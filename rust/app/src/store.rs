//! Store (Model.swift/Board.swift/Quota.swift/Workers.swift/Update.swift): state and operations
//! without AppKit. The UI polls `refresh()` and calls the action methods; nothing here draws.
use crate::board::{Board, Note, Tone, Usage, action_note};
use crate::config::{Config, WorkerOpts};
use crate::demo::Demo;
use crate::model::{
    Problem, Snapshot, Status, Up, Worker, and_list, compute_problems, fmt_dur, fmt_waited, hm,
    parse_ts, tail,
};
use crate::quota::{
    QState, Quota, quota_problems as quota_problem_count, source_title, window_adj,
};
use crate::strings::{t, tf};
use crate::workers::{
    AdminRunner, Awake, Doctor, HCardState, Health, SSHResult, SyncFile, SyncW, ToolsReport,
    UpdateInfo, Updates, WorkerStats, admin_result, app_version, awake_holds, awake_request,
    demo_install_stages, is_executable_file, look_count, parse_updates, run_admin_osascript,
    stage_text, suhu_path, suhu_request, user_name,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub body: String,
}

/// App-only values Swift kept in UserDefaults (`seenFailuresAt`, `updateLater`), stored in
/// `state/app-prefs.json` so they survive a restart without touching CLI files. `updateTriedAt` is
/// memory-only like Swift's `@ObservationIgnored`, so the hourly update gate restarts with the app.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPrefs {
    pub seen_failures_at: Option<i64>,
    pub update_later: Option<String>,
}

impl AppPrefs {
    pub fn load(path: &std::path::Path) -> AppPrefs {
        std::fs::read(path)
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default()
    }
}

/// One running `sidekick update` (S20): the runner thread owns the child, reads the last line of
/// `state/update/app-run.log` every 500 ms and records the exit code.
#[derive(Debug)]
pub struct Installer {
    pid: i32,
    state: Mutex<InstallState>,
}

#[derive(Debug, Default)]
struct InstallState {
    stage: Option<String>,
    rc: Option<i32>,
}

/// Persistent-in-memory part of `Store.notify()`: what was already announced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotifyState {
    pub seen_events: Option<BTreeSet<String>>,
    pub notified: BTreeSet<String>,
    pub first_seen: BTreeMap<String, i64>,
}

/// R9 / AC5: one notification when a problem appears, not one per poll; jobs follow R25 (R27).
/// A worker posts nothing (U11). Pure: returns the notifications to send and the next state.
pub fn notifications(
    prev: &NotifyState,
    role: Option<&str>,
    problems: &[Problem],
    history: &[crate::model::JobRecord],
    long_job_seconds: i64,
    title_of: &dyn Fn(Option<&str>) -> String,
) -> (Vec<Notification>, NotifyState) {
    if role == Some("worker") {
        return (Vec::new(), prev.clone());
    }
    let mut next = prev.clone();
    let mut out = Vec::new();
    let keys: BTreeSet<String> = problems.iter().map(Problem::key).collect();
    for p in problems {
        let key = p.key();
        if !prev.notified.contains(&key) {
            out.push(Notification {
                id: key,
                title: p.title.clone(),
                body: p.body.clone(),
            });
        }
    }
    next.notified = keys.clone();
    next.first_seen.retain(|k, _| keys.contains(k));
    if let Some(seen) = &prev.seen_events {
        for (r, n) in crate::model::JobRecord::notices(history, seen, long_job_seconds) {
            let m = title_of(r.machine.as_deref());
            let d = r.duration_ms.map(|ms| fmt_dur(ms / 1000));
            let note = match n {
                crate::model::Notice::Start => Notification {
                    id: format!("{} s", r.id),
                    title: tf("Job started: %@", &[&r.name()]),
                    body: m,
                },
                crate::model::Notice::Done => Notification {
                    id: format!("{} e", r.id),
                    title: tf("Job finished: %@", &[&r.name()]),
                    body: [Some(m), d]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · "),
                },
                crate::model::Notice::Failed if r.outcome() == crate::model::Outcome::Expired => {
                    Notification {
                        id: format!("{} e", r.id),
                        title: tf("Job expired: %@", &[&r.name()]),
                        body: tf("Not run: waited %@", &[&fmt_waited(r.wait_ms)]),
                    }
                }
                crate::model::Notice::Failed => Notification {
                    id: format!("{} e", r.id),
                    title: tf("Job failed: %@", &[&r.name()]),
                    body: [Some(m), r.exit.map(|e| tf("Exit %lld", &[&e])), d]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · "),
                },
            };
            out.push(note);
        }
    }
    next.seen_events = Some(crate::model::JobRecord::events(history));
    (out, next)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookAt {
    pub sym: String,
    pub title: String,
    pub hint: String,
}

/// The held caffeinate processes. A clone holds none: only the Store that spawned them owns them.
#[derive(Debug, Default)]
struct Procs(BTreeMap<String, Child>);

impl Clone for Procs {
    fn clone(&self) -> Procs {
        Procs::default()
    }
}

/// `Clone` gives the UI a copy to draw from while the poll thread keeps the original (D3); a copy
/// holds no caffeinate process; the UI never calls `hold_awake` on it.
#[derive(Debug, Clone)]
pub struct Store {
    pub paths: crate::model::Paths,
    pub demo: Option<String>,
    pub fixed_now: Option<i64>,
    pub app_version: String,
    pub status: Option<Status>,
    pub cli_error: Option<String>,
    pub action_error: Option<String>,
    pub checked_at: Option<i64>,
    pub history: Vec<crate::model::JobRecord>,
    pub pending: BTreeSet<String>,
    pub poll_seconds: u64,
    pub role: Option<String>,
    pub ssh_results: BTreeMap<String, SSHResult>,
    pub ssh_testing: BTreeSet<String>,
    pub long_job_seconds: i64,
    pub wait_minutes: i64,
    pub clean_gb: i64,
    pub board: Option<Board>,
    pub board_error: Option<String>,
    pub report_running: bool,
    pub board_note: Option<Note>,
    pub quota: Option<Quota>,
    pub quota_reading: bool,
    pub quota_error: Option<String>,
    pub quota_auto: bool,
    pub quota_minutes: i64,
    pub quota_low: i64,
    pub caffeinate: BTreeSet<String>,
    /// D3/app sets this true to hold real `/usr/bin/caffeinate` processes; tests keep it false.
    pub manage_awake: bool,
    caffeinate_procs: Procs,
    pub health: BTreeMap<String, Health>,
    pub stats: Option<WorkerStats>,
    pub keep_awake: bool,
    pub awake: Option<Awake>,
    pub update: Option<UpdateInfo>,
    pub update_checking: bool,
    pub update_stage: Option<String>,
    pub update_note: Option<Note>,
    pub update_auto: bool,
    pub show_update: bool,
    pub sync: BTreeMap<String, SyncW>,
    pub seen_failures_at: i64,
    pub last_link: BTreeMap<String, crate::model::Link>,
    pub notify_state: NotifyState,
    pub outgoing: Vec<Notification>,
    pub config: Option<Config>,
    pub has_config: bool,
    pub last_update_tried_at: i64,
    pub update_later_value: Option<String>,
    pub updates: Option<Updates>,
    pub updates_pending: Option<String>,
    pub push_note: Option<Note>,
    pub suhu_on: bool,
    pub demo_awake: Option<Awake>,
    pub admin_runner: AdminRunner,
    pub telegram_chat: Option<String>,
    pub installer: Option<Arc<Installer>>,
    install_starting: bool,
    pub quota_at: i64,
    pub last_announcement: Option<String>,
    pub demo_keychain_allowed: bool,
    pub demo_acted: BTreeSet<String>,
    pub demo_update_kind: String,
    pub demo_quota_off: bool,
    pub demo_synced: BTreeSet<String>,
}

/// The last non-empty line of the update run log in the user's words (Swift `stageFromLog`).
fn log_stage(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let line = text.split('\n').rfind(|l| !l.is_empty())?;
    Some(stage_text(&line.replace("sidekick: ", "")))
}

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// S7 draft for `doctor`: a fresh 0700 folder of this process and a 0600 file opened with
/// O_EXCL (never follows a symlink). Returns (folder, file path) so the caller can remove both.
fn write_private_draft(data: &[u8]) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    use std::hash::{BuildHasher, Hasher};
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let tmp = std::env::temp_dir();
    for _ in 0..16 {
        let n = std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish();
        let dir = tmp.join(format!("sidekick-draft-{}-{n:016x}", std::process::id()));
        match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => {
                let path = dir.join("draft.json");
                let opened = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&path);
                let mut file = match opened {
                    Ok(f) => f,
                    Err(e) => {
                        let _ = std::fs::remove_dir_all(&dir);
                        return Err(e.to_string());
                    }
                };
                if let Err(e) = std::io::Write::write_all(&mut file, data) {
                    drop(file);
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(e.to_string());
                }
                drop(file);
                return Ok((dir, path));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("could not create a private draft folder".into())
}

fn doctor_cli(paths: &crate::model::Paths, draft: Option<&Config>) -> Result<Doctor, String> {
    if let Some(c) = draft {
        let (dir, f) = write_private_draft(&c.encoded())?;
        let f_str = f.to_string_lossy().to_string();
        let r = paths
            .run_cli(
                &["doctor", "--json"],
                None,
                &[("SIDEKICK_CONFIG", &f_str)],
                &[0, 1],
            )
            .and_then(|d| Doctor::decode(&d));
        let _ = std::fs::remove_dir_all(&dir);
        return r;
    }
    paths
        .run_cli(&["doctor", "--json"], None, &[], &[0, 1])
        .and_then(|d| Doctor::decode(&d))
}

fn demo_ssh_result(a: &str) -> SSHResult {
    if a.starts_with("air") && a.ends_with("-vpn") {
        SSHResult {
            alias: a.to_string(),
            ok: false,
            error: Some("ssh: connect to host air-vpn port 22: Operation timed out".into()),
            fix: Some(
                "(user) on air: System Settings > General > Sharing > Remote Login on".into(),
            ),
        }
    } else {
        SSHResult {
            alias: a.to_string(),
            ok: true,
            error: None,
            fix: None,
        }
    }
}

impl Store {
    pub fn new(paths: crate::model::Paths) -> Store {
        let prefs = AppPrefs::load(&paths.prefs_file());
        Store {
            paths,
            demo: None,
            fixed_now: None,
            app_version: app_version(),
            status: None,
            cli_error: None,
            action_error: None,
            checked_at: None,
            history: Vec::new(),
            pending: BTreeSet::new(),
            poll_seconds: 30,
            role: None,
            ssh_results: BTreeMap::new(),
            ssh_testing: BTreeSet::new(),
            long_job_seconds: 60,
            wait_minutes: 60,
            clean_gb: 20,
            board: None,
            board_error: None,
            report_running: true,
            board_note: None,
            quota: None,
            quota_reading: false,
            quota_error: None,
            quota_auto: true,
            quota_minutes: 5,
            quota_low: 10,
            caffeinate: BTreeSet::new(),
            manage_awake: true,
            caffeinate_procs: Procs::default(),
            health: BTreeMap::new(),
            stats: None,
            keep_awake: false,
            awake: None,
            update: None,
            update_checking: false,
            update_stage: None,
            update_note: None,
            update_auto: true,
            show_update: false,
            sync: BTreeMap::new(),
            seen_failures_at: prefs.seen_failures_at.unwrap_or(0),
            last_link: BTreeMap::new(),
            notify_state: NotifyState::default(),
            outgoing: Vec::new(),
            config: None,
            has_config: false,
            last_update_tried_at: 0,
            update_later_value: prefs.update_later,
            updates: None,
            updates_pending: None,
            push_note: None,
            suhu_on: false,
            demo_awake: None,
            admin_runner: run_admin_osascript,
            telegram_chat: None,
            installer: None,
            install_starting: false,
            quota_at: 0,
            last_announcement: None,
            demo_keychain_allowed: false,
            demo_acted: BTreeSet::new(),
            demo_update_kind: "available".into(),
            demo_quota_off: false,
            demo_synced: BTreeSet::new(),
        }
    }

    pub fn with_demo(paths: crate::model::Paths, scene: &str) -> Store {
        let mut s = Store::new(paths);
        s.demo = Some(scene.to_string());
        s.seen_failures_at = Demo::seen_failures_at();
        s.last_update_tried_at = 0;
        s.update_later_value = None;
        if scene.starts_with("v13") {
            s.app_version = "1.3.0".into();
        }
        s
    }

    pub fn now(&self) -> i64 {
        if let Some(n) = self.fixed_now {
            return n;
        }
        if let Some(scene) = &self.demo {
            return Demo::now_for(scene);
        }
        now_epoch()
    }

    pub fn checking(&self) -> bool {
        self.status.is_none() && self.cli_error.is_none()
    }

    pub fn workers(&self) -> &[Worker] {
        self.status.as_ref().map_or(&[], |s| &s.workers)
    }

    pub fn job_count(&self) -> usize {
        self.status.as_ref().map_or(0, |s| s.jobs.len())
    }

    pub fn host_title(&self) -> String {
        self.status
            .as_ref()
            .and_then(|s| s.host.as_ref())
            .and_then(|h| h.kind.clone())
            .unwrap_or_else(|| t("Host"))
    }

    pub fn title(&self, machine: Option<&str>) -> String {
        if self.status.as_ref().is_some_and(Status::is_worker) {
            return self.host_title();
        }
        match machine {
            None | Some("host") => t("Mac mini"),
            Some(m) => self
                .status
                .as_ref()
                .and_then(|s| s.worker(m))
                .map(|w| w.title().to_string())
                .unwrap_or_else(|| m.to_string()),
        }
    }

    pub fn has_config(&self) -> bool {
        self.has_config
    }

    pub fn problems(&self) -> Vec<Problem> {
        compute_problems(
            self.has_config,
            self.demo.is_some(),
            self.cli_error.as_deref(),
            self.status.as_ref(),
        )
    }

    pub fn top(&self) -> Option<Problem> {
        self.problems().into_iter().next()
    }

    pub fn decide_count(&self) -> usize {
        self.board.as_ref().map_or(0, |b| {
            b.cards.iter().filter(|c| c.state == "decide").count()
        })
    }

    pub fn link(&self, w: &Worker) -> crate::model::Link {
        w.link()
            .or_else(|| self.last_link.get(&w.name).copied())
            .unwrap_or(crate::model::Link::Lan)
    }

    pub fn load_config(&self) -> Option<Config> {
        if self.demo.is_some() {
            if self.role.as_deref() == Some("worker") {
                let mut c = Config {
                    role: "worker".into(),
                    ..Config::default()
                };
                c.worker = Some(WorkerOpts {
                    keep_awake: Some(true),
                    disable_sleep: None,
                });
                return Some(c);
            }
            let names: Vec<String> = self.workers().iter().map(|w| w.name.clone()).collect();
            return Some(Demo::config(&names));
        }
        std::fs::read(self.paths.config())
            .ok()
            .and_then(|d| Config::parse(&d))
    }

    fn read_config_state(&mut self) {
        let data = std::fs::read(self.paths.config()).ok();
        self.has_config = data.is_some();
        self.config = data.as_deref().and_then(Config::parse);
        if let Some(v) = data
            .as_deref()
            .and_then(|d| serde_json::from_slice::<Value>(d).ok())
        {
            if let Some(s) = v.get("pollSeconds").and_then(Value::as_i64) {
                self.poll_seconds = s.clamp(10, 300) as u64;
            }
            self.role = v.get("role").and_then(Value::as_str).map(String::from);
            if let Some(s) = v
                .get("notify")
                .and_then(|n| n.get("longJobSeconds"))
                .and_then(Value::as_i64)
            {
                self.long_job_seconds = s;
            }
            self.wait_minutes = v
                .pointer("/queue/waitMinutes")
                .and_then(Value::as_i64)
                .unwrap_or(60);
            self.clean_gb = v
                .pointer("/clean/thresholdGB")
                .and_then(Value::as_i64)
                .unwrap_or(20);
            self.keep_awake = v
                .pointer("/worker/keepAwake")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let q = v.get("quota");
            self.quota_auto = q
                .and_then(|q| q.get("auto"))
                .and_then(Value::as_bool)
                .unwrap_or(true);
            self.quota_minutes = q
                .and_then(|q| q.get("minutes"))
                .and_then(Value::as_i64)
                .unwrap_or(5);
            self.quota_low = q
                .and_then(|q| q.get("lowPct"))
                .and_then(Value::as_i64)
                .unwrap_or(10);
            self.update_auto = v
                .pointer("/update/auto")
                .and_then(Value::as_bool)
                .unwrap_or(true);
        }
    }

    fn finish_status(&mut self, now: i64, result: Result<Status, String>) {
        match result {
            Ok(s) => {
                self.status = Some(s);
                self.cli_error = None;
            }
            Err(e) => self.cli_error = Some(e),
        }
        self.checked_at = Some(now);
        let jobs_text = std::fs::read_to_string(self.paths.jobs()).unwrap_or_default();
        self.history = crate::model::JobRecord::parse(&jobs_text, 200);
        if let Some(s) = &self.status {
            for w in &s.workers {
                if let Some(l) = w.link() {
                    self.last_link.insert(w.name.clone(), l);
                }
            }
        }
        self.run_notify();
    }

    /// First time a worker's shared SSD is seen lost (the UI copy needs the timestamp).
    pub fn prep_snapshot(&mut self) {
        let lost: Vec<_> = self
            .workers()
            .iter()
            .filter(|w| w.up() == Up::Up && w.ssd == Some(false))
            .cloned()
            .collect();
        for w in &lost {
            self.ssd_since(w);
        }
    }

    pub fn refresh(&mut self) {
        let now = self.now();
        if let Some(scene) = self.demo.clone() {
            if self.status.is_none() {
                self.status = Demo::status(&scene);
            }
            self.role = Some(
                self.status
                    .as_ref()
                    .and_then(|s| s.role.clone())
                    .unwrap_or_else(|| "host".into()),
            );
            self.history = Demo::history(&scene);
            self.checked_at = Some(now);
            self.has_config = true;
            self.config = self.load_config();
            self.load_board(false, false);
            if self.quota.is_none() {
                self.load_quota(false);
            }
            if self.health.is_empty() {
                self.load_health(false);
            }
            if self.update.is_none() {
                self.load_update(false);
            }
            return;
        }
        self.read_config_state();
        let result = self
            .paths
            .run_cli(&["status", "--json"], None, &[], &[0])
            .and_then(|d| Status::parse(&d));
        self.finish_status(now, result);
        self.load_board(false, false);
        if self.role.as_deref() != Some("worker") {
            self.load_health(false);
        }
        if self.role.as_deref() == Some("worker") {
            self.load_awake();
        }
        let flags = if self.role.as_deref() == Some("worker") {
            awake_holds(
                self.keep_awake,
                self.awake.as_ref().and_then(|a| a.ac),
                self.awake.as_ref().and_then(|a| a.jobs),
            )
        } else {
            Vec::new()
        };
        self.hold_awake(&flags);
        let qdue = if self.role.as_deref() == Some("worker") {
            now - self.quota_at >= self.quota_minutes * 60
        } else {
            self.board.as_ref().and_then(|b| b.quota.as_ref()).is_some()
        };
        if qdue {
            self.quota_at = now;
            self.load_quota(false);
        }
        self.load_update(false);
    }

    fn run_notify(&mut self) {
        let problems = self.problems();
        let (notes, state) = {
            let title_of = |m: Option<&str>| self.title(m);
            notifications(
                &self.notify_state,
                self.role.as_deref(),
                &problems,
                &self.history,
                self.long_job_seconds,
                &title_of,
            )
        };
        self.outgoing = notes;
        self.notify_state = state;
    }

    fn load_board_start(&mut self, direct: bool, fresh: bool) -> Option<bool> {
        // S22 (U113-U115): a worker only ever shows the host's filtered copy at
        // ~/.sidekick/board.json; no copy / no readOnly = empty. Never asks the CLI.
        if self.role.as_deref() == Some("worker") {
            if self.demo.is_some() {
                self.board = None;
            } else {
                let copy = std::fs::read(self.paths.worker_board()).ok();
                self.board = Board::worker_copy(copy.as_deref());
            }
            self.board_error = None;
            return None;
        }
        if let Some(scene) = self.demo.clone() {
            let mut b = Demo::board_for(&scene);
            if let Some(b) = &mut b {
                b.cards.retain(|c| !self.demo_acted.contains(&c.id));
            }
            self.board = b;
            self.board_error = None;
            self.report_running = true;
            return None;
        }
        let pid = std::fs::read_link(self.paths.watch_pid())
            .ok()
            .and_then(|p| p.to_string_lossy().trim().parse::<i32>().ok());
        self.report_running = pid.is_some_and(|p| {
            // SAFETY: kill(pid, 0) only checks that the process exists.
            unsafe { libc::kill(p, 0) == 0 }
        });
        // fresh: right after an action board.json is up to a poll old, so ask the CLI
        if self.report_running
            && !fresh
            && let Ok(d) = std::fs::read(self.paths.board())
            && let Ok(b) = Board::decode(&d)
        {
            self.board = Some(b);
            self.board_error = None;
            return None;
        }
        if !direct && self.board.is_none() {
            return None;
        }
        Some(self.paths.nine_router_db().exists())
    }

    fn load_board_finish(
        &mut self,
        need_usage: bool,
        result: Result<Board, String>,
        usage: Option<Result<Vec<u8>, String>>,
    ) {
        match result {
            Ok(mut b) => {
                if need_usage {
                    b.usage = usage
                        .and_then(|r| r.ok())
                        .and_then(|d| serde_json::from_slice::<Usage>(&d).ok())
                        .or_else(|| Some(Usage::default()));
                }
                self.board = Some(b);
                self.board_error = None;
            }
            Err(e) => self.board_error = Some(e),
        }
    }

    pub fn load_board(&mut self, direct: bool, fresh: bool) {
        let Some(need_usage) = self.load_board_start(direct, fresh) else {
            return;
        };
        let result = self
            .paths
            .run_cli(&["board", "--json"], None, &[], &[0])
            .and_then(|d| Board::decode(&d));
        let usage = if result.is_ok() && need_usage {
            Some(self.paths.run_cli(&["usage", "--json"], None, &[], &[0]))
        } else {
            None
        };
        self.load_board_finish(need_usage, result, usage);
    }

    fn load_health_files(&mut self) {
        let mut next = BTreeMap::new();
        if let Some(s) = &self.status {
            for w in &s.workers {
                if let Ok(d) = std::fs::read(self.paths.health_file(&w.name))
                    && let Ok(h) = Health::decode(&d)
                {
                    next.insert(w.name.clone(), h);
                }
            }
        }
        if next != self.health {
            self.health = next;
        }
    }

    pub fn load_health(&mut self, with_stats: bool) {
        if self.demo.is_some() {
            self.health = Demo::health();
            if with_stats {
                self.stats = Demo::stats();
            }
            return;
        }
        self.load_health_files();
        if with_stats
            && let Ok(d) = self.paths.run_cli(&["stats", "--json"], None, &[], &[0])
            && let Ok(st) = WorkerStats::decode(&d)
        {
            self.stats = Some(st);
        }
    }

    fn apply_awake_result(&mut self, result: Result<Vec<u8>, String>) {
        if let Ok(d) = result {
            // Swift `awake = try? decode(...)`: exit 0 with bad JSON clears the old state.
            self.awake = serde_json::from_slice::<Awake>(&d).ok();
        }
    }

    pub fn load_awake(&mut self) {
        if self.demo.is_some() {
            self.awake = Some(self.demo_awake.clone().unwrap_or_else(Demo::awake));
            return;
        }
        let result = self.paths.run_cli(&["awake", "--json"], None, &[], &[0, 1]);
        self.apply_awake_result(result);
    }

    /// R82: true when `/usr/local/sbin/sidekick-suhu` (or `SIDEKICK_SUHU`) is executable; demo toggles.
    pub fn suhu_installed(&self) -> bool {
        if self.demo.is_some() {
            return self.suhu_on;
        }
        is_executable_file(&suhu_path())
    }

    /// AC53: only on click; macOS asks for the admin password (no dialog in tests: `admin_runner`).
    pub fn install_suhu(&mut self) -> Option<String> {
        if self.demo.is_some() {
            self.suhu_on = true;
            return None;
        }
        match suhu_request(&user_name()) {
            Ok(script) => admin_result((self.admin_runner)(&script)),
            Err(e) => Some(e),
        }
    }

    /// R91 A43: only on click; reads the `awake rule` line, installs the sudo rule, reloads `awake`.
    pub fn install_awake(&mut self) -> Option<String> {
        if self.demo.is_some() {
            let mut a = self.demo_awake.clone().unwrap_or_else(Demo::awake);
            a.rule = Some(true);
            a.reason = Some("on".into());
            a.sleep_disabled = Some(true);
            self.demo_awake = Some(a);
            self.load_awake();
            return None;
        }
        let line = match self.paths.run_cli(&["awake", "rule"], None, &[], &[0]) {
            Ok(d) => String::from_utf8_lossy(&d)
                .trim_matches(|c| c == '\n' || c == '\r')
                .to_string(),
            Err(_) => return Some(t("Sidekick could not read the sudo rule for this account.")),
        };
        let script = match awake_request(&line) {
            Ok(s) => s,
            Err(e) => return Some(e),
        };
        match (self.admin_runner)(&script) {
            Err(e) => Some(e),
            Ok(r) => {
                self.load_awake();
                admin_result(Ok(r))
            }
        }
    }

    /// S16: `health updates <w>` (lists macOS updates, installs nothing). Demo: the brief's two rows.
    pub fn check_updates(&mut self, w: &Worker) {
        self.updates_pending = Some(w.name.clone());
        if self.demo.is_some() {
            self.updates = Some(Updates {
                worker: w.name.clone(),
                items: vec![
                    format!("macOS Tahoe 27.2.2 · {} · 1.9 GB", t("needs restart")),
                    "Safari 27.2 · 180 MB".into(),
                ],
                error: None,
            });
            self.updates_pending = None;
            return;
        }
        self.updates = Some(
            match self
                .paths
                .run_cli(&["health", "updates", &w.name], None, &[], &[0])
            {
                Ok(d) => Updates {
                    worker: w.name.clone(),
                    items: parse_updates(&String::from_utf8_lossy(&d)),
                    error: None,
                },
                Err(e) => Updates {
                    worker: w.name.clone(),
                    items: Vec::new(),
                    error: Some(e),
                },
            },
        );
        self.updates_pending = None;
    }

    /// R75/Q33: `health settings <w>` opens Software Update on the worker's screen.
    pub fn open_update_settings(&mut self, worker: &str) {
        if self.demo.is_some() {
            return;
        }
        if let Err(e) = self
            .paths
            .run_cli(&["health", "settings", worker], None, &[], &[0])
            && let Some(u) = &mut self.updates
        {
            u.error = Some(e);
        }
    }

    /// R81 A36: `app push <w>` copies this Mac's app (only after the user's confirmation in the UI).
    pub fn push_app(&mut self, w: &Worker) {
        self.updates_pending = Some(w.name.clone());
        let ok = tf(
            "Sidekick app on %@ updated to %@.",
            &[&w.title(), &self.app_version],
        );
        if self.demo.is_some() {
            self.push_note = Some(Note {
                text: ok,
                tone: Tone::Ok,
            });
        } else {
            self.push_note = Some(
                match self
                    .paths
                    .run_cli(&["app", "push", &w.name], None, &[], &[0])
                {
                    Ok(_) => Note {
                        text: ok,
                        tone: Tone::Ok,
                    },
                    Err(e) => Note {
                        text: e,
                        tone: Tone::Fail,
                    },
                },
            );
        }
        self.load_health(false);
        self.updates_pending = None;
    }

    /// S6 Telegram: `telegram set|link|test`; `set` sends the token + newline on stdin. Returns the
    /// success text shown under the buttons.
    pub fn telegram_action(&mut self, verb: &str, input: Option<&str>) -> Result<String, String> {
        let text = match verb {
            "set" => t("Token saved. Send the bot a message, then press Link chat."),
            "link" => t("Chat linked."),
            _ => t("Test message sent."),
        };
        if self.demo.is_some() {
            if verb == "link" {
                self.telegram_chat = Some("42".into());
            }
            return Ok(text);
        }
        let stdin = input.map(|s| format!("{}\n", s.trim()));
        self.paths.run_cli(
            &["telegram", verb],
            stdin.as_deref().map(str::as_bytes),
            &[],
            &[0],
        )?;
        self.read_chat();
        Ok(text)
    }

    /// Reads `telegram.chatId` from the raw config.json (the token never comes back from the CLI).
    pub fn read_chat(&mut self) {
        if self.demo.is_some() {
            return;
        }
        self.telegram_chat = std::fs::read(self.paths.config())
            .ok()
            .and_then(|d| serde_json::from_slice::<Value>(&d).ok())
            .and_then(|v| {
                v.get("telegram")
                    .and_then(|t| t.get("chatId"))
                    .and_then(Value::as_str)
                    .map(String::from)
            });
    }

    fn load_quota_start(&mut self, keychain: bool) -> bool {
        let worker = self.role.as_deref() == Some("worker");
        if self.demo.is_some() {
            if keychain {
                self.quota_reading = true;
                self.demo_keychain_allowed = true;
                self.quota_reading = false;
            }
            self.quota = Demo::quota_with(worker, self.demo_keychain_allowed);
            self.quota_auto = !self.demo_quota_off;
            return false;
        }
        if !keychain
            && !worker
            && self.report_running
            && let Some(q) = self.board.as_ref().and_then(|b| b.quota.clone())
        {
            self.quota = Some(q);
            self.quota_error = None;
            return false;
        }
        if !self.quota_auto && !keychain {
            return false;
        }
        self.quota_reading = true;
        true
    }

    fn finish_quota(&mut self, result: Result<Quota, String>) {
        match result {
            Ok(q) => {
                self.quota = Some(q);
                self.quota_error = None;
            }
            Err(e) => {
                self.quota_error = Some(e);
            }
        }
        self.quota_reading = false;
    }

    pub fn load_quota(&mut self, keychain: bool) {
        if !self.load_quota_start(keychain) {
            return;
        }
        let args: &[&str] = if keychain {
            &["quota", "--json", "--keychain"]
        } else {
            &["quota", "--json"]
        };
        let result = self
            .paths
            .run_cli(args, None, &[], &[0])
            .and_then(|d| Quota::decode(&d));
        self.finish_quota(result);
    }

    fn demo_update(&mut self, check: bool) {
        if check {
            self.update_checking = true;
            self.update_checking = false;
        }
        let kind = if self.demo_update_kind.is_empty() {
            "available"
        } else {
            self.demo_update_kind.as_str()
        };
        let worker = self.role.as_deref() == Some("worker");
        self.update = Demo::update(kind, worker);
        let scene = self.demo.clone().unwrap_or_default();
        self.sync = if scene.starts_with("v13") {
            Demo::sync("pending")
        } else {
            BTreeMap::new()
        };
        if kind == "installing" {
            self.update_stage = Some(stage_text(
                "waiting for 1 running or queued job(s) to finish (sidekick update --force skips this)",
            ));
        }
    }

    fn read_update_file(&mut self) {
        if let Ok(d) = std::fs::read(self.paths.update_file())
            && let Ok(u) = UpdateInfo::decode(&d)
            && self.update.as_ref() != Some(&u)
        {
            self.update = Some(u);
        }
    }

    fn read_sync_file(&mut self) {
        if let Ok(d) = std::fs::read(self.paths.sync_file())
            && let Ok(sf) = serde_json::from_slice::<SyncFile>(&d)
        {
            self.sync = sf
                .workers
                .into_iter()
                .map(|w| (w.name.clone(), w))
                .collect();
        }
    }

    pub fn load_update(&mut self, check: bool) {
        if self.demo.is_some() {
            self.demo_update(check);
            return;
        }
        if check {
            self.update_checking = true;
            if let Ok(d) =
                self.paths
                    .run_cli(&["update", "--check", "--json"], None, &[], &[0, 1, 10])
            {
                self.update = UpdateInfo::decode(&d).ok();
            }
            self.update_checking = false;
            return;
        }
        self.read_update_file();
        let now = self.now();
        let worker = self.role.as_deref() == Some("worker");
        if self.update_auto
            && (worker || !self.report_running)
            && now - self.last_update_tried_at >= 3600
        {
            self.last_update_tried_at = now;
            self.save_prefs();
            if let Ok(d) = self.paths.run_cli(
                &["update", "--check", "--auto", "--json"],
                None,
                &[],
                &[0, 1, 10],
            ) {
                self.update = UpdateInfo::decode(&d).ok();
            }
        }
        self.read_sync_file();
    }

    pub fn quota_problems(&self) -> usize {
        quota_problem_count(self.quota.as_ref(), self.quota_low)
    }

    pub fn look_at(&self) -> Vec<LookAt> {
        let mut out = Vec::new();
        if let Some(q) = &self.quota {
            let low = q.low_pct.unwrap_or(self.quota_low);
            let h = q.machines.iter().find(|m| m.name == "host");
            for m in q
                .machines
                .iter()
                .filter(|m| m.state != "off" && !m.same_as(h))
            {
                let on = if m.name == "local" || m.name == "host" {
                    self.host_title()
                } else {
                    self.title(Some(&m.name))
                };
                for s in &m.sources {
                    match s.state(low, false, false) {
                        QState::Low | QState::Out => {
                            let Some(w) = s.wins().iter().max_by(|a, b| {
                                a.used_pct
                                    .partial_cmp(&b.used_pct)
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            }) else {
                                continue;
                            };
                            let left = ((100.0 - w.used_pct).round() as i64).max(0);
                            let sym = if left == 0 {
                                "xmark.octagon.fill"
                            } else {
                                "exclamationmark.triangle.fill"
                            };
                            let title = tf(
                                "%@ on %@: %lld%% left in the %@ window",
                                &[&source_title(&s.name), &on, &left, &window_adj(&w.name)],
                            );
                            let hint = w
                                .reset_at
                                .map(|r| tf("Resets %@.", &[&hm(r)]))
                                .unwrap_or_default();
                            out.push(LookAt {
                                sym: sym.into(),
                                title,
                                hint,
                            });
                        }
                        QState::Login => {
                            out.push(LookAt {
                                sym: "person.crop.circle.badge.exclamationmark".into(),
                                title: tf("%@ on %@ needs login", &[&source_title(&s.name), &on]),
                                hint: tf("Open %@ CLI once on %@.", &[&source_title(&s.name), &on]),
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
        for w in self
            .workers()
            .iter()
            .filter(|w| !w.locked() && w.up() == Up::Up)
        {
            let Some(h) = self.health.get(&w.name) else {
                continue;
            };
            if look_count(h.warns().len(), self.sync.get(&w.name)) == 0 {
                continue;
            }
            let name_of = |k: &str| -> String {
                match k {
                    "thermal" => t("heat"),
                    "disk" => t("disk"),
                    "autoUpdate" => t("automatic macOS updates"),
                    "app" => t("an older app"),
                    "battery" => t("battery"),
                    "rebooted" => t("a restart"),
                    "sleepDisabled" => t("a sleep setting"),
                    "clean" => t("a failed cleanup"),
                    _ => k.to_string(),
                }
            };
            let mut list: Vec<String> = h.warns().iter().map(|k| name_of(k)).collect();
            if self.sync.get(&w.name).is_some_and(|s| s.state == "failed") {
                list.push(t("an app update"));
            }
            let joined = and_list(&list);
            let title = if list.len() == 1 {
                tf("%@: 1 item to look at", &[&w.title()])
            } else {
                tf("%@: %lld items to look at", &[&w.title(), &list.len()])
            };
            let mut chars = joined.chars();
            let first = chars
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default();
            let cap = format!("{first}{}", chars.as_str());
            out.push(LookAt {
                sym: "exclamationmark.triangle".into(),
                title,
                hint: tf("%@. See Workers.", &[&cap]),
            });
        }
        for w in self.workers().iter().filter(|w| w.locked()) {
            let since = w
                .since
                .as_deref()
                .and_then(parse_ts)
                .map(hm)
                .unwrap_or_else(|| "?".into());
            out.push(LookAt {
                sym: "lock".into(),
                title: tf(
                    "%@ has been at its password screen since %@",
                    &[&w.title(), &since],
                ),
                hint: tf(
                    "Type the password on the %@. Sidekick reconnects by itself.",
                    &[&w.title()],
                ),
            });
        }
        out
    }

    pub fn card_state(&self, w: &Worker) -> HCardState {
        if w.locked() {
            return HCardState::Locked;
        }
        match w.up() {
            Up::Down => return HCardState::Lost,
            Up::Off => return HCardState::Off,
            Up::Up => {}
        }
        let Some(h) = self.health.get(&w.name) else {
            return HCardState::None;
        };
        if h.state == "failed" {
            return HCardState::Failed;
        }
        if look_count(h.warns().len(), self.sync.get(&w.name)) == 0 {
            HCardState::Healthy
        } else {
            HCardState::Problems
        }
    }

    pub fn worker_problems(&self) -> usize {
        self.workers()
            .iter()
            .filter(|w| self.card_state(w) < HCardState::Healthy)
            .count()
    }

    pub fn unseen_failures(&self) -> usize {
        self.history
            .iter()
            .filter(|j| j.is_problem() && j.start > self.seen_failures_at)
            .count()
    }

    pub fn mark_failures_seen(&mut self) {
        self.seen_failures_at = self.now();
        self.save_prefs();
    }

    /// S20 Later: true when the user already chose Later for this latest version.
    pub fn update_later(&self) -> bool {
        match (&self.update, &self.update_later_value) {
            (Some(u), Some(l)) => u.latest.as_deref() == Some(l.as_str()),
            _ => false,
        }
    }

    /// Stores "Later" for the current newer version (`updateLater` = latest), persisted.
    pub fn set_update_later(&mut self) {
        if let Some(u) = &self.update
            && u.newer()
        {
            self.update_later_value = u.latest.clone();
            self.save_prefs();
        }
    }

    fn save_prefs(&self) {
        if self.demo.is_some() {
            return;
        }
        let prefs = AppPrefs {
            seen_failures_at: Some(self.seen_failures_at),
            update_later: self.update_later_value.clone(),
        };
        let path = self.paths.prefs_file();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(d) = serde_json::to_vec(&prefs) {
            let _ = std::fs::write(path, d);
        }
    }

    /// U62/U77/U95: hold `/usr/bin/caffeinate <flag> -w <pid>` while the flag is wanted, release
    /// the rest. Tests set `manage_awake = false` so no real process is spawned.
    pub fn hold_awake(&mut self, flags: &[String]) {
        self.caffeinate = flags.iter().cloned().collect();
        if !self.manage_awake {
            return;
        }
        let wanted: BTreeSet<&str> = flags.iter().map(String::as_str).collect();
        let drop: Vec<String> = self
            .caffeinate_procs
            .0
            .keys()
            .filter(|f| !wanted.contains(f.as_str()))
            .cloned()
            .collect();
        for f in drop {
            if let Some(mut c) = self.caffeinate_procs.0.remove(&f) {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
        let pid = std::process::id().to_string();
        for f in flags {
            if self.caffeinate_procs.0.contains_key(f) {
                continue;
            }
            if let Ok(c) = Command::new("/usr/bin/caffeinate")
                .args([f.as_str(), "-w", pid.as_str()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                self.caffeinate_procs.0.insert(f.clone(), c);
            }
        }
    }

    pub fn awake_flags(&self) -> Vec<String> {
        self.caffeinate.iter().cloned().collect()
    }

    pub fn since(&mut self, key: &str, now: i64) -> i64 {
        *self
            .notify_state
            .first_seen
            .entry(key.to_string())
            .or_insert(now)
    }

    pub fn ssd_since(&mut self, w: &Worker) -> i64 {
        if self.demo.is_some() {
            Demo::ssd_lost()
        } else {
            let now = self.now();
            self.since(&format!("ssd-{}", w.name), now)
        }
    }

    pub fn announce_text(&self, args: &[&str]) -> Option<String> {
        if let Some(e) = &self.action_error {
            return Some(e.clone());
        }
        match args.first().copied() {
            Some("switch") => {
                let name = args.get(1).copied().unwrap_or("");
                let w = self.title(Some(name));
                if args.last().copied() == Some("off") {
                    Some(tf("%@ released", &[&w]))
                } else {
                    Some(tf("%@ is a worker again", &[&w]))
                }
            }
            Some("remount") => Some(t("Shared SSD connected again")),
            Some("check") => {
                let name = args.get(1).copied().unwrap_or("");
                let w = self.title(Some(name));
                let up = self
                    .status
                    .as_ref()
                    .and_then(|s| s.worker(name))
                    .is_some_and(|w| w.up() == Up::Up);
                if up {
                    Some(tf("%@ reachable again", &[&w]))
                } else {
                    Some(tf("%@ still unreachable", &[&w]))
                }
            }
            _ => None,
        }
    }

    pub fn pending_key(args: &[&str]) -> String {
        args.join(" ")
    }

    pub fn is_pending(&self, args: &[&str]) -> bool {
        self.pending.contains(&Self::pending_key(args))
    }

    /// Runs one CLI action; pending holds its key while it runs; announce text is kept on the store.
    pub fn act(&mut self, args: &[&str]) {
        let key = Self::pending_key(args);
        if !crate::view::claim_pending(&mut self.pending, &key) {
            return;
        }
        self.action_error = None;
        if self.demo.is_some() {
            let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            self.status = Demo::apply(&owned, self.status.take());
        } else {
            if let Err(e) = self.paths.run_cli(args, None, &[], &[0]) {
                self.action_error = Some(e);
            }
            self.refresh();
        }
        self.pending.remove(&key);
        self.last_announcement = self.announce_text(args);
    }

    pub fn set_worker(&mut self, w: &Worker, on: bool) {
        let args = ["switch", w.name.as_str(), if on { "on" } else { "off" }];
        self.act(&args);
    }

    pub fn save(&mut self, c: &Config) -> Result<(), String> {
        if self.demo.is_some() {
            return Ok(());
        }
        // A41: moving the setting to off releases first; with the setting off `awake` never touches it again
        if c.role == "worker"
            && !c.sleep_off()
            && self.load_config().is_some_and(|old| old.sleep_off())
        {
            let _ = self.paths.run_cli(&["awake", "off"], None, &[], &[0, 1]);
        }
        let old = std::fs::read(self.paths.config()).ok();
        let data = c.encoded_keeping(old.as_deref());
        self.paths
            .run_cli(&["config", "set"], Some(&data), &[], &[0])?;
        self.refresh();
        Ok(())
    }

    pub fn doctor(&mut self, draft: Option<&Config>) -> Result<Doctor, String> {
        if self.demo.is_some() {
            let cfg = draft.cloned().or_else(|| self.load_config());
            return Ok(Demo::doctor(cfg.as_ref()));
        }
        doctor_cli(&self.paths, draft)
    }

    pub fn ssh_test(&mut self, alias: &str) -> Option<SSHResult> {
        let a = alias.trim().to_string();
        if a.is_empty() || self.ssh_testing.contains(&a) {
            return None;
        }
        self.ssh_testing.insert(a.clone());
        let res = if self.demo.is_some() {
            demo_ssh_result(&a)
        } else {
            let arg = a.clone();
            match self
                .paths
                .run_cli(&["ssh-test", &arg], None, &[], &[0, 1])
                .and_then(|d| serde_json::from_slice::<SSHResult>(&d).map_err(|e| e.to_string()))
            {
                Ok(r) => r,
                Err(e) => SSHResult {
                    alias: a.clone(),
                    ok: false,
                    error: Some(e),
                    fix: None,
                },
            }
        };
        self.ssh_testing.remove(&a);
        self.ssh_results.insert(a, res.clone());
        Some(res)
    }

    pub fn tools(&mut self) -> Result<ToolsReport, String> {
        if self.demo.is_some() {
            let synced = self.demo_synced.clone();
            return Ok(Demo::tools(self.status.as_ref(), &synced));
        }
        self.paths
            .run_cli(&["tools", "--json"], None, &[], &[0])
            .and_then(|d| ToolsReport::decode(&d))
    }

    pub fn board_action(&mut self, action: &str, id: &str, text: Option<&str>) -> String {
        if self.demo.is_some() {
            self.demo_acted.insert(id.to_string());
            self.load_board(true, false);
            return if action == "close" {
                "closed".into()
            } else {
                "ready".into()
            };
        }
        let input = text.map(str::as_bytes);
        let r = match self
            .paths
            .run_cli(&["board", action, id, "--json"], input, &[], &[0, 1, 4])
        {
            Ok(d) => serde_json::from_slice::<Value>(&d)
                .ok()
                .and_then(|v| v.get("result").and_then(Value::as_str).map(String::from))
                .unwrap_or_else(|| "failed".into()),
            Err(e) => format!("error:{e}"),
        };
        self.load_board(true, true);
        r
    }

    /// True while a `sidekick update` run is in progress (S20 Cancel button).
    pub fn installing(&self) -> bool {
        self.installer.is_some() || self.install_starting
    }

    /// A46: `sidekick update` with its output in `state/update/app-run.log`, truncated first, so
    /// the stage survives the CLI quitting the app. The runner polls the last line every 500 ms.
    pub fn install_update(&mut self) {
        if self.installer.is_some() {
            return;
        }
        self.update_stage = Some(t("Starting…"));
        self.update_note = None;
        if self.demo.is_some() {
            self.update_stage = demo_install_stages().pop();
            return;
        }
        let Some(exe) = self.paths.cli.clone() else {
            self.update_stage = None;
            self.update_note = Some(Note {
                text: t("The sidekick CLI was not found."),
                tone: Tone::Fail,
            });
            return;
        };
        let log = self.paths.update_run_log();
        if let Some(dir) = log.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let file = match std::fs::File::create(&log) {
            Ok(f) => f,
            Err(_) => return,
        };
        let err_file = match file.try_clone() {
            Ok(f) => f,
            Err(_) => return,
        };
        let child = match Command::new(exe)
            .arg("update")
            .stdin(Stdio::null())
            .stdout(Stdio::from(file))
            .stderr(Stdio::from(err_file))
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                self.update_stage = None;
                self.update_note = Some(Note {
                    text: e.to_string(),
                    tone: Tone::Fail,
                });
                return;
            }
        };
        let inst = Arc::new(Installer {
            pid: child.id() as i32,
            state: Mutex::new(InstallState::default()),
        });
        self.installer = Some(inst.clone());
        let log_path = log;
        std::thread::spawn(move || {
            let mut child = child;
            loop {
                if let Some(stage) = log_stage(&log_path) {
                    inst.state.lock().unwrap_or_else(|e| e.into_inner()).stage = Some(stage);
                }
                match child.try_wait() {
                    Ok(Some(st)) => {
                        let rc = st.code().unwrap_or_else(|| st.signal().unwrap_or(0));
                        inst.state.lock().unwrap_or_else(|e| e.into_inner()).rc = Some(rc);
                        break;
                    }
                    Ok(None) => {}
                    Err(_) => {
                        inst.state.lock().unwrap_or_else(|e| e.into_inner()).rc = Some(-1);
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });
    }

    /// Reads the last line of the run log into `update_stage` (Swift `stageFromLog`).
    pub fn stage_from_log(&mut self) {
        if let Some(stage) = log_stage(&self.paths.update_run_log()) {
            self.update_stage = Some(stage);
        }
    }

    /// Copies the runner's latest stage and, once the child exited, finishes like Swift
    /// `installDone` (note, delete the run log, reload update). Returns true while still running.
    pub fn poll_install(&mut self) -> bool {
        let Some(inst) = self.installer.clone() else {
            return false;
        };
        let (stage, rc) = {
            let st = inst.state.lock().unwrap_or_else(|e| e.into_inner());
            (st.stage.clone(), st.rc)
        };
        if let Some(s) = stage {
            self.update_stage = Some(s);
        }
        match rc {
            None => true,
            Some(rc) => {
                self.stage_from_log();
                self.install_done(rc);
                false
            }
        }
    }

    fn finish_install_state(&mut self, rc: i32) {
        let last = self.update_stage.take().unwrap_or_default();
        self.update_note = Some(if rc == 0 {
            Note {
                text: last,
                tone: Tone::Ok,
            }
        } else if rc == 130 {
            Note {
                text: t("Update cancelled. Nothing was changed."),
                tone: Tone::Warn,
            }
        } else {
            Note {
                text: last,
                tone: Tone::Fail,
            }
        });
        self.installer = None;
        let _ = std::fs::remove_file(self.paths.update_run_log());
    }

    fn install_done(&mut self, rc: i32) {
        self.finish_install_state(rc);
        self.load_update(false);
    }

    /// S20 Cancel: SIGTERM to the running `sidekick update` (the CLI removes its download; demo clears).
    pub fn cancel_install(&mut self) {
        if self.demo.is_some() {
            self.update_stage = None;
            return;
        }
        if let Some(inst) = &self.installer {
            // SAFETY: kill(pid, SIGTERM) signals the child we spawned; ESRCH on a finished pid is harmless.
            unsafe {
                libc::kill(inst.pid, libc::SIGTERM);
            }
        }
    }

    pub fn read_install_result(&mut self) {
        if self.demo.is_some() {
            return;
        }
        let path = self.paths.update_run_log();
        let Ok(meta) = std::fs::metadata(&path) else {
            return;
        };
        let Ok(modified) = meta.modified() else {
            return;
        };
        let mtime = modified
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        if self.now() - mtime >= 600 {
            return;
        }
        let Ok(s) = std::fs::read_to_string(&path) else {
            return;
        };
        let _ = std::fs::remove_file(&path);
        if s.contains("old app is back") {
            self.update_note = Some(Note {
                text: t(
                    "The update was cancelled: the new app did not start. The old app is back.",
                ),
                tone: Tone::Fail,
            });
        } else if s.contains("installed Sidekick") {
            self.update_note = Some(Note {
                text: tf("Sidekick was updated to %@.", &[&self.app_version]),
                tone: Tone::Ok,
            });
        } else {
            return;
        }
        self.show_update = true;
    }

    /// Text for one board action result (re-exported for D3).
    pub fn action_note(&self, r: &str, a: &str, agent: &str) -> Note {
        action_note(r, a, agent)
    }

    /// Snapshot compatibility: menu-bar view of the current data.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            has_config: self.has_config,
            config: self.config.clone(),
            status: self.status.clone(),
            cli_error: self.cli_error.clone(),
            checked_at: self.checked_at,
        }
    }

    /// First/last lines of a job log, like Model.swift `tail`.
    pub fn job_log(&self, id: &str, n: usize) -> Vec<String> {
        tail(self.paths.log(id).as_path(), n)
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        for (_, mut c) in std::mem::take(&mut self.caffeinate_procs.0) {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

type Publisher = Arc<dyn Fn(Store) + Send + Sync>;

struct SharedInner {
    store: Mutex<Store>,
    publisher: Option<Publisher>,
    refresh_seq: AtomicU64,
    board_seq: AtomicU64,
    stats_seq: AtomicU64,
    awake_seq: AtomicU64,
    quota_seq: AtomicU64,
    update_seq: AtomicU64,
    updates_seq: AtomicU64,
    settings_seq: AtomicU64,
    push_seq: AtomicU64,
}

/// The store shared by the poll thread and actions: lock for state only, release around CLI I/O.
/// Each result merges only if no newer operation of that kind started meanwhile; publishers get a
/// snapshot while the lock is still held so the main queue sees snapshots in mutation order.
#[derive(Clone)]
pub struct SharedStore {
    inner: Arc<SharedInner>,
}

impl SharedStore {
    pub fn new(store: Store) -> SharedStore {
        SharedStore::with_optional_publisher(store, None)
    }

    pub fn with_publisher(store: Store, publisher: Publisher) -> SharedStore {
        SharedStore::with_optional_publisher(store, Some(publisher))
    }

    fn with_optional_publisher(store: Store, publisher: Option<Publisher>) -> SharedStore {
        SharedStore {
            inner: Arc::new(SharedInner {
                store: Mutex::new(store),
                publisher,
                refresh_seq: AtomicU64::new(0),
                board_seq: AtomicU64::new(0),
                stats_seq: AtomicU64::new(0),
                awake_seq: AtomicU64::new(0),
                quota_seq: AtomicU64::new(0),
                update_seq: AtomicU64::new(0),
                updates_seq: AtomicU64::new(0),
                settings_seq: AtomicU64::new(0),
                push_seq: AtomicU64::new(0),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Store> {
        self.inner.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn next(counter: &AtomicU64) -> u64 {
        counter.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn is_latest(counter: &AtomicU64, token: u64) -> bool {
        counter.load(Ordering::SeqCst) == token
    }

    fn publish_locked(&self, s: &mut Store) {
        if let Some(p) = &self.inner.publisher {
            s.prep_snapshot();
            let copy = s.clone();
            p(copy);
        }
    }

    pub fn publish(&self) {
        let mut s = self.lock();
        self.publish_locked(&mut s);
    }

    /// Runs an action through the lock-short SharedStore methods, then publishes the resulting
    /// snapshot while the lock is held so the main queue keeps mutation order (no manual snapshot).
    pub fn then_publish<R>(&self, job: impl FnOnce(SharedStore) -> R) -> R {
        let r = job(self.clone());
        self.publish();
        r
    }

    pub fn read_chat(&self) {
        let mut s = self.lock();
        s.read_chat();
    }

    pub fn snapshot(&self) -> Store {
        self.lock().clone()
    }

    pub fn worker(&self, name: &str) -> Option<Worker> {
        self.lock().status.as_ref()?.worker(name).cloned()
    }

    pub fn poll_seconds(&self) -> u64 {
        self.lock().poll_seconds
    }

    pub fn installing(&self) -> bool {
        self.lock().installing()
    }

    pub fn take_outgoing(&self) -> Vec<Notification> {
        let mut s = self.lock();
        if s.demo.is_some() {
            Vec::new()
        } else {
            std::mem::take(&mut s.outgoing)
        }
    }

    fn refresh_current(&self, token: u64) -> bool {
        Self::is_latest(&self.inner.refresh_seq, token)
    }

    fn refresh_start(&self) -> Option<(u64, crate::model::Paths)> {
        let mut s = self.lock();
        if s.demo.is_some() {
            s.refresh();
            self.publish_locked(&mut s);
            return None;
        }
        s.read_config_state();
        let token = Self::next(&self.inner.refresh_seq);
        let paths = s.paths.clone();
        Some((token, paths))
    }

    pub fn refresh(&self) {
        let now = self.lock().now();
        let Some((token, paths)) = self.refresh_start() else {
            return;
        };
        let result = paths
            .run_cli(&["status", "--json"], None, &[], &[0])
            .and_then(|d| Status::parse(&d));
        {
            let mut s = self.lock();
            if !self.refresh_current(token) {
                return;
            }
            s.finish_status(now, result);
            self.publish_locked(&mut s);
        }
        self.load_board_guarded(false, false, Some(token));
        if !self.refresh_current(token) {
            return;
        }
        {
            let mut s = self.lock();
            if !self.refresh_current(token) {
                return;
            }
            if s.role.as_deref() != Some("worker") {
                s.load_health_files();
                self.publish_locked(&mut s);
            }
        }
        if !self.refresh_current(token) {
            return;
        }
        let worker = self.lock().role.as_deref() == Some("worker");
        if worker {
            self.load_awake_guarded(Some(token));
            if !self.refresh_current(token) {
                return;
            }
        }
        let qdue = {
            let mut s = self.lock();
            if !self.refresh_current(token) {
                return;
            }
            let flags = if s.role.as_deref() == Some("worker") {
                awake_holds(
                    s.keep_awake,
                    s.awake.as_ref().and_then(|a| a.ac),
                    s.awake.as_ref().and_then(|a| a.jobs),
                )
            } else {
                Vec::new()
            };
            s.hold_awake(&flags);
            let qdue = if s.role.as_deref() == Some("worker") {
                now - s.quota_at >= s.quota_minutes * 60
            } else {
                s.board.as_ref().and_then(|b| b.quota.as_ref()).is_some()
            };
            if qdue {
                s.quota_at = now;
            }
            self.publish_locked(&mut s);
            qdue
        };
        if qdue {
            if !self.refresh_current(token) {
                return;
            }
            self.load_quota_guarded(false, Some(token));
        }
        if !self.refresh_current(token) {
            return;
        }
        self.load_update_guarded(false, Some(token));
    }

    pub fn load_board(&self, direct: bool, fresh: bool) {
        let _ = self.load_board_guarded(direct, fresh, None);
    }

    fn load_board_guarded(&self, direct: bool, fresh: bool, guard: Option<u64>) -> bool {
        let job = {
            let mut s = self.lock();
            if guard.is_some_and(|g| !self.refresh_current(g)) {
                return false;
            }
            let job = s.load_board_start(direct, fresh).map(|need_usage| {
                let token = Self::next(&self.inner.board_seq);
                (need_usage, s.paths.clone(), token)
            });
            self.publish_locked(&mut s);
            job
        };
        let Some((need_usage, paths, token)) = job else {
            return guard.is_none_or(|g| self.refresh_current(g));
        };
        let result = paths
            .run_cli(&["board", "--json"], None, &[], &[0])
            .and_then(|d| Board::decode(&d));
        let usage = if result.is_ok() && need_usage {
            Some(paths.run_cli(&["usage", "--json"], None, &[], &[0]))
        } else {
            None
        };
        let mut s = self.lock();
        if Self::is_latest(&self.inner.board_seq, token)
            && guard.is_none_or(|g| self.refresh_current(g))
        {
            s.load_board_finish(need_usage, result, usage);
            self.publish_locked(&mut s);
        }
        guard.is_none_or(|g| self.refresh_current(g))
    }

    pub fn load_health(&self, with_stats: bool) {
        let _ = self.load_health_guarded(with_stats, None);
    }

    fn load_health_guarded(&self, with_stats: bool, guard: Option<u64>) -> bool {
        let job = {
            let mut s = self.lock();
            if guard.is_some_and(|g| !self.refresh_current(g)) {
                return false;
            }
            if s.demo.is_some() {
                s.load_health(with_stats);
                self.publish_locked(&mut s);
                return true;
            }
            s.load_health_files();
            let job = if with_stats {
                Some((Self::next(&self.inner.stats_seq), s.paths.clone()))
            } else {
                None
            };
            self.publish_locked(&mut s);
            job
        };
        let Some((token, paths)) = job else {
            return guard.is_none_or(|g| self.refresh_current(g));
        };
        let result = paths
            .run_cli(&["stats", "--json"], None, &[], &[0])
            .and_then(|d| WorkerStats::decode(&d));
        let mut s = self.lock();
        if Self::is_latest(&self.inner.stats_seq, token)
            && guard.is_none_or(|g| self.refresh_current(g))
        {
            if let Ok(st) = result {
                s.stats = Some(st);
            }
            self.publish_locked(&mut s);
        }
        guard.is_none_or(|g| self.refresh_current(g))
    }

    pub fn load_awake(&self) {
        let _ = self.load_awake_guarded(None);
    }

    fn load_awake_guarded(&self, guard: Option<u64>) -> bool {
        let job = {
            let mut s = self.lock();
            if guard.is_some_and(|g| !self.refresh_current(g)) {
                return false;
            }
            if s.demo.is_some() {
                s.awake = Some(s.demo_awake.clone().unwrap_or_else(Demo::awake));
                self.publish_locked(&mut s);
                return true;
            }
            (Self::next(&self.inner.awake_seq), s.paths.clone())
        };
        let result = job.1.run_cli(&["awake", "--json"], None, &[], &[0, 1]);
        let mut s = self.lock();
        if Self::is_latest(&self.inner.awake_seq, job.0)
            && guard.is_none_or(|g| self.refresh_current(g))
        {
            s.apply_awake_result(result);
            self.publish_locked(&mut s);
        }
        guard.is_none_or(|g| self.refresh_current(g))
    }

    pub fn load_quota(&self, keychain: bool) {
        let _ = self.load_quota_guarded(keychain, None);
    }

    fn load_quota_guarded(&self, keychain: bool, guard: Option<u64>) -> bool {
        let job = {
            let mut s = self.lock();
            if guard.is_some_and(|g| !self.refresh_current(g)) {
                return false;
            }
            if !s.load_quota_start(keychain) {
                self.publish_locked(&mut s);
                return guard.is_none_or(|g| self.refresh_current(g));
            }
            let token = Self::next(&self.inner.quota_seq);
            let paths = s.paths.clone();
            self.publish_locked(&mut s);
            (token, paths)
        };
        let args: &[&str] = if keychain {
            &["quota", "--json", "--keychain"]
        } else {
            &["quota", "--json"]
        };
        let result = job
            .1
            .run_cli(args, None, &[], &[0])
            .and_then(|d| Quota::decode(&d));
        let mut s = self.lock();
        if Self::is_latest(&self.inner.quota_seq, job.0)
            && guard.is_none_or(|g| self.refresh_current(g))
        {
            s.finish_quota(result);
            self.publish_locked(&mut s);
        }
        guard.is_none_or(|g| self.refresh_current(g))
    }

    pub fn load_update(&self, check: bool) {
        let _ = self.load_update_guarded(check, None);
    }

    fn load_update_guarded(&self, check: bool, guard: Option<u64>) -> bool {
        let job = {
            let mut s = self.lock();
            if guard.is_some_and(|g| !self.refresh_current(g)) {
                return false;
            }
            if s.demo.is_some() {
                s.demo_update(check);
                self.publish_locked(&mut s);
                return true;
            }
            if check {
                s.update_checking = true;
                let token = Self::next(&self.inner.update_seq);
                let paths = s.paths.clone();
                self.publish_locked(&mut s);
                (true, token, paths)
            } else {
                s.read_update_file();
                let now = s.now();
                let worker = s.role.as_deref() == Some("worker");
                if s.update_auto
                    && !s.update_checking
                    && (worker || !s.report_running)
                    && now - s.last_update_tried_at >= 3600
                {
                    s.last_update_tried_at = now;
                    s.save_prefs();
                    let token = Self::next(&self.inner.update_seq);
                    let paths = s.paths.clone();
                    self.publish_locked(&mut s);
                    (false, token, paths)
                } else {
                    s.read_sync_file();
                    self.publish_locked(&mut s);
                    return true;
                }
            }
        };
        let (is_check, token, paths) = job;
        let args: &[&str] = if is_check {
            &["update", "--check", "--json"]
        } else {
            &["update", "--check", "--auto", "--json"]
        };
        let result = paths.run_cli(args, None, &[], &[0, 1, 10]);
        let mut s = self.lock();
        let latest = Self::is_latest(&self.inner.update_seq, token)
            && guard.is_none_or(|g| self.refresh_current(g));
        if is_check {
            if latest {
                if let Ok(d) = result {
                    s.update = UpdateInfo::decode(&d).ok();
                }
                s.update_checking = false;
                self.publish_locked(&mut s);
            }
        } else {
            if latest && let Ok(d) = result {
                s.update = UpdateInfo::decode(&d).ok();
            }
            s.read_sync_file();
            if latest {
                self.publish_locked(&mut s);
            }
        }
        guard.is_none_or(|g| self.refresh_current(g))
    }

    pub fn check_updates(&self, w: &Worker) {
        let name = w.name.clone();
        let job = {
            let mut s = self.lock();
            s.updates_pending = Some(name.clone());
            if s.demo.is_some() {
                s.check_updates(w);
                self.publish_locked(&mut s);
                return;
            }
            let token = Self::next(&self.inner.updates_seq);
            let paths = s.paths.clone();
            self.publish_locked(&mut s);
            (token, paths)
        };
        let result = job
            .1
            .run_cli(&["health", "updates", &name], None, &[], &[0]);
        let mut s = self.lock();
        if Self::is_latest(&self.inner.updates_seq, job.0) {
            let updates = match result {
                Ok(d) => Updates {
                    worker: name,
                    items: parse_updates(&String::from_utf8_lossy(&d)),
                    error: None,
                },
                Err(e) => Updates {
                    worker: name,
                    items: Vec::new(),
                    error: Some(e),
                },
            };
            s.updates = Some(updates);
            s.updates_pending = None;
            self.publish_locked(&mut s);
        }
    }

    pub fn open_update_settings(&self, worker: &str) {
        let job = {
            let s = self.lock();
            if s.demo.is_some() {
                return;
            }
            (
                Self::next(&self.inner.settings_seq),
                s.paths.clone(),
                worker.to_string(),
            )
        };
        if let Err(e) = job
            .1
            .run_cli(&["health", "settings", &job.2], None, &[], &[0])
        {
            let mut s = self.lock();
            if Self::is_latest(&self.inner.settings_seq, job.0) {
                if let Some(u) = &mut s.updates {
                    u.error = Some(e);
                }
                self.publish_locked(&mut s);
            }
        }
    }

    pub fn push_app(&self, w: &Worker) {
        let name = w.name.clone();
        let job = {
            let mut s = self.lock();
            s.updates_pending = Some(name.clone());
            if s.demo.is_some() {
                s.push_app(w);
                self.publish_locked(&mut s);
                return;
            }
            let ok = tf(
                "Sidekick app on %@ updated to %@.",
                &[&w.title(), &s.app_version],
            );
            let token = Self::next(&self.inner.push_seq);
            let paths = s.paths.clone();
            self.publish_locked(&mut s);
            (token, paths, ok)
        };
        let result = job.1.run_cli(&["app", "push", &name], None, &[], &[0]);
        let mut s = self.lock();
        if Self::is_latest(&self.inner.push_seq, job.0) {
            s.push_note = Some(match result {
                Ok(_) => Note {
                    text: job.2,
                    tone: Tone::Ok,
                },
                Err(e) => Note {
                    text: e,
                    tone: Tone::Fail,
                },
            });
            s.load_health_files();
            s.updates_pending = None;
            self.publish_locked(&mut s);
        }
    }

    pub fn act(&self, args: &[&str]) {
        let key = Store::pending_key(args);
        let paths = {
            let mut s = self.lock();
            if !crate::view::claim_pending(&mut s.pending, &key) {
                return;
            }
            s.action_error = None;
            if s.demo.is_some() {
                let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
                s.status = Demo::apply(&owned, s.status.take());
                s.pending.remove(&key);
                s.last_announcement = s.announce_text(args);
                self.publish_locked(&mut s);
                return;
            }
            let paths = s.paths.clone();
            self.publish_locked(&mut s);
            paths
        };
        let result = paths.run_cli(args, None, &[], &[0]);
        {
            let mut s = self.lock();
            if let Err(e) = result {
                s.action_error = Some(e);
            }
            self.publish_locked(&mut s);
        }
        self.refresh();
        {
            let mut s = self.lock();
            s.pending.remove(&key);
            s.last_announcement = s.announce_text(args);
            self.publish_locked(&mut s);
        }
    }

    pub fn set_worker(&self, w: &Worker, on: bool) {
        let args = ["switch", w.name.as_str(), if on { "on" } else { "off" }];
        self.act(&args);
    }

    /// Save then read back the saved config and clock for the Settings footer.
    pub fn save_draft(&self, c: &Config) -> Result<(Config, i64), String> {
        self.save(c)?;
        let s = self.lock();
        let cur = if s.demo.is_some() {
            c.clone()
        } else {
            s.load_config().unwrap_or_else(|| c.clone())
        };
        Ok((cur, s.now()))
    }

    pub fn save(&self, c: &Config) -> Result<(), String> {
        let (paths, data, awake_off) = {
            let s = self.lock();
            if s.demo.is_some() {
                return Ok(());
            }
            let awake_off = c.role == "worker"
                && !c.sleep_off()
                && s.load_config().is_some_and(|old| old.sleep_off());
            let old = std::fs::read(s.paths.config()).ok();
            let data = c.encoded_keeping(old.as_deref());
            (s.paths.clone(), data, awake_off)
        };
        if awake_off {
            let _ = paths.run_cli(&["awake", "off"], None, &[], &[0, 1]);
        }
        paths.run_cli(&["config", "set"], Some(data.as_slice()), &[], &[0])?;
        self.refresh();
        Ok(())
    }

    pub fn doctor(&self, draft: Option<&Config>) -> Result<Doctor, String> {
        let (demo, cfg, paths) = {
            let s = self.lock();
            if s.demo.is_some() {
                (
                    true,
                    draft.cloned().or_else(|| s.load_config()),
                    s.paths.clone(),
                )
            } else {
                (false, None, s.paths.clone())
            }
        };
        if demo {
            return Ok(Demo::doctor(cfg.as_ref()));
        }
        doctor_cli(&paths, draft)
    }

    pub fn ssh_test(&self, alias: &str) -> Option<SSHResult> {
        let a = alias.trim().to_string();
        let paths = {
            let mut s = self.lock();
            if a.is_empty() || s.ssh_testing.contains(&a) {
                return None;
            }
            s.ssh_testing.insert(a.clone());
            if s.demo.is_some() {
                let res = demo_ssh_result(&a);
                s.ssh_testing.remove(&a);
                s.ssh_results.insert(a, res.clone());
                self.publish_locked(&mut s);
                return Some(res);
            }
            let paths = s.paths.clone();
            self.publish_locked(&mut s);
            paths
        };
        let res = match paths
            .run_cli(&["ssh-test", &a], None, &[], &[0, 1])
            .and_then(|d| serde_json::from_slice::<SSHResult>(&d).map_err(|e| e.to_string()))
        {
            Ok(r) => r,
            Err(e) => SSHResult {
                alias: a.clone(),
                ok: false,
                error: Some(e),
                fix: None,
            },
        };
        let mut s = self.lock();
        s.ssh_testing.remove(&a);
        s.ssh_results.insert(a, res.clone());
        self.publish_locked(&mut s);
        Some(res)
    }

    pub fn tools(&self) -> Result<ToolsReport, String> {
        let paths = {
            let s = self.lock();
            if s.demo.is_some() {
                let synced = s.demo_synced.clone();
                return Ok(Demo::tools(s.status.as_ref(), &synced));
            }
            s.paths.clone()
        };
        paths
            .run_cli(&["tools", "--json"], None, &[], &[0])
            .and_then(|d| ToolsReport::decode(&d))
    }

    /// Demo `tools sync` finished: the next comparison shows the worker as synced.
    pub fn mark_tools_synced(&self, name: &str) {
        let mut s = self.lock();
        if s.demo.is_some() {
            s.demo_synced.insert(name.to_string());
        }
    }

    pub fn board_action(&self, action: &str, id: &str, text: Option<&str>) -> String {
        {
            let mut s = self.lock();
            if s.demo.is_some() {
                s.demo_acted.insert(id.to_string());
                s.load_board(true, false);
                let r = if action == "close" {
                    "closed".into()
                } else {
                    "ready".into()
                };
                self.publish_locked(&mut s);
                return r;
            }
        }
        let paths = self.lock().paths.clone();
        let input = text.map(str::as_bytes);
        let r = match paths.run_cli(&["board", action, id, "--json"], input, &[], &[0, 1, 4]) {
            Ok(d) => serde_json::from_slice::<Value>(&d)
                .ok()
                .and_then(|v| v.get("result").and_then(Value::as_str).map(String::from))
                .unwrap_or_else(|| "failed".into()),
            Err(e) => format!("error:{e}"),
        };
        self.load_board(true, true);
        r
    }

    pub fn telegram_action(&self, verb: &str, input: Option<&str>) -> Result<String, String> {
        let text = match verb {
            "set" => t("Token saved. Send the bot a message, then press Link chat."),
            "link" => t("Chat linked."),
            _ => t("Test message sent."),
        };
        let paths = {
            let mut s = self.lock();
            if s.demo.is_some() {
                if verb == "link" {
                    s.telegram_chat = Some("42".into());
                }
                self.publish_locked(&mut s);
                return Ok(text);
            }
            s.paths.clone()
        };
        let stdin = input.map(|s| format!("{}\n", s.trim()));
        paths.run_cli(
            &["telegram", verb],
            stdin.as_deref().map(str::as_bytes),
            &[],
            &[0],
        )?;
        let mut s = self.lock();
        s.read_chat();
        self.publish_locked(&mut s);
        Ok(text)
    }

    pub fn install_update(&self) {
        let paths = {
            let mut s = self.lock();
            if s.installing() {
                return;
            }
            s.update_stage = Some(t("Starting…"));
            s.update_note = None;
            if s.demo.is_some() {
                s.update_stage = demo_install_stages().pop();
                self.publish_locked(&mut s);
                return;
            }
            s.install_starting = true;
            let paths = s.paths.clone();
            self.publish_locked(&mut s);
            paths
        };
        let fail = |e: Option<String>| {
            let mut s = self.lock();
            s.install_starting = false;
            s.update_stage = None;
            if let Some(text) = e {
                s.update_note = Some(Note {
                    text,
                    tone: Tone::Fail,
                });
            }
            self.publish_locked(&mut s);
        };
        let Some(exe) = paths.cli.clone() else {
            fail(Some(t("The sidekick CLI was not found.")));
            return;
        };
        let log = paths.update_run_log();
        if let Some(dir) = log.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let file = match std::fs::File::create(&log) {
            Ok(f) => f,
            Err(_) => {
                fail(None);
                return;
            }
        };
        let err_file = match file.try_clone() {
            Ok(f) => f,
            Err(_) => {
                fail(None);
                return;
            }
        };
        let child = match Command::new(exe)
            .arg("update")
            .stdin(Stdio::null())
            .stdout(Stdio::from(file))
            .stderr(Stdio::from(err_file))
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                fail(Some(e.to_string()));
                return;
            }
        };
        let inst = Arc::new(Installer {
            pid: child.id() as i32,
            state: Mutex::new(InstallState::default()),
        });
        {
            let mut s = self.lock();
            s.installer = Some(inst.clone());
            s.install_starting = false;
            self.publish_locked(&mut s);
        }
        let log_path = log;
        std::thread::spawn(move || {
            let mut child = child;
            loop {
                if let Some(stage) = log_stage(&log_path) {
                    inst.state.lock().unwrap_or_else(|e| e.into_inner()).stage = Some(stage);
                }
                match child.try_wait() {
                    Ok(Some(st)) => {
                        let rc = st.code().unwrap_or_else(|| st.signal().unwrap_or(0));
                        inst.state.lock().unwrap_or_else(|e| e.into_inner()).rc = Some(rc);
                        break;
                    }
                    Ok(None) => {}
                    Err(_) => {
                        inst.state.lock().unwrap_or_else(|e| e.into_inner()).rc = Some(-1);
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });
    }

    pub fn poll_install(&self) -> bool {
        let mut finished = false;
        {
            let mut s = self.lock();
            let Some(inst) = s.installer.clone() else {
                return false;
            };
            let (stage, rc) = {
                let st = inst.state.lock().unwrap_or_else(|e| e.into_inner());
                (st.stage.clone(), st.rc)
            };
            let mut changed = false;
            if let Some(stage) = stage
                && s.update_stage.as_deref() != Some(stage.as_str())
            {
                s.update_stage = Some(stage);
                changed = true;
            }
            if let Some(rc) = rc {
                s.stage_from_log();
                s.finish_install_state(rc);
                self.publish_locked(&mut s);
                finished = true;
            } else if changed {
                self.publish_locked(&mut s);
            }
        }
        if finished {
            self.load_update(false);
            return false;
        }
        true
    }

    pub fn cancel_install(&self) {
        let mut s = self.lock();
        if s.demo.is_some() {
            s.update_stage = None;
            self.publish_locked(&mut s);
            return;
        }
        if let Some(inst) = &s.installer {
            // SAFETY: kill(pid, SIGTERM) signals the child we spawned; ESRCH on a finished pid is harmless.
            unsafe {
                libc::kill(inst.pid, libc::SIGTERM);
            }
        }
    }

    pub fn watch_install(&self) {
        let paths = self.lock().paths.clone();
        let _ = paths.run_cli(&["watch", "install"], None, &[], &[0]);
        self.load_board(false, false);
    }

    pub fn install_suhu(&self) -> Option<String> {
        let runner = {
            let mut s = self.lock();
            if s.demo.is_some() {
                s.suhu_on = true;
                self.publish_locked(&mut s);
                return None;
            }
            s.admin_runner
        };
        match suhu_request(&user_name()) {
            Ok(script) => admin_result((runner)(&script)),
            Err(e) => Some(e),
        }
    }

    pub fn install_awake(&self) -> Option<String> {
        let (paths, runner) = {
            let mut s = self.lock();
            if s.demo.is_some() {
                let mut a = s.demo_awake.clone().unwrap_or_else(Demo::awake);
                a.rule = Some(true);
                a.reason = Some("on".into());
                a.sleep_disabled = Some(true);
                s.demo_awake = Some(a.clone());
                s.awake = Some(a);
                self.publish_locked(&mut s);
                return None;
            }
            (s.paths.clone(), s.admin_runner)
        };
        let line = match paths.run_cli(&["awake", "rule"], None, &[], &[0]) {
            Ok(d) => String::from_utf8_lossy(&d)
                .trim_matches(|c| c == '\n' || c == '\r')
                .to_string(),
            Err(_) => return Some(t("Sidekick could not read the sudo rule for this account.")),
        };
        let script = match awake_request(&line) {
            Ok(s) => s,
            Err(e) => return Some(e),
        };
        match (runner)(&script) {
            Err(e) => Some(e),
            Ok(r) => {
                self.load_awake();
                admin_result(Ok(r))
            }
        }
    }

    pub fn mark_failures_seen(&self) {
        let mut s = self.lock();
        s.mark_failures_seen();
        self.publish_locked(&mut s);
    }

    pub fn set_update_later(&self) {
        let mut s = self.lock();
        s.set_update_later();
        self.publish_locked(&mut s);
    }

    pub fn close_updates(&self) {
        let mut s = self.lock();
        s.updates = None;
        self.publish_locked(&mut s);
    }

    pub fn set_board_note(&self, note: Option<Note>) {
        let mut s = self.lock();
        s.board_note = note;
        self.publish_locked(&mut s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{JobRecord, Link};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("sk-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn write(path: &Path, s: &str) {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).unwrap();
        }
        fs::write(path, s).unwrap();
    }

    const SCRIPT: &str = r#"#!/bin/sh
D="__BASE__"
echo "$*" >> "$D/calls.log"
if [ -f "$D/fail_$1" ]; then echo "sidekick: boom" >&2; exit 2; fi
case "$1" in
status) cat "$D/status.json" ;;
config) cat > "$D/config.in"; echo saved ;;
doctor) if [ -n "$SIDEKICK_CONFIG" ]; then stat -f %Lp "$SIDEKICK_CONFIG" > "$D/draft.mode" 2>/dev/null; stat -f %Lp "$(dirname "$SIDEKICK_CONFIG")" > "$D/draft.dirmode" 2>/dev/null; cp "$SIDEKICK_CONFIG" "$D/draft.seen"; echo "$SIDEKICK_CONFIG" >> "$D/env.log"; fi; cat "$D/doctor.json" ;;
ssh-test) cat "$D/ssh.json" ;;
tools) cat "$D/tools.json" ;;
board)
  if [ "$2" = "--json" ]; then cat "$D/board.json"; else cat > "$D/board.in"; cat "$D/board_action.json"; if [ -f "$D/board_exit4" ]; then exit 4; fi; fi ;;
usage) cat "$D/usage.json" ;;
quota) cat "$D/quota.json" ;;
awake) if [ "$2" = "--json" ]; then cat "$D/awake.json"; elif [ "$2" = "rule" ]; then cat "$D/awake_rule.txt"; else :; fi ;;
update)
  if [ $# -eq 1 ]; then
    echo "sidekick: downloading Sidekick 1.4.6"; echo "sha256 matches"
    if [ -f "$D/install_wait" ]; then trap 'exit 130' TERM; while :; do sleep 0.05; done; fi
    exit "$(cat "$D/install_rc" 2>/dev/null || echo 0)"
  fi
  cat "$D/update.json" ;;
health) if [ "$2" = "updates" ]; then cat "$D/updates.txt"; else :; fi ;;
app) : ;;
telegram) cat > "$D/telegram.in"; echo ok ;;
switch|check|remount) : ;;
*) echo "sidekick: unexpected $*" >&2; exit 2 ;;
esac
"#;

    fn setup(name: &str) -> (PathBuf, crate::model::Paths) {
        let base = tmp(name);
        let home = base.join("home");
        let user = base.join("user");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&user).unwrap();
        let script = base.join("sidekick");
        write(
            &script,
            &SCRIPT.replace("__BASE__", &base.to_string_lossy()),
        );
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let mut p = crate::model::Paths::new(
            Some(home.into_os_string()),
            None,
            &user,
            Path::new("/nonexistent"),
        );
        p.cli = Some(script);
        (base, p)
    }

    fn host_status() -> String {
        r#"{"ts":"2026-12-21T10:39:25+08:00","role":"host","dataRoot":"/Volumes/W","host":{"kind":"Mac mini","ssd":true,"ports":{}},"workers":[{"name":"macbook","kind":"MacBook Air","switch":"on","path":"cable","ssd":true,"ports":{},"running":1,"maxJobs":2,"waiting":0},{"name":"b","kind":"MacBook Pro","switch":"off","reason":"unreachable","ports":{}}],"jobs":[],"queue":[]}"#.into()
    }

    fn put_board_fixture(base: &Path, with_quota: bool) {
        let quota = if with_quota {
            r#","quota":{"ts":"2026-12-21T10:30:00+08:00","minutes":5,"lowPct":10,"machines":[{"name":"host","state":"ok","ts":"2026-12-21T10:30:00+08:00","sources":[]}]}"#
        } else {
            ""
        };
        write(
            &base.join("board.json"),
            &format!(
                r#"{{"ts":"2026-12-21T10:39:25+08:00","sources":[],"cards":[],"workers":[],"usage":{{"since":null,"rows":[]}}{quota}}}"#
            ),
        );
    }

    fn put_update_fixture(base: &Path) {
        write(
            &base.join("update.json"),
            r#"{"checkedAt":"2026-12-21T10:00:00+08:00","okAt":null,"error":null,"current":"1.4.5","cli":"1.4.5","latest":"1.4.6","available":true,"publishedAt":null,"url":null,"notes":null,"blocked":null,"devCli":false}"#,
        );
    }

    fn put_doctor_fixture(base: &Path) {
        write(
            &base.join("doctor.json"),
            r#"{"checks":[{"target":"host","check":"config","ok":true,"fix":null}],"ok":true}"#,
        );
    }

    fn put_tools_fixture(base: &Path) {
        write(
            &base.join("tools.json"),
            r#"{"workers":[{"name":"macbook","state":"on cable","missing":{"brew":["ffmpeg"],"cask":[],"npm":[],"uv":[]}}]}"#,
        );
    }

    fn put_ssh_fixture(base: &Path) {
        write(
            &base.join("ssh.json"),
            r#"{"alias":"macbook-lan","ok":true,"error":null,"fix":null}"#,
        );
    }

    fn put_quota_fixture(base: &Path) {
        write(
            &base.join("quota.json"),
            r#"{"ts":"2026-12-21T10:00:00+08:00","minutes":5,"lowPct":10,"machines":[{"name":"host","state":"ok","ts":"2026-12-21T10:00:00+08:00","sources":[{"name":"codex","state":"ok","plan":"Plus","checkedAt":"2026-12-21T10:00:00+08:00","okAt":"2026-12-21T10:00:00+08:00","limited":false,"windows":[{"name":"5h","usedPct":91,"resetAt":"2026-12-21T15:10:00+08:00"}]}]}]}"#,
        );
    }

    fn calls(base: &Path) -> String {
        fs::read_to_string(base.join("calls.log")).unwrap_or_default()
    }

    #[test]
    fn refresh_reads_config_status_history_board_health_and_quota() {
        let (base, p) = setup("refresh");
        write(
            &p.config(),
            r#"{"version":1,"role":"host","dataRoot":"/Volumes/W","pollSeconds":12,"notify":{"longJobSeconds":45},"queue":{"waitMinutes":0},"clean":{"thresholdGB":25},"worker":{"keepAwake":true},"quota":{"auto":true,"minutes":7,"lowPct":20},"update":{"auto":false},"workers":[{"name":"macbook","lan":"mb-lan"}]}"#,
        );
        write(&base.join("status.json"), &host_status());
        write(
            &p.jobs(),
            concat!(
                r#"{"id":"a","event":"start","ts":"2026-12-21T10:00:00+08:00","cmd":"make","dir":"/d","machine":"macbook"}"#,
                "\n",
                r#"{"id":"a","event":"end","ts":"2026-12-21T10:01:00+08:00","exit":0,"durationMs":60000,"status":"ok"}"#,
                "\n",
                r#"{"id":"b","event":"start","ts":"2026-12-21T10:02:00+08:00","cmd":"x","dir":"/d","machine":"macbook"}"#,
                "\n"
            ),
        );
        let pid = std::process::id().to_string();
        write(&p.watch_pid(), "");
        fs::remove_file(p.watch_pid()).unwrap();
        std::os::unix::fs::symlink(&pid, p.watch_pid()).unwrap();
        put_board_fixture(&base, true);
        write(
            &p.board(),
            &fs::read_to_string(base.join("board.json")).unwrap(),
        );
        write(
            &p.health_file("macbook"),
            r#"{"name":"macbook","state":"ok","checkedAt":"2026-12-21T10:00:00+08:00","cores":10,"warn":[]}"#,
        );
        put_update_fixture(&base);
        write(
            &p.update_file(),
            r#"{"checkedAt":"2026-12-21T10:00:00+08:00","current":"1.4.5","latest":"1.4.6","available":true}"#,
        );
        write(
            &p.sync_file(),
            r#"{"workers":[{"name":"studio","app":"1.2.0","state":"pending","reason":"busy","since":"2026-12-21T10:00:00+08:00"}]}"#,
        );
        let mut s = Store::new(p.clone());
        s.fixed_now = Some(1_000_000);
        s.refresh();
        assert!(s.has_config && s.config.is_some());
        assert_eq!(s.poll_seconds, 12);
        assert_eq!(s.role.as_deref(), Some("host"));
        assert_eq!(s.long_job_seconds, 45);
        assert_eq!(s.wait_minutes, 0);
        assert_eq!(s.clean_gb, 25);
        assert!(s.keep_awake);
        assert_eq!((s.quota_auto, s.quota_minutes, s.quota_low), (true, 7, 20));
        assert!(!s.update_auto);
        assert_eq!(s.checked_at, Some(1_000_000));
        assert_eq!(s.history.len(), 2);
        assert!(s.status.is_some() && s.health.len() == 1 && s.health["macbook"].cores == Some(10));
        assert!(s.report_running && s.board.is_some() && s.board_error.is_none());
        assert!(s.quota.is_some());
        assert!(s.update.is_some() && s.sync.contains_key("studio"));
        let c = calls(&base);
        assert!(c.contains("status --json"));
        assert!(!c.contains("board --json"));
        assert!(!c.contains("quota --json"));
        assert!(!c.contains("update --check"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn refresh_notifications_problem_once_and_new_job_events() {
        let (base, p) = setup("notify");
        write(
            &p.config(),
            r#"{"role":"host","dataRoot":"/d","notify":{"longJobSeconds":60},"workers":[{"name":"macbook","lan":"mb-lan"}]}"#,
        );
        write(&base.join("status.json"), &host_status());
        write(
            &p.jobs(),
            r#"{"id":"j1","event":"start","ts":"2026-12-21T10:00:00+08:00","cmd":"make","dir":"/d","machine":"macbook","label":"build"}"#,
        );
        put_board_fixture(&base, false);
        let mut s = Store::new(p.clone());
        s.fixed_now = Some(1_000_000);
        s.refresh();
        // first refresh: problem notification for b, no job notices (seenEvents baseline)
        assert_eq!(s.outgoing.len(), 1);
        assert_eq!(s.outgoing[0].id, "unreachable-b");
        assert!(
            s.notify_state
                .seen_events
                .as_ref()
                .unwrap()
                .contains("j1 s")
        );
        s.refresh();
        assert!(s.outgoing.is_empty(), "problem announced once");
        // new end event on a long-enough job
        let mut text = fs::read_to_string(p.jobs()).unwrap();
        text.push_str(
            "\n{\"id\":\"j1\",\"event\":\"end\",\"ts\":\"2026-12-21T10:01:30+08:00\",\"exit\":0,\"durationMs\":90000,\"status\":\"ok\"}",
        );
        write(&p.jobs(), &text);
        s.refresh();
        assert_eq!(s.outgoing.len(), 1);
        assert_eq!(s.outgoing[0].id, "j1 e");
        assert_eq!(s.outgoing[0].title, "Job finished: build");
        assert_eq!(s.outgoing[0].body, "MacBook Air · 1 min 30 s");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn notifications_pure_rules_and_worker_silence() {
        let rec = |id: &str, st: Option<&str>, sec: i64, quiet: bool| JobRecord {
            id: id.into(),
            exit: if st == Some("ok") { Some(0) } else { Some(1) },
            duration_ms: st.map(|_| sec * 1000),
            status: st.map(String::from),
            quiet,
            ..Default::default()
        };
        let h = vec![
            rec("run", None, 0, false),
            rec("fast", Some("ok"), 3, false),
            rec("long", Some("ok"), 90, false),
            rec("qok", Some("ok"), 90, true),
            rec("qbad", Some("failed"), 2, true),
            rec("rej", Some("rejected"), 0, false),
        ];
        let ids = |long: i64, seen: BTreeSet<String>| -> Vec<String> {
            let prev = NotifyState {
                seen_events: Some(seen),
                ..Default::default()
            };
            notifications(&prev, Some("host"), &[], &h, long, &|_| "m".into())
                .0
                .into_iter()
                .map(|n| n.id)
                .collect()
        };
        assert_eq!(
            ids(0, BTreeSet::new()),
            ["run s", "fast e", "long e", "qbad e"]
        );
        assert_eq!(ids(60, BTreeSet::new()), ["long e", "qbad e"]);
        let seen = BTreeSet::from([
            "long s".to_string(),
            "fast s".to_string(),
            "fast e".to_string(),
        ]);
        assert_eq!(ids(0, seen), ["run s", "long e", "qbad e"]);
        assert!(ids(0, JobRecord::events(&h)).is_empty());

        // first call (seen_events none) posts no job messages and sets the baseline
        let (n, st) = notifications(&NotifyState::default(), Some("host"), &[], &h, 0, &|_| {
            "MacBook Air".into()
        });
        assert!(n.is_empty());
        assert_eq!(st.seen_events, Some(JobRecord::events(&h)));

        // message formatting: done, expired, failed, start
        let done = JobRecord {
            id: "d".into(),
            cmd: "c".into(),
            machine: Some("macbook".into()),
            duration_ms: Some(90_000),
            status: Some("ok".into()),
            ..Default::default()
        };
        let exp = JobRecord {
            id: "x".into(),
            cmd: "ffmpeg".into(),
            status: Some("expired".into()),
            wait_ms: Some(3_600_000),
            ..Default::default()
        };
        let fail = JobRecord {
            id: "f".into(),
            cmd: "z".into(),
            machine: Some("macbook".into()),
            status: Some("failed".into()),
            exit: Some(1),
            duration_ms: Some(48_000),
            ..Default::default()
        };
        let start = JobRecord {
            id: "s".into(),
            cmd: "make".into(),
            machine: None,
            ..Default::default()
        };
        let prev = NotifyState {
            seen_events: Some(BTreeSet::new()),
            ..Default::default()
        };
        let (n, _) = notifications(
            &prev,
            Some("host"),
            &[],
            &[done.clone(), exp, fail, start],
            0,
            &|m| match m {
                Some("macbook") => "MacBook Air".into(),
                _ => "Mac mini".into(),
            },
        );
        assert_eq!(n.len(), 4);
        assert_eq!(n[0].body, "MacBook Air · 1 min 30 s");
        assert_eq!(n[1].title, "Job expired: ffmpeg");
        assert_eq!(n[1].body, "Not run: waited 60 min");
        assert_eq!(n[2].body, "MacBook Air · Exit 1 · 48 s");
        assert_eq!(n[3].title, "Job started: make");
        assert_eq!(n[3].body, "Mac mini");

        // worker posts nothing; problems once + first_seen pruned
        let (n, st) = notifications(
            &NotifyState::default(),
            Some("worker"),
            &[],
            std::slice::from_ref(&done),
            0,
            &|_| "x".into(),
        );
        assert!(n.is_empty() && st.seen_events.is_none());
        let p = Problem {
            kind: crate::model::ProblemKind::Unreachable,
            worker: Some("w".into()),
            title: "w unreachable".into(),
            body: "b".into(),
            button: "Try again".into(),
            args: None,
        };
        let (n1, st1) = notifications(
            &NotifyState::default(),
            Some("host"),
            std::slice::from_ref(&p),
            &[],
            0,
            &|_| "x".into(),
        );
        let (n2, _) = notifications(&st1, Some("host"), &[p], &[], 0, &|_| "x".into());
        assert_eq!(n1.len(), 1);
        assert_eq!(n1[0].id, "unreachable-w");
        assert!(n2.is_empty());
    }

    #[test]
    fn direct_board_usage_and_error_paths() {
        let (base, p) = setup("board");
        write(
            &p.config(),
            r#"{"role":"host","dataRoot":"/d","update":{"auto":false},"workers":[{"name":"macbook","lan":"mb-lan"}]}"#,
        );
        write(&base.join("status.json"), &host_status());
        put_board_fixture(&base, false);
        write(
            &base.join("usage.json"),
            r#"{"since":null,"rows":[{"provider":"p","model":"m","requests":3,"input":10,"cached":2,"output":5}]}"#,
        );
        write(&p.nine_router_db(), "");
        let mut s = Store::new(p.clone());
        s.fixed_now = Some(1_000_000);
        s.refresh();
        assert!(s.board.is_none(), "no watch, not direct");
        s.load_board(true, false);
        assert!(s.board.is_some());
        assert_eq!(
            s.board
                .as_ref()
                .unwrap()
                .usage
                .as_ref()
                .unwrap()
                .rows
                .as_ref()
                .unwrap()
                .len(),
            1
        );
        let c = calls(&base);
        assert!(c.contains("board --json") && c.contains("usage --json"));
        fs::remove_file(base.join("usage.json")).unwrap();
        s.load_board(true, false);
        assert!(
            s.board
                .as_ref()
                .unwrap()
                .usage
                .as_ref()
                .unwrap()
                .rows
                .is_none()
        );
        fs::remove_file(base.join("board.json")).unwrap();
        s.load_board(true, false);
        assert!(s.board_error.is_some());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn act_pending_error_announce_and_demo_apply() {
        let (base, p) = setup("act");
        write(
            &p.config(),
            r#"{"role":"host","dataRoot":"/d","update":{"auto":false},"workers":[{"name":"macbook","lan":"mb-lan"}]}"#,
        );
        write(&base.join("status.json"), &host_status());
        put_board_fixture(&base, false);
        let mut s = Store::new(p.clone());
        s.fixed_now = Some(1_000_000);
        s.refresh();
        s.act(&["switch", "macbook", "off"]);
        assert_eq!(s.action_error, None);
        assert_eq!(s.last_announcement.as_deref(), Some("MacBook Air released"));
        assert!(calls(&base).contains("switch macbook off"));
        assert!(!s.is_pending(&["switch", "macbook", "off"]));
        s.act(&["remount", "macbook"]);
        assert_eq!(
            s.last_announcement.as_deref(),
            Some("Shared SSD connected again")
        );
        s.act(&["check", "macbook"]);
        assert_eq!(
            s.last_announcement.as_deref(),
            Some("MacBook Air reachable again")
        );
        write(&base.join("fail_check"), "");
        s.act(&["check", "macbook"]);
        assert_eq!(s.action_error.as_deref(), Some("boom"));
        assert_eq!(s.last_announcement.as_deref(), Some("boom"));
        fs::remove_file(base.join("fail_check")).unwrap();
        // pending guard skips a duplicate while the key is held
        s.pending.insert("switch macbook off".into());
        let before = calls(&base).matches("switch macbook off").count();
        s.act(&["switch", "macbook", "off"]);
        assert_eq!(calls(&base).matches("switch macbook off").count(), before);
        s.pending.clear();

        // demo apply changes in-memory status only
        let (dhome, dp) = setup("act-demo");
        let mut d = Store::with_demo(dp, "1w-normal");
        d.refresh();
        d.act(&["switch", "macbook", "off"]);
        assert_eq!(d.status.as_ref().unwrap().workers[0].up(), Up::Off);
        assert_eq!(d.last_announcement.as_deref(), Some("MacBook Pro released"));
        assert!(!calls(&dhome).contains("status"));
        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&dhome);
    }

    /// The crossfades fire on a line that changes state or path, a moved card or a machine cell
    /// that changes; a refresh with only new numbers must not flash the page.
    #[test]
    fn motion_keys_follow_lines_cards_and_cells_not_numbers() {
        use crate::view::{board_key, topology_key};
        let (dhome, dp) = setup("motion");
        let mut d = Store::with_demo(dp, "v13");
        d.refresh();
        let k = topology_key(&d);
        let s = d.status.as_mut().unwrap();
        s.workers[0].cpu_pct = Some(1.0);
        s.workers[0].latency_ms = Some(99.0);
        assert_eq!(topology_key(&d), k);
        let name = d.status.as_ref().unwrap().workers[0].name.clone();
        d.act(&["switch", &name, "off"]);
        assert_ne!(topology_key(&d), k);

        d.load_board(true, false);
        let b = d.board.as_mut().unwrap();
        let k = board_key(b);
        b.machines
            .iter_mut()
            .flatten()
            .for_each(|m| m.cpu_pct = Some(50.0));
        assert_eq!(board_key(b), k);
        let i = b.cards.iter().position(|c| c.state == "decide").unwrap();
        b.cards[i].state = "done".into();
        assert_ne!(board_key(b), k);
        let _ = fs::remove_dir_all(&dhome);
    }

    #[test]
    fn save_doctor_ssh_tools_and_board_action() {
        let (base, p) = setup("ops");
        write(
            &p.config(),
            r#"{"version":1,"role":"host","dataRoot":"/old","workers":[{"name":"macbook","lan":"mb-lan"}],"telegram":{"chatId":"42"},"tools":{"exclude":["x"],"versions":[{"check":"c"}]}}"#,
        );
        write(&base.join("status.json"), &host_status());
        put_board_fixture(&base, false);
        put_doctor_fixture(&base);
        put_ssh_fixture(&base);
        put_tools_fixture(&base);
        let mut s = Store::new(p.clone());
        s.fixed_now = Some(1_000_000);
        let mut c = Config::parse(
            br#"{"version":1,"role":"host","dataRoot":" /Volumes/W ","workers":[{"name":"macbook","lan":"mb-lan"}]}"#,
        )
        .unwrap();
        c.poll_seconds = 30;
        s.save(&c).unwrap();
        let saved: Value =
            serde_json::from_slice(&fs::read(base.join("config.in")).unwrap()).unwrap();
        assert_eq!(saved["dataRoot"], "/Volumes/W");
        assert_eq!(saved["telegram"]["chatId"], "42");
        assert!(saved["tools"].get("versions").is_some());
        assert!(calls(&base).contains("config set"));
        write(&base.join("fail_config"), "");
        assert!(s.save(&c).unwrap_err().contains("boom"));
        fs::remove_file(base.join("fail_config")).unwrap();

        put_doctor_fixture(&base);
        let doc = s.doctor(None).unwrap();
        assert!(doc.ok);
        assert!(!base.join("draft.seen").exists());
        let doc2 = s.doctor(Some(&c)).unwrap();
        assert!(doc2.ok);
        let seen = fs::read(base.join("draft.seen")).unwrap();
        assert_eq!(seen, c.encoded());
        let env_path = fs::read_to_string(base.join("env.log")).unwrap();
        assert!(!Path::new(env_path.trim()).exists(), "draft temp removed");

        put_tools_fixture(&base);
        let tools = s.tools().unwrap();
        assert_eq!(tools.workers[0].name, "macbook");
        let ssh = s.ssh_test(" macbook-lan ").unwrap();
        assert!(ssh.ok && ssh.alias == "macbook-lan");
        assert!(s.ssh_test("   ").is_none());
        write(&base.join("fail_ssh-test"), "");
        let bad = s.ssh_test("macbook-lan").unwrap();
        assert!(!bad.ok && bad.error.as_deref() == Some("boom"));
        fs::remove_file(base.join("fail_ssh-test")).unwrap();

        write(&base.join("board_action.json"), r#"{"result":"ready"}"#);
        assert_eq!(s.board_action("answer", "id1", Some("hello")), "ready");
        assert_eq!(fs::read_to_string(base.join("board.in")).unwrap(), "hello");
        assert!(calls(&base).contains("board answer id1 --json"));
        write(&base.join("board_action.json"), r#"{"result":"changed"}"#);
        write(&base.join("board_exit4"), "");
        assert_eq!(s.board_action("close", "id1", None), "changed");
        fs::remove_file(base.join("board_exit4")).unwrap();
        write(&base.join("fail_board"), "");
        assert_eq!(s.board_action("close", "id1", None), "error:boom");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn quota_look_at_card_state_and_problems() {
        let (base, p) = setup("look");
        let mut s = Store::new(p);
        s.demo = None;
        s.has_config = true;
        s.role = Some("host".into());
        s.quota_low = 10;
        s.status = Demo::status("v13");
        s.quota = Demo::quota(false);
        s.health = Demo::health();
        s.sync = Demo::sync("failed");
        s.seen_failures_at = 0;
        assert_eq!(s.quota_problems(), 2);
        let look = s.look_at();
        assert!(
            look.iter()
                .any(|l| l.title == "Codex on Mac mini: 9% left in the 5-hour window")
        );
        assert!(
            look.iter()
                .any(|l| l.title == "Codex on Mac Studio needs login")
        );
        assert!(
            look.iter()
                .any(|l| l.title == "Mac Studio: 5 items to look at")
        );
        assert!(look.iter().any(|l| {
            l.title
                .starts_with("MacBook Air has been at its password screen since ")
        }));
        assert_eq!(look.len(), 4);
        s.health.get_mut("macbook").unwrap().warn = Some(vec!["clean".into()]);
        assert!(
            s.look_at()
                .iter()
                .any(|l| l.hint == "A failed cleanup. See Workers.")
        );
        s.health = Demo::health();
        // card states and counts
        let ws = s.workers().to_vec();
        assert_eq!(s.card_state(&ws[0]), HCardState::Healthy);
        assert_eq!(s.card_state(&ws[1]), HCardState::Problems);
        assert_eq!(s.card_state(&ws[2]), HCardState::Locked);
        assert_eq!(s.worker_problems(), 2);
        let mut offw = ws[0].clone();
        offw.switch = "off".into();
        offw.reason = Some("manual".into());
        assert_eq!(s.card_state(&offw), HCardState::Off);
        let mut lost = ws[0].clone();
        lost.switch = "off".into();
        lost.reason = Some("unreachable".into());
        assert!(lost.wanted());
        assert_eq!(s.card_state(&lost), HCardState::Lost);
        let mut down = ws[0].clone();
        down.switch = "off".into();
        down.reason = Some("manual".into());
        assert!(!down.wanted());
        // history failures counted against seen_failures_at
        s.history = Demo::history("v13");
        assert_eq!(s.unseen_failures(), 2);
        s.fixed_now = Some(1_800_000_000);
        s.mark_failures_seen();
        assert_eq!(s.unseen_failures(), 0);
        assert_eq!(s.link(&ws[0]), Link::Cable);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn worker_board_uses_only_readonly_host_copy_and_never_calls_board_cli() {
        let (base, p) = setup("worker-board");
        write(
            &p.config(),
            r#"{"role":"worker","dataRoot":"/d","worker":{"keepAwake":false},"quota":{"auto":false},"update":{"auto":false}}"#,
        );
        write(
            &base.join("status.json"),
            r#"{"ts":"2026-12-21T10:39:36+08:00","role":"worker","cpuPct":10,"jobs":[]}"#,
        );
        let pid = std::process::id().to_string();
        write(&p.watch_pid(), "");
        fs::remove_file(p.watch_pid()).unwrap();
        std::os::unix::fs::symlink(&pid, p.watch_pid()).unwrap();
        // local state board must never be used on a worker
        write(
            &p.board(),
            r#"{"ts":"2026-12-07T14:32:00+08:00","sources":[],"cards":[{"id":"local-card","source":"local","harness":"x","state":"working"}],"readOnly":true}"#,
        );
        write(&p.nine_router_db(), "");
        let copy = r#"{"ts":"2026-12-07T14:32:00+08:00","sources":[],"cards":[{"id":"hermes-kanban:t_host","source":"hermes-kanban","harness":"Hermes","state":"decide","open":["hermes"],"actions":["answer"],"ask":"?","chat":"https://t.me/x","subs":2}],"usage":{"since":null,"rows":[]},"quota":{"ts":"2026-12-07T14:30:00+08:00","minutes":5,"lowPct":10,"machines":[]},"sessions":[{"profile":"enterprise","alias":"Nova","kind":"group","title":"Kanban","messages":336,"link":null}],"readOnly":true,"truncated":true,"machinesAt":"2026-12-07T14:32:00+08:00","machines":[{"name":"host","role":"host"}]}"#;
        write(&p.worker_board(), copy);
        let mut s = Store::new(p.clone());
        s.fixed_now = Some(1_000_000);
        s.refresh();
        assert_eq!(s.role.as_deref(), Some("worker"));
        let b = s.board.as_ref().expect("worker board copy");
        assert_eq!(b.cards.len(), 1);
        assert_eq!(b.cards[0].id, "hermes-kanban:t_host");
        assert_eq!(b.cards[0].subs, Some(2));
        assert!(
            b.cards[0].open.is_none()
                && b.cards[0].actions.is_none()
                && b.cards[0].chat.is_none()
                && b.cards[0].ask.is_none()
        );
        assert!(b.usage.is_none() && b.quota.is_none() && b.sessions.is_none());
        assert_eq!((b.read_only, b.truncated), (Some(true), Some(true)));
        assert!(b.machines_at.is_some() && b.machines.is_some());
        // direct load reads the same copy and still never asks the CLI
        s.load_board(true, false);
        assert!(s.board.is_some());
        let calls_now = calls(&base);
        assert!(!calls_now.contains("board --json") && !calls_now.contains("usage --json"));
        // a copy without readOnly: true (or readOnly: false) is not a copy
        write(
            &p.worker_board(),
            r#"{"ts":"2026-12-07T14:32:00+08:00","sources":[],"cards":[],"readOnly":false}"#,
        );
        s.refresh();
        assert!(s.board.is_none());
        write(
            &p.worker_board(),
            r#"{"ts":"2026-12-07T14:32:00+08:00","sources":[],"cards":[]}"#,
        );
        s.refresh();
        assert!(s.board.is_none());
        fs::remove_file(p.worker_board()).unwrap();
        s.refresh();
        assert!(s.board.is_none());
        let calls_now = calls(&base);
        assert!(!calls_now.contains("board --json") && !calls_now.contains("usage --json"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn doctor_draft_is_private_exclusive_and_does_not_follow_symlinks() {
        let (base, p) = setup("draft-priv");
        put_doctor_fixture(&base);
        let c = Config::parse(br#"{"version":1,"role":"host","dataRoot":"/Volumes/W"}"#).unwrap();
        let target = base.join("target.json");
        write(&target, "keep");
        let guessed =
            std::env::temp_dir().join(format!("sidekick-draft-{}-0.json", std::process::id()));
        let _ = fs::remove_file(&guessed);
        std::os::unix::fs::symlink(&target, &guessed).unwrap();
        let mut s = Store::new(p.clone());
        assert!(s.doctor(Some(&c)).unwrap().ok);
        assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
        assert!(guessed.symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(fs::read(base.join("draft.seen")).unwrap(), c.encoded());
        assert_eq!(
            fs::read_to_string(base.join("draft.mode")).unwrap().trim(),
            "600"
        );
        assert_eq!(
            fs::read_to_string(base.join("draft.dirmode"))
                .unwrap()
                .trim(),
            "700"
        );
        let env_path = PathBuf::from(fs::read_to_string(base.join("env.log")).unwrap().trim());
        assert_ne!(env_path, guessed);
        assert!(!env_path.exists());
        assert!(!env_path.parent().unwrap().exists(), "draft folder removed");
        let _ = fs::remove_file(&guessed);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn awake_invalid_json_clears_state_and_releases_hold_flags() {
        let (base, p) = setup("awake-invalid");
        let cfg_on = r#"{"role":"worker","dataRoot":"/d","worker":{"keepAwake":true},"quota":{"auto":false},"update":{"auto":false}}"#;
        write(&p.config(), cfg_on);
        write(
            &base.join("status.json"),
            r#"{"ts":"2026-12-21T10:39:36+08:00","role":"worker","cpuPct":10,"jobs":[]}"#,
        );
        write(
            &base.join("awake.json"),
            r#"{"want":1,"sleepDisabled":true,"rule":true,"reason":"job","ac":false,"jobs":2}"#,
        );
        let mut s = Store::new(p.clone());
        s.fixed_now = Some(1_000_000);
        s.manage_awake = false;
        s.refresh();
        assert_eq!(s.awake_flags(), ["-i", "-s"]);
        // exit 0 with invalid JSON: awake becomes nil, -i is released
        write(&base.join("awake.json"), "not json");
        s.refresh();
        assert!(s.awake.is_none());
        assert_eq!(s.awake_flags(), ["-s"]);
        // keeping awake off releases -s as well
        write(
            &p.config(),
            r#"{"role":"worker","dataRoot":"/d","worker":{"keepAwake":false},"quota":{"auto":false},"update":{"auto":false}}"#,
        );
        s.refresh();
        assert!(s.awake.is_none());
        assert!(s.awake_flags().is_empty());
        // a CLI failure keeps the last valid state, like Swift's `if let d = try? cli`
        write(
            &base.join("awake.json"),
            r#"{"want":1,"sleepDisabled":true,"rule":true,"reason":"job","ac":false,"jobs":2}"#,
        );
        write(
            &p.config(),
            r#"{"role":"worker","dataRoot":"/d","worker":{"keepAwake":true},"quota":{"auto":false},"update":{"auto":false}}"#,
        );
        s.refresh();
        assert!(s.awake.is_some() && s.awake_flags() == ["-i", "-s"]);
        write(&base.join("fail_awake"), "");
        s.load_awake();
        assert!(s.awake.is_some());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn load_quota_keychain_awake_hold_flags_and_update_gate() {
        let (base, p) = setup("quota");
        write(
            &p.config(),
            r#"{"role":"worker","dataRoot":"/d","worker":{"keepAwake":true},"quota":{"auto":true,"minutes":5},"update":{"auto":true}}"#,
        );
        write(
            &base.join("status.json"),
            r#"{"ts":"2026-12-21T10:39:36+08:00","role":"worker","cpuPct":10,"memFreeBytes":1000,"diskFreeBytes":2000,"ssd":true,"ports":{},"jobs":[]}"#,
        );
        put_quota_fixture(&base);
        write(
            &base.join("awake.json"),
            r#"{"want":1,"sleepDisabled":true,"rule":true,"reason":"job","ac":false,"jobs":2}"#,
        );
        write(
            &base.join("update.json"),
            r#"{"checkedAt":"2026-12-21T10:00:00+08:00","okAt":null,"error":null,"current":"1.4.5","cli":"1.4.5","latest":"1.4.6","available":true,"publishedAt":null,"url":null,"notes":null,"blocked":null,"devCli":false}"#,
        );
        write(
            &p.update_file(),
            r#"{"checkedAt":"2026-12-21T10:00:00+08:00","current":"1.4.5","latest":"1.4.6","available":true}"#,
        );
        write(
            &p.sync_file(),
            r#"{"workers":[{"name":"studio","app":"1.2.0","state":"pending","reason":"busy","since":null}]}"#,
        );
        let mut s = Store::new(p.clone());
        s.fixed_now = Some(1_000_000);
        s.manage_awake = false;
        s.refresh();
        assert_eq!(s.role.as_deref(), Some("worker"));
        assert!(s.awake.is_some());
        assert_eq!(s.awake_flags(), ["-i", "-s"]);
        assert!(calls(&base).contains("awake --json"));
        assert!(calls(&base).contains("quota --json"));
        assert!(s.quota.is_some());
        assert_eq!(s.sync.len(), 1);
        assert_eq!(s.outgoing.len(), 0, "worker posts nothing");
        // auto check gated once per hour on a worker
        let n1 = calls(&base).matches("update --check --auto --json").count();
        s.refresh();
        let n2 = calls(&base).matches("update --check --auto --json").count();
        assert_eq!(n1, 1);
        assert_eq!(n2, 1);
        s.load_update(true);
        assert!(calls(&base).contains("update --check --json"));
        s.load_quota(true);
        assert!(calls(&base).contains("quota --json --keychain"));
        assert!(!s.quota_reading);
        s.hold_awake(&[]);
        assert!(s.awake_flags().is_empty());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn read_install_result_mark_seen_and_ssd_since() {
        let (base, p) = setup("install");
        let mut s = Store::new(p.clone());
        s.app_version = "1.4.5".into();
        write(&p.update_run_log(), "installed Sidekick 1.4.5\n");
        s.read_install_result();
        assert!(s.show_update);
        assert_eq!(
            s.update_note.as_ref().map(|n| (n.text.as_str(), n.tone)),
            Some(("Sidekick was updated to 1.4.5.", Tone::Ok))
        );
        assert!(!p.update_run_log().exists());
        write(&p.update_run_log(), "old app is back\n");
        s.show_update = false;
        s.read_install_result();
        assert!(s.show_update);
        assert_eq!(s.update_note.as_ref().map(|n| n.tone), Some(Tone::Fail));
        // old run log is ignored and kept
        write(&p.update_run_log(), "installed Sidekick 1.4.5\n");
        s.fixed_now = Some(now_epoch() + 3600);
        s.read_install_result();
        assert!(p.update_run_log().exists());

        s.fixed_now = Some(1_800_000_000);
        s.history = vec![JobRecord {
            id: "f".into(),
            status: Some("failed".into()),
            exit: Some(1),
            start: 1_700_000_000,
            ..Default::default()
        }];
        assert_eq!(s.unseen_failures(), 1);
        s.mark_failures_seen();
        assert_eq!(s.unseen_failures(), 0);
        let w = Worker {
            name: "macbook".into(),
            kind: None,
            switch: "on".into(),
            reason: None,
            since: None,
            path: None,
            latency_ms: None,
            ssd: None,
            ports: None,
            cpu_pct: None,
            mem_free_bytes: None,
            disk_free_bytes: None,
            iface: None,
            busy: None,
            running: None,
            max_jobs: None,
            waiting: None,
        };
        let a = s.ssd_since(&w);
        let b = s.ssd_since(&w);
        assert_eq!(a, b);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn demo_store_refresh_board_action_quota_ssh_tools_doctor() {
        let (base, p) = setup("demo");
        let mut s = Store::with_demo(p.clone(), "v13");
        s.refresh();
        assert!(s.status.is_some());
        assert_eq!(s.role.as_deref(), Some("host"));
        assert_eq!(s.history.len(), 4);
        assert!(s.board.is_some());
        assert!(s.quota.is_some() && !s.health.is_empty() && s.update.is_some());
        assert_eq!(s.sync.len(), 1);
        assert_eq!(s.checked_at, Some(Demo::now_for("v13")));
        assert_eq!(s.seen_failures_at, Demo::seen_failures_at());
        assert_eq!(s.app_version, "1.3.0");
        assert_eq!(s.unseen_failures(), 2);
        s.mark_failures_seen();
        assert_eq!(s.unseen_failures(), 0);
        let before = s.board.as_ref().unwrap().cards.len();
        assert_eq!(
            s.board_action("answer", "hermes-kanban:t_ex01", Some("ok")),
            "ready"
        );
        assert_eq!(s.board.as_ref().unwrap().cards.len(), before - 1);
        let sha = s.ssh_test("air-vpn").unwrap();
        assert!(!sha.ok && sha.error.as_deref().unwrap().contains("timed out"));
        assert!(sha.fix.is_some());
        assert!(s.ssh_test("macbook-lan").unwrap().ok);
        assert_eq!(s.tools().unwrap().workers.len(), 3);
        assert!(!s.doctor(None).unwrap().ok);
        s.load_quota(true);
        assert!(s.demo_keychain_allowed);
        assert_eq!(s.quota.as_ref().unwrap().machines[0].sources[0].state, "ok");
        assert!(calls(&base).is_empty(), "demo never calls the CLI");

        let mut w = Store::with_demo(p.clone(), "v13-worker");
        w.refresh();
        assert_eq!(w.role.as_deref(), Some("worker"));
        assert_eq!(
            w.quota.as_ref().unwrap().machines[0].sources[1].state,
            "permit"
        );
        w.load_quota(true);
        assert_eq!(w.quota.as_ref().unwrap().machines[0].sources[1].state, "ok");
        let _ = fs::remove_dir_all(&base);
    }

    thread_local! {
        static ADMIN_SCRIPTS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn admin_ok(s: &str) -> Result<(i32, String), String> {
        ADMIN_SCRIPTS.with_borrow_mut(|v| v.push(s.to_string()));
        Ok((0, String::new()))
    }
    fn admin_cancel(s: &str) -> Result<(i32, String), String> {
        ADMIN_SCRIPTS.with_borrow_mut(|v| v.push(s.to_string()));
        Ok((1, "execution error: User canceled. (-128)\n".into()))
    }
    fn admin_fail(s: &str) -> Result<(i32, String), String> {
        ADMIN_SCRIPTS.with_borrow_mut(|v| v.push(s.to_string()));
        Ok((
            1,
            "macbook is writable by an account other than root; nothing installed\n".into(),
        ))
    }
    fn admin_scripts() -> Vec<String> {
        ADMIN_SCRIPTS.with_borrow_mut(std::mem::take)
    }

    fn macbook() -> Worker {
        Status::parse(host_status().as_bytes()).unwrap().workers[0].clone()
    }

    #[test]
    fn health_updates_settings_and_app_push_use_the_cli() {
        let (base, p) = setup("d4health");
        let mut s = Store::new(p.clone());
        let w = macbook();
        write(
            &base.join("updates.txt"),
            "Software Update Tool\n* Label: macOS\n\tTitle: macOS Tahoe 27.2.2, Version: 27.2.2, Size: 1953125KiB, Recommended: YES, Action: restart,\n",
        );
        s.check_updates(&w);
        assert!(calls(&base).contains("health updates macbook"));
        assert_eq!(
            s.updates,
            Some(Updates {
                worker: "macbook".into(),
                items: vec!["macOS Tahoe 27.2.2 · needs restart · 2 GB".into()],
                error: None,
            })
        );
        assert_eq!(s.updates_pending, None);
        s.open_update_settings("macbook");
        assert!(calls(&base).contains("health settings macbook"));
        assert_eq!(s.updates.as_ref().unwrap().error, None);
        write(&base.join("fail_health"), "");
        s.open_update_settings("macbook");
        assert_eq!(s.updates.as_ref().unwrap().error.as_deref(), Some("boom"));
        s.check_updates(&w);
        let u = s.updates.clone().unwrap();
        assert!(u.items.is_empty() && u.error.as_deref() == Some("boom"));

        s.app_version = "1.4.5".into();
        s.push_app(&w);
        assert!(calls(&base).contains("app push macbook"));
        assert_eq!(
            s.push_note,
            Some(Note {
                text: "Sidekick app on MacBook Air updated to 1.4.5.".into(),
                tone: Tone::Ok,
            })
        );
        write(&base.join("fail_app"), "");
        s.push_app(&w);
        assert_eq!(
            s.push_note,
            Some(Note {
                text: "boom".into(),
                tone: Tone::Fail
            })
        );
        assert_eq!(s.updates_pending, None);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn install_suhu_and_awake_validate_and_use_the_injected_runner() {
        let (base, p) = setup("d4admin");
        let mut s = Store::new(p.clone());
        let _ = admin_scripts();
        s.admin_runner = admin_ok;
        let user = user_name();
        let r = s.install_suhu();
        if crate::workers::valid_user(&user) {
            assert_eq!(r, None);
            assert_eq!(admin_scripts(), [suhu_request(&user).unwrap()]);
        } else {
            assert_eq!(r, Some(t("This account name cannot go in a sudo rule.")));
            assert!(admin_scripts().is_empty());
        }
        s.admin_runner = admin_cancel;
        assert_eq!(s.install_suhu(), None, "Cancel (-128) shows nothing");
        s.admin_runner = admin_fail;
        if crate::workers::valid_user(&user) {
            assert_eq!(
                s.install_suhu().as_deref(),
                Some("macbook is writable by an account other than root; nothing installed")
            );
        }
        let _ = admin_scripts();

        // awake: the rule line comes from `awake rule`, is checked, then `awake --json` is reloaded
        let line = format!("#501{}", crate::workers::AWAKE_TAIL);
        write(&base.join("awake_rule.txt"), &format!("{line}\n"));
        write(
            &base.join("awake.json"),
            r#"{"want":1,"sleepDisabled":true,"rule":true,"reason":"on"}"#,
        );
        s.admin_runner = admin_ok;
        assert_eq!(s.install_awake(), None);
        assert_eq!(admin_scripts(), [awake_request(&line).unwrap()]);
        assert!(calls(&base).contains("awake rule"));
        assert!(calls(&base).contains("awake --json"));
        assert_eq!(s.awake.as_ref().and_then(|a| a.rule), Some(true));
        s.admin_runner = admin_cancel;
        assert_eq!(s.install_awake(), None);
        s.admin_runner = admin_fail;
        assert!(s.install_awake().unwrap().contains("nothing installed"));
        let _ = admin_scripts();
        // free text in the rule never reaches the runner
        write(
            &base.join("awake_rule.txt"),
            "budi ALL=(ALL) NOPASSWD: ALL\n",
        );
        s.admin_runner = admin_ok;
        assert_eq!(
            s.install_awake(),
            Some(t("Sidekick could not read the sudo rule for this account."))
        );
        write(&base.join("fail_awake"), "");
        assert_eq!(
            s.install_awake(),
            Some(t("Sidekick could not read the sudo rule for this account."))
        );
        assert!(admin_scripts().is_empty());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn telegram_action_sends_token_on_stdin_and_reads_chat() {
        let (base, p) = setup("d4tg");
        let mut s = Store::new(p.clone());
        assert_eq!(
            s.telegram_action("set", Some("  123:ABC \n")),
            Ok(t(
                "Token saved. Send the bot a message, then press Link chat."
            ))
        );
        assert_eq!(
            fs::read_to_string(base.join("telegram.in")).unwrap(),
            "123:ABC\n"
        );
        assert!(calls(&base).contains("telegram set"));
        assert_eq!(s.telegram_chat, None);
        write(
            &p.config(),
            r#"{"role":"host","telegram":{"chatId":"98765","summaryTime":"21:00"}}"#,
        );
        assert_eq!(s.telegram_action("link", None), Ok(t("Chat linked.")));
        assert_eq!(fs::read_to_string(base.join("telegram.in")).unwrap(), "");
        assert_eq!(s.telegram_chat.as_deref(), Some("98765"));
        assert_eq!(s.telegram_action("test", None), Ok(t("Test message sent.")));
        write(&p.config(), r#"{"role":"host"}"#);
        s.read_chat();
        assert_eq!(s.telegram_chat, None);
        write(&base.join("fail_telegram"), "");
        assert_eq!(s.telegram_action("test", None), Err("boom".into()));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn seen_failures_and_update_later_survive_a_restart_but_tried_at_resets() {
        let (base, p) = setup("d4prefs");
        let mut s = Store::new(p.clone());
        assert_eq!((s.seen_failures_at, s.last_update_tried_at), (0, 0));
        s.fixed_now = Some(1_700_000_500);
        s.mark_failures_seen();
        s.update =
            UpdateInfo::decode(br#"{"current":"1.4.5","latest":"1.4.6","available":true}"#).ok();
        assert!(!s.update_later());
        s.set_update_later();
        assert!(s.update_later());
        // the hourly auto check records its time
        put_update_fixture(&base);
        s.role = Some("worker".into());
        s.update_auto = true;
        s.load_update(false);
        assert!(calls(&base).contains("update --check --auto --json"));
        assert_eq!(s.last_update_tried_at, 1_700_000_500);

        let mut again = Store::new(p.clone());
        assert_eq!(again.seen_failures_at, 1_700_000_500);
        assert_eq!(
            again.last_update_tried_at, 0,
            "updateTriedAt is memory-only, as Swift"
        );
        again.update = UpdateInfo::decode(br#"{"latest":"1.4.6","available":true}"#).ok();
        assert!(again.update_later());
        again.update = UpdateInfo::decode(br#"{"latest":"1.4.7","available":true}"#).ok();
        assert!(!again.update_later(), "a newer release asks again");
        // the hourly gate restarts with the app (Swift's in-memory updateTriedAt), then holds
        again.role = Some("worker".into());
        again.fixed_now = Some(1_700_000_600);
        let n = calls(&base).matches("--auto").count();
        again.load_update(false);
        assert_eq!(calls(&base).matches("--auto").count(), n + 1);
        assert_eq!(again.last_update_tried_at, 1_700_000_600);
        again.load_update(false);
        assert_eq!(calls(&base).matches("--auto").count(), n + 1);
        // demo never writes the file
        let d = Store::with_demo(p.clone(), "v13");
        assert_eq!(d.seen_failures_at, Demo::seen_failures_at());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn refresh_keeps_running_and_poll_install_reads_the_stage_while_installing() {
        let (base, p) = setup("d4installrefresh");
        write(&p.config(), r#"{"role":"host","update":{"auto":false}}"#);
        write(&base.join("status.json"), &host_status());
        write(&base.join("install_wait"), "");
        let mut s = Store::new(p.clone());
        s.install_update();
        assert!(s.installing());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while s.update_stage.as_deref() != Some(t("Download is intact.").as_str()) {
            assert!(std::time::Instant::now() < until, "no stage from the log");
            s.poll_install();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(s.installing());
        // the regular status/board refresh runs between stage polls and keeps the installer
        let before = calls(&base).matches("status --json").count();
        s.refresh();
        assert!(s.installing());
        assert_eq!(calls(&base).matches("status --json").count(), before + 1);
        assert!(s.status.is_some());
        assert!(s.poll_install());
        assert_eq!(
            s.update_stage.as_deref(),
            Some(t("Download is intact.").as_str())
        );
        s.cancel_install();
        wait_install(&mut s);
        let _ = fs::remove_dir_all(&base);
    }

    fn wait_install(s: &mut Store) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while s.poll_install() {
            assert!(std::time::Instant::now() < until, "install did not finish");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    #[test]
    fn install_update_streams_stage_and_reports_rc() {
        let (base, p) = setup("d4install");
        let mut s = Store::new(p.clone());
        write(&p.update_run_log(), "junk from an old run\n");
        s.install_update();
        assert!(s.installing());
        assert!(
            !fs::read_to_string(p.update_run_log())
                .unwrap_or_default()
                .contains("junk"),
            "the run log is truncated first"
        );
        wait_install(&mut s);
        assert!(!s.installing());
        assert_eq!(s.update_stage, None);
        assert_eq!(
            s.update_note,
            Some(Note {
                text: t("Download is intact."),
                tone: Tone::Ok
            })
        );
        assert!(!p.update_run_log().exists(), "the run log is removed");

        write(&base.join("install_rc"), "3");
        s.install_update();
        wait_install(&mut s);
        assert_eq!(s.update_note.as_ref().map(|n| n.tone), Some(Tone::Fail));
        assert_eq!(
            s.update_note.as_ref().unwrap().text,
            t("Download is intact.")
        );

        // Cancel = SIGTERM; the CLI exits 130
        write(&base.join("install_wait"), "");
        s.install_update();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while s.update_stage.as_deref() != Some(t("Download is intact.").as_str()) {
            assert!(std::time::Instant::now() < until, "no stage from the log");
            s.poll_install();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        s.install_update();
        assert_eq!(
            calls(&base).lines().filter(|l| *l == "update").count(),
            3,
            "one run at a time"
        );
        s.cancel_install();
        wait_install(&mut s);
        assert_eq!(
            s.update_note,
            Some(Note {
                text: t("Update cancelled. Nothing was changed."),
                tone: Tone::Warn
            })
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn install_update_without_cli_and_demo_paths() {
        let (base, mut p) = setup("d4nocli");
        p.cli = None;
        let mut s = Store::new(p.clone());
        s.install_update();
        assert!(!s.installing() && s.update_stage.is_none());
        assert_eq!(
            s.update_note,
            Some(Note {
                text: t("The sidekick CLI was not found."),
                tone: Tone::Fail
            })
        );

        let mut d = Store::with_demo(p.clone(), "v13");
        d.refresh();
        let w = d.workers()[0].clone();
        d.check_updates(&w);
        assert_eq!(d.updates.as_ref().unwrap().items.len(), 2);
        d.push_app(&w);
        assert_eq!(d.push_note.as_ref().map(|n| n.tone), Some(Tone::Ok));
        assert!(!d.suhu_installed());
        assert_eq!(d.install_suhu(), None);
        assert!(d.suhu_installed());
        assert_eq!(d.awake.as_ref().and_then(|a| a.rule), None);
        assert_eq!(d.install_awake(), None);
        assert_eq!(d.awake.as_ref().and_then(|a| a.rule), Some(true));
        assert_eq!(d.telegram_action("link", None), Ok(t("Chat linked.")));
        assert_eq!(d.telegram_chat.as_deref(), Some("42"));
        d.install_update();
        assert!(d.update_stage.is_some() && !d.installing());
        d.cancel_install();
        assert!(d.update_stage.is_none());
        assert!(calls(&base).is_empty(), "demo never calls the CLI");
        assert!(!p.prefs_file().exists(), "demo never writes prefs");
        let _ = fs::remove_dir_all(&base);
    }

    fn wait_for(path: &Path, what: &str) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while !path.exists() {
            assert!(
                std::time::Instant::now() < until,
                "timed out waiting for {what}"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    fn put_shared_script(base: &Path, script: &str) {
        write(&base.join("sidekick"), script);
        fs::set_permissions(base.join("sidekick"), fs::Permissions::from_mode(0o755)).unwrap();
    }

    type InstallSeen = std::sync::Arc<std::sync::Mutex<Vec<(bool, Option<String>)>>>;

    #[test]
    fn slow_refresh_does_not_block_snapshot_poll_cancel_or_actions() {
        let (base, p) = setup("sharedslow");
        let script = SCRIPT.replace("__BASE__", &base.to_string_lossy()).replace(
            "status) cat \"$D/status.json\" ;;",
            "status) touch \"$D/status.started\"; sleep 2; cat \"$D/status.json\" ;;",
        );
        put_shared_script(&base, &script);
        write(
            &p.config(),
            r#"{"role":"host","dataRoot":"/d","quota":{"auto":false},"update":{"auto":false}}"#,
        );
        write(&base.join("status.json"), &host_status());
        write(
            &base.join("updates.txt"),
            "Software Update Tool\n* Label: macOS\n\tTitle: macOS Tahoe 27.2.2, Version: 27.2.2, Size: 1953125KiB, Recommended: YES, Action: restart,\n",
        );
        write(&base.join("install_wait"), "");
        let mut s = Store::new(p.clone());
        s.manage_awake = false;
        let shared = SharedStore::new(s);
        shared.install_update();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while shared.snapshot().update_stage.as_deref() != Some(t("Download is intact.").as_str()) {
            assert!(std::time::Instant::now() < until, "no stage from the log");
            shared.poll_install();
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let r = shared.clone();
        let handle = std::thread::spawn(move || r.refresh());
        wait_for(&base.join("status.started"), "status CLI");

        let t0 = std::time::Instant::now();
        let snap = shared.snapshot();
        assert!(
            t0.elapsed() < std::time::Duration::from_millis(300),
            "snapshot waited for slow status"
        );
        assert!(
            snap.status.is_none(),
            "status arrived before the CLI returned"
        );

        let w = macbook();
        let t0 = std::time::Instant::now();
        shared.check_updates(&w);
        assert!(
            t0.elapsed() < std::time::Duration::from_millis(300),
            "action waited for slow status"
        );
        assert!(shared.snapshot().updates.is_some());

        let t0 = std::time::Instant::now();
        assert!(shared.poll_install());
        assert!(
            t0.elapsed() < std::time::Duration::from_millis(300),
            "poll_install waited for slow status"
        );
        let t0 = std::time::Instant::now();
        shared.cancel_install();
        assert!(
            t0.elapsed() < std::time::Duration::from_millis(300),
            "cancel waited for slow status"
        );
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while shared.poll_install() {
            assert!(
                std::time::Instant::now() < until,
                "cancelled install did not finish"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let snap = shared.snapshot();
        assert_eq!(
            snap.update_note,
            Some(Note {
                text: t("Update cancelled. Nothing was changed."),
                tone: Tone::Warn,
            })
        );
        assert!(
            !handle.is_finished(),
            "refresh was still in its 2 s status call"
        );
        handle.join().unwrap();
        assert!(shared.snapshot().status.is_some());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn slow_quota_publishes_reading_before_io_and_clears_it_after() {
        let (base, p) = setup("sharedquota");
        put_shared_script(
            &base,
            "#!/bin/sh\nD=\"__BASE__\"\necho \"$*\" >> \"$D/calls.log\"\ncase \"$1\" in\nquota) touch \"$D/quota.started\"; sleep 1; cat \"$D/quota.json\" ;;\nesac\n"
                .replace("__BASE__", &base.to_string_lossy())
                .as_str(),
        );
        put_quota_fixture(&base);
        let mut s = Store::new(p.clone());
        s.role = Some("host".into());
        s.quota_auto = true;
        s.report_running = false;
        let seen: std::sync::Arc<std::sync::Mutex<Vec<(bool, bool)>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen_pub = seen.clone();
        let shared = SharedStore::with_publisher(
            s,
            std::sync::Arc::new(move |copy: Store| {
                seen_pub
                    .lock()
                    .unwrap()
                    .push((copy.quota_reading, copy.quota.is_some()));
            }),
        );
        let r = shared.clone();
        let handle = std::thread::spawn(move || r.load_quota(false));
        wait_for(&base.join("quota.started"), "quota CLI");
        let t0 = std::time::Instant::now();
        let snap = shared.snapshot();
        assert!(t0.elapsed() < std::time::Duration::from_millis(300));
        assert!(
            snap.quota_reading,
            "reading state must be visible during I/O"
        );
        assert!(snap.quota.is_none());
        handle.join().unwrap();
        let snap = shared.snapshot();
        assert!(!snap.quota_reading);
        let q = snap.quota.as_ref().expect("quota result");
        assert_eq!(q.machines[0].sources[0].wins()[0].used_pct, 91.0);
        let seen = seen.lock().unwrap().clone();
        assert_eq!(seen.first(), Some(&(true, false)));
        assert_eq!(seen.last(), Some(&(false, true)));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn slow_push_does_not_block_refresh() {
        let (base, p) = setup("sharedpush");
        put_shared_script(
            &base,
            "#!/bin/sh\nD=\"__BASE__\"\necho \"$*\" >> \"$D/calls.log\"\ncase \"$1\" in\nstatus) cat \"$D/status.json\" ;;\napp) touch \"$D/push.started\"; sleep 2; echo ok ;;\nesac\n"
                .replace("__BASE__", &base.to_string_lossy())
                .as_str(),
        );
        write(
            &p.config(),
            r#"{"role":"host","dataRoot":"/d","quota":{"auto":false},"update":{"auto":false}}"#,
        );
        write(&base.join("status.json"), &host_status());
        let mut s = Store::new(p.clone());
        s.app_version = "1.4.5".into();
        s.manage_awake = false;
        let shared = SharedStore::new(s);
        let sh = shared.clone();
        let w = macbook();
        let handle = std::thread::spawn(move || sh.push_app(&w));
        wait_for(&base.join("push.started"), "app push CLI");
        let t0 = std::time::Instant::now();
        shared.refresh();
        assert!(
            t0.elapsed() < std::time::Duration::from_millis(300),
            "refresh waited for slow app push"
        );
        let snap = shared.snapshot();
        assert!(snap.status.is_some());
        assert_eq!(snap.updates_pending.as_deref(), Some("macbook"));
        assert!(snap.push_note.is_none());
        handle.join().unwrap();
        let snap = shared.snapshot();
        assert_eq!(
            snap.push_note,
            Some(Note {
                text: "Sidekick app on MacBook Air updated to 1.4.5.".into(),
                tone: Tone::Ok,
            })
        );
        assert_eq!(snap.updates_pending, None);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn install_publishes_starting_before_spawning_the_cli() {
        let (base, p) = setup("sharedinstallpub");
        put_shared_script(
            &base,
            "#!/bin/sh\nD=\"__BASE__\"\nif [ -f \"$D/published\" ]; then echo started-after-publish > \"$D/child.saw\"; else echo started-before-publish > \"$D/child.saw\"; fi\necho done\nsleep 0.1\n"
                .replace("__BASE__", &base.to_string_lossy())
                .as_str(),
        );
        let seen: InstallSeen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen_pub = seen.clone();
        let base_pub = base.clone();
        let shared = SharedStore::with_publisher(
            Store::new(p.clone()),
            std::sync::Arc::new(move |copy: Store| {
                if copy.update_stage.as_deref() == Some(t("Starting…").as_str()) {
                    let _ = fs::write(base_pub.join("published"), "1");
                }
                seen_pub
                    .lock()
                    .unwrap()
                    .push((copy.installing(), copy.update_stage.clone()));
            }),
        );
        shared.install_update();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while shared.poll_install() {
            assert!(std::time::Instant::now() < until, "install did not finish");
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert_eq!(
            fs::read_to_string(base.join("child.saw")).unwrap().trim(),
            "started-after-publish"
        );
        let seen = seen.lock().unwrap().clone();
        assert!(
            seen.iter().any(|(installing, stage)| *installing
                && stage.as_deref() == Some(t("Starting…").as_str()))
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn slow_refresh_result_does_not_overwrite_a_newer_refresh() {
        let (base, p) = setup("sharedstale");
        put_shared_script(
            &base,
            "#!/bin/sh\nD=\"__BASE__\"\necho \"$*\" >> \"$D/calls.log\"\ncase \"$1\" in\nstatus)\n  if [ ! -f \"$D/status.seen\" ]; then\n    : > \"$D/status.seen\"\n    touch \"$D/status.started\"\n    sleep 1\n    cat \"$D/status.old.json\"\n  else\n    cat \"$D/status.json\"\n  fi ;;\nesac\n"
                .replace("__BASE__", &base.to_string_lossy())
                .as_str(),
        );
        write(
            &p.config(),
            r#"{"role":"host","dataRoot":"/d","quota":{"auto":false},"update":{"auto":false}}"#,
        );
        let old = host_status().replace("Mac mini", "Old Mini");
        let new = host_status().replace("Mac mini", "New Mini");
        write(&base.join("status.old.json"), &old);
        write(&base.join("status.json"), &new);
        let mutable = {
            let mut s = Store::new(p.clone());
            s.fixed_now = Some(1_000_000);
            s
        };
        let shared = SharedStore::new(mutable);
        let r = shared.clone();
        let handle = std::thread::spawn(move || r.refresh());
        wait_for(&base.join("status.started"), "old status CLI");
        shared.refresh();
        assert_eq!(shared.snapshot().host_title(), "New Mini");
        handle.join().unwrap();
        assert_eq!(
            shared.snapshot().host_title(),
            "New Mini",
            "the slower older status must not overwrite the newer one"
        );
        let _ = fs::remove_dir_all(&base);
    }

    const D4B_SCRIPT: &str = r#"#!/bin/sh
D="__BASE__"
echo "$*" >> "$D/calls.log"
case "$1" in
status) cat "$D/status.json" ;;
config)
  cat > "$D/config.in"
  if [ -f "$D/slow_config" ]; then touch "$D/config.started"; sleep 2; fi
  echo saved ;;
doctor)
  if [ -f "$D/slow_doctor" ]; then touch "$D/doctor.started"; sleep 2; fi
  cat "$D/doctor.json" ;;
tools)
  if [ -f "$D/slow_tools" ]; then touch "$D/tools.started"; sleep 2; fi
  cat "$D/tools.json" ;;
ssh-test) cat "$D/ssh.json" ;;
telegram)
  cat > "$D/telegram.in"
  if [ -f "$D/slow_telegram" ]; then touch "$D/telegram.started"; sleep 2; fi
  echo ok ;;
awake)
  if [ "$2" = "rule" ]; then
    if [ -f "$D/slow_awake" ]; then touch "$D/awake.started"; sleep 2; fi
    cat "$D/awake_rule.txt"
  elif [ "$2" = "--json" ]; then cat "$D/awake.json"; fi ;;
*) : ;;
esac
"#;

    #[test]
    fn d4b_slow_actions_do_not_block_shared_store_and_callbacks_fill_forms() {
        use crate::forms::{Forms, Setup as SetupPage};
        use std::sync::atomic::AtomicBool;
        use std::time::{Duration, Instant};
        static SLOW_SUHU_STARTED: AtomicBool = AtomicBool::new(false);
        fn slow_admin(script: &str) -> Result<(i32, String), String> {
            if script.contains("sidekick-suhu") {
                SLOW_SUHU_STARTED.store(true, Ordering::SeqCst);
                std::thread::sleep(Duration::from_secs(2));
                Ok((1, "suhu install failed\n".into()))
            } else {
                Ok((0, String::new()))
            }
        }
        let (base, p) = setup("sharedd4b");
        put_shared_script(
            &base,
            &D4B_SCRIPT.replace("__BASE__", &base.to_string_lossy()),
        );
        write(
            &p.config(),
            r#"{"version":1,"role":"host","dataRoot":"/Volumes/W","quota":{"auto":false},"update":{"auto":false},"workers":[{"name":"macbook","lan":"mb-lan","maxJobs":2}]}"#,
        );
        write(&base.join("status.json"), &host_status());
        put_doctor_fixture(&base);
        put_tools_fixture(&base);
        put_ssh_fixture(&base);
        write(
            &base.join("awake_rule.txt"),
            &format!("#501{}\n", crate::workers::AWAKE_TAIL),
        );
        write(
            &base.join("awake.json"),
            r#"{"want":1,"sleepDisabled":true,"rule":true,"reason":"on"}"#,
        );
        for m in [
            "slow_tools",
            "slow_config",
            "slow_doctor",
            "slow_telegram",
            "slow_awake",
        ] {
            write(&base.join(m), "");
        }
        let mut s = Store::new(p.clone());
        s.fixed_now = Some(1_000_030);
        s.manage_awake = false;
        s.admin_runner = slow_admin;
        let shared = SharedStore::new(s);
        shared.refresh();
        assert!(shared.snapshot().status.is_some());
        let draft = Config::parse(
            br#"{"version":1,"role":"host","dataRoot":"/Volumes/W","workers":[{"name":"macbook","lan":"mb-lan"}]}"#,
        )
        .unwrap();
        SLOW_SUHU_STARTED.store(false, Ordering::SeqCst);
        let sh = shared.clone();
        let t_tools = std::thread::spawn(move || sh.tools());
        let sh = shared.clone();
        let save_draft = draft.clone();
        let t_save = std::thread::spawn(move || sh.save_draft(&save_draft));
        let sh = shared.clone();
        let doctor_draft = draft.clone();
        let t_doctor = std::thread::spawn(move || sh.doctor(Some(&doctor_draft)));
        let sh = shared.clone();
        let t_tg = std::thread::spawn(move || sh.telegram_action("set", Some("123:ABC")));
        let sh = shared.clone();
        let t_suhu = std::thread::spawn(move || sh.install_suhu());
        let sh = shared.clone();
        let t_awake = std::thread::spawn(move || sh.install_awake());
        let until = Instant::now() + Duration::from_secs(5);
        for m in [
            "tools.started",
            "config.started",
            "doctor.started",
            "telegram.started",
            "awake.started",
        ] {
            while !base.join(m).exists() {
                assert!(Instant::now() < until, "slow job did not start: {m}");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        while !SLOW_SUHU_STARTED.load(Ordering::SeqCst) {
            assert!(Instant::now() < until, "slow admin did not start");
            std::thread::sleep(Duration::from_millis(10));
        }

        let t0 = Instant::now();
        let snap = shared.snapshot();
        assert!(
            t0.elapsed() < Duration::from_millis(300),
            "snapshot waited for a slow D4b action"
        );
        assert!(snap.status.is_some());
        let t0 = Instant::now();
        shared.refresh();
        assert!(
            t0.elapsed() < Duration::from_millis(300),
            "refresh waited for a slow D4b action"
        );
        let t0 = Instant::now();
        assert!(!shared.poll_install());
        assert!(
            t0.elapsed() < Duration::from_millis(300),
            "poll waited for a slow D4b action"
        );
        let t0 = Instant::now();
        shared.cancel_install();
        assert!(
            t0.elapsed() < Duration::from_millis(300),
            "cancel waited for a slow D4b action"
        );
        let t0 = Instant::now();
        let ssh = shared.ssh_test("macbook-lan").expect("ssh-test result");
        assert!(
            t0.elapsed() < Duration::from_millis(300),
            "ssh_test waited for a slow D4b action"
        );
        assert!(ssh.ok);

        let mut forms = Forms::default();
        let tools = t_tools.join().unwrap();
        forms.tools.done(tools);
        assert_eq!(
            forms.tools.report.as_ref().unwrap().workers[0].name,
            "macbook"
        );
        assert!(forms.tools.error.is_none());

        let saved = t_save.join().unwrap();
        assert!(saved.is_ok(), "save failed: {saved:?}");
        forms.settings.saved_done(saved);
        assert_eq!(forms.settings.saved_at, Some(1_000_030));
        assert_eq!(forms.settings.draft.data_root, "/Volumes/W");
        assert!(forms.settings.saved.is_some());
        assert!(forms.settings.error.is_none());

        let doctor = t_doctor.join().unwrap();
        assert!(doctor.as_ref().is_ok_and(|d| d.ok));
        let mut setup = SetupPage::new(Some("done"));
        setup.doctor_done(doctor);
        assert!(setup.doctor.as_ref().is_some_and(|d| d.ok));
        assert!(setup.error.is_none());

        let tg = t_tg.join().unwrap();
        assert!(tg.is_ok());
        assert_eq!(
            fs::read_to_string(base.join("telegram.in")).unwrap(),
            "123:ABC\n"
        );
        forms.settings.token = "123:ABC".into();
        forms.settings.telegram_done("set", tg);
        assert!(forms.settings.token.is_empty());
        assert!(forms.settings.tg_result.as_ref().is_some_and(|r| r.0));

        let suhu = t_suhu.join().unwrap();
        forms.settings.suhu_note = suhu;
        assert_eq!(
            forms.settings.suhu_note.as_deref(),
            Some("suhu install failed")
        );
        let awake = t_awake.join().unwrap();
        forms.settings.rule_note = awake;
        assert_eq!(forms.settings.rule_note, None);
        assert!(calls(&base).contains("awake --json"));

        fs::remove_file(base.join("slow_config")).unwrap();
        let res = shared.then_publish(|s| match s.save(&draft) {
            Err(e) => Err(e),
            Ok(()) => Ok(s.doctor(None)),
        });
        let mut setup = SetupPage::new(Some("done"));
        setup.save_check_done(res);
        assert!(setup.saved);
        assert!(setup.doctor.as_ref().is_some_and(|d| d.ok));
        assert!(setup.error.is_none());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn demo_tools_sync_marks_only_the_demo_store() {
        let (base, p) = setup("sharetools");
        let demo = SharedStore::new(Store::with_demo(p.clone(), "1w-normal"));
        demo.mark_tools_synced("macbook");
        assert!(demo.snapshot().demo_synced.contains("macbook"));
        let real = SharedStore::new(Store::new(p));
        real.mark_tools_synced("macbook");
        assert!(real.snapshot().demo_synced.is_empty());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn action_publish_before_ui_show_keeps_the_later_refresh() {
        let (base, p) = setup("sharedorder");
        write(
            &p.config(),
            r#"{"version":1,"role":"host","dataRoot":"/Volumes/W","quota":{"auto":false},"update":{"auto":false},"workers":[{"name":"macbook","lan":"mb-lan"}]}"#,
        );
        write(
            &base.join("status.json"),
            &host_status().replace("Mac mini", "Old Mini"),
        );
        put_tools_fixture(&base);
        let mut s = Store::new(p.clone());
        s.fixed_now = Some(1_000_000);
        s.manage_awake = false;
        let queue: Arc<Mutex<Vec<Store>>> = Arc::new(Mutex::new(Vec::new()));
        let q = queue.clone();
        let shared = SharedStore::with_publisher(
            s,
            Arc::new(move |copy: Store| q.lock().unwrap().push(copy)),
        );
        shared.refresh();
        assert_eq!(shared.snapshot().host_title(), "Old Mini");
        queue.lock().unwrap().clear();

        let tools = shared.then_publish(|s| s.tools());
        assert!(tools.is_ok());
        {
            let q = queue.lock().unwrap();
            assert_eq!(q.len(), 1);
            assert_eq!(q[0].host_title(), "Old Mini");
        }
        // Refresh B starts after action A finished, but the UI has not shown A yet.
        write(
            &base.join("status.json"),
            &host_status().replace("Mac mini", "New Mini"),
        );
        shared.refresh();
        let copies = std::mem::take(&mut *queue.lock().unwrap());
        assert!(
            copies.len() >= 2,
            "expected the action and refresh snapshots"
        );
        let mut ui = copies[0].clone();
        for copy in copies.into_iter().skip(1) {
            ui = copy;
        }
        assert_eq!(
            ui.host_title(),
            "New Mini",
            "the UI must end on refresh B, not the earlier action snapshot"
        );
        let _ = fs::remove_dir_all(&base);
    }
}
