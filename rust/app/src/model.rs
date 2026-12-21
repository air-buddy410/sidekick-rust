//! Port of the logic in Sidekick 1.4.5 `Model.swift` the menu bar and the S2 panel need: the
//! `status --json` shapes (BSD §2, §6.7, 9.3), the CLI call, config reads and the top problem.
//! The app only reads files and calls the CLI; it never writes config or state.
use crate::strings::{t, tf};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub kind: Option<String>,
    pub ssd: Option<bool>,
    pub ports: Option<BTreeMap<String, Option<bool>>>,
    pub cpu_pct: Option<f64>,
    pub mem_free_bytes: Option<i64>,
    pub disk_free_bytes: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Up {
    Up,
    Off,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Cable,
    Lan,
    Wifi,
    Vpn,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Worker {
    pub name: String,
    pub kind: Option<String>,
    pub switch: String,
    pub reason: Option<String>,
    pub since: Option<String>,
    pub path: Option<String>,
    pub latency_ms: Option<f64>,
    pub ssd: Option<bool>,
    pub ports: Option<BTreeMap<String, Option<bool>>>,
    pub cpu_pct: Option<f64>,
    pub mem_free_bytes: Option<i64>,
    pub disk_free_bytes: Option<i64>,
    pub iface: Option<String>,
    pub busy: Option<bool>,
    /// v1.3 BSD 9.3; none = CLI v1.2
    pub running: Option<i64>,
    pub max_jobs: Option<i64>,
    pub waiting: Option<i64>,
}

impl Worker {
    pub fn title(&self) -> &str {
        self.kind.as_deref().unwrap_or(&self.name)
    }
    /// At the FileVault password screen after a restart (U64): drawn like unreachable, own words.
    pub fn locked(&self) -> bool {
        self.switch != "on" && self.reason.as_deref() == Some("locked")
    }
    pub fn up(&self) -> Up {
        if self.switch == "on" {
            Up::Up
        } else if self.reason.as_deref() == Some("unreachable") || self.locked() {
            Up::Down
        } else {
            Up::Off
        }
    }
    pub fn full(&self) -> bool {
        self.up() == Up::Up
            && self
                .max_jobs
                .is_some_and(|m| self.running.unwrap_or(0) >= m)
    }
    pub fn link(&self) -> Option<Link> {
        match self.path.as_deref()? {
            "cable" => Some(Link::Cable),
            "lan"
                if self
                    .iface
                    .as_deref()
                    .is_some_and(|i| i.to_lowercase().contains("wi-fi")) =>
            {
                Some(Link::Wifi)
            }
            "lan" => Some(Link::Lan),
            "vpn" => Some(Link::Vpn),
            _ => None,
        }
    }
}

pub fn link_name(l: Link) -> &'static str {
    match l {
        Link::Cable => "Thunderbolt",
        Link::Lan => "LAN",
        Link::Wifi => "Wi-Fi",
        Link::Vpn => "VPN",
    }
}

/// Host jobs (BSD §6.1) and worker jobs: running.json `since` (§6.2), or the ps fallback with only
/// `cmd` and `elapsed` (§6.7).
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunningJob {
    pub id: Option<String>,
    pub cmd: String,
    pub dir: Option<String>,
    pub started_at: Option<String>,
    pub since: Option<String>,
    pub machine: Option<String>,
    pub label: Option<String>,
    pub kind: Option<String>,
    pub elapsed: Option<String>,
}

impl RunningJob {
    /// Start in Unix seconds: startedAt, else since, else the status time minus ps `elapsed`.
    pub fn start(&self, status_ts: Option<i64>) -> Option<i64> {
        let at = self.started_at.as_deref().or(self.since.as_deref());
        at.and_then(parse_ts)
            .or_else(|| Some(status_ts? - etime_seconds(self.elapsed.as_deref()?)))
    }
}

/// ps etime `[[dd-]hh:]mm:ss` in seconds.
pub fn etime_seconds(e: &str) -> i64 {
    let (d, hms) = e
        .split_once('-')
        .map_or((0, e), |(d, r)| (d.parse().unwrap_or(0), r));
    d * 86400
        + hms
            .split(':')
            .fold(0, |a, p| a * 60 + p.parse::<i64>().unwrap_or(0))
}

/// One ticket of `status --json` queue[] (BSD 9.3), oldest first.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Queued {
    pub id: String,
    pub kind: Option<String>,
    pub label: Option<String>,
    pub cmd: String,
    pub workers: Vec<String>,
    pub since: String,
    pub pos: i64,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub ts: String,
    pub role: Option<String>,
    pub data_root: Option<String>,
    pub data_free_bytes: Option<i64>,
    pub host: Option<Metrics>,
    #[serde(default)]
    pub workers: Vec<Worker>,
    pub jobs: Vec<RunningJob>,
    #[serde(default)]
    pub queue: Vec<Queued>,
}

impl Status {
    /// Host shape (BSD §2) and worker shape (§6.7): a worker has its own metrics at the top.
    pub fn parse(d: &[u8]) -> Result<Status, String> {
        let v: Value = serde_json::from_slice(d).map_err(|e| e.to_string())?;
        let mut s = Status::deserialize(&v).map_err(|e| e.to_string())?;
        if s.is_worker() {
            s.host = Some(Metrics::deserialize(&v).map_err(|e| e.to_string())?);
        }
        Ok(s)
    }
    pub fn is_worker(&self) -> bool {
        self.role.as_deref() == Some("worker")
    }
    pub fn jobs_on(&self, n: &str) -> usize {
        self.jobs
            .iter()
            .filter(|j| j.machine.as_deref() == Some(n))
            .count()
    }
    /// The CI supervisor and other tools take a worker's lock without a running/ entry.
    pub fn used_elsewhere(&self, w: &Worker) -> bool {
        w.busy == Some(true) && self.jobs_on(&w.name) == 0
    }
    pub fn all_off(&self) -> bool {
        self.workers.iter().all(|w| w.up() != Up::Up)
    }
}

/// The config keys the app reads, each on its own like `Store.refresh`: one odd value never hides
/// the others, and nothing is ever written back.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub role: Option<String>,
    /// clamped to 10..300 s; none = 30
    pub poll_seconds: u64,
    pub workers: Vec<String>,
}

impl Config {
    pub fn parse(d: &[u8]) -> Option<Config> {
        let v: Value = serde_json::from_slice(d).ok()?;
        Some(Config {
            role: v["role"].as_str().map(String::from),
            poll_seconds: v["pollSeconds"]
                .as_i64()
                .map_or(30, |s| s.clamp(10, 300) as u64),
            workers: v["workers"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|w| w["name"].as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
        })
    }
}

/// One merged line pair of state/jobs.jsonl (BSD §3): start + end of a job id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JobRecord {
    pub id: String,
    pub cmd: String,
    pub dir: String,
    pub machine: Option<String>,
    pub label: Option<String>,
    /// Unix seconds
    pub start: i64,
    pub exit: Option<i64>,
    pub duration_ms: Option<i64>,
    /// none = still running
    pub status: Option<String>,
}

impl JobRecord {
    /// Newest first, at most `keep`. A half-written last line (CLI still appending) is skipped.
    pub fn parse(text: &str, keep: usize) -> Vec<JobRecord> {
        let mut by_id: HashMap<String, JobRecord> = HashMap::new();
        for l in text.lines() {
            let Ok(v) = serde_json::from_str::<Value>(l) else {
                continue;
            };
            let (Some(id), Some(ev), Some(ts)) = (
                v["id"].as_str(),
                v["event"].as_str(),
                v["ts"].as_str().and_then(parse_ts),
            ) else {
                continue;
            };
            let r = by_id.entry(id.to_string()).or_insert_with(|| JobRecord {
                id: id.to_string(),
                ..Default::default()
            });
            let s = |k: &str| v[k].as_str().map(String::from);
            if let Some(x) = s("cmd") {
                r.cmd = x;
            }
            if let Some(x) = s("dir") {
                r.dir = x;
            }
            if let Some(x) = s("machine") {
                r.machine = Some(x);
            }
            if let Some(x) = s("label") {
                r.label = Some(x);
            }
            if ev == "start" {
                r.start = ts;
            } else {
                r.exit = v["exit"].as_i64();
                r.duration_ms = v["durationMs"].as_i64();
                r.status = Some(s("status").unwrap_or_else(|| "failed".into()));
                if r.start == 0 {
                    r.start = ts - r.duration_ms.unwrap_or(0) / 1000;
                }
            }
        }
        let mut out: Vec<JobRecord> = by_id.into_values().collect();
        out.sort_by(|a, b| b.start.cmp(&a.start).then_with(|| a.id.cmp(&b.id)));
        out.truncate(keep);
        out
    }
}

/// ISO-8601 as the CLI writes it (`2026-12-21T10:39:25+08:00`, or `Z`) to Unix seconds.
pub fn parse_ts(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let n = |r: std::ops::Range<usize>| -> Option<i64> { s.get(r)?.parse().ok() };
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' {
        return None;
    }
    let (y, mo, d, h, mi, se) = (
        n(0..4)?,
        n(5..7)?,
        n(8..10)?,
        n(11..13)?,
        n(14..16)?,
        n(17..19)?,
    );
    let mut i = 19;
    if b.get(i) == Some(&b'.') {
        i += 1;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
    }
    let off = match b.get(i)? {
        b'Z' if b.len() == i + 1 => 0,
        c @ (b'+' | b'-') if b.len() == i + 6 && b[i + 3] == b':' => {
            let o = n(i + 1..i + 3)? * 3600 + n(i + 4..i + 6)? * 60;
            if *c == b'-' { -o } else { o }
        }
        _ => return None,
    };
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    // days from civil (Howard Hinnant)
    let y = if mo <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if mo > 2 { mo - 3 } else { mo + 9 }) + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    Some(days * 86400 + h * 3600 + mi * 60 + se - off)
}

/// Where the app reads: `$SIDEKICK_HOME` (empty = unset, as the CLI) or the default app folder.
/// The config is `$SIDEKICK_CONFIG` when non-empty, else `<home>/config.json`, as `conf_paths`.
#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    pub home: PathBuf,
    config: PathBuf,
    /// the CLI the app runs; none = not found
    pub cli: Option<PathBuf>,
}

impl Paths {
    pub fn new(
        sidekick_home: Option<OsString>,
        sidekick_config: Option<OsString>,
        user_home: &Path,
        resources: &Path,
    ) -> Paths {
        let home = sidekick_home.filter(|h| !h.is_empty()).map_or_else(
            || user_home.join("Library/Application Support/Sidekick"),
            PathBuf::from,
        );
        let config = sidekick_config
            .filter(|c| !c.is_empty())
            .map_or_else(|| home.join("config.json"), PathBuf::from);
        Paths {
            home,
            config,
            cli: cli_path(user_home, resources),
        }
    }
    pub fn from_env() -> Paths {
        let user = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        Paths::new(
            std::env::var_os("SIDEKICK_HOME"),
            std::env::var_os("SIDEKICK_CONFIG"),
            &user,
            &resources_dir(),
        )
    }
    pub fn config(&self) -> PathBuf {
        self.config.clone()
    }
    pub fn jobs(&self) -> PathBuf {
        self.home.join("state/jobs.jsonl")
    }
    pub fn board(&self) -> PathBuf {
        self.home.join("state/board.json")
    }
    pub fn watch_pid(&self) -> PathBuf {
        self.home.join("state/watch/pid")
    }

    /// Runs the CLI. `input` goes to stdin, `env` is added to the app's environment, `ok` = exit
    /// codes that are answers, not errors. Error text = stderr without "sidekick: ".
    pub fn run_cli(
        &self,
        args: &[&str],
        input: Option<&[u8]>,
        env: &[(&str, &str)],
        ok: &[i32],
    ) -> Result<Vec<u8>, String> {
        let exe = self
            .cli
            .as_deref()
            .ok_or_else(|| t("The sidekick CLI was not found."))?;
        run(exe, args, input, env, ok, CLI_TIMEOUT)
    }
}

/// Above the 20 s cap of the metrics ssh inside `status` (bash `cap 20`), so a slow worker is not
/// reported as a dead CLI.
pub const CLI_TIMEOUT: Duration = Duration::from_secs(30);

fn run(
    exe: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    env: &[(&str, &str)],
    ok: &[i32],
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let mut c = Command::new(exe)
        .args(args)
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut stdin = c.stdin.take();
    if let (Some(i), Some(w)) = (input, stdin.as_mut()) {
        // config is a few kB, under the pipe buffer, so writing before reading cannot block
        let _ = w.write_all(i);
    }
    drop(stdin);
    let drain = |p: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(mut p) = p {
                let _ = p.read_to_end(&mut b);
            }
            b
        })
    };
    let out = drain(c.stdout.take().map(|p| Box::new(p) as _));
    let err = drain(c.stderr.take().map(|p| Box::new(p) as _));
    let end = Instant::now() + timeout;
    let st = loop {
        match c.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None if Instant::now() >= end => {
                let _ = c.kill();
                let _ = c.wait();
                return Err(format!("no answer after {} s", timeout.as_secs_f32()));
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    let (out, err) = (
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    );
    match st.code() {
        Some(code) if ok.contains(&code) => Ok(out),
        code => {
            let msg = String::from_utf8_lossy(&err)
                .trim()
                .replace("sidekick: ", "");
            Err(if msg.is_empty() {
                format!("exit {}", code.unwrap_or(-1))
            } else {
                msg
            })
        }
    }
}

/// `Contents/Resources` of the bundle; a bare binary (`target/release/Sidekick`) uses its own
/// folder, like `Bundle.main` does, so it finds the CLI built next to it.
pub fn resources_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().unwrap_or(Path::new("/"));
    if dir.ends_with("Contents/MacOS") {
        dir.join("../Resources")
    } else {
        dir.to_path_buf()
    }
}

/// The bundled CLI first: a CLI on an external drive would need the removable-volume permission.
pub fn cli_path(user_home: &Path, resources: &Path) -> Option<PathBuf> {
    [
        resources.join("sidekick"),
        user_home.join(".local/bin/sidekick"),
        "/opt/homebrew/bin/sidekick".into(),
        "/usr/local/bin/sidekick".into(),
    ]
    .into_iter()
    .find(|p| {
        std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemKind {
    Setup,
    Cli,
    Unreachable,
    Ssd,
    Port,
}

/// The one problem worth showing first (DBD §5); its fix button comes with the full S2 (D2).
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub kind: ProblemKind,
    pub worker: Option<String>,
    pub title: String,
    pub body: String,
}

/// What the menu bar and the panel show, from the last refresh.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub has_config: bool,
    pub config: Option<Config>,
    /// kept when a later call fails, like `Store.status`
    pub status: Option<Status>,
    pub cli_error: Option<String>,
    /// Unix seconds of the last refresh
    pub checked_at: Option<i64>,
}

impl Snapshot {
    pub fn new() -> Snapshot {
        Snapshot {
            has_config: false,
            config: None,
            status: None,
            cli_error: None,
            checked_at: None,
        }
    }
    /// `Store.refresh` for D1: config, then `status --json`.
    pub fn refresh(&mut self, p: &Paths, now: i64) {
        let cfg = std::fs::read(p.config()).ok();
        self.has_config = cfg.is_some();
        self.config = cfg.as_deref().and_then(Config::parse);
        match p
            .run_cli(&["status", "--json"], None, &[], &[0])
            .and_then(|d| Status::parse(&d))
        {
            Ok(s) => {
                self.status = Some(s);
                self.cli_error = None;
            }
            Err(e) => self.cli_error = Some(e),
        }
        self.checked_at = Some(now);
    }
    pub fn poll_seconds(&self) -> u64 {
        self.config.as_ref().map_or(30, |c| c.poll_seconds)
    }
    pub fn checking(&self) -> bool {
        self.status.is_none() && self.cli_error.is_none()
    }
    pub fn job_count(&self) -> usize {
        self.status.as_ref().map_or(0, |s| s.jobs.len())
    }
    pub fn workers(&self) -> &[Worker] {
        self.status.as_ref().map_or(&[], |s| &s.workers)
    }

    pub fn problems(&self) -> Vec<Problem> {
        let p = |kind, worker: Option<&str>, title: String, body: String| Problem {
            kind,
            worker: worker.map(String::from),
            title,
            body,
        };
        if !self.has_config {
            return vec![p(
                ProblemKind::Setup,
                None,
                t("Sidekick is not set up yet"),
                t("Answer a few questions so Sidekick knows your workers and data folder."),
            )];
        }
        let mut out = Vec::new();
        if let Some(e) = &self.cli_error {
            out.push(p(
                ProblemKind::Cli,
                None,
                t("The sidekick CLI is not answering"),
                e.clone(),
            ));
        }
        let Some(s) = &self.status else { return out };
        let others = s.workers.iter().any(|w| w.up() == Up::Up);
        // locked has its own line in the Overview list (T51)
        for w in s
            .workers
            .iter()
            .filter(|w| w.up() == Up::Down && !w.locked())
        {
            let body = if others {
                t("New jobs go to the other workers.")
            } else {
                t("New jobs run on this Mac.")
            };
            out.push(p(
                ProblemKind::Unreachable,
                Some(&w.name),
                tf("%@ unreachable", &[&w.title()]),
                body,
            ));
        }
        // K32 U108: run uses rsync over vpn, no mount
        for w in s.workers.iter().filter(|w| {
            w.up() == Up::Up && w.ssd == Some(false) && w.path.as_deref() != Some("vpn")
        }) {
            out.push(p(
                ProblemKind::Ssd,
                Some(&w.name),
                t("Shared SSD disconnected"),
                tf(
                    "%@ cannot open files on the shared drive until it is back.",
                    &[&w.title()],
                ),
            ));
        }
        for w in s.workers.iter().filter(|w| w.up() == Up::Up) {
            for (port, _) in w
                .ports
                .iter()
                .flatten()
                .filter(|(_, ok)| **ok == Some(false))
            {
                out.push(p(
                    ProblemKind::Port,
                    Some(&w.name),
                    tf("Model proxy down on %@", &[&w.title()]),
                    tf(
                        "Port %@ is not forwarded, so jobs there cannot reach the proxy on the host.",
                        &[port],
                    ),
                ));
            }
        }
        out
    }
    pub fn top(&self) -> Option<Problem> {
        self.problems().into_iter().next()
    }
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot::new()
    }
}

/// D-34: "2 of 2 jobs · full · 3 waiting"; full is said in words, not only by weight.
pub fn jobs_line(w: &Worker, s: &Status) -> String {
    if w.locked() {
        return t("Not taking jobs");
    }
    if w.up() != Up::Up {
        return String::new();
    }
    if let Some(m) = w.max_jobs {
        let k = w.running.unwrap_or(s.jobs_on(&w.name) as i64);
        let q = w.waiting.unwrap_or(0);
        if k == 0 && q == 0 {
            return t("No jobs");
        }
        let mut out = tf("%lld of %lld jobs", &[&k, &m]);
        if k >= m {
            out += &format!(" · {}", t("full"));
        }
        if q > 0 {
            out += &format!(" · {}", tf("%lld waiting", &[&q]));
        }
        return out;
    }
    if s.used_elsewhere(w) {
        return t("Locked by another process");
    }
    match s.jobs_on(&w.name) {
        0 => t("No jobs"),
        k => tf("%lld jobs running", &[&k]),
    }
}

/// The menu row shows the job count once a worker holds or awaits jobs (S2 D-34).
pub fn compact_jobs(w: &Worker) -> bool {
    w.up() == Up::Up
        && w.max_jobs.is_some()
        && (w.running.unwrap_or(0) > 0 || w.waiting.unwrap_or(0) > 0)
}

/// Running time in words so it is never read as a start time (DBD §4): "3 min 12 s".
pub fn fmt_dur(sec: i64) -> String {
    let (h, m, s) = (sec / 3600, sec / 60 % 60, sec % 60);
    if h > 0 {
        tf("%lld h %lld min", &[&h, &m])
    } else if m > 0 {
        tf("%lld min %lld s", &[&m, &s])
    } else {
        tf("%lld s", &[&s])
    }
}

/// Folder relative to the data root so the column stays readable.
pub fn short_dir(p: &str, root: Option<&str>) -> String {
    if let Some(r) = root.and_then(|r| p.strip_prefix(r)?.strip_prefix('/')) {
        return r.to_string();
    }
    let parts: Vec<&str> = p.split('/').filter(|s| !s.is_empty()).collect();
    if p.starts_with("/Volumes/") && parts.len() > 2 {
        return parts[2..].join("/");
    }
    p.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = include_str!("../tests/fixtures/status-host.json");
    const WORKER: &str = include_str!("../tests/fixtures/status-worker.json");
    const PORTS_NULL: &str = include_str!("../tests/fixtures/status-ports-null.json");
    /// Shapes from the Swift selftest (T57): full, locked, queue; plus unreachable, SSD and port.
    const MIXED: &str = r#"{"ts":"2026-12-02T14:32:00+08:00","role":"host","dataRoot":"/Volumes/W",
      "workers":[{"name":"a","kind":"MacBook Pro","switch":"on","path":"cable","running":2,"maxJobs":2,"waiting":3,"ports":{"20128":false}},
       {"name":"b","switch":"off","reason":"locked","since":"2026-12-02T13:58:00+08:00"},
       {"name":"c","switch":"on","path":"lan","iface":"Wi-Fi","running":1,"maxJobs":2,"waiting":0,"ssd":false},
       {"name":"d","switch":"off","reason":"unreachable","path":"vpn"}],
      "queue":[{"id":"q1","kind":"run","label":null,"cmd":"make","workers":["a","c"],"since":"2026-12-02T14:05:00+08:00","pos":1}],
      "jobs":[{"id":"j1","cmd":"ffmpeg -i x","dir":"/Volumes/W/video","startedAt":"2026-12-02T14:30:00+08:00","machine":"a","label":"render promo"}]}"#;

    fn snap(status: &str) -> Snapshot {
        Snapshot {
            has_config: true,
            config: None,
            status: Some(Status::parse(status.as_bytes()).unwrap()),
            cli_error: None,
            checked_at: None,
        }
    }

    #[test]
    fn real_cli_status_parses() {
        let s = Status::parse(HOST.as_bytes()).unwrap();
        assert!(!s.is_worker());
        assert_eq!(s.host.as_ref().unwrap().kind.as_deref(), Some("Mac mini"));
        let w = &s.workers[0];
        assert_eq!(
            (w.title(), w.up(), w.max_jobs),
            ("MacBook Air", Up::Off, Some(2))
        );
        assert!(snap(HOST).problems().is_empty());
        // worker shape: metrics at the top, a ps-fallback job with only cmd + elapsed
        let ws = Status::parse(WORKER.as_bytes()).unwrap();
        assert!(
            ws.is_worker() && ws.workers.is_empty() && ws.host.unwrap().mem_free_bytes.is_some()
        );
        let j = &ws.jobs[0];
        let ts = parse_ts(&ws.ts).unwrap();
        assert_eq!(
            j.start(Some(ts)),
            Some(ts - etime_seconds(j.elapsed.as_deref().unwrap()))
        );
        assert!(Status::parse(b"{\"ts\":\"x\"}").is_err());
    }

    #[test]
    fn worker_states_problems_and_job_lines() {
        let sn = snap(MIXED);
        let s = sn.status.as_ref().unwrap();
        let ups: Vec<Up> = s.workers.iter().map(Worker::up).collect();
        assert_eq!(ups, [Up::Up, Up::Down, Up::Up, Up::Down]);
        assert!(s.workers[1].locked() && s.workers[0].full() && !s.workers[2].full());
        assert_eq!(s.workers[2].link(), Some(Link::Wifi));
        assert_eq!(s.workers[0].link(), Some(Link::Cable));
        let kinds: Vec<_> = sn
            .problems()
            .iter()
            .map(|p| (p.kind, p.worker.clone().unwrap()))
            .collect();
        assert_eq!(
            kinds,
            [
                (ProblemKind::Unreachable, "d".into()),
                (ProblemKind::Ssd, "c".into()),
                (ProblemKind::Port, "a".into())
            ]
        );
        assert_eq!(sn.top().unwrap().body, "New jobs go to the other workers.");
        assert_eq!(
            jobs_line(&s.workers[0], s),
            "2 of 2 jobs · full · 3 waiting"
        );
        assert_eq!(jobs_line(&s.workers[2], s), "1 of 2 jobs");
        assert_eq!(jobs_line(&s.workers[1], s), "Not taking jobs");
        assert!(compact_jobs(&s.workers[0]) && !compact_jobs(&s.workers[1]));
        assert_eq!(s.queue[0].workers, ["a", "c"]);
        assert_eq!(
            short_dir("/Volumes/W/video", s.data_root.as_deref()),
            "video"
        );
        assert_eq!(short_dir("/Volumes/X/a/b", None), "a/b");
        assert_eq!(s.jobs[0].start(None), parse_ts("2026-12-02T06:30:00Z"));
    }

    #[test]
    fn nullable_ports_keep_status_intact_and_only_false_is_a_problem() {
        let s = Status::parse(PORTS_NULL.as_bytes()).unwrap();
        assert_eq!((s.workers.len(), s.jobs.len()), (1, 1));
        let w = &s.workers[0];
        assert_eq!((w.up(), w.title()), (Up::Up, "MacBook Pro"));
        let ports = w.ports.as_ref().unwrap();
        assert_eq!(
            (ports["20128"], ports["20129"], ports["20130"]),
            (Some(true), Some(false), None)
        );
        assert_eq!(
            s.host.as_ref().unwrap().ports.as_ref().unwrap()["20128"],
            None
        );
        let sn = snap(PORTS_NULL);
        assert!(sn.status.is_some() && sn.cli_error.is_none());
        let problems = sn.problems();
        assert_eq!(problems.len(), 1);
        assert_eq!(
            (problems[0].kind, problems[0].worker.as_deref()),
            (ProblemKind::Port, Some("a"))
        );
        assert!(problems[0].body.contains("20129"));
    }

    #[test]
    fn setup_and_cli_problems_come_first() {
        let mut sn = snap(MIXED);
        sn.cli_error = Some("boom".into());
        assert_eq!(sn.top().unwrap().kind, ProblemKind::Cli);
        sn.has_config = false;
        assert_eq!(sn.problems().len(), 1);
        assert_eq!(sn.top().unwrap().kind, ProblemKind::Setup);
        let fresh = Snapshot::new();
        assert!(fresh.checking() && fresh.job_count() == 0 && fresh.poll_seconds() == 30);
    }

    #[test]
    fn config_poll_seconds_is_clamped_and_odd_values_do_not_hide_others() {
        let c = |s: &str| Config::parse(s.as_bytes()).unwrap();
        assert_eq!(c(r#"{"pollSeconds":5}"#).poll_seconds, 10);
        assert_eq!(c(r#"{"pollSeconds":900}"#).poll_seconds, 300);
        assert_eq!(c(r#"{"pollSeconds":15}"#).poll_seconds, 15);
        assert_eq!(c(r#"{}"#).poll_seconds, 30);
        let odd = c(r#"{"pollSeconds":"x","role":"worker","workers":[{"name":"mb"},{"lan":"x"}]}"#);
        assert_eq!(
            (odd.poll_seconds, odd.role.as_deref()),
            (30, Some("worker"))
        );
        assert_eq!(odd.workers, ["mb"]);
        assert!(Config::parse(b"{").is_none());
    }

    #[test]
    fn timestamps_and_durations() {
        assert_eq!(parse_ts("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_ts("2026-12-21T10:39:25+08:00"),
            parse_ts("2026-12-21T02:39:25Z")
        );
        assert_eq!(
            parse_ts("2024-02-29T12:00:00.250-05:30"),
            parse_ts("2024-02-29T17:30:00Z")
        );
        for bad in [
            "",
            "2026-12-21",
            "2026-13-01T00:00:00Z",
            "2026-12-21T10:39:25+0800",
            "2026-12-21T10:39:25",
        ] {
            assert_eq!(parse_ts(bad), None, "{bad}");
        }
        assert_eq!(etime_seconds("1-01:02:03"), 90123);
        assert_eq!(etime_seconds("05:07"), 307);
        assert_eq!(fmt_dur(3 * 3600 + 10 * 60 + 5), "3 h 10 min");
        assert_eq!(fmt_dur(192), "3 min 12 s");
        assert_eq!(fmt_dur(9), "9 s");
    }

    #[test]
    fn job_history_merges_start_and_end_newest_first() {
        let text = concat!(
            r#"{"id":"a","event":"start","ts":"2026-12-02T10:00:00+08:00","cmd":"make","dir":"/d","machine":"mb","label":"build"}"#,
            "\n",
            r#"{"id":"b","event":"end","ts":"2026-12-02T12:00:00+08:00","cmd":"x","exit":null,"durationMs":60000,"status":"expired"}"#,
            "\n",
            r#"{"id":"a","event":"end","ts":"2026-12-02T10:05:00+08:00","exit":0,"durationMs":300000,"status":"ok"}"#,
            "\n",
            r#"{"id":"c","event":"start","ts":"2026-12-02T11:00:00+08:00","cmd":"half"#,
        );
        let r = JobRecord::parse(text, 200);
        assert_eq!(
            r.iter().map(|j| j.id.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(r[0].start, parse_ts("2026-12-02T11:59:00+08:00").unwrap());
        assert_eq!(
            (r[1].label.as_deref(), r[1].status.as_deref(), r[1].exit),
            (Some("build"), Some("ok"), Some(0))
        );
        assert_eq!(JobRecord::parse(text, 1).len(), 1);
    }

    #[test]
    fn paths_follow_sidekick_home_like_the_cli() {
        let tmp = std::env::temp_dir().join(format!("sk-app-paths-{}", std::process::id()));
        let none = Path::new("/nonexistent");
        let p = Paths::new(Some(tmp.clone().into()), None, none, none);
        assert_eq!(p.config(), tmp.join("config.json"));
        assert_eq!(p.jobs(), tmp.join("state/jobs.jsonl"));
        assert_eq!(p.board(), tmp.join("state/board.json"));
        assert_eq!(p.watch_pid(), tmp.join("state/watch/pid"));
        let user = Path::new("/Users/x");
        let d = Paths::new(Some("".into()), None, user, none);
        assert_eq!(d.home, user.join("Library/Application Support/Sidekick"));
        assert_eq!(Paths::new(None, None, user, none).home, d.home);
    }

    #[test]
    fn sidekick_config_sets_config_path_and_state_stays_in_home() {
        let base = std::env::temp_dir().join(format!("sk-app-cfg-{}", std::process::id()));
        let home = base.join("home");
        let alt = base.join("alternate.json");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(
            &alt,
            r#"{"role":"worker","pollSeconds":12,"workers":[{"name":"mb"}]}"#,
        )
        .unwrap();
        let none = Path::new("/nonexistent");
        let p = Paths::new(
            Some(home.clone().into()),
            Some(alt.clone().into()),
            none,
            none,
        );
        assert_eq!(p.config(), alt);
        assert_eq!(p.jobs(), home.join("state/jobs.jsonl"));
        assert_eq!(p.board(), home.join("state/board.json"));
        let mut sn = Snapshot::new();
        sn.refresh(&p, 7);
        assert!(sn.has_config);
        assert_eq!(sn.poll_seconds(), 12);
        let c = sn.config.as_ref().unwrap();
        assert_eq!(c.role.as_deref(), Some("worker"));
        assert_eq!(c.workers, ["mb"]);
        let def = Paths::new(Some(home.clone().into()), None, none, none);
        assert_eq!(def.config(), home.join("config.json"));
        let empty = Paths::new(Some(home.clone().into()), Some("".into()), none, none);
        assert_eq!(empty.config(), home.join("config.json"));
        let mut dsn = Snapshot::new();
        dsn.refresh(&def, 8);
        assert!(!dsn.has_config && dsn.config.is_none());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn run_cli_errors_missing_cli_stderr_and_timeout() {
        let dir = std::env::temp_dir().join(format!("sk-app-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let none = Path::new("/nonexistent");
        let mut p = Paths::new(Some(dir.clone().into()), None, none, none);
        p.cli = None;
        assert_eq!(
            p.run_cli(&["status"], None, &[], &[0]),
            Err("The sidekick CLI was not found.".into())
        );
        let exe = dir.join("sidekick");
        std::fs::write(
            &exe,
            "#!/bin/sh\ncase $1 in\n echo) cat; echo \"$SK_X\";;\n fail) echo 'sidekick: boom' >&2; exit 2;;\n quiet) exit 3;;\n slow) sleep 5;;\nesac\n",
        )
        .unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(cli_path(none, &dir), Some(exe.clone()));
        p.cli = Some(exe.clone());
        assert_eq!(
            p.run_cli(&["echo"], Some(b"in\n"), &[("SK_X", "env")], &[0]),
            Ok(b"in\nenv\n".to_vec())
        );
        assert_eq!(p.run_cli(&["fail"], None, &[], &[0]), Err("boom".into()));
        assert_eq!(p.run_cli(&["quiet"], None, &[], &[0]), Err("exit 3".into()));
        assert_eq!(p.run_cli(&["quiet"], None, &[], &[0, 3]), Ok(vec![]));
        let t0 = Instant::now();
        let r = run(&exe, &["slow"], None, &[], &[0], Duration::from_millis(300));
        assert!(
            r.unwrap_err().starts_with("no answer after") && t0.elapsed() < Duration::from_secs(3)
        );
        // a refresh with a failing CLI keeps the last status and records the error
        let mut sn = snap(HOST);
        std::fs::write(dir.join("config.json"), r#"{"pollSeconds":12}"#).unwrap();
        p.cli = Some(dir.join("missing"));
        sn.refresh(&p, 7);
        assert!(sn.status.is_some() && sn.cli_error.is_some() && sn.poll_seconds() == 12);
        assert_eq!(sn.checked_at, Some(7));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
