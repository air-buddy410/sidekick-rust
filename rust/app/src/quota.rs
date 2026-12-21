//! Quota (BSD §9.2): `quota --json`, `state/quota.json`, `board.json.quota`. Read only.
use crate::model::{day_month, fmt_wait, hm, local_ymd, serde_ts};
use crate::strings::{t, tf};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub name: String,
    pub used_pct: f64,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub reset_at: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Credits {
    pub balance: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub name: String,
    pub state: String,
    pub plan: Option<String>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub checked_at: Option<i64>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub ok_at: Option<i64>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub retry_at: Option<i64>,
    pub error: Option<String>,
    pub limited: Option<bool>,
    pub windows: Option<Vec<Window>>,
    pub credits: Option<Credits>,
}

impl Source {
    pub fn wins(&self) -> &[Window] {
        self.windows.as_deref().unwrap_or(&[])
    }

    /// D-22: left = 100 - used; out = provider says limited or one window at 100.
    pub fn state(&self, low: i64, stale: bool, reading: bool) -> QState {
        if reading {
            return QState::Reading;
        }
        match self.state.as_str() {
            "login" => return QState::Login,
            "permit" => return QState::Permit,
            "error" => return QState::Error,
            _ => {}
        }
        if stale {
            return QState::Stale;
        }
        if self.limited == Some(true) || self.wins().iter().any(|w| w.used_pct >= 100.0) {
            return QState::Out;
        }
        if low > 0 && self.wins().iter().any(|w| 100.0 - w.used_pct < low as f64) {
            return QState::Low;
        }
        QState::Ok
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Machine {
    pub name: String,
    pub state: String,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub ts: Option<i64>,
    pub sources: Vec<Source>,
}

impl Machine {
    /// C-4: fold only when sources, window names, resets AND every percentage match the host exactly.
    pub fn same_as(&self, h: Option<&Machine>) -> bool {
        let Some(h) = h else { return false };
        if self.name == "host"
            || self.name == h.name
            || self.sources.is_empty()
            || !self.sources.iter().all(|s| s.state == "ok")
            || !h.sources.iter().all(|s| s.state == "ok")
        {
            return false;
        }
        self.sources.iter().all(|s| {
            !s.wins().is_empty()
                && h.sources
                    .iter()
                    .find(|x| x.name == s.name)
                    .is_some_and(|x| x.wins() == s.wins())
        })
    }
}

/// D-25/C-4: fold a machine into the host's line only when a different host row with numbers was
/// already drawn above it (a worker's local machine is never folded into itself).
pub fn folds_into_host(m: &Machine, h: Option<&Machine>, host_before: bool) -> bool {
    host_before && h.is_some_and(|h| !h.sources.is_empty() && m.same_as(Some(h)))
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Quota {
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub ts: Option<i64>,
    pub minutes: Option<i64>,
    #[serde(rename = "lowPct")]
    pub low_pct: Option<i64>,
    pub machines: Vec<Machine>,
}

impl Quota {
    pub fn decode(d: &[u8]) -> Result<Quota, String> {
        serde_json::from_slice(d).map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QState {
    Ok,
    Low,
    Out,
    Login,
    Permit,
    Error,
    Stale,
    Reading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    Ok,
    Caution,
    Fail,
}

/// K30 (TRD U91): colour band from what is left, as shown (rounded): >70 ok, 30-70 caution, <30 fail.
pub fn band(left: f64) -> Band {
    let n = left.round();
    let n = if n < 0.0 { 0 } else { n as i64 };
    if n > 70 {
        Band::Ok
    } else if n >= 30 {
        Band::Caution
    } else {
        Band::Fail
    }
}

pub fn source_title(n: &str) -> String {
    match n {
        "codex" => "Codex".into(),
        "claude" => "Claude".into(),
        "openrouter" => "OpenRouter".into(),
        "antigravity" => "Antigravity".into(),
        _ => n.to_string(),
    }
}

/// R120 (AFD §23): the colour bands of R106, then the icon threshold quota.lowPct; 0 = no icon.
pub fn quota_head(low: i64) -> String {
    let base = t("Left of each window: green above 70%, yellow 30 to 70%, red below 30%.");
    if low > 0 {
        format!("{base} {}", tf("Warning icon below %lld%%.", &[&low]))
    } else {
        format!("{base} {}", t("Warning icon off."))
    }
}

fn capitalized(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = true;
    for c in s.chars() {
        if c.is_alphabetic() {
            if start {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            start = false;
        } else {
            out.push(c);
            start = true;
        }
    }
    out
}

/// "5h" → 5 hours, "7d" → 7 days, "7d opus" → 7 days · Opus (D-30).
pub fn window_title(n: &str) -> String {
    if n == "5h" {
        return t("5 hours");
    }
    if n == "7d" {
        return t("7 days");
    }
    if let Some(rest) = n.strip_prefix("7d ") {
        return format!("{} · {}", t("7 days"), capitalized(rest));
    }
    if let Some(h) = n.strip_suffix('h').and_then(|x| x.parse::<i64>().ok()) {
        return tf("%lld hours", &[&h]);
    }
    n.to_string()
}

/// The adjective form inside a sentence: "in the 5-hour window" (review D B-4).
pub fn window_adj(n: &str) -> String {
    if n == "5h" {
        return t("5-hour");
    }
    if n == "7d" {
        return t("7-day");
    }
    if let Some(rest) = n.strip_prefix("7d ") {
        return format!("{} · {}", t("7-day"), capitalized(rest));
    }
    if let Some(h) = n.strip_suffix('h').and_then(|x| x.parse::<i64>().ok()) {
        return tf("%lld-hour", &[&h]);
    }
    n.to_string()
}

/// D-23: reset as two lines, the time (with the day when it is not today) and a countdown.
pub fn reset_lines(r: i64, now: i64) -> (String, String) {
    let today = local_ymd(r) == local_ymd(now);
    let at = if today {
        hm(r)
    } else {
        format!("{} {}", day_month(r), hm(r))
    };
    let s = (r - now).max(0);
    let left = if today {
        fmt_wait(s)
    } else {
        let d = s / 86400;
        let h = s / 3600 % 24;
        if d == 0 {
            tf("%lld h", &[&h])
        } else if h == 0 {
            tf("%lld d", &[&d])
        } else {
            tf("%lld d %lld h", &[&d, &h])
        }
    };
    (tf("resets %@", &[&at]), tf("in %@", &[&left]))
}

/// A CLI error word in the user's words (Quota.swift `note`, Update.swift `errText`).
pub fn err_text(e: &str) -> String {
    match e {
        "timeout" => t("Timed out."),
        "network" => t("Network."),
        "shape" => t("Answer shape changed."),
        e => format!("{}.", e.replace("http", "HTTP")),
    }
}

/// AFD §17: older than 2 × quota.minutes, or from a worker that is off, is old data.
pub fn is_stale(m: &Machine, s: &Source, minutes: i64, now: i64) -> bool {
    m.state == "off"
        || s.ok_at
            .or(m.ts)
            .is_some_and(|ts| now - ts > 2 * minutes * 60)
}

/// D-24 text per state (Quota.swift `SourceRow.note`); `who` = "this Mac" or the worker's name.
pub fn source_note(s: &Source, st: QState, local: bool, who: &str, minutes: i64) -> Option<String> {
    let name = source_title(&s.name);
    match st {
        QState::Out => {
            let w = s
                .wins()
                .iter()
                .find(|w| w.used_pct >= 100.0)
                .or(s.wins().first());
            w.and_then(|w| w.reset_at)
                .map(|r| tf("%@ cannot be used until %@.", &[&name, &hm(r)]))
        }
        QState::Login => Some(tf(
            "Open %@ CLI once on %@. Sidekick reads again by itself within %lld min.",
            &[&name, &who, &minutes],
        )),
        QState::Permit if local => Some(t(
            "The Claude Code login on this Mac is in the Keychain. macOS asks once; Sidekick only reads the quota.",
        )),
        QState::Permit => Some(tf(
            "The login is in the Keychain of %@. Allow it from Sidekick on that Mac.",
            &[&who],
        )),
        QState::Error => {
            let next = s.retry_at.or(s.checked_at.map(|c| c + minutes * 60));
            let parts = [
                Some(err_text(s.error.as_deref().unwrap_or(""))),
                s.ok_at.map(|o| tf("Numbers from %@.", &[&hm(o)])),
                next.map(|n| tf("Trying again %@.", &[&hm(n)])),
            ];
            Some(parts.into_iter().flatten().collect::<Vec<_>>().join(" "))
        }
        _ => None,
    }
}

/// Right-hand state word of a source row: symbol, token colour, text (Quota.swift `stateLine`).
pub fn state_line(
    st: QState,
    s: &Source,
    ts: Option<i64>,
    dark: bool,
) -> Option<(&'static str, u32, String)> {
    let k = crate::theme::tokens(dark);
    let at = |v: Option<i64>| v.map_or_else(|| "?".to_string(), hm);
    Some(match st {
        QState::Ok => return None,
        QState::Low => ("exclamationmark.triangle.fill", k.warn, t("Almost used up")),
        QState::Out => ("xmark.octagon.fill", k.fail, t("Used up")),
        QState::Login => (
            "person.crop.circle.badge.exclamationmark",
            k.warn,
            t("Needs login"),
        ),
        QState::Permit => ("key", k.warn, t("Needs Keychain access")),
        QState::Error => (
            "exclamationmark.circle",
            k.fail,
            tf("Read failed %@", &[&at(s.checked_at)]),
        ),
        QState::Stale => ("clock", k.text2, tf("Old data · %@", &[&at(ts)])),
        QState::Reading => ("arrow.triangle.2.circlepath", k.text2, t("Reading…")),
    })
}

/// Sources that need a look (D-20 sidebar count): low, out, login, permit, error.
pub fn quota_problems(q: Option<&Quota>, quota_low: i64) -> usize {
    let Some(q) = q else { return 0 };
    let low = q.low_pct.unwrap_or(quota_low);
    let h = q.machines.iter().find(|m| m.name == "host");
    q.machines
        .iter()
        .filter(|m| m.state != "off" && !m.same_as(h))
        .flat_map(|m| m.sources.iter())
        .filter(|s| {
            matches!(
                s.state(low, false, false),
                QState::Low | QState::Out | QState::Login | QState::Permit | QState::Error
            )
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;

    #[test]
    fn quota_demo_states_fold_and_low_pct() {
        let qd = Demo::quota(false).unwrap();
        assert_eq!(
            qd.machines
                .iter()
                .map(|m| m.name.as_str())
                .collect::<Vec<_>>(),
            ["host", "macbook", "studio", "air"]
        );
        assert_eq!(qd.low_pct, Some(10));
        let qh = &qd.machines[0];
        let states: Vec<QState> = qh
            .sources
            .iter()
            .map(|s| s.state(10, false, false))
            .collect();
        assert_eq!(states, [QState::Low, QState::Ok, QState::Ok]);
        assert!(qd.machines[1].same_as(Some(qh)));
        assert!(!qd.machines[2].same_as(Some(qh)));
        assert!(!qh.same_as(Some(qh)));
        assert_eq!(
            qd.machines[2].sources[1].state(10, false, false),
            QState::Login
        );
        assert_eq!(qh.sources[0].state(0, false, false), QState::Ok);

        let mut full = qh.sources[0].clone();
        full.windows.as_mut().unwrap()[0].used_pct = 100.0;
        assert_eq!(full.state(10, false, false), QState::Out);
        assert_eq!(qh.sources[1].state(10, true, false), QState::Stale);
        let mut mb = qd.machines[1].clone();
        mb.sources[0].windows.as_mut().unwrap()[0].used_pct = 90.0;
        assert!(!mb.same_as(Some(qh)));
        assert_eq!(full.state(10, false, true), QState::Reading);

        // notes and state words per state (Quota.swift SourceRow)
        let now = qh.ts.unwrap();
        assert!(!is_stale(qh, &qh.sources[0], 5, now));
        assert!(is_stale(qh, &qh.sources[0], 5, now + 11 * 60));
        let mut off = qh.clone();
        off.state = "off".into();
        assert!(is_stale(&off, &off.sources[0], 5, now));
        let r = full.wins()[0].reset_at.unwrap();
        assert_eq!(
            source_note(&full, QState::Out, true, "this Mac", 5),
            Some(format!("Codex cannot be used until {}.", hm(r)))
        );
        assert_eq!(source_note(&full, QState::Ok, true, "this Mac", 5), None);
        assert!(
            source_note(&full, QState::Permit, false, "Studio", 5)
                .unwrap()
                .contains("Studio")
        );
        let mut err = full.clone();
        err.error = Some("http 503".into());
        err.ok_at = None;
        err.retry_at = None;
        err.checked_at = Some(now);
        assert_eq!(
            source_note(&err, QState::Error, true, "this Mac", 5),
            Some(format!("HTTP 503. Trying again {}.", hm(now + 300)))
        );
        assert_eq!(err_text("timeout"), "Timed out.");
        assert!(state_line(QState::Ok, &full, None, false).is_none());
        let (_, c, w) = state_line(QState::Out, &full, None, false).unwrap();
        assert_eq!((c, w.as_str()), (crate::theme::LIGHT.fail, "Used up"));
        assert_eq!(
            state_line(QState::Stale, &full, None, true).unwrap().2,
            "Old data · ?"
        );
    }

    #[test]
    fn quota_bands_titles_head_and_reset_lines() {
        assert_eq!(band(100.0), Band::Ok);
        assert_eq!(band(71.0), Band::Ok);
        assert_eq!(band(70.0), Band::Caution);
        assert_eq!(band(30.0), Band::Caution);
        assert_eq!(band(29.0), Band::Fail);
        assert_eq!(band(1.0), Band::Fail);
        assert_eq!(band(0.0), Band::Fail);
        assert_eq!(band(70.4), Band::Caution);
        assert_eq!(band(29.5), Band::Caution);
        assert_eq!(band(70.6), Band::Ok);

        assert_eq!(window_title("7d opus"), "7 days · Opus");
        assert_eq!(window_title("5h"), "5 hours");
        assert_eq!(source_title("openrouter"), "OpenRouter");
        assert_eq!(window_adj("5h"), "5-hour");
        let rl = reset_lines(Demo::d13("15:10:00"), Demo::d13("14:32:00"));
        assert_eq!(rl.1, format!("in {}", fmt_wait(38 * 60)));
        assert!(quota_head(10).contains("10%"));
        assert!(quota_head(0).ends_with("off."));
        assert!(!quota_head(0).contains("10%"));
    }

    #[test]
    fn worker_local_never_folds_into_itself_and_host_rows_still_fold() {
        let q = Demo::quota(true).unwrap();
        let local = &q.machines[0];
        assert_eq!(local.name, "local");
        assert!(!local.same_as(Some(local)));
        assert!(!folds_into_host(local, Some(local), true));
        let mut single = local.clone();
        single.sources.truncate(1);
        single.sources[0].windows.as_mut().unwrap()[0].used_pct = 91.0;
        assert!(!single.same_as(Some(&single)));
        assert!(!folds_into_host(&single, Some(&single), true));
        assert_eq!(single.sources[0].wins()[0].used_pct, 91.0);

        let qh = Demo::quota(false).unwrap();
        let host = qh.machines.iter().find(|m| m.name == "host");
        let mb = &qh.machines[1];
        assert_eq!(mb.name, "macbook");
        assert!(mb.same_as(host));
        assert!(folds_into_host(mb, host, true));
        assert!(!folds_into_host(mb, host, false));
        assert!(!folds_into_host(host.unwrap(), host, false));
    }
}
