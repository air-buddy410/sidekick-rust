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

/// Helper used by the Store's lookAt: "gb(d)".
pub fn gb(b: Option<i64>) -> String {
    fmt_bytes(b).unwrap_or_else(|| "–".into())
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
        assert_eq!(app_version(), "1.4.5");
    }
}
