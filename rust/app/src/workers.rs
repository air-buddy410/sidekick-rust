//! Workers, health, stats, update, tools, awake (BSD §9.4-§9.6, §10.3-§10.4, §11.3).
use crate::model::{fmt_bytes, serde_ts};
use crate::strings::{t, tf};
use crate::theme::tokens;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Thermal {
    pub source: Option<String>,
    pub level: Option<String>,
    pub cpu_w: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub pct: Option<i64>,
    pub ac: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub name: String,
    pub state: String,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub checked_at: Option<i64>,
    pub thermal: Option<Thermal>,
    pub battery: Option<Battery>,
    pub disk_free_bytes: Option<i64>,
    pub load: Option<f64>,
    pub cores: Option<i64>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub boot_at: Option<i64>,
    pub macos: Option<String>,
    pub app: Option<String>,
    pub auto_update: Option<bool>,
    pub file_vault: Option<bool>,
    pub keep_awake: Option<bool>,
    pub sleep_disabled: Option<bool>,
    pub sleep_auto: Option<bool>,
    pub sleep_reason: Option<String>,
    pub warn: Option<Vec<String>>,
}

impl Health {
    pub fn warns(&self) -> &[String] {
        self.warn.as_deref().unwrap_or(&[])
    }
    pub fn decode(d: &[u8]) -> Result<Health, String> {
        serde_json::from_slice(d).map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub day: String,
    pub jobs: i64,
    pub seconds: i64,
    pub failed: i64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Longest {
    pub label: Option<String>,
    pub seconds: Option<i64>,
    pub day: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatsW {
    pub name: String,
    pub jobs: i64,
    pub ok: i64,
    pub failed: i64,
    pub seconds: i64,
    pub longest: Option<Longest>,
    pub days: Vec<Day>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkerStats {
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub until: Option<i64>,
    pub workers: Vec<StatsW>,
}

pub type Stats = WorkerStats;
pub type W = StatsW;

impl WorkerStats {
    pub fn decode(d: &[u8]) -> Result<WorkerStats, String> {
        serde_json::from_slice(d).map_err(|e| e.to_string())
    }
}

/// Pure bar math from `Workers.swift`: shared scale for every row (B-5).
pub struct Bars;

impl Bars {
    pub fn hours(r: &StatsW, d: &str) -> f64 {
        r.days
            .iter()
            .find(|x| x.day == d)
            .map_or(0.0, |x| x.seconds as f64 / 3600.0)
    }

    pub fn top(days: &[String], rs: &[StatsW]) -> f64 {
        let mut max = 0.0f64;
        for r in rs {
            for d in days {
                max = max.max(Self::hours(r, d));
            }
        }
        max.max(1.0)
    }
}

/// The card state of B1; order = B1 sort order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HCardState {
    Locked,
    Lost,
    Failed,
    Problems,
    Healthy,
    None,
    Off,
}

/// v1.3.5 B-10 (DBD §19): items to look at = health warns + a failed app update; a pending one resolves by itself.
pub fn look_count(warns: usize, s: Option<&SyncW>) -> usize {
    warns + usize::from(s.is_some_and(|s| s.state == "failed"))
}

/// B-10: pending update text2, unreachable/failed fail, the rest warn. Returns an 0xRRGGBB token.
pub fn fix_tint(sym: &str, dark: bool) -> u32 {
    let t = tokens(dark);
    if sym == "clock.arrow.circlepath" {
        t.text2
    } else if sym == "network.slash" || sym == "exclamationmark.circle" {
        t.fail
    } else {
        t.warn
    }
}

/// U95: the caffeinate holds of worker.keepAwake: -s always (only holds on power), -i on battery while a job runs.
pub fn awake_holds(keep_awake: bool, ac: Option<bool>, jobs: Option<i64>) -> Vec<String> {
    if !keep_awake {
        return Vec::new();
    }
    if ac == Some(false) && jobs.unwrap_or(0) > 0 {
        vec!["-s".into(), "-i".into()]
    } else {
        vec!["-s".into()]
    }
}

/// B2: battery Macs sleep with the lid closed whatever keepAwake says; the text picks itself from keepAwake and battery.
pub fn awake_text(h: &Health, running: i64) -> (String, Option<String>) {
    if h.sleep_disabled == Some(true) {
        if h.sleep_auto != Some(true) {
            return (
                t("Stays awake, lid closed too"),
                Some(t("outside Sidekick")),
            );
        }
        let why = match h.sleep_reason.as_deref() {
            Some("on") => t("by Sidekick, plugged in"),
            Some("job") => t("by Sidekick, job on battery"),
            _ => t("by Sidekick"),
        };
        return (t("Stays awake, lid closed too"), Some(why));
    }
    if h.sleep_reason.as_deref() == Some("on-battery") {
        return (t("Sleeps as usual"), Some(t("on battery, no job")));
    }
    let Some(k) = h.keep_awake else {
        return ("–".into(), None);
    };
    if let Some(b) = &h.battery {
        if k && b.ac == Some(true) {
            return (t("Stays awake on power"), None);
        }
        if k && running > 0 {
            return (
                t("Awake while the job runs"),
                Some(t("may sleep if the lid closes")),
            );
        }
        if k {
            return (t("Sleeps when the lid closes"), Some(t("on battery")));
        }
        return (
            t("Sleeps when the lid closes"),
            Some(t("setting off or app closed")),
        );
    }
    if k {
        (t("Stays awake"), None)
    } else {
        (t("May sleep"), Some(t("sleeps when idle")))
    }
}

/// K32 U107: an unreachable worker whose last reading was on battery with no job may just be asleep.
pub fn lost_hint(h: Option<&Health>) -> String {
    let base = t("New jobs go to the other workers.");
    if h.and_then(|h| h.sleep_reason.as_deref()) == Some("on-battery") {
        format!(
            "{} {base}",
            t("Last seen on battery with no job, so it may be asleep.")
        )
    } else {
        base
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Awake {
    pub want: Option<i64>,
    pub sleep_disabled: Option<bool>,
    pub rule: Option<bool>,
    pub reason: Option<String>,
    pub ac: Option<bool>,
    pub jobs: Option<i64>,
}

/// S16 updates panel data (`Store.Updates` in Workers.swift): worker, rows, error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Updates {
    pub worker: String,
    pub items: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub checked_at: Option<i64>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub ok_at: Option<i64>,
    pub error: Option<String>,
    pub current: Option<String>,
    pub latest: Option<String>,
    pub available: Option<bool>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub published_at: Option<i64>,
    pub url: Option<String>,
    pub notes: Option<String>,
    pub blocked: Option<String>,
    pub dev_cli: Option<bool>,
}

impl UpdateInfo {
    pub fn decode(d: &[u8]) -> Result<UpdateInfo, String> {
        serde_json::from_slice(d).map_err(|e| e.to_string())
    }
    pub fn newer(&self) -> bool {
        self.available == Some(true)
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncW {
    pub name: String,
    pub app: Option<String>,
    pub state: String,
    pub reason: Option<String>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct SyncFile {
    #[serde(default)]
    pub workers: Vec<SyncW>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct SSHResult {
    pub alias: String,
    pub ok: bool,
    pub error: Option<String>,
    pub fix: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DoctorCheck {
    pub target: String,
    pub check: String,
    pub ok: bool,
    pub fix: Option<String>,
    pub warn: Option<bool>,
}

impl DoctorCheck {
    pub fn id(&self) -> String {
        format!("{}/{}", self.target, self.check)
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Doctor {
    pub checks: Vec<DoctorCheck>,
    pub ok: bool,
}

impl Doctor {
    pub fn decode(d: &[u8]) -> Result<Doctor, String> {
        serde_json::from_slice(d).map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ToolsW {
    pub name: String,
    pub state: String,
    pub missing: Option<BTreeMap<String, Vec<String>>>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ToolsReport {
    pub workers: Vec<ToolsW>,
}

impl ToolsReport {
    pub fn decode(d: &[u8]) -> Result<ToolsReport, String> {
        serde_json::from_slice(d).map_err(|e| e.to_string())
    }
}

/// S16 `health updates <w>`: one row per line with `Title:`, same fields/format as Workers.swift:
/// title, "needs restart" when `Action: restart`, and the size (KiB -> bytes) when present.
pub fn parse_updates(out: &str) -> Vec<String> {
    out.lines()
        .filter(|l| l.contains("Title:"))
        .map(|l| {
            let fields: Vec<&str> = l.split(',').map(str::trim).collect();
            let v = |k: &str| {
                fields
                    .iter()
                    .find(|f| f.starts_with(k))
                    .map(|f| f[k.len()..].trim())
            };
            let size = v("Size:")
                .map(|s| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>())
                .and_then(|s| s.parse::<i64>().ok())
                .and_then(|kb| fmt_bytes(Some(kb * 1024)));
            [
                v("* Title:").or_else(|| v("Title:")).map(str::to_string),
                l.contains("Action: restart").then(|| t("needs restart")),
                size,
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
        })
        .collect()
}

/// Update.swift demo branch: the four stages shown while installing in `-demo`.
pub fn demo_install_stages() -> Vec<String> {
    [
        "downloading Sidekick 1.3.3",
        "sha256 matches",
        "bundle checked",
        "waiting for 1 running or queued job(s) to finish",
    ]
    .iter()
    .map(|l| stage_text(l))
    .collect()
}

/// Design review B-3: the CLI's install stages in the user's words; unknown lines pass through.
pub fn stage_text(l: &str) -> String {
    if let Some(rest) = l.strip_prefix("downloading Sidekick ") {
        return tf("Downloading Sidekick %@…", &[&rest]);
    }
    if l == "sha256 matches" {
        return t("Download is intact.");
    }
    if l == "bundle checked" {
        return t("App checked.");
    }
    if let Some(rest) = l.strip_prefix("waiting for ") {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<i64>() {
            return tf(
                "Waiting for %lld jobs to finish. Installing starts by itself after that.",
                &[&n],
            );
        }
    }
    l.to_string()
}

/// `workerSub` second line, shared by D2/D3 (`App.swift:126`).
pub fn worker_sub(w: &crate::model::Worker, s: &crate::model::Status) -> String {
    use crate::model::{Up, hm, link_name, parse_ts};
    let since = w.since.as_deref().and_then(parse_ts).map(hm);
    match w.up() {
        Up::Off => since.map_or_else(|| t("Off"), |h| tf("Off since %@", &[&h])),
        Up::Down if w.locked() => t("Locked · waiting for password"),
        Up::Down => {
            let h = since.unwrap_or_else(|| "?".into());
            match w.link() {
                None => tf("Lost %@", &[&h]),
                Some(l) => tf("%@ · lost %@", &[&link_name(l), &h]),
            }
        }
        Up::Up => {
            use crate::model::Link;
            let l = link_name(w.link().unwrap_or(Link::Lan));
            if s.used_elsewhere(w) {
                return tf("%@ · in use by another process", &[&l]);
            }
            match w.latency_ms {
                Some(ms) => format!("{l} · {} ms", format_ms(ms)),
                None => l.to_string(),
            }
        }
    }
}

/// One decimal under 10 ms, in the app language's decimal mark (Swift: `.formatted`, D1: locale).
fn format_ms(ms: f64) -> String {
    let s = if ms < 10.0 {
        format!("{ms:.1}")
    } else {
        format!("{ms:.0}")
    };
    if crate::strings::lang() == "id" {
        s.replace('.', ",")
    } else {
        s
    }
}

/// One value of a HealthCard (Workers.swift `HCell.C`).
#[derive(Debug, Clone, PartialEq)]
pub struct HCell {
    pub k: String,
    pub v: String,
    pub warn: bool,
    pub sub: Option<String>,
}

fn cell(k: impl Into<String>, v: impl Into<String>, warn: bool, sub: Option<String>) -> HCell {
    HCell {
        k: k.into(),
        v: v.into(),
        warn,
        sub,
    }
}

/// One decimal in the app language's decimal mark (Swift `.formatted(.number.precision(.fractionLength(1)))`).
fn dec1(v: f64) -> String {
    let s = format!("{v:.1}");
    if crate::strings::lang() == "id" {
        s.replace('.', ",")
    } else {
        s
    }
}

/// The 10 cells of BSD 9.4 in the mockup order; a cell over its limit is warn (C-1).
/// `day_time` formats the last restart ("Sat 5 Dec 09:00").
pub fn health_cells(
    h: &Health,
    st: HCardState,
    running: i64,
    app: &str,
    clean_gb: i64,
    day_time: &dyn Fn(i64) -> String,
) -> Vec<HCell> {
    let wn = |k: &str| h.warns().iter().any(|w| w == k);
    let na = "–";
    let heat = match &h.thermal {
        Some(th) if th.level.is_some() => {
            let l = th.level.as_deref().unwrap_or("");
            let word = if wn("thermal") {
                t("Slowed down")
            } else if th.source.as_deref() == Some("script") && l != "Nominal" {
                l.to_string()
            } else {
                t("Normal")
            };
            th.cpu_w
                .map_or(word.clone(), |w| format!("{word} · {} W", dec1(w)))
        }
        _ => na.into(),
    };
    let batt = match &h.battery {
        Some(b) => b.pct.map_or(na.to_string(), |p| {
            format!(
                "{p}% · {}",
                if b.ac == Some(true) {
                    t("plugged in")
                } else {
                    t("on battery")
                }
            )
        }),
        None if h.state == "ok" => t("No battery"),
        None => na.into(),
    };
    let locked = st == HCardState::Locked;
    let app_v = h.app.as_deref().map_or_else(
        || t("Not installed"),
        |a| {
            if a == app {
                tf("%@ · same as host", &[&a])
            } else {
                tf("%@ · host %@", &[&a, &app])
            }
        },
    );
    let on_off =
        |b: Option<bool>| b.map_or(na.to_string(), |b| t(if b { "On" } else { "setting.off" }));
    let (awake, awake_sub) = awake_text(h, running);
    vec![
        cell(
            t("Heat"),
            heat,
            wn("thermal"),
            Some(
                if h.thermal.as_ref().and_then(|t| t.source.as_deref()) == Some("script") {
                    t("source: temperature reader")
                } else {
                    t("source: macOS signal")
                },
            ),
        ),
        cell(t("Battery"), batt, wn("battery"), None),
        cell(
            t("Disk free"),
            gb(h.disk_free_bytes),
            wn("disk"),
            wn("disk").then(|| tf("limit %lld GB", &[&clean_gb])),
        ),
        // C-5: without `cores` the sub line goes
        cell(
            t("Load"),
            h.load.map_or(na.to_string(), dec1),
            false,
            h.cores.map(|c| tf("%lld cores", &[&c])),
        ),
        cell(
            t("Last restart"),
            if locked {
                na.to_string()
            } else {
                h.boot_at.map_or(na.to_string(), day_time)
            },
            wn("rebooted"),
            locked.then(|| t("read after the password")),
        ),
        cell(
            "macOS",
            h.macos.clone().unwrap_or_else(|| na.into()),
            false,
            None,
        ),
        cell(
            t("Sidekick app"),
            app_v,
            wn("app") || h.app.as_deref().is_some_and(|a| a != app),
            None,
        ),
        cell(
            t("Automatic updates"),
            on_off(h.auto_update),
            wn("autoUpdate"),
            None,
        ),
        cell("FileVault", on_off(h.file_vault), false, None),
        cell(t("Awake"), awake, false, awake_sub),
    ]
}

/// One FixLine of a HealthCard: symbol, sentence, hint (Workers.swift `fixes` + `syncLine`).
pub type Fix = (&'static str, String, String);

/// Fix rows: the B1/C-2 line for locked/lost/failed, one per warn[] item, then the app sync line.
pub fn card_fixes(
    st: HCardState,
    name: &str,
    since: Option<i64>,
    h: Option<&Health>,
    sync: Option<&SyncW>,
    app: &str,
    clean_gb: i64,
) -> Vec<Fix> {
    let at = |v: Option<i64>| v.map_or_else(|| "?".to_string(), crate::model::hm);
    let mut out: Vec<Fix> = match (st, h) {
        (HCardState::Locked, _) => vec![(
            "lock",
            tf("Waiting at the password screen since %@", &[&at(since)]),
            tf(
                "Type the password on the %@. Until then new jobs go to other workers.",
                &[&name],
            ),
        )],
        (HCardState::Lost, _) => vec![(
            "network.slash",
            tf("Not reachable since %@", &[&at(since)]),
            lost_hint(h),
        )],
        (HCardState::Failed, _) => vec![(
            "exclamationmark.circle",
            t("Health check failed"),
            t("Tried again within 5 min."),
        )],
        (HCardState::Problems, Some(h)) => h
            .warns()
            .iter()
            .map(|k| warn_line(k, h, name, app, clean_gb))
            .collect(),
        _ => Vec::new(),
    };
    if let Some(s) = sync {
        let since = at(s.since);
        match (s.state.as_str(), s.reason.as_deref()) {
            ("pending", Some("busy")) => out.push((
                "clock.arrow.circlepath",
                tf(
                    "App update to %@ waiting since %@: worker busy",
                    &[&app, &since],
                ),
                t("Copied by itself once the worker has no job."),
            )),
            ("pending", _) => out.push((
                "clock.arrow.circlepath",
                tf(
                    "App update to %@ waiting since %@: worker off or locked",
                    &[&app, &since],
                ),
                t("Copied by itself when it is back."),
            )),
            ("failed", _) => out.push((
                "exclamationmark.circle",
                tf("Automatic app update to %@ failed", &[&app]),
                t("Tried again on the next round, or use Update app."),
            )),
            _ => {}
        }
    }
    out
}

fn warn_line(k: &str, h: &Health, n: &str, app: &str, clean_gb: i64) -> Fix {
    match k {
        "thermal" => (
            "thermometer.medium",
            t("Heat: macOS is slowing the CPU"),
            if h.thermal.as_ref().and_then(|t| t.source.as_deref()) == Some("script") {
                t(
                    "Read from the temperature reader. Give it room to cool or move heavy jobs elsewhere.",
                )
            } else {
                tf(
                    "Read from the macOS slowdown signal, not a temperature reader. Turn the reader on in Sidekick on %@.",
                    &[&n],
                )
            },
        ),
        "disk" => (
            "internaldrive",
            tf(
                "Disk: %@ free, limit %lld GB",
                &[&gb(h.disk_free_bytes), &clean_gb],
            ),
            t("Clean runs by itself once the worker has no job."),
        ),
        "autoUpdate" => (
            "arrow.triangle.2.circlepath",
            t("Automatic macOS updates are on"),
            tf(
                "macOS can restart by itself and stop at the FileVault password. Turn it off in System Settings on %@.",
                &[&n],
            ),
        ),
        "battery" => (
            "battery.25",
            tf(
                "Battery: %lld%%, not plugged in",
                &[&h.battery.as_ref().and_then(|b| b.pct).unwrap_or(0)],
            ),
            tf("Plug in %@ or new jobs may stop when it sleeps.", &[&n]),
        ),
        "rebooted" => (
            "restart",
            tf(
                "Restarted at %@, connected again",
                &[&h.boot_at.map_or_else(|| "?".to_string(), crate::model::hm)],
            ),
            t("Check History for cut-off jobs."),
        ),
        "sleepDisabled" if h.sleep_auto == Some(true) => (
            "moon.zzz",
            t("Sleep turned off by Sidekick while it is a worker"),
            tf(
                "Back on when you switch %@ off, when Sidekick quits there, or below 20%% battery.",
                &[&n],
            ),
        ),
        "sleepDisabled" => (
            "moon.zzz",
            t("A macOS setting keeps this Mac awake (SleepDisabled 1)"),
            tf("Turn it off on %@: sudo pmset -a disablesleep 0", &[&n]),
        ),
        "clean" => (
            "trash.slash",
            t("The automatic cleanup failed"),
            tf("See why in Terminal: sidekick clean check %@", &[&n]),
        ),
        "app" => (
            "arrow.down.app",
            tf(
                "Sidekick app %@, host has %@",
                &[&h.app.as_deref().unwrap_or("?"), &app],
            ),
            t("Update the app once the worker has no job."),
        ),
        k => ("exclamationmark.triangle", k.to_string(), String::new()),
    }
}

/// Why the card's actions are off (Workers.swift `actions.why`); None = they work.
pub fn actions_why(st: HCardState, busy: i64) -> Option<String> {
    match st {
        HCardState::Locked => Some(t("Unavailable: the worker is locked.")),
        HCardState::Off => Some(t("Unavailable: the worker is off.")),
        HCardState::Lost => Some(t("Unavailable: the worker is lost.")),
        HCardState::None => Some(t("Unavailable: no health data yet.")),
        _ if busy == 1 => Some(t("Works while the worker has no job. Now 1 job running.")),
        _ if busy > 1 => Some(tf(
            "Works while the worker has no job. Now %lld jobs running.",
            &[&busy],
        )),
        _ => None,
    }
}

/// S17: the last 8 local days up to `end`, oldest first, as `yyyy-MM-dd` (mockup 25 … 2).
pub fn day_list(end: i64) -> Vec<String> {
    (0..8)
        .rev()
        .map(|i| {
            let (y, m, d) = crate::model::local_ymd(end - i * 86400);
            format!("{y:04}-{:02}-{d:02}", m + 1)
        })
        .collect()
}

/// `appVersion`: the host's app version, `Demo.v13` uses 1.3.0.
pub fn app_version() -> String {
    const PLIST: &str = include_str!("../Resources/Info.plist");
    PLIST
        .split("<key>CFBundleShortVersionString</key><string>")
        .nth(1)
        .and_then(|s| s.split("</string>").next())
        .map(str::to_string)
        .unwrap_or_else(|| "?".into())
}

/// The version in `sidekick version` output ("sidekick 1.4.5").
pub fn cli_version(out: &[u8]) -> Option<String> {
    let v = std::str::from_utf8(out)
        .ok()?
        .trim()
        .strip_prefix("sidekick ")?;
    (!v.trim().is_empty()).then(|| v.trim().to_string())
}

/// Helper used by the Store's lookAt: "gb(d)".
pub fn gb(b: Option<i64>) -> String {
    fmt_bytes(b).unwrap_or_else(|| "–".into())
}

/// Workers.swift `suhuPath`: `SIDEKICK_SUHU` or the installed reader path.
pub fn suhu_path() -> std::path::PathBuf {
    std::env::var_os("SIDEKICK_SUHU")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "/usr/local/sbin/sidekick-suhu".into())
}

/// Swift `FileManager.isExecutableFile(atPath:)`: a regular file with an execute bit.
pub fn is_executable_file(p: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Workers.swift `rootOnly`: refuse paths that are not root's or are group/other-writable.
pub const ROOT_ONLY: &str = r#"ro() { for p in "$@"; do [ -e "$p" ] || continue; s=$(stat -L -f '%u %Lp' "$p"); m=${s#* }; if [ "${s%% *}" != 0 ] || [ $((0$m & 022)) != 0 ]; then echo "$p is writable by an account other than root; nothing installed" >&2; exit 5; fi; done; }"#;

/// Workers.swift `suhuRule`: the one sudoers line for the temperature reader (no arguments allowed).
pub fn suhu_rule(user: &str) -> String {
    format!("{user} ALL=(root) NOPASSWD: /usr/local/sbin/sidekick-suhu \"\"")
}

/// Workers.swift `suhuInstaller`: runs once as root through the admin dialog.
pub fn suhu_installer(user: &str) -> String {
    format!(
        "set -eu\n\
         t=$(mktemp -d)\n\
         printf '%s\\n' '#!/bin/sh' 'exec /usr/bin/powermetrics -n 1 -i 1000 --samplers thermal,cpu_power' > \"$t/suhu\"\n\
         printf '%s\\n' '{rule}' > \"$t/sudoers\"\n\
         /usr/sbin/visudo -cf \"$t/sudoers\" >/dev/null\n\
         {root}\n\
         ro /usr/local /usr/local/sbin /usr/local/sbin/sidekick-suhu /etc/sudoers.d\n\
         mkdir -p /usr/local/sbin\n\
         install -o root -g wheel -m 755 \"$t/suhu\" /usr/local/sbin/sidekick-suhu\n\
         install -o root -g wheel -m 440 \"$t/sudoers\" /etc/sudoers.d/sidekick-suhu\n\
         rm -rf \"$t\"",
        rule = suhu_rule(user),
        root = ROOT_ONLY
    )
}

/// Workers.swift `awakeTail`: the exact suffix of the one sudoers line Sidekick installs.
pub const AWAKE_TAIL: &str =
    " ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1";

/// Workers.swift `awakeCheck`: root's own check of the line (#digits + exact tail), exit 3 = refused.
pub fn awake_check() -> String {
    format!(
        "u=${{l%% *}}; u=${{u#\\#}}; case $u in ''|*[!0-9]*) exit 3 ;; esac; [ \"$l\" = \"#$u{AWAKE_TAIL}\" ] || exit 3"
    )
}

/// Workers.swift `awakeInstaller`: installs /etc/sudoers.d/sidekick-awake and verifies `sudo -n`.
pub fn awake_installer(line: &str) -> String {
    format!(
        "set -eu\n\
         l='{line}'\n\
         {check}\n\
         {root}\n\
         ro /var/root /etc/sudoers.d\n\
         t=$(mktemp -d /var/root/sidekick-awake.XXXXXX)\n\
         printf '%s\\n' \"$l\" > \"$t/rule\"\n\
         /usr/sbin/visudo -cf \"$t/rule\" >/dev/null\n\
         install -o root -g wheel -m 440 \"$t/rule\" /etc/sudoers.d/sidekick-awake\n\
         rm -rf \"$t\"\n\
         v=$(pmset -g | awk '$1 == \"SleepDisabled\" {{print $2; exit}}'); [ \"$v\" = 1 ] || v=0\n\
         sudo -u \"#$u\" sudo -n /usr/bin/pmset -a disablesleep \"$v\" || {{ rm -f /etc/sudoers.d/sidekick-awake; exit 4; }}",
        line = line,
        check = awake_check(),
        root = ROOT_ONLY
    )
}

/// Swift's regex `^#[0-9]+` + escaped awakeTail + `$`: no free text reaches sudoers.
pub fn valid_awake_line(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('#') else {
        return false;
    };
    let n = rest.chars().take_while(|c| c.is_ascii_digit()).count();
    n > 0 && &rest[n..] == AWAKE_TAIL
}

/// Swift's `^[A-Za-z_][A-Za-z0-9_.-]*$` check before a name goes into a sudo rule.
pub fn valid_user(user: &str) -> bool {
    let mut it = user.chars();
    match it.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    it.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// `NSUserName()`: the current account name from the password database, `$USER` as fallback.
pub fn user_name() -> String {
    // SAFETY: getpwuid_r fills a caller-owned buffer; pw_name is copied before the buffer drops.
    unsafe {
        let mut buf = vec![0u8; 4096];
        let mut pw: libc::passwd = std::mem::zeroed();
        let mut res: *mut libc::passwd = std::ptr::null_mut();
        let rc = libc::getpwuid_r(
            libc::getuid(),
            &mut pw,
            buf.as_mut_ptr().cast(),
            buf.len(),
            &mut res,
        );
        if rc == 0 && !res.is_null() && !pw.pw_name.is_null() {
            return std::ffi::CStr::from_ptr(pw.pw_name)
                .to_string_lossy()
                .into_owned();
        }
    }
    std::env::var("USER").unwrap_or_default()
}

/// Runs the admin script; returns (exit code, stderr). Injectable so tests never open the dialog.
pub type AdminRunner = fn(&str) -> Result<(i32, String), String>;

/// `/usr/bin/osascript -e do shell script "…" with administrator privileges` (stdout null, stderr pipe).
pub fn run_admin_osascript(script: &str) -> Result<(i32, String), String> {
    use std::process::{Command, Stdio};
    let child = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(script)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    Ok((
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

/// Swift's result rule: rc 0 = done, stderr with "-128" = Cancel, anything else = the message.
pub fn admin_result(r: Result<(i32, String), String>) -> Option<String> {
    match r {
        Err(e) => Some(e),
        Ok((0, _)) => None,
        Ok((_, err)) if err.contains("-128") => None,
        Ok((_, err)) => Some(err.trim().to_string()),
    }
}

/// Escapes the shell string for AppleScript `do shell script "…"` (Swift's two replacements).
pub fn osascript_script(sh: &str) -> String {
    let escaped = sh.replace('\\', "\\\\").replace('"', "\\\"");
    format!("do shell script \"{escaped}\" with administrator privileges")
}

/// Validation + osascript script for `installSuhu`; Err = the message shown to the user.
pub fn suhu_request(user: &str) -> Result<String, String> {
    if !valid_user(user) {
        return Err(t("This account name cannot go in a sudo rule."));
    }
    Ok(osascript_script(&suhu_installer(user)))
}

/// Validation + osascript script for `installAwake` (line from `awake rule`).
pub fn awake_request(line: &str) -> Result<String, String> {
    if !valid_awake_line(line) {
        return Err(t("Sidekick could not read the sudo rule for this account."));
    }
    Ok(osascript_script(&awake_installer(line)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;

    fn hh(extra: &str) -> Health {
        let j = format!(
            r#"{{"name":"m","state":"ok","battery":{{"pct":80,"ac":false}},"keepAwake":true,{extra}}}"#
        );
        Health::decode(j.as_bytes()).unwrap()
    }

    #[test]
    fn awake_holds_text_lost_hint_follow_t75() {
        assert_eq!(awake_holds(true, Some(true), Some(1)), ["-s"]);
        assert_eq!(awake_holds(true, Some(false), Some(1)), ["-s", "-i"]);
        assert_eq!(awake_holds(true, Some(false), Some(0)), ["-s"]);
        assert!(awake_holds(false, Some(false), Some(2)).is_empty());

        let aw = serde_json::from_str::<Awake>(r#"{"want":1,"reason":"job","ac":false,"jobs":2}"#)
            .unwrap();
        assert_eq!(aw.ac, Some(false));
        assert_eq!(aw.jobs, Some(2));

        assert_eq!(
            awake_text(
                &hh(r#""sleepDisabled":true,"sleepAuto":true,"sleepReason":"on""#),
                0
            ),
            (
                t("Stays awake, lid closed too"),
                Some(t("by Sidekick, plugged in"))
            )
        );
        assert_eq!(
            awake_text(
                &hh(r#""sleepDisabled":true,"sleepAuto":true,"sleepReason":"job""#),
                1
            )
            .1,
            Some(t("by Sidekick, job on battery"))
        );
        assert_eq!(
            awake_text(
                &hh(r#""sleepDisabled":false,"sleepReason":"on-battery""#),
                0
            ),
            (t("Sleeps as usual"), Some(t("on battery, no job")))
        );
        assert_eq!(
            awake_text(&hh(r#""sleepDisabled":false"#), 1),
            (
                t("Awake while the job runs"),
                Some(t("may sleep if the lid closes"))
            )
        );
        assert_eq!(
            awake_text(&hh(r#""sleepDisabled":false"#), 0),
            (t("Sleeps when the lid closes"), Some(t("on battery")))
        );
        assert_eq!(
            lost_hint(Some(&hh(r#""sleepReason":"on-battery""#))),
            format!(
                "{} {}",
                t("Last seen on battery with no job, so it may be asleep."),
                t("New jobs go to the other workers.")
            )
        );
        assert_eq!(
            lost_hint(Some(&hh(r#""sleepReason":"on""#))),
            t("New jobs go to the other workers.")
        );
        assert_eq!(lost_hint(None), t("New jobs go to the other workers."));
    }

    #[test]
    fn health_stats_look_count_and_fix_tint() {
        let hd = Demo::health();
        assert_eq!(
            hd["studio"].warns(),
            ["thermal", "disk", "autoUpdate", "app"]
        );
        assert_eq!(hd["macbook"].cores, Some(10));
        assert_eq!(hd["air"].state, "locked");
        assert_eq!(
            Demo::stats()
                .unwrap()
                .workers
                .iter()
                .map(|w| w.seconds)
                .collect::<Vec<_>>(),
            [36000, 81600, 11160]
        );
        let sw = Demo::stats().unwrap().workers.clone();
        let mut dd: Vec<String> = sw
            .iter()
            .flat_map(|w| w.days.iter().map(|d| d.day.clone()))
            .collect();
        dd.sort();
        dd.dedup();
        let peak = sw
            .iter()
            .flat_map(|w| w.days.iter())
            .map(|d| d.seconds as f64 / 3600.0)
            .fold(0.0f64, f64::max);
        assert_eq!(Bars::top(&dd, &sw), peak.max(1.0));
        assert_eq!(Bars::top(&dd, &[]), 1.0);

        let pending = SyncW {
            name: "s".into(),
            app: None,
            state: "pending".into(),
            reason: Some("busy".into()),
            since: None,
        };
        let failed = SyncW {
            state: "failed".into(),
            ..pending.clone()
        };
        assert_eq!(look_count(4, Some(&pending)), 4);
        assert_eq!(look_count(4, Some(&failed)), 5);
        assert_eq!(look_count(0, None), 0);
        assert_eq!(
            fix_tint("clock.arrow.circlepath", false),
            tokens(false).text2
        );
        assert_eq!(fix_tint("network.slash", false), tokens(false).fail);
        assert_eq!(fix_tint("internaldrive", false), tokens(false).warn);
        let mut states = vec![
            HCardState::Healthy,
            HCardState::Locked,
            HCardState::Off,
            HCardState::Problems,
        ];
        states.sort();
        assert_eq!(
            states,
            [
                HCardState::Locked,
                HCardState::Problems,
                HCardState::Healthy,
                HCardState::Off
            ]
        );
    }

    #[test]
    fn health_cells_fixes_and_why_follow_workers_swift() {
        let hd = Demo::health();
        let dt = |_: i64| "DAY".to_string();
        let s = &hd["studio"];
        let c = health_cells(s, HCardState::Problems, 0, "1.3.0", 20, &dt);
        assert_eq!(c.len(), 10);
        let by = |k: &str| c.iter().find(|x| x.k == k).unwrap().clone();
        assert!(by("Heat").warn && by("Heat").v == "Slowed down");
        assert_eq!(by("Heat").sub.as_deref(), Some("source: macOS signal"));
        assert_eq!(by("Battery").v, "No battery");
        assert_eq!(by("Disk free").sub.as_deref(), Some("limit 20 GB"));
        assert_eq!(by("Load").v, "14.8");
        assert_eq!(by("Load").sub.as_deref(), Some("20 cores"));
        assert!(by("Sidekick app").warn);
        assert_eq!(by("Sidekick app").v, "1.2.0 · host 1.3.0");
        assert!(by("Automatic updates").warn);
        let m = health_cells(&hd["macbook"], HCardState::Healthy, 0, "1.3.0", 20, &dt);
        assert_eq!(m[0].v, "Normal · 6.1 W");
        assert_eq!(m[1].v, "84% · plugged in");
        assert_eq!(m[4].v, "DAY");
        assert_eq!(m[6].v, "1.3.0 · same as host");
        assert!(m.iter().all(|x| !x.warn));
        let a = health_cells(&hd["air"], HCardState::Locked, 0, "1.3.0", 20, &dt);
        assert_eq!(
            (a[4].v.as_str(), a[4].sub.as_deref()),
            ("–", Some("read after the password"))
        );

        let fx = card_fixes(
            HCardState::Problems,
            "Studio",
            None,
            Some(s),
            None,
            "1.3.0",
            20,
        );
        let syms: Vec<&str> = fx.iter().map(|f| f.0).collect();
        assert_eq!(
            syms,
            [
                "thermometer.medium",
                "internaldrive",
                "arrow.triangle.2.circlepath",
                "arrow.down.app"
            ]
        );
        let sync = SyncW {
            name: "studio".into(),
            app: None,
            state: "pending".into(),
            reason: Some("busy".into()),
            since: None,
        };
        let fx = card_fixes(
            HCardState::Healthy,
            "Studio",
            None,
            Some(s),
            Some(&sync),
            "1.3.0",
            20,
        );
        assert_eq!(fx.len(), 1);
        assert_eq!(fx[0].1, "App update to 1.3.0 waiting since ?: worker busy");
        assert_eq!(
            card_fixes(HCardState::Lost, "Air", None, None, None, "1.3.0", 20)[0].0,
            "network.slash"
        );
        assert_eq!(actions_why(HCardState::Healthy, 0), None);
        assert_eq!(
            actions_why(HCardState::Healthy, 2).as_deref(),
            Some("Works while the worker has no job. Now 2 jobs running.")
        );
        assert!(actions_why(HCardState::Off, 0).is_some());

        let days = day_list(crate::model::parse_ts("2026-12-02T14:00:00+08:00").unwrap());
        assert_eq!(days.len(), 8);
        assert!(days.windows(2).all(|p| p[0] < p[1]));
        assert_eq!(days.last().map(|d| d.len()), Some(10));
    }

    #[test]
    fn update_decode_newer_and_stage_text() {
        let raw = r#"{"checkedAt":"2026-12-04T09:00:00+08:00","okAt":null,"error":null,"current":"1.3.2","cli":"1.3.2","latest":"1.3.3","available":true,"publishedAt":"2026-12-05T02:00:00Z","url":"https://x","notes":"a","digest":null,"blocked":null,"devCli":true}"#;
        let ui = UpdateInfo::decode(raw.as_bytes()).unwrap();
        assert!(ui.newer());
        assert_eq!(ui.dev_cli, Some(true));
        assert_eq!(ui.latest.as_deref(), Some("1.3.3"));
        assert!(ui.published_at.is_some());
        assert!(Demo::update("available", false).unwrap().newer());
        assert!(!Demo::update("latest", false).unwrap().newer());
        assert_eq!(
            Demo::update("failed", false).unwrap().error.as_deref(),
            Some("timeout")
        );

        assert_eq!(
            stage_text("downloading Sidekick 1.3.3"),
            "Downloading Sidekick 1.3.3…"
        );
        assert_eq!(
            stage_text(
                "waiting for 2 running or queued job(s) to finish (sidekick update --force skips this)"
            ),
            "Waiting for 2 jobs to finish. Installing starts by itself after that."
        );
        assert!(!stage_text("waiting for 1 running or queued job(s) to finish (sidekick update --force skips this)").contains("--force"));
        assert_eq!(stage_text("sha256 matches"), "Download is intact.");
        assert_eq!(stage_text("bundle checked"), "App checked.");
        assert_eq!(stage_text("x y"), "x y");
        assert_eq!(app_version(), env!("CARGO_PKG_VERSION"));
        assert_eq!(cli_version(b"sidekick 1.4.5\n").as_deref(), Some("1.4.5"));
        assert_eq!(cli_version(b"sidekick \n"), None);
        assert_eq!(cli_version(b"usage: sidekick ..."), None);
        assert_eq!(cli_version(&[0xff, 0xfe]), None);
    }

    #[test]
    fn parse_updates_matches_swift_format() {
        let out = "Software Update Tool\n\
                   Finding available software\n\
                   * Label: macOS Tahoe 27.2.2-27.2.2\n\
                   \tTitle: macOS Tahoe 27.2.2, Version: 27.2.2, Size: 1953125KiB, Recommended: YES, Action: restart,\n\
                   * Label: Safari27.2-27.2\n\
                   \tTitle: Safari, Version: 27.2, Size: 180000KiB, Recommended: YES,\n\
                   * Label: Xcode\n\
                   \tTitle: Xcode, Version: 27.2, Size: 2500000KiB,\n\
                   * Title: Foo, Version: 1\n";
        assert_eq!(
            parse_updates(out),
            [
                "macOS Tahoe 27.2.2 · needs restart · 2 GB",
                "Safari · 184 MB",
                "Xcode · 2.6 GB",
                "Foo",
            ]
        );
        assert!(parse_updates("").is_empty());
        assert!(parse_updates("No updates\n").is_empty());
        assert_eq!(
            parse_updates("\tTitle: Only, Action: restart"),
            ["Only · needs restart"]
        );
        assert_eq!(parse_updates("\tTitle: NoSize, Size: KiB"), ["NoSize"]);
    }

    #[test]
    fn installer_strings_and_validators_match_swift() {
        assert_eq!(
            ROOT_ONLY,
            r#"ro() { for p in "$@"; do [ -e "$p" ] || continue; s=$(stat -L -f '%u %Lp' "$p"); m=${s#* }; if [ "${s%% *}" != 0 ] || [ $((0$m & 022)) != 0 ]; then echo "$p is writable by an account other than root; nothing installed" >&2; exit 5; fi; done; }"#
        );
        assert_eq!(
            suhu_rule("budi"),
            "budi ALL=(root) NOPASSWD: /usr/local/sbin/sidekick-suhu \"\""
        );
        let sh = suhu_installer("budi");
        assert!(sh.starts_with("set -eu\nt=$(mktemp -d)\nprintf '%s\\n' '#!/bin/sh'"));
        assert!(sh.contains("printf '%s\\n' 'budi ALL=(root) NOPASSWD: /usr/local/sbin/sidekick-suhu \"\"' > \"$t/sudoers\""));
        assert!(sh.contains(&format!(
            "/usr/sbin/visudo -cf \"$t/sudoers\" >/dev/null\n{ROOT_ONLY}\nro /usr/local"
        )));
        assert!(sh.ends_with("install -o root -g wheel -m 440 \"$t/sudoers\" /etc/sudoers.d/sidekick-suhu\nrm -rf \"$t\""));
        assert!(!sh.ends_with('\n'));

        assert_eq!(
            AWAKE_TAIL,
            " ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1"
        );
        assert_eq!(
            awake_check(),
            "u=${l%% *}; u=${u#\\#}; case $u in ''|*[!0-9]*) exit 3 ;; esac; [ \"$l\" = \"#$u ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1\" ] || exit 3"
        );
        let line = format!("#501{AWAKE_TAIL}");
        let aw = awake_installer(&line);
        assert!(aw.starts_with(&format!("set -eu\nl='{line}'\n{}", awake_check())));
        assert!(aw.contains("ro /var/root /etc/sudoers.d"));
        assert!(aw.ends_with("sudo -u \"#$u\" sudo -n /usr/bin/pmset -a disablesleep \"$v\" || { rm -f /etc/sudoers.d/sidekick-awake; exit 4; }"));

        assert!(valid_awake_line(&line));
        assert!(valid_awake_line(&format!("#0{AWAKE_TAIL}")));
        assert!(!valid_awake_line(&format!("{line} ")));
        assert!(!valid_awake_line(&format!("#{AWAKE_TAIL}")));
        assert!(!valid_awake_line(&format!("#1x{AWAKE_TAIL}")));
        assert!(!valid_awake_line(""));
        assert!(!valid_awake_line("budi ALL=(root) NOPASSWD: anything"));

        for ok in ["air_buddy", "_a", "A.b-c_9"] {
            assert!(valid_user(ok), "{ok}");
        }
        for bad in ["", "1budi", "-budi", "bu di", "bu$di", "büdi"] {
            assert!(!valid_user(bad), "{bad}");
        }

        // Escaping for AppleScript: backslash first, then quotes.
        assert_eq!(
            osascript_script("a \"b\" \\ c"),
            "do shell script \"a \\\"b\\\" \\\\ c\" with administrator privileges"
        );
        assert_eq!(
            suhu_request("bad name"),
            Err(t("This account name cannot go in a sudo rule."))
        );
        assert_eq!(
            suhu_request("budi").unwrap(),
            osascript_script(&suhu_installer("budi"))
        );
        assert_eq!(
            awake_request("nope"),
            Err(t("Sidekick could not read the sudo rule for this account."))
        );
        assert_eq!(
            awake_request(&line).unwrap(),
            osascript_script(&awake_installer(&line))
        );
    }

    #[test]
    fn executable_check_and_admin_result() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("sk-suhu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("suhu");
        assert!(!is_executable_file(&f));
        std::fs::write(&f, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!is_executable_file(&f));
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(is_executable_file(&f));
        assert!(!is_executable_file(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(admin_result(Ok((0, "warn".into()))), None);
        assert_eq!(
            admin_result(Ok((1, "osascript: User canceled. (-128)\n".into()))),
            None
        );
        assert_eq!(admin_result(Ok((1, "boom \n".into()))), Some("boom".into()));
        assert_eq!(
            admin_result(Err("spawn failed".into())),
            Some("spawn failed".into())
        );
        assert_eq!(user_name(), user_name());
        assert!(!user_name().is_empty());
    }
}
