//! Board (BSD §6.4, §8.2, §9.3): `state/board.json` or `sidekick board --json`.
use crate::model::{Link, Queued, fmt_days, fmt_wait, hm, link_name, serde_ts};
use crate::quota::Quota;
use crate::strings::{t, tf};
use serde::Deserialize;

pub const STATES: [&str; 4] = ["decide", "working", "done", "stuck"];

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Host {
    pub title: Option<String>,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Source {
    pub name: String,
    pub ok: bool,
    pub error: Option<String>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub source: String,
    pub harness: String,
    pub agent: Option<String>,
    pub machine: Option<String>,
    pub title: Option<String>,
    pub state: String,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
    pub reason: Option<String>,
    pub exit: Option<i64>,
    pub open: Option<Vec<String>>,
    pub ask: Option<String>,
    pub answered: Option<bool>,
    pub actions: Option<Vec<String>>,
    pub stale: Option<bool>,
    pub chat: Option<String>,
    /// U141 (BSD 12.11): busy sub-agents of a Hermes chat
    pub subs: Option<i64>,
    /// hermes-delegation: last activity (log mtime), the tool of the last log line, the final summary
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub last_at: Option<i64>,
    pub tool: Option<String>,
    pub summary: Option<String>,
}

impl Card {
    pub fn acts(&self) -> &[String] {
        self.actions.as_deref().unwrap_or(&[])
    }
    /// Answer or Resume, never both (BSD 8.2).
    pub fn main(&self) -> Option<&'static str> {
        let a = self.acts();
        if a.iter().any(|x| x == "answer") {
            Some("answer")
        } else if a.iter().any(|x| x == "resume") {
            Some("resume")
        } else {
            None
        }
    }
    /// Only a t.me link opens: board.json is a file on disk, not trusted (R52).
    pub fn chat_url(&self) -> Option<&str> {
        self.chat
            .as_deref()
            .filter(|c| c.starts_with("https://t.me/"))
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct WorkerEntry {
    pub name: String,
    pub title: Option<String>,
    pub kind: Option<String>,
    pub up: Option<String>,
    pub switch: Option<String>,
    pub reason: Option<String>,
    pub path: Option<String>,
}

/// v1.4 U128: a long open Telegram session (host copy only).
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Session {
    pub profile: String,
    pub alias: Option<String>,
    pub chat: Option<String>,
    pub kind: Option<String>,
    pub title: Option<String>,
    pub messages: Option<i64>,
    pub link: Option<String>,
}

/// One job of machines[] (BSD 12.2).
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MachineJob {
    pub id: Option<String>,
    pub label: Option<String>,
    pub cmd: Option<String>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
    pub auto: Option<bool>,
}

/// One heavy process group of machines[].heavy.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Heavy {
    pub name: String,
    pub cpu_pct: Option<f64>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
    pub pgid: Option<i64>,
}

/// machines[] (BSD 12.2): host first, then workers in config order.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    pub name: String,
    pub title: Option<String>,
    pub kind: Option<String>,
    pub role: Option<String>,
    pub up: Option<String>,
    pub switch: Option<String>,
    pub reason: Option<String>,
    pub path: Option<String>,
    pub latency_ms: Option<f64>,
    pub iface: Option<String>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
    pub load: Option<f64>,
    pub cpu_pct: Option<f64>,
    pub mem_free_pct: Option<f64>,
    pub running: Option<i64>,
    pub max_jobs: Option<i64>,
    pub waiting: Option<i64>,
    pub jobs: Option<Vec<MachineJob>>,
    pub heavy: Option<Vec<Heavy>>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct UsageRow {
    pub provider: Option<String>,
    pub model: Option<String>,
    pub requests: Option<i64>,
    pub input: Option<i64>,
    pub cached: Option<i64>,
    pub output: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Usage {
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
    pub rows: Option<Vec<UsageRow>>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    #[serde(deserialize_with = "serde_ts::req")]
    pub ts: i64,
    pub host: Option<Host>,
    pub sources: Vec<Source>,
    pub cards: Vec<Card>,
    pub workers: Option<Vec<WorkerEntry>>,
    pub usage: Option<Usage>,
    pub quota: Option<Quota>,
    pub stale_days: Option<i64>,
    pub hermes: Option<bool>,
    pub wait_minutes: Option<i64>,
    pub machines: Option<Vec<Machine>>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub machines_at: Option<i64>,
    pub queue: Option<Vec<Queued>>,
    /// v1.4 BSD 12.3: the copy on a worker
    pub read_only: Option<bool>,
    pub truncated: Option<bool>,
    /// v1.4 BSD 12.5: host only, never on a worker copy
    pub sessions: Option<Vec<Session>>,
}

impl Session {
    /// U128b: who and where, e.g. "Nova (enterprise) · Group: PerumNet Enterprise Agents".
    pub fn who(&self) -> String {
        let name = self
            .alias
            .as_deref()
            .filter(|a| !a.is_empty())
            .unwrap_or(&self.profile);
        let mut who = if name == self.profile {
            name.to_string()
        } else {
            format!("{name} ({})", self.profile)
        };
        match self.kind.as_deref() {
            Some("group") => {
                who += &format!(" · {}", t("Group"));
                if let Some(c) = self.chat.as_deref().filter(|c| !c.is_empty()) {
                    who += &format!(": {c}");
                }
            }
            Some("dm") => who += &format!(" · {}", t("Private chat")),
            _ => {}
        }
        who
    }
    /// U128b: the session itself, e.g. "Kanban · 336 messages".
    pub fn what(&self) -> String {
        let n = tf("%lld messages", &[&self.messages.unwrap_or(0)]);
        match self.title.as_deref().filter(|s| !s.is_empty()) {
            Some(title) => format!("{title} · {n}"),
            None => n,
        }
    }
    /// U128/BSD 12.7: only https://t.me/<handle>[/<topic>] opens: no userinfo, port, query or
    /// fragment, a handle of 5+ word characters, a topic of 1-20 digits.
    pub fn tg_link(&self) -> Option<&str> {
        let s = self.link.as_deref()?;
        let rest = s.strip_prefix("https://t.me/")?;
        let (handle, topic) = rest
            .split_once('/')
            .map_or((rest, None), |(h, t)| (h, Some(t)));
        let ok = handle.len() >= 5
            && handle
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
            && topic.is_none_or(|t| {
                (1..=20).contains(&t.len()) && t.bytes().all(|c| c.is_ascii_digit())
            });
        ok.then_some(s)
    }
}

/// State of a machine cell (Machines.swift `St`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MSt {
    Up,
    Off,
    Down,
    Locked,
}

impl Machine {
    pub fn is_host(&self) -> bool {
        self.role.as_deref() == Some("host") || self.name == "host"
    }
    pub fn st(&self) -> MSt {
        if self.is_host() {
            MSt::Up
        } else if self.reason.as_deref() == Some("locked") {
            MSt::Locked
        } else {
            match self.up.as_deref() {
                Some("up") => MSt::Up,
                Some("off") => MSt::Off,
                _ => MSt::Down,
            }
        }
    }
    /// The switch shows the owner's wish: locked or unreachable stays on (D-40c).
    pub fn wanted(&self) -> bool {
        !(self.switch.as_deref() == Some("off") && self.reason.as_deref() == Some("manual"))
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
            "wifi" => Some(Link::Wifi),
            "vpn" => Some(Link::Vpn),
            _ => None,
        }
    }
    /// "worker · Thunderbolt" without the latency (the role line when the full one does not fit).
    pub fn role_base(&self) -> String {
        match self.link() {
            Some(l) => format!("worker · {}", link_name(l)),
            None => "worker".into(),
        }
    }
    /// The role line: main Mac, worker · path · latency, switched off, unreachable or locked.
    pub fn role_text(&self) -> String {
        if self.is_host() {
            return t("main Mac");
        }
        match self.st() {
            MSt::Up => match self.latency_ms {
                Some(l) => format!(
                    "{} · {} ms",
                    self.role_base(),
                    dec(l, usize::from(l < 10.0))
                ),
                None => self.role_base(),
            },
            MSt::Off => t("worker · switched off"),
            MSt::Down => match self.since {
                Some(s) => tf("Unreachable since %@", &[&hm(s)]),
                None => t("Unreachable"),
            },
            MSt::Locked => t("Locked · waiting for password"),
        }
    }
    /// "2 of 2 jobs · full" and "3 waiting" (wrapAtLastDot: the waiting part on its own line).
    pub fn slot_text(&self) -> (String, Option<String>) {
        let k = self
            .running
            .unwrap_or_else(|| self.jobs.as_ref().map_or(0, |j| j.len() as i64));
        let mx = self.max_jobs.unwrap_or(0);
        let mut a = tf("%lld of %lld jobs", &[&k, &mx]);
        if mx > 0 && k >= mx {
            a += &format!(" · {}", t("full"));
        }
        let w = self
            .waiting
            .filter(|w| *w > 0)
            .map(|w| tf("%lld waiting", &[&w]));
        (a, w)
    }
    /// D-41: biggest CPU first.
    pub fn heavy_sorted(&self) -> Vec<&Heavy> {
        let mut h: Vec<&Heavy> = self.heavy.iter().flatten().collect();
        h.sort_by(|a, b| {
            b.cpu_pct
                .unwrap_or(0.0)
                .total_cmp(&a.cpu_pct.unwrap_or(0.0))
        });
        h
    }
}

/// "1.8 cores · since 14:31".
pub fn heavy_detail(h: &Heavy) -> String {
    tf(
        "%@ cores · since %@",
        &[
            &fmt_cores(h.cpu_pct),
            &h.since.map_or_else(|| "–".into(), hm),
        ],
    )
}

/// `v` with `frac` decimals in the app language ("4.1" / "4,1").
pub fn dec(v: f64, frac: usize) -> String {
    let s = format!("{v:.frac$}");
    if crate::strings::lang() == "id" {
        s.replace('.', ",")
    } else {
        s
    }
}

/// Load with one decimal; None = not read.
pub fn fmt_load(v: Option<f64>) -> Option<String> {
    v.map(|v| dec(v, 1))
}

/// Whole percent; None = not read.
pub fn fmt_pct(v: Option<f64>) -> Option<String> {
    v.map(|v| (v.round() as i64).to_string())
}

/// D-41a: a program's CPU in cores (180 % = 1.8), so it is not read as the machine's CPU percent.
pub fn fmt_cores(pct: Option<f64>) -> String {
    dec(pct.unwrap_or(0.0) / 100.0, 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dev {
    Mini,
    Laptop,
    Studio,
}

impl Dev {
    pub fn from_kind(kind: Option<&str>) -> Dev {
        let k = kind.unwrap_or("").to_lowercase();
        if k.contains("studio") {
            Dev::Studio
        } else if k.contains("mini") {
            Dev::Mini
        } else {
            Dev::Laptop
        }
    }
}

impl Board {
    pub fn decode(d: &[u8]) -> Result<Board, String> {
        serde_json::from_slice(d).map_err(|e| e.to_string())
    }

    /// v1.4 U113: the host's filtered copy on a worker. Not readOnly = not a copy; what a copy
    /// may not carry is dropped again (Machines.swift:36-41).
    pub fn worker_copy(d: Option<&[u8]>) -> Option<Board> {
        let mut b = Board::decode(d?).ok()?;
        if b.read_only != Some(true) {
            return None;
        }
        for c in &mut b.cards {
            c.open = None;
            c.actions = None;
            c.chat = None;
            c.ask = None;
        }
        b.usage = None;
        b.quota = None;
        b.sessions = None;
        Some(b)
    }

    /// Decide oldest first (U9), the rest newest first; the CLI already sorts, the app does not rely on it.
    pub fn cards(&self, state: &str) -> Vec<&Card> {
        let mut c: Vec<&Card> = self.cards.iter().filter(|c| c.state == state).collect();
        if state == "decide" {
            c.sort_by_key(|c| c.since.unwrap_or(self.ts));
        } else {
            c.sort_by_key(|c| std::cmp::Reverse(c.since.unwrap_or(self.ts)));
        }
        c
    }

    pub fn title(&self, m: Option<&str>) -> String {
        match m {
            None | Some("host") => self
                .host
                .as_ref()
                .and_then(|h| h.title.clone())
                .unwrap_or_else(|| t("Host")),
            Some(m) => self
                .workers
                .as_ref()
                .and_then(|ws| ws.iter().find(|w| w.name == m))
                .and_then(|w| w.title.clone())
                .unwrap_or_else(|| m.to_string()),
        }
    }

    pub fn dev(&self, m: Option<&str>) -> Dev {
        let kind = match m {
            None | Some("host") => self
                .host
                .as_ref()
                .and_then(|h| h.kind.clone())
                .unwrap_or_else(|| "mini".into()),
            Some(m) => self
                .workers
                .as_ref()
                .and_then(|ws| ws.iter().find(|w| w.name == m))
                .and_then(|w| w.kind.clone())
                .unwrap_or_else(|| m.to_string()),
        };
        Dev::from_kind(Some(&kind))
    }

    pub fn off(&self, m: Option<&str>) -> bool {
        let Some(m) = m else { return false };
        self.workers
            .as_ref()
            .and_then(|ws| ws.iter().find(|w| w.name == m))
            .is_some_and(|w| w.up.as_deref() == Some("off"))
    }

    /// Sources = adaptors that read fine (DBD §8); 9router is not a source.
    pub fn sources_read(&self) -> usize {
        self.sources.iter().filter(|s| s.ok).count()
    }

    pub fn stale_days(&self) -> i64 {
        self.stale_days.unwrap_or(7)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub tone: Tone,
}

/// D-15: what one `sidekick board <action>` result means to the owner (R51).
pub fn action_note(r: &str, a: &str, agent: &str) -> Note {
    let n = |text: String, tone: Tone| Note { text, tone };
    if let Some(e) = r.strip_prefix("error:") {
        return n(e.to_string(), Tone::Fail);
    }
    match r {
        "ready" => {
            if a == "answer" {
                n(tf("Answer sent. %@ can continue.", &[&agent]), Tone::Ok)
            } else {
                n(tf("Resumed. %@ can continue.", &[&agent]), Tone::Ok)
            }
        }
        "todo" => n(t("Answer saved. The task waits for its parent."), Tone::Ok),
        "closed" => n(t("Card closed. The task is archived in Hermes."), Tone::Ok),
        "partial" => n(
            t("Answer saved, task still blocked. Press Resume."),
            Tone::Warn,
        ),
        "changed" => n(
            t("This task changed elsewhere. Board refreshed."),
            Tone::Warn,
        ),
        "children" => n(t("Can't close: child tasks still wait."), Tone::Fail),
        "no-hermes" => n(t("Actions off: Hermes CLI not found."), Tone::Fail),
        _ => {
            if a == "answer" {
                n(
                    t("Not sent · exit 1. Your answer is still here."),
                    Tone::Fail,
                )
            } else {
                n(tf("Failed · exit %lld", &[&1]), Tone::Fail)
            }
        }
    }
}

/// Column heading of S8 (Board.swift `name`).
pub fn column_title(s: &str) -> String {
    t(match s {
        "decide" => "Needs your decision",
        "working" => "Working",
        "done" => "Done today",
        _ => "Stuck or missed",
    })
}

/// Empty column text (Board.swift `empty`).
pub fn column_empty(s: &str) -> String {
    t(match s {
        "decide" => "Nothing is waiting for you.",
        "working" => "No agent or job is working.",
        "done" => "Nothing finished today yet.",
        _ => "Nothing is stuck.",
    })
}

/// A card's time or reason line and its tone (Board.swift `when` + sub-agents); None = text2.
pub fn card_when(c: &Card, ts: i64) -> (String, Option<Tone>) {
    let t0 = c.since.unwrap_or(ts);
    let (w, tone) = if c.stale == Some(true) {
        (
            tf("Stale · waiting %@", &[&fmt_days(ts - t0)]),
            Some(Tone::Warn),
        )
    } else {
        match c.state.as_str() {
            "decide" => (tf("waiting %@", &[&fmt_wait(ts - t0)]), Some(Tone::Warn)),
            "working" => {
                let s = tf("since %@", &[&hm(t0)]);
                // a card that reports its last activity also shows how long it has run
                match c.last_at {
                    Some(_) => (format!("{s} · {}", fmt_wait(ts - t0)), None),
                    None => (s, None),
                }
            }
            "done" => (tf("done %@", &[&hm(t0)]), None),
            _ => match c.reason.as_deref() {
                Some("failed") => (
                    c.exit
                        .map_or_else(|| t("Failed"), |e| tf("Failed · exit %lld", &[&e])),
                    Some(Tone::Fail),
                ),
                // D-35: never ran, warn
                Some("expired") => (tf("Expired %@", &[&hm(t0)]), Some(Tone::Warn)),
                Some("blocked") => (tf("Blocked since %@", &[&hm(t0)]), Some(Tone::Fail)),
                Some("triage") => (tf("Bot asked again · %@", &[&hm(t0)]), Some(Tone::Fail)),
                Some("waiting-bot") => (
                    tf(
                        "Unblocked, bot hasn't picked it up · %@",
                        &[&fmt_wait(ts - t0)],
                    ),
                    Some(Tone::Fail),
                ),
                _ => (tf("No news since %@", &[&hm(t0)]), Some(Tone::Fail)),
            },
        }
    };
    match c.subs {
        Some(n) if n > 0 => (format!("{w} · {}", tf("%lld sub-agents", &[&n])), tone),
        _ => (w, tone),
    }
}

/// The small line under the time: last activity of a working or silent card ("3 min ago · terminal"),
/// the final summary of a done or failed one, as is (§3b); None = no line.
pub fn card_note(c: &Card, ts: i64) -> Option<String> {
    let text = |s: Option<&str>| s.map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    match (c.state.as_str(), c.reason.as_deref()) {
        ("working", _) | ("stuck", Some("silent")) => {
            let d = ts - c.last_at?;
            let ago = if d < 60 {
                t("just now")
            } else {
                tf("%@ ago", &[&fmt_wait(d)])
            };
            Some(match text(c.tool.as_deref()) {
                Some(tool) => format!("{ago} · {tool}"),
                None => ago,
            })
        }
        ("done", _) | ("stuck", Some("failed")) => c
            .summary
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(String::from),
        _ => None,
    }
}

impl Board {
    /// Working column: one group per machine, host first, then workers in config order, then the
    /// rest as they come; a machine without cards is left out.
    pub fn machine_groups<'a>(&self, cs: &[&'a Card]) -> Vec<(String, Vec<&'a Card>)> {
        let mut order: Vec<String> = vec!["host".into()];
        let rest = self
            .workers
            .iter()
            .flatten()
            .map(|w| w.name.clone())
            .chain(cs.iter().filter_map(|c| c.machine.clone()));
        for m in rest {
            if !order.contains(&m) {
                order.push(m);
            }
        }
        order
            .into_iter()
            .filter_map(|m| {
                let g: Vec<&Card> = cs
                    .iter()
                    .copied()
                    .filter(|c| c.machine.as_deref().unwrap_or("host") == m)
                    .collect();
                (!g.is_empty()).then_some((m, g))
            })
            .collect()
    }

    /// A board without machines[] (older CLI, first cycle) = host + workers[] with no numbers.
    pub fn cells(&self) -> Vec<Machine> {
        if let Some(m) = self.machines.as_ref().filter(|m| !m.is_empty()) {
            return m.clone();
        }
        let host = Machine {
            name: "host".into(),
            title: self.host.as_ref().and_then(|h| h.title.clone()),
            kind: self.host.as_ref().and_then(|h| h.kind.clone()),
            role: Some("host".into()),
            ..Machine::default()
        };
        std::iter::once(host)
            .chain(self.workers.iter().flatten().map(|w| Machine {
                name: w.name.clone(),
                title: w.title.clone(),
                kind: w.kind.clone(),
                role: Some("worker".into()),
                up: w.up.clone(),
                switch: w.switch.clone(),
                reason: w.reason.clone(),
                path: w.path.clone(),
                ..Machine::default()
            }))
            .collect()
    }

    /// Host: agent cards working on this Mac (the Working column's group), not Sidekick jobs.
    pub fn host_agents(&self) -> usize {
        self.cards
            .iter()
            .filter(|c| {
                c.state == "working"
                    && c.machine.as_deref().unwrap_or("host") == "host"
                    && c.source != "sidekick"
            })
            .count()
    }

    /// "1 agent working" / "3 agents working" ("No agent working" when `zero_word`).
    pub fn agents_text(&self, zero_word: bool) -> String {
        match self.host_agents() {
            0 if zero_word => t("No agent working"),
            1 => t("1 agent working"),
            n => tf("%lld agents working", &[&n]),
        }
    }

    /// How long a machine job runs, counted to machinesAt (else the board time), " · auto" added.
    pub fn job_dur(&self, j: &MachineJob) -> String {
        let r = self.machines_at.unwrap_or(self.ts);
        let d = crate::model::fmt_dur((r - j.since.unwrap_or(r)).max(0));
        if j.auto == Some(true) {
            d + &t(" · auto")
        } else {
            d
        }
    }

    /// VoiceOver value of a machine cell: everything it shows, every heavy mark too (D-41b).
    pub fn cell_value(&self, m: &Machine) -> String {
        let mut v = Vec::new();
        if m.load.is_none() && m.cpu_pct.is_none() && m.mem_free_pct.is_none() {
            v.push(t("no numbers"));
        } else {
            v.push(format!(
                "{} {}, CPU {}, {} {}",
                t("Load"),
                fmt_load(m.load).unwrap_or_else(|| "–".into()),
                fmt_pct(m.cpu_pct).map_or_else(|| "–".into(), |p| p + "%"),
                t("Memory free"),
                fmt_pct(m.mem_free_pct).map_or_else(|| "–".into(), |p| p + "%"),
            ));
        }
        if m.is_host() {
            v.push(self.agents_text(false));
        } else if m.st() == MSt::Up && m.max_jobs.is_some() {
            let (a, w) = m.slot_text();
            v.push(a);
            v.extend(w);
        } else if matches!(m.st(), MSt::Off | MSt::Locked) {
            v.push(t("Not taking jobs"));
        }
        for j in m.jobs.iter().flatten() {
            let name = j.label.as_deref().or(j.cmd.as_deref()).unwrap_or("");
            v.push(format!("{name}, {}", self.job_dur(j)));
        }
        if m.is_host() {
            for h in m.heavy_sorted() {
                v.push(format!(
                    "{}: {}, {}",
                    t("Heavy work outside Sidekick"),
                    h.name,
                    heavy_detail(h)
                ));
            }
        }
        v.join(", ")
    }

    /// D-11 S13: stale cards, oldest first.
    pub fn stale_cards(&self) -> Vec<&Card> {
        let mut c: Vec<&Card> = self
            .cards
            .iter()
            .filter(|c| c.stale == Some(true))
            .collect();
        c.sort_by_key(|c| c.since.unwrap_or(self.ts));
        c
    }

    /// Name of a source that could not be read: Hermes chat, else the harness of its cards.
    pub fn source_name(&self, src: &Source) -> String {
        if src.name == "hermes-chat" {
            return t("Hermes chat");
        }
        self.cards
            .iter()
            .find(|c| c.source == src.name)
            .map_or_else(|| src.name.clone(), |c| c.harness.clone())
    }
}

/// Runs a card's `open` argv straight, never through a shell (AC15); the program must be a bare
/// name found in the fixed PATH dirs (Board.swift `openCard`).
pub fn open_card(argv: &[String], home: &std::path::Path) {
    let Some(exe) = argv.first().filter(|e| !e.is_empty() && !e.contains('/')) else {
        return;
    };
    let dirs = [
        home.join(".local/bin"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
        "/usr/bin".into(),
        "/bin".into(),
    ];
    let Some(path) = dirs
        .iter()
        .map(|d| d.join(exe))
        .find(|p| crate::workers::is_executable_file(p))
    else {
        return;
    };
    let path_var = dirs
        .iter()
        .map(|d| d.to_string_lossy())
        .collect::<Vec<_>>()
        .join(":");
    let _ = std::process::Command::new(path)
        .args(&argv[1..])
        .env("PATH", path_var)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;
    use crate::model::{fmt_days, fmt_tokens, fmt_wait, wrap_at_last_dot};

    #[test]
    fn board_demo_decodes_columns_sources_and_titles() {
        let bd = Demo::board().unwrap();
        let counts: Vec<usize> = STATES.iter().map(|s| bd.cards(s).len()).collect();
        assert_eq!(counts, [2, 5, 12, 3]);
        assert_eq!(bd.sources_read(), 8);
        let agents: Vec<&str> = bd
            .cards("decide")
            .iter()
            .filter_map(|c| c.agent.as_deref())
            .collect();
        assert_eq!(agents, ["reviewer", "frontend"]);
        assert_eq!(
            bd.cards("done").first().and_then(|c| c.agent.as_deref()),
            Some("reviewer")
        );
        assert_eq!(bd.cards("stuck").first().and_then(|c| c.exit), Some(1));
        assert_eq!(bd.title(Some("host")), "Mac mini");
        assert_eq!(bd.title(Some("mac-studio")), "Mac Studio");
        assert!(bd.off(Some("macbook-air")));
        assert_eq!(bd.dev(Some("macbook-pro")), Dev::Laptop);
        assert_eq!(bd.dev(Some("host")), Dev::Mini);
        assert_eq!(
            bd.usage
                .as_ref()
                .and_then(|u| u.rows.as_ref())
                .map(|r| r.len()),
            Some(3)
        );
        assert_eq!(fmt_wait(3 * 3600 + 10 * 60), "3 h 10 min");
        assert_eq!(fmt_wait(24 * 60), "24 min");
        assert!(fmt_tokens(Some(1_240_000)).starts_with('1'));
        assert_eq!(fmt_tokens(Some(0)), "0");
        let bad = Board::decode(
            br#"{"ts":"2026-11-29T14:32:00+08:00","sources":[],"cards":[],"usage":{"since":null,"rows":null,"error":"x"}}"#,
        )
        .unwrap();
        assert!(bad.usage.is_some());
        assert!(bad.usage.as_ref().unwrap().rows.is_none());
        assert!(bad.workers.is_none());
    }

    #[test]
    fn board_v14_fields_decode_and_worker_copy_filters() {
        use crate::model::parse_ts;
        let raw = br#"{
          "ts":"2026-12-07T14:32:00+08:00",
          "host":{"title":"Mac mini","kind":"mini"},
          "sources":[],
          "cards":[{"id":"hermes-kanban:t_1","source":"hermes-kanban","harness":"Hermes","agent":"backend","machine":"host","title":"T","state":"decide","since":"2026-12-07T14:00:00+08:00","reason":null,"exit":null,"open":["hermes"],"ask":"?","answered":null,"actions":["answer"],"stale":false,"chat":"https://t.me/x","subs":2}],
          "workers":[{"name":"a","title":"A","kind":"laptop","up":"off","switch":"on","reason":"locked","path":"wifi"}],
          "usage":{"since":null,"rows":[{"provider":"p","model":"m","requests":1,"input":10,"cached":2,"output":5}]},
          "quota":{"ts":"2026-12-07T14:30:00+08:00","minutes":5,"lowPct":10,"machines":[]},
          "staleDays":7,"hermes":true,"waitMinutes":60,
          "machinesAt":"2026-12-07T14:32:00+08:00",
          "machines":[
            {"name":"host","title":"Mac mini","kind":"mini","role":"host","load":4.1,"cpuPct":41,"memFreePct":38,"running":1,"maxJobs":2,"waiting":0,
             "jobs":[{"id":"j1","label":"render","cmd":"ffmpeg","since":"2026-12-07T14:30:00+08:00","auto":true}],
             "heavy":[{"name":"node","cpuPct":180,"since":"2026-12-07T14:31:00+08:00","pgid":7}]},
            {"name":"a","role":"worker","up":"off","switch":"on","reason":"locked","path":"wifi","latencyMs":12.5,"iface":"Wi-Fi"}
          ],
          "queue":[{"id":"q1","kind":"run","label":null,"cmd":"make","workers":["a"],"since":"2026-12-07T14:05:00+08:00","pos":1}],
          "readOnly":true,"truncated":true,
          "sessions":[{"profile":"enterprise","alias":"Nova","chat":"PerumNet Enterprise Agents","kind":"group","title":"Kanban","messages":336,"link":null}]
        }"#;
        let b = Board::decode(raw).unwrap();
        assert_eq!(
            (b.wait_minutes, b.read_only, b.truncated),
            (Some(60), Some(true), Some(true))
        );
        assert_eq!(b.cards[0].subs, Some(2));
        let w = &b.workers.as_ref().unwrap()[0];
        assert_eq!(
            (w.switch.as_deref(), w.reason.as_deref(), w.path.as_deref()),
            (Some("on"), Some("locked"), Some("wifi"))
        );
        assert_eq!(
            b.machines_at,
            Some(parse_ts("2026-12-07T14:32:00+08:00").unwrap())
        );
        let m = &b.machines.as_ref().unwrap()[0];
        assert_eq!(
            (
                m.name.as_str(),
                m.role.as_deref(),
                m.load,
                m.cpu_pct,
                m.mem_free_pct,
                m.running,
                m.max_jobs,
                m.waiting
            ),
            (
                "host",
                Some("host"),
                Some(4.1),
                Some(41.0),
                Some(38.0),
                Some(1),
                Some(2),
                Some(0)
            )
        );
        let mj = &m.jobs.as_ref().unwrap()[0];
        assert_eq!(
            (
                mj.id.as_deref(),
                mj.label.as_deref(),
                mj.cmd.as_deref(),
                mj.auto
            ),
            (Some("j1"), Some("render"), Some("ffmpeg"), Some(true))
        );
        assert_eq!(
            mj.since,
            Some(parse_ts("2026-12-07T14:30:00+08:00").unwrap())
        );
        let hv = &m.heavy.as_ref().unwrap()[0];
        assert_eq!(
            (hv.name.as_str(), hv.cpu_pct, hv.pgid),
            ("node", Some(180.0), Some(7))
        );
        assert_eq!(
            hv.since,
            Some(parse_ts("2026-12-07T14:31:00+08:00").unwrap())
        );
        let m2 = &b.machines.as_ref().unwrap()[1];
        assert_eq!(
            (m2.latency_ms, m2.iface.as_deref()),
            (Some(12.5), Some("Wi-Fi"))
        );
        let q = &b.queue.as_ref().unwrap()[0];
        assert_eq!((q.id.as_str(), q.pos), ("q1", 1));
        assert_eq!(q.workers, ["a"]);
        let s = &b.sessions.as_ref().unwrap()[0];
        assert_eq!(
            (
                s.profile.as_str(),
                s.alias.as_deref(),
                s.chat.as_deref(),
                s.kind.as_deref(),
                s.title.as_deref(),
                s.messages,
                s.link.as_deref()
            ),
            (
                "enterprise",
                Some("Nova"),
                Some("PerumNet Enterprise Agents"),
                Some("group"),
                Some("Kanban"),
                Some(336),
                None
            )
        );
        // worker copy: readOnly required; strips action fields, usage, quota, sessions
        let wc = Board::worker_copy(Some(raw)).unwrap();
        assert_eq!((wc.read_only, wc.truncated), (Some(true), Some(true)));
        assert!(
            wc.cards[0].open.is_none()
                && wc.cards[0].actions.is_none()
                && wc.cards[0].chat.is_none()
                && wc.cards[0].ask.is_none()
        );
        assert_eq!(wc.cards[0].subs, Some(2));
        assert!(wc.usage.is_none() && wc.quota.is_none() && wc.sessions.is_none());
        assert!(wc.machines.is_some() && wc.queue.is_some());
        let no_ro = String::from_utf8(raw.to_vec())
            .unwrap()
            .replace(r#""readOnly":true,"#, "");
        assert!(Board::worker_copy(Some(no_ro.as_bytes())).is_none());
        assert!(
            Board::worker_copy(Some(
                br#"{"ts":"2026-12-07T14:32:00+08:00","sources":[],"cards":[],"readOnly":false}"#
            ))
            .is_none()
        );
        assert!(Board::worker_copy(None).is_none());
        assert!(Board::worker_copy(Some(b"{")).is_none());
        // an older board without v1.4 fields still decodes
        let old = Board::decode(br#"{"ts":"2026-12-07T14:32:00+08:00","sources":[],"cards":[]}"#)
            .unwrap();
        assert!(
            old.read_only.is_none()
                && old.truncated.is_none()
                && old.machines.is_none()
                && old.machines_at.is_none()
                && old.queue.is_none()
                && old.sessions.is_none()
                && old.wait_minutes.is_none()
        );
    }

    #[test]
    fn card_when_groups_and_stale_follow_board_swift() {
        let bd = Demo::board().unwrap();
        let ts = bd.ts;
        let mut c = bd.cards("decide")[0].clone();
        c.stale = None;
        c.subs = None;
        c.since = Some(ts - (3 * 3600 + 10 * 60));
        assert_eq!(
            card_when(&c, ts),
            ("waiting 3 h 10 min".into(), Some(Tone::Warn))
        );
        c.stale = Some(true);
        c.since = Some(ts - 9 * 86400);
        assert_eq!(card_when(&c, ts).0, "Stale · waiting 9 days");
        c.stale = None;
        c.state = "stuck".into();
        for (reason, tone) in [
            (Some("failed"), Tone::Fail),
            (Some("expired"), Tone::Warn),
            (Some("blocked"), Tone::Fail),
            (None, Tone::Fail),
        ] {
            c.reason = reason.map(String::from);
            assert_eq!(card_when(&c, ts).1, Some(tone), "{reason:?}");
        }
        c.reason = Some("failed".into());
        c.exit = Some(3);
        assert_eq!(card_when(&c, ts).0, "Failed · exit 3");
        c.state = "working".into();
        c.subs = Some(2);
        assert_eq!(
            card_when(&c, ts),
            (
                format!("since {} · 2 sub-agents", hm(c.since.unwrap())),
                None
            )
        );

        // working: host first, then workers in config order, empty machines dropped
        let w = bd.cards("working");
        let groups = bd.machine_groups(&w);
        let names: Vec<&str> = groups.iter().map(|(m, _)| m.as_str()).collect();
        assert_eq!(names.first(), Some(&"host"));
        assert_eq!(groups.iter().map(|(_, g)| g.len()).sum::<usize>(), w.len());
        assert!(groups.iter().all(|(_, g)| !g.is_empty()));
        let cfg: Vec<&str> = bd
            .workers
            .iter()
            .flatten()
            .map(|w| w.name.as_str())
            .collect();
        let pos: Vec<usize> = names[1..]
            .iter()
            .filter_map(|n| cfg.iter().position(|c| c == n))
            .collect();
        assert!(pos.windows(2).all(|p| p[0] < p[1]));

        let stale = bd.stale_cards();
        assert!(!stale.is_empty() && stale.iter().all(|c| c.stale == Some(true)));
        assert!(stale.windows(2).all(|p| p[0].since <= p[1].since));
        let chat = bd.sources.iter().find(|s| s.name == "hermes-chat").unwrap();
        assert_eq!(bd.source_name(chat), "Hermes chat");
        assert_eq!(column_title("stuck"), "Stuck or missed");
        assert_eq!(column_empty("decide"), "Nothing is waiting for you.");
    }

    #[test]
    fn delegation_fields_decode_and_drive_when_and_note() {
        use crate::model::parse_ts;
        let card = |extra: &str| {
            let raw = format!(
                r#"{{"ts":"2026-12-22T17:03:00+08:00","sources":[],"cards":[{{"id":"hermes-delegation:leo:deleg_b09f3389/1","source":"hermes-delegation","harness":"Hermes subagent","agent":"leo","machine":"host","title":"T","state":"working","since":"2026-12-22T15:17:35+08:00","reason":null,"exit":null,"open":["open","-t","/x/task-1.log"]{extra}}}]}}"#
            );
            Board::decode(raw.as_bytes()).unwrap().cards.remove(0)
        };
        let ts = parse_ts("2026-12-22T17:03:00+08:00").unwrap();
        let mut c = card(
            r#","lastAt":"2026-12-22T17:00:00+08:00","tool":"terminal","summary":"  done ok  ""#,
        );
        assert_eq!(c.last_at, Some(ts - 180));
        assert_eq!(c.tool.as_deref(), Some("terminal"));
        // an older card without the new fields still decodes, with none of them
        let old = card("");
        assert!(old.last_at.is_none() && old.tool.is_none() && old.summary.is_none());
        assert_eq!(card_note(&old, ts), None);
        assert_eq!(
            card_when(&old, ts).0,
            format!("since {}", hm(old.since.unwrap()))
        );

        // §3a: working + lastAt also shows the run time since `since`
        assert_eq!(
            card_when(&c, ts),
            (format!("since {} · 1 h 45 min", hm(c.since.unwrap())), None)
        );
        // §3b: last activity on working and silent cards
        assert_eq!(card_note(&c, ts).as_deref(), Some("3 min ago · terminal"));
        c.last_at = Some(ts - 59);
        assert_eq!(card_note(&c, ts).as_deref(), Some("just now · terminal"));
        c.last_at = Some(ts - 180);
        c.tool = Some(" ".into());
        assert_eq!(card_note(&c, ts).as_deref(), Some("3 min ago"));
        c.tool = None;
        assert_eq!(card_note(&c, ts).as_deref(), Some("3 min ago"));
        c.tool = Some("terminal".into());
        c.state = "stuck".into();
        c.reason = Some("silent".into());
        assert_eq!(card_note(&c, ts).as_deref(), Some("3 min ago · terminal"));
        // done or failed: the summary as is, edge spaces kept
        c.reason = Some("failed".into());
        assert_eq!(card_note(&c, ts).as_deref(), Some("  done ok  "));
        assert_eq!(card_when(&c, ts), ("Failed".into(), Some(Tone::Fail)));
        c.exit = Some(3);
        assert_eq!(card_when(&c, ts).0, "Failed · exit 3");
        c.state = "done".into();
        c.reason = None;
        assert_eq!(card_note(&c, ts).as_deref(), Some("  done ok  "));
        c.summary = Some(" \n ".into());
        assert_eq!(card_note(&c, ts), None);
        c.summary = None;
        assert_eq!(card_note(&c, ts), None);
        // other states never get a line
        c.state = "decide".into();
        c.summary = Some("x".into());
        assert_eq!(card_note(&c, ts), None);
    }

    #[test]
    fn machines_sessions_follow_machines_swift() {
        // U128b (Model.swift selftest): who first, then title and message count
        let s =
            |alias: Option<&str>, kind: Option<&str>, chat: Option<&str>, link: Option<&str>| {
                Session {
                    profile: "enterprise".into(),
                    alias: alias.map(String::from),
                    chat: chat.map(String::from),
                    kind: kind.map(String::from),
                    title: Some("Kanban".into()),
                    messages: Some(336),
                    link: link.map(String::from),
                }
            };
        let g = s(
            Some("Nova"),
            Some("group"),
            Some("PerumNet Enterprise Agents"),
            None,
        );
        assert_eq!(
            g.who(),
            "Nova (enterprise) · Group: PerumNet Enterprise Agents"
        );
        assert_eq!(g.what(), "Kanban · 336 messages");
        assert_eq!(
            s(None, Some("dm"), None, None).who(),
            "enterprise · Private chat"
        );
        assert_eq!(s(Some(""), None, None, None).who(), "enterprise");
        let mut no_title = g.clone();
        no_title.title = None;
        assert_eq!(no_title.what(), "336 messages");
        for (link, ok) in [
            ("https://t.me/nova_bot", true),
            ("https://t.me/nova_bot/42", true),
            ("https://t.me/abc", false),
            ("https://t.me/nova_bot?start=x", false),
            ("https://t.me/nova_bot#x", false),
            ("https://t.me/nova_bot/4x", false),
            ("https://t.me.evil.com/nova_bot", false),
            ("https://u@t.me/nova_bot", false),
            ("https://t.me:8443/nova_bot", false),
            ("http://t.me/nova_bot", false),
        ] {
            assert_eq!(
                s(None, None, None, Some(link)).tg_link().is_some(),
                ok,
                "{link}"
            );
        }

        // old board without machines[]: host + workers[] without numbers
        let old = Board::decode(
            br#"{"ts":"2026-11-29T14:32:00+08:00","host":{"title":"Mac mini","kind":"mini"},"sources":[],"cards":[],
              "workers":[{"name":"macbook-pro","title":"MacBook Pro","kind":"laptop","switch":"on","path":"cable","up":"up"},
                         {"name":"mac-studio","title":"Mac Studio","kind":"studio","switch":"on","path":"lan","up":"up"},
                         {"name":"macbook-air","title":"MacBook Air","kind":"laptop","switch":"off","path":"vpn","up":"off"}]}"#,
        )
        .unwrap();
        let old_cells = old.cells();
        let old_names: Vec<&str> = old_cells.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(
            old_names,
            ["host", "macbook-pro", "mac-studio", "macbook-air"]
        );
        assert_eq!(
            old_cells.iter().map(Machine::st).collect::<Vec<_>>(),
            [MSt::Up, MSt::Up, MSt::Up, MSt::Off]
        );
        assert_eq!(old_cells[1].role_text(), "worker · Thunderbolt");
        assert_eq!(old_cells[3].role_text(), "worker · switched off");
        assert_eq!(old.cell_value(&old_cells[3]), "no numbers, Not taking jobs");

        // demo fixture has machines + machinesAt: CPU/RAM numbers show, no endless "Reading machines…"
        let bd = Demo::board().unwrap();
        assert_eq!(bd.machines_at, Some(bd.ts));
        let cells = bd.cells();
        let names: Vec<&str> = cells.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["host", "macbook-pro", "mac-studio", "macbook-air"]);
        assert!(cells[0].is_host() && cells[0].title.as_deref() == Some("Mac mini"));
        assert_eq!(
            cells.iter().map(Machine::st).collect::<Vec<_>>(),
            [MSt::Up, MSt::Up, MSt::Up, MSt::Off]
        );
        assert_eq!(cells[1].role_text(), "worker · Thunderbolt · 0.4 ms");
        assert_eq!(cells[3].role_text(), "worker · switched off");
        assert_eq!(
            bd.cell_value(&cells[0]),
            "Load 4.1, CPU 41%, Memory free 38%, 2 agents working"
        );
        assert_eq!(
            bd.cell_value(&cells[1]),
            "Load 2.3, CPU 23%, Memory free 46%, 1 of 2 jobs, render promo, 4 min 0 s"
        );
        assert_eq!(bd.cell_value(&cells[3]), "no numbers, Not taking jobs");
        // demo: docs + backend work on the host, the Sidekick job does not count
        assert_eq!(bd.host_agents(), 2);
        assert_eq!(bd.agents_text(true), "2 agents working");

        // machines[] wins; state, switch wish, link, slots, VoiceOver value
        let raw = br#"{"ts":"2026-12-07T14:32:00+08:00","sources":[],"cards":[],
          "machinesAt":"2026-12-07T14:32:00+08:00",
          "machines":[
            {"name":"host","role":"host","load":4.14,"cpuPct":40.6,"memFreePct":38,
             "jobs":[{"label":"render","cmd":"ffmpeg","since":"2026-12-07T14:30:00+08:00","auto":true}],
             "heavy":[{"name":"node","cpuPct":180,"since":"2026-12-07T14:31:00+08:00"},{"name":"cc","cpuPct":320}]},
            {"name":"a","role":"worker","up":"up","switch":"on","path":"lan","iface":"Wi-Fi","latencyMs":2.46,"running":2,"maxJobs":2,"waiting":3},
            {"name":"b","role":"worker","up":"down","switch":"off","reason":"locked"},
            {"name":"c","role":"worker","up":"off","switch":"off","reason":"manual"},
            {"name":"d","role":"worker","up":"down","switch":"off","reason":"unreachable","since":"2026-12-07T14:00:00+08:00"}
          ]}"#;
        let b = Board::decode(raw).unwrap();
        let c = b.cells();
        assert_eq!(c.len(), 5);
        assert_eq!(
            c.iter().map(Machine::st).collect::<Vec<_>>(),
            [MSt::Up, MSt::Up, MSt::Locked, MSt::Off, MSt::Down]
        );
        assert_eq!(
            c.iter().map(Machine::wanted).collect::<Vec<_>>(),
            [true, true, true, false, true]
        );
        assert_eq!(c[0].role_text(), "main Mac");
        assert_eq!(c[1].link(), Some(Link::Wifi));
        assert_eq!(c[1].role_text(), "worker · Wi-Fi · 2.5 ms");
        assert_eq!(c[1].role_base(), "worker · Wi-Fi");
        assert_eq!(c[2].role_text(), "Locked · waiting for password");
        assert_eq!(
            c[4].role_text(),
            format!("Unreachable since {}", hm(c[4].since.unwrap()))
        );
        assert_eq!(
            c[1].slot_text(),
            ("2 of 2 jobs · full".into(), Some("3 waiting".into()))
        );
        assert_eq!(fmt_load(c[0].load).as_deref(), Some("4.1"));
        assert_eq!(fmt_pct(c[0].cpu_pct).as_deref(), Some("41"));
        assert_eq!(fmt_cores(Some(180.0)), "1.8");
        let heavy: Vec<&str> = c[0]
            .heavy_sorted()
            .iter()
            .map(|h| h.name.as_str())
            .collect();
        assert_eq!(heavy, ["cc", "node"]);
        let since = |s: &str| hm(crate::model::parse_ts(s).unwrap());
        assert_eq!(
            b.cell_value(&c[0]),
            format!(
                "Load 4.1, CPU 41%, Memory free 38%, 0 agents working, render, 2 min 0 s · auto, Heavy work outside Sidekick: cc, 3.2 cores · since –, Heavy work outside Sidekick: node, 1.8 cores · since {}",
                since("2026-12-07T14:31:00+08:00")
            )
        );
        assert_eq!(
            b.cell_value(&c[1]),
            "no numbers, 2 of 2 jobs · full, 3 waiting"
        );
    }

    #[test]
    fn board_card_fields_chat_url_only_tme_and_action_notes() {
        let bd = Demo::board().unwrap();
        let ca = bd
            .cards
            .iter()
            .find(|c| c.id == "hermes-kanban:t_ex01")
            .unwrap();
        let cs = bd
            .cards
            .iter()
            .find(|c| c.id == "hermes-kanban:t_ex04")
            .unwrap();
        assert_eq!(ca.main(), Some("answer"));
        assert!(ca.chat_url().is_some());
        assert_eq!(ca.stale, Some(false));
        assert_eq!(cs.main(), Some("resume"));
        assert_eq!(cs.stale, Some(true));
        assert_eq!(bd.stale_days(), 7);
        let mut cx = ca.clone();
        cx.chat = Some("file:///etc/passwd".into());
        assert!(cx.chat_url().is_none());
        assert!(
            bd.cards("working")
                .iter()
                .all(|c| c.main().is_none() && c.acts().is_empty())
        );

        assert_eq!(action_note("ready", "answer", "x").tone, Tone::Ok);
        assert_eq!(action_note("partial", "answer", "x").tone, Tone::Warn);
        assert_eq!(action_note("children", "close", "x").tone, Tone::Fail);
        assert_eq!(action_note("error:boom", "close", "x").text, "boom");
        assert_eq!(
            action_note("partial", "answer", "x").text,
            t("Answer saved, task still blocked. Press Resume.")
        );
        assert_eq!(fmt_days(9 * 86400 + 5), "9 days");
        assert_eq!(fmt_days(10), "1 day");
        assert_eq!(
            wrap_at_last_dot("2 of 2 jobs · full · 3 waiting"),
            "2 of 2 jobs · full\n3 waiting"
        );
        assert_eq!(wrap_at_last_dot("No jobs"), "No jobs");
    }
}
