//! S5 Tools, S6 Settings and S7 Setup without AppKit (wave D4b): the page state, the edit each
//! control makes in a draft, and the S7 steps with their Continue rule (Screens.swift 1.4.5).
use crate::config::{
    BoardOpts, Config, ConfigWorker, Queue, QuotaOpts, Share, Telegram, Tools as ToolOpts,
    UpdateOpts, Web, WorkerOpts, bots, ports, strings, valid_name,
};
use crate::live::{Cancel, LiveRun};
use crate::strings::{t, tf};
use crate::workers::{Doctor, DoctorCheck, SSHResult, ToolsReport, ToolsW};
use std::collections::BTreeMap;

pub const MAC_KINDS: [&str; 6] = [
    "MacBook Air",
    "MacBook Pro",
    "Mac mini",
    "Mac Studio",
    "iMac",
    "Mac Pro",
];
pub const TOOL_KINDS: [&str; 4] = ["brew", "cask", "npm", "uv"];

/// Which draft a control edits: S6 Settings or S7 Setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    Settings,
    Setup,
}

/// One field of a worker block (`WorkerFields`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wf {
    Name,
    Kind,
    Tags,
    MaxJobs,
    Cable,
    Lan,
    Vpn,
}

/// One config value a control edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fk {
    Role,
    DataRoot,
    Share,
    SyncExclude,
    Ports,
    ToolsExclude,
    Poll,
    LongJob,
    WaitMin,
    UpdAuto,
    UpdSync,
    QAuto,
    QMinutes,
    QLow,
    QExclude,
    Summary,
    Lang,
    WebPort,
    WebLogin,
    BoardExclude,
    Bots,
    StaleDays,
    KeepAwake,
    SleepOff,
    W(usize, Wf),
    /// the Telegram bot token field: never part of the config
    Token,
}

/// What a control reports: field text, a stepper value or a picked index, a switch state.
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Text(String),
    Int(i64),
    On(bool),
}

/// Comma lists keep the text as typed (`ListField`); the draft holds the parsed value.
pub fn is_list(k: Fk) -> bool {
    matches!(
        k,
        Fk::SyncExclude
            | Fk::Ports
            | Fk::ToolsExclude
            | Fk::QExclude
            | Fk::BoardExclude
            | Fk::Bots
            | Fk::W(_, Wf::Tags)
    )
}

fn join(v: Option<&Vec<String>>) -> String {
    v.map(|v| v.join(", ")).unwrap_or_default()
}

/// The text a field shows for `k`, as the Swift bindings format it.
pub fn text(c: &Config, k: Fk) -> String {
    match k {
        Fk::DataRoot => c.data_root.clone(),
        Fk::Share => c
            .share
            .as_ref()
            .and_then(|s| s.url.clone())
            .unwrap_or_default(),
        Fk::SyncExclude => join(c.sync_exclude.as_ref()),
        Fk::Ports => c.forward_ports.as_ref().map_or(String::new(), |p| {
            p.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")
        }),
        Fk::ToolsExclude => join(c.tools.as_ref().and_then(|t| t.exclude.as_ref())),
        Fk::QExclude => join(c.quota.as_ref().and_then(|q| q.exclude.as_ref())),
        Fk::Summary => c
            .telegram
            .as_ref()
            .and_then(|t| t.summary_time.clone())
            .unwrap_or_default(),
        Fk::WebPort => c
            .web
            .as_ref()
            .and_then(|w| w.port)
            .map_or(String::new(), |p| p.to_string()),
        Fk::BoardExclude => join(c.board.as_ref().and_then(|b| b.exclude.as_ref())),
        Fk::Bots => c
            .board
            .as_ref()
            .and_then(|b| b.bots.as_ref())
            .map_or(String::new(), |m| {
                m.iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            }),
        Fk::W(i, f) => {
            let Some(w) = c.workers.as_ref().and_then(|ws| ws.get(i)) else {
                return String::new();
            };
            match f {
                Wf::Name => w.name.clone(),
                Wf::Tags => join(w.tags.as_ref()),
                Wf::Cable => w.cable.clone().unwrap_or_default(),
                Wf::Lan => w.lan.clone(),
                Wf::Vpn => w.vpn.clone().unwrap_or_default(),
                Wf::Kind | Wf::MaxJobs => String::new(),
            }
        }
        _ => String::new(),
    }
}

/// After a render: the text a field must show instead of `typed`, if any. A list keeps what was
/// typed while it parses to the draft's value; other fields follow the draft (a Revert, a move).
pub fn resync(c: &Config, k: Fk, typed: &str) -> Option<String> {
    let want = text(c, k);
    let same = if is_list(k) {
        let mut tmp = c.clone();
        set(&mut tmp, k, Val::Text(typed.to_string()));
        text(&tmp, k) == want
    } else {
        typed == want
    };
    (!same).then_some(want)
}

fn int(v: &Val) -> i64 {
    match v {
        Val::Int(i) => *i,
        Val::On(b) => *b as i64,
        Val::Text(s) => s.trim().parse().unwrap_or(0),
    }
}

fn on(v: &Val) -> bool {
    match v {
        Val::On(b) => *b,
        _ => int(v) != 0,
    }
}

/// Applies one control's value to the draft (the Swift `Binding` setters). Text that leaves the
/// field's value as it is changes nothing, so typing and deleting does not mark the draft dirty.
pub fn set(c: &mut Config, k: Fk, v: Val) {
    if let Val::Text(s) = &v
        && !is_list(k)
        && text(c, k) == *s
    {
        return;
    }
    let s = match &v {
        Val::Text(s) => s.clone(),
        _ => String::new(),
    };
    // a list only takes a parse that differs from what it holds (`ListField.onChange`)
    macro_rules! list {
        ($slot:expr, $parse:expr) => {{
            let p = $parse;
            if *$slot != p {
                *$slot = p;
            }
        }};
    }
    match k {
        Fk::Role => c.role = if int(&v) == 1 { "worker" } else { "host" }.into(),
        Fk::DataRoot => c.data_root = s,
        Fk::Share => c.share = Some(Share { url: Some(s) }),
        Fk::SyncExclude => list!(&mut c.sync_exclude, strings(&s)),
        Fk::Ports => list!(&mut c.forward_ports, ports(&s)),
        Fk::ToolsExclude => {
            let p = strings(&s);
            if c.tools.as_ref().and_then(|t| t.exclude.clone()) != p {
                let versions = c.tools.take().and_then(|t| t.versions);
                c.tools = Some(ToolOpts {
                    exclude: p,
                    versions,
                });
            }
        }
        Fk::Poll => c.poll_seconds = int(&v).clamp(10, 300) as u64,
        Fk::LongJob => c.notify.long_job_seconds = int(&v),
        Fk::WaitMin => {
            c.queue = Some(Queue {
                wait_minutes: Some(int(&v)),
            })
        }
        Fk::UpdAuto => c.update.get_or_insert_with(UpdateOpts::default).auto = Some(on(&v)),
        Fk::UpdSync => {
            c.update
                .get_or_insert_with(UpdateOpts::default)
                .sync_workers = Some(on(&v))
        }
        Fk::QAuto => c.quota.get_or_insert_with(QuotaOpts::default).auto = Some(on(&v)),
        Fk::QMinutes => c.quota.get_or_insert_with(QuotaOpts::default).minutes = Some(int(&v)),
        Fk::QLow => c.quota.get_or_insert_with(QuotaOpts::default).low_pct = Some(int(&v)),
        Fk::QExclude => {
            let p = strings(&s);
            if c.quota.as_ref().and_then(|q| q.exclude.clone()) != p {
                c.quota.get_or_insert_with(QuotaOpts::default).exclude = p;
            }
        }
        Fk::Summary => {
            c.telegram
                .get_or_insert_with(Telegram::default)
                .summary_time = Some(s)
        }
        Fk::Lang => {
            c.telegram.get_or_insert_with(Telegram::default).lang =
                (int(&v) == 1).then(|| "id".into())
        }
        Fk::WebPort => c.web.get_or_insert_with(Web::default).port = s.trim().parse().ok(),
        Fk::WebLogin => c.web.get_or_insert_with(Web::default).login = Some(on(&v)),
        Fk::BoardExclude => {
            let p = strings(&s);
            if c.board.as_ref().and_then(|b| b.exclude.clone()) != p {
                c.board.get_or_insert_with(BoardOpts::default).exclude = p;
            }
        }
        Fk::Bots => {
            let p = bots(&s);
            if c.board.as_ref().and_then(|b| b.bots.clone()) != p {
                c.board.get_or_insert_with(BoardOpts::default).bots = p;
            }
        }
        Fk::StaleDays => {
            let d = int(&v);
            c.board.get_or_insert_with(BoardOpts::default).stale_days = (d != 7).then_some(d);
        }
        Fk::KeepAwake => c.worker.get_or_insert_with(WorkerOpts::default).keep_awake = Some(on(&v)),
        // segmented: 0 = Automatic (disableSleep on), 1 = Off
        Fk::SleepOff => {
            c.worker
                .get_or_insert_with(WorkerOpts::default)
                .disable_sleep = Some(int(&v) == 0)
        }
        Fk::Token => {}
        Fk::W(i, f) => {
            let Some(w) = c.workers.as_mut().and_then(|ws| ws.get_mut(i)) else {
                return;
            };
            match f {
                Wf::Name => w.name = s,
                Wf::Kind => {
                    let i = int(&v);
                    w.kind = (i > 0)
                        .then(|| MAC_KINDS.get(i as usize - 1).map(|k| k.to_string()))
                        .flatten();
                }
                Wf::Tags => list!(&mut w.tags, strings(&s)),
                Wf::MaxJobs => w.max_jobs = Some(int(&v).clamp(1, 8)),
                Wf::Cable => w.cable = Some(s),
                Wf::Lan => w.lan = s,
                Wf::Vpn => w.vpn = Some(s),
            }
        }
    }
}

/// Index of a worker's Mac in the picker: 0 = Not set.
pub fn kind_index(w: &ConfigWorker) -> usize {
    w.kind
        .as_deref()
        .and_then(|k| MAC_KINDS.iter().position(|m| *m == k))
        .map_or(0, |i| i + 1)
}

/// Header of a worker block in S6: "New worker", "name · kind" or the name.
pub fn worker_header(w: &ConfigWorker) -> String {
    if w.name.is_empty() {
        t("New worker")
    } else {
        match &w.kind {
            Some(k) => format!("{} · {k}", w.name),
            None => w.name.clone(),
        }
    }
}

pub fn name_bad(w: &ConfigWorker) -> bool {
    !w.name.is_empty() && !valid_name(&w.name)
}

/// `^([01][0-9]|2[0-3]):[0-5][0-9]$`
pub fn summary_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 2 || c.is_ascii_digit())
        && (b[0] < b'2' || (b[0] == b'2' && b[1] <= b'3'))
        && b[3] <= b'5'
}

pub fn summary_bad(c: &Config) -> bool {
    let s = text(c, Fk::Summary);
    !s.is_empty() && !summary_ok(&s)
}

pub fn web_port_bad(c: &Config) -> bool {
    c.web
        .as_ref()
        .and_then(|w| w.port)
        .is_some_and(|p| !(1024..=65535).contains(&p))
}

pub fn login_needs_port(c: &Config) -> bool {
    c.web
        .as_ref()
        .is_some_and(|w| w.login == Some(true) && w.port.is_none())
}

pub fn quota_exclude_bad(c: &Config) -> bool {
    c.quota
        .as_ref()
        .and_then(|q| q.exclude.as_ref())
        .is_some_and(|e| {
            e.iter()
                .any(|s| !["codex", "claude", "openrouter"].contains(&s.as_str()))
        })
}

// ---- S5 Tools ----

/// S5 page state (`ToolsPage` @State).
#[derive(Debug, Default)]
pub struct Tools {
    pub report: Option<ToolsReport>,
    pub error: Option<String>,
    pub worker: Option<String>,
    pub live: LiveRun,
    pub syncing: String,
    pub cancel: Option<Cancel>,
}

impl Tools {
    /// The picked worker, else the first.
    pub fn current(&self) -> Option<&ToolsW> {
        let r = self.report.as_ref()?;
        r.workers
            .iter()
            .find(|w| Some(&w.name) == self.worker.as_ref())
            .or_else(|| r.workers.first())
    }

    pub fn done(&mut self, r: Result<ToolsReport, String>) {
        match r {
            Ok(rep) => {
                self.report = Some(rep);
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }
}

pub fn missing_count(w: &ToolsW) -> usize {
    w.missing
        .as_ref()
        .map_or(0, |m| m.values().map(Vec::len).sum())
}

/// Released (`off manual`) comes back with `switch <w> on`; anything else is checked again.
pub fn revive_args(w: &ToolsW) -> Vec<String> {
    if w.state.starts_with("off manual") {
        vec!["switch".into(), w.name.clone(), "on".into()]
    } else {
        vec!["check".into(), w.name.clone()]
    }
}

// ---- S6 Settings ----

/// S6 page state (`SettingsPage`, `TelegramSection`, `WorkerSelf` @State).
#[derive(Debug, Default)]
pub struct Settings {
    pub saved: Option<Config>,
    pub draft: Config,
    pub error: Option<String>,
    pub saved_at: Option<i64>,
    pub login: bool,
    pub login_note: Option<String>,
    /// Telegram bot token as typed: sent once on stdin, never stored or read back
    pub token: String,
    pub tg_result: Option<(bool, String)>,
    pub suhu_note: Option<String>,
    pub rule_note: Option<String>,
}

impl Settings {
    /// Page opened: an unsaved edit outlives a page switch (review T6 A-3); otherwise the file wins.
    pub fn open(&mut self, c: Config) {
        if self.saved.is_none() || !self.dirty() {
            self.draft = c.clone();
        }
        self.saved = Some(c);
    }

    pub fn dirty(&self) -> bool {
        self.saved.as_ref() != Some(&self.draft)
    }

    pub fn revert(&mut self) {
        if let Some(s) = &self.saved {
            self.draft = s.clone();
        }
        self.error = None;
    }

    pub fn saved_done(&mut self, r: Result<(Config, i64), String>) {
        match r {
            Ok((c, at)) => {
                self.saved = Some(c.clone());
                self.draft = c;
                self.saved_at = Some(at);
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn telegram_done(&mut self, verb: &str, r: Result<String, String>) {
        if r.is_ok() && verb == "set" {
            self.token.clear();
        }
        self.tg_result = Some(match r {
            Ok(t) => (true, t),
            Err(e) => (false, e),
        });
    }

    /// Swaps worker `i` with `i + d` when both exist.
    pub fn move_worker(&mut self, i: usize, d: isize) {
        let Some(ws) = self.draft.workers.as_mut() else {
            return;
        };
        let j = i as isize + d;
        if i < ws.len() && j >= 0 && (j as usize) < ws.len() {
            ws.swap(i, j as usize);
        }
    }

    /// Footer text left of Revert/Save, and whether it is an error.
    pub fn footer(&self, hm: impl Fn(i64) -> String) -> Option<(String, bool)> {
        if let Some(e) = &self.error {
            Some((e.clone(), true))
        } else if let (Some(at), false) = (self.saved_at, self.dirty()) {
            Some((
                tf(
                    "Saved %@. The previous file is kept as config.json.bak.",
                    &[&hm(at)],
                ),
                false,
            ))
        } else if self.dirty() {
            Some((t("Unsaved changes"), false))
        } else {
            None
        }
    }
}

// ---- S7 Setup ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Role,
    Workers,
    Data,
    Ports,
    Done,
}

impl Step {
    /// `-setupStep` values, as 1.4.5.
    pub fn parse(s: &str) -> Option<Step> {
        Some(match s {
            "role" => Step::Role,
            "workers" => Step::Workers,
            "data" => Step::Data,
            "ports" => Step::Ports,
            "done" => Step::Done,
            _ => return None,
        })
    }
}

/// A worker Mac has no workers and no forwarded ports to set up.
pub fn steps(role: &str) -> Vec<Step> {
    if role == "host" {
        vec![
            Step::Role,
            Step::Workers,
            Step::Data,
            Step::Ports,
            Step::Done,
        ]
    } else {
        vec![Step::Role, Step::Data, Step::Done]
    }
}

/// S7 state (`SetupView` @State).
#[derive(Debug, Clone)]
pub struct Setup {
    pub step: Step,
    pub draft: Config,
    pub doctor: Option<Doctor>,
    pub error: Option<String>,
    pub saved: bool,
}

impl Setup {
    pub fn new(step: Option<&str>) -> Setup {
        Setup {
            step: step.and_then(Step::parse).unwrap_or(Step::Role),
            draft: Config {
                workers: Some(vec![ConfigWorker::default()]),
                ..Config::default()
            },
            doctor: None,
            error: None,
            saved: false,
        }
    }

    pub fn steps(&self) -> Vec<Step> {
        steps(&self.draft.role)
    }

    pub fn index(&self) -> usize {
        self.steps()
            .iter()
            .position(|s| *s == self.step)
            .unwrap_or(0)
    }

    /// Continue/Back: the step changes and its doctor result and error go (`onChange(of: step)`).
    /// True when it arrived at the last step, which runs the check at once.
    pub fn go(&mut self, d: isize) -> bool {
        let steps = self.steps();
        let i = self.index() as isize + d;
        if i < 0 || i as usize >= steps.len() {
            return false;
        }
        self.step = steps[i as usize];
        self.doctor = None;
        self.error = None;
        self.step == Step::Done
    }

    pub fn doctor_done(&mut self, r: Result<Doctor, String>) {
        match r {
            Ok(d) => self.doctor = Some(d),
            Err(e) => self.error = Some(e),
        }
    }

    pub fn save_check_done(&mut self, r: Result<Result<Doctor, String>, String>) {
        match r {
            Err(e) => self.error = Some(e),
            Ok(d) => {
                self.saved = true;
                self.doctor = None;
                match d {
                    Ok(d) => self.doctor = Some(d),
                    Err(e) => self.error = Some(e),
                }
            }
        }
    }

    /// What is saved: a worker Mac keeps no workers and no share.
    pub fn final_draft(&self) -> Config {
        let mut c = self.draft.clone();
        if c.role != "host" {
            c.workers = None;
            c.share = None;
        }
        c
    }

    fn lan_ok(w: &ConfigWorker, ssh: &BTreeMap<String, SSHResult>) -> bool {
        ssh.get(w.lan.trim()).is_some_and(|r| r.ok)
    }

    fn names_ok(&self) -> bool {
        let ws = self.draft.workers.as_deref().unwrap_or(&[]);
        let names: Vec<&str> = ws.iter().map(|w| w.name.trim()).collect();
        let mut uniq = names.clone();
        uniq.sort_unstable();
        uniq.dedup();
        uniq.len() == names.len() && names.iter().all(|n| valid_name(n))
    }

    /// Continue needs the step's test to be green (DBD v1 §5 S7); ports are optional.
    pub fn can_continue(&self, ssh: &BTreeMap<String, SSHResult>) -> bool {
        match self.step {
            Step::Role | Step::Ports | Step::Done => true,
            Step::Workers => {
                let ws = self.draft.workers.as_deref().unwrap_or(&[]);
                !ws.is_empty() && self.names_ok() && ws.iter().all(|w| Self::lan_ok(w, ssh))
            }
            Step::Data => self
                .doctor
                .as_ref()
                .is_some_and(|d| d.checks.iter().any(|c| data_check(c) && c.ok)),
        }
    }

    /// One line next to Continue when it is off, so the user knows what is missing.
    pub fn blocker(&self, ssh: &BTreeMap<String, SSHResult>) -> Option<String> {
        if self.can_continue(ssh) {
            return None;
        }
        match self.step {
            Step::Workers => {
                if !self.names_ok() {
                    return Some(t("Give every worker its own name first."));
                }
                self.draft
                    .workers
                    .iter()
                    .flatten()
                    .find(|w| !Self::lan_ok(w, ssh))
                    .map(|w| tf("Test the LAN alias of %@ first.", &[&w.name]))
            }
            Step::Data => Some(t("Test the folder first.")),
            _ => None,
        }
    }

    pub fn title(&self) -> String {
        t(match self.step {
            Step::Role => "Which Mac is this?",
            Step::Workers => "Workers",
            Step::Data => "Data folder",
            Step::Ports => "Forwarded ports",
            Step::Done => "Check and save",
        })
    }

    pub fn lead(&self) -> String {
        t(match self.step {
            Step::Role => {
                "The host is the Mac you work on. It sends heavy jobs to the workers and takes them back when a worker leaves."
            }
            Step::Workers => {
                "One block per worker. Each alias is a Host in ~/.ssh/config with key login. The LAN alias is required and must pass Test."
            }
            Step::Data => {
                "Jobs only run from inside this folder, so results always land on the drive you choose. Workers need the same path."
            }
            Step::Ports => {
                "Optional. Ports on this Mac that jobs on a worker should reach as 127.0.0.1, for example a local model proxy."
            }
            Step::Done => {
                "Sidekick saves the config, then runs `sidekick doctor`. Anything that fails comes with one fix."
            }
        })
    }

    /// The doctor rows a step shows.
    pub fn checks(&self) -> Vec<&DoctorCheck> {
        let Some(d) = &self.doctor else {
            return Vec::new();
        };
        d.checks
            .iter()
            .filter(|c| match self.step {
                Step::Data => data_check(c),
                Step::Ports => c.check.starts_with("port ") || c.check == "remote login",
                Step::Done => true,
                _ => false,
            })
            .collect()
    }

    /// Last step: the line under the doctor rows ("ready" only once the file is written, T6 A-4).
    pub fn summary(&self) -> Option<String> {
        let d = self.doctor.as_ref()?;
        Some(t(match (d.ok, self.saved) {
            (true, true) => "Everything passed. Sidekick is ready.",
            (true, false) => "Everything passed. Save to finish.",
            (false, true) => "Saved. Fix the items marked above, then check again.",
            (false, false) => "Fix the items marked above, or save now and fix them later.",
        }))
    }
}

fn data_check(c: &DoctorCheck) -> bool {
    c.target == "host" && c.check.starts_with("dataRoot")
}

/// Everything the three D4b pages keep between renders.
#[derive(Debug, Default)]
pub struct Forms {
    pub tools: Tools,
    pub settings: Settings,
    pub setup: Option<Setup>,
    /// the fix whose Copy button shows a checkmark for 1.5 s
    pub copied: Option<String>,
}

impl Forms {
    pub fn draft(&mut self, f: Form) -> Option<&mut Config> {
        match f {
            Form::Settings => Some(&mut self.settings.draft),
            Form::Setup => self.setup.as_mut().map(|s| &mut s.draft),
        }
    }

    pub fn draft_ref(&self, f: Form) -> Option<&Config> {
        match f {
            Form::Settings => Some(&self.settings.draft),
            Form::Setup => self.setup.as_ref().map(|s| &s.draft),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ssh(alias: &str, ok: bool) -> (String, SSHResult) {
        (
            alias.into(),
            SSHResult {
                alias: alias.into(),
                ok,
                error: None,
                fix: None,
            },
        )
    }

    #[test]
    fn edits_follow_the_swift_bindings() {
        let mut c = Config {
            workers: Some(vec![ConfigWorker::default()]),
            tools: Some(ToolOpts {
                exclude: None,
                versions: Some(serde_json::json!({"brew": 1})),
            }),
            ..Config::default()
        };
        set(&mut c, Fk::Role, Val::Int(1));
        assert_eq!(c.role, "worker");
        set(&mut c, Fk::W(0, Wf::Name), Val::Text("mb".into()));
        set(&mut c, Fk::W(0, Wf::Kind), Val::Int(2));
        set(&mut c, Fk::W(0, Wf::Tags), Val::Text("render, , 3d".into()));
        set(&mut c, Fk::W(0, Wf::MaxJobs), Val::Int(12));
        let w = &c.workers.as_ref().unwrap()[0];
        assert_eq!(
            (w.name.as_str(), w.kind.as_deref(), w.max_jobs),
            ("mb", Some("MacBook Pro"), Some(8))
        );
        assert_eq!(w.tags, Some(vec!["render".into(), "3d".into()]));
        assert_eq!(kind_index(w), 2);
        // the CLI-owned versions stay when the exclude list changes
        set(&mut c, Fk::ToolsExclude, Val::Text("docker, nginx".into()));
        let t = c.tools.as_ref().unwrap();
        assert_eq!(t.exclude, Some(vec!["docker".into(), "nginx".into()]));
        assert!(t.versions.is_some());
        set(&mut c, Fk::Bots, Val::Text("infra=@MyBot, x".into()));
        assert_eq!(text(&c, Fk::Bots), "infra=MyBot");
        set(&mut c, Fk::StaleDays, Val::Int(7));
        assert_eq!(c.board.as_ref().unwrap().stale_days, None);
        set(&mut c, Fk::SleepOff, Val::Int(1));
        assert!(!c.sleep_off());
        set(&mut c, Fk::Lang, Val::Int(0));
        assert_eq!(c.telegram.as_ref().unwrap().lang, None);
        set(&mut c, Fk::WebPort, Val::Text(" 8765 ".into()));
        assert_eq!(c.web.as_ref().unwrap().port, Some(8765));
        set(&mut c, Fk::Poll, Val::Int(5));
        assert_eq!(c.poll_seconds, 10);
    }

    #[test]
    fn typing_back_to_the_saved_value_leaves_the_draft_clean() {
        let saved = Config {
            data_root: "/Volumes/Work".into(),
            ..Config::default()
        };
        let mut s = Settings::default();
        s.open(saved.clone());
        assert_eq!(s.draft, saved, "the first open takes the file");
        set(&mut s.draft, Fk::Share, Val::Text(String::new()));
        set(&mut s.draft, Fk::SyncExclude, Val::Text(" , ".into()));
        assert!(!s.dirty());
        set(&mut s.draft, Fk::DataRoot, Val::Text("/Volumes/W".into()));
        assert!(s.dirty());
        set(
            &mut s.draft,
            Fk::DataRoot,
            Val::Text("/Volumes/Work".into()),
        );
        assert!(!s.dirty());
        set(&mut s.draft, Fk::DataRoot, Val::Text("/Volumes/W".into()));
        assert!(s.dirty());
        assert_eq!(s.footer(|_| "10.00".into()).unwrap().0, "Unsaved changes");
        // a page switch keeps the unsaved draft; Revert brings the file back
        s.open(saved.clone());
        assert_eq!(s.draft.data_root, "/Volumes/W");
        s.revert();
        assert!(!s.dirty());
        s.saved_at = Some(0);
        assert!(
            s.footer(|_| "10.00".into())
                .unwrap()
                .0
                .contains("config.json.bak")
        );
        s.error = Some("bad".into());
        assert_eq!(s.footer(|_| String::new()), Some(("bad".into(), true)));
    }

    #[test]
    fn list_fields_keep_the_typed_text_until_the_draft_moves() {
        let mut c = Config::default();
        set(&mut c, Fk::Ports, Val::Text("20128,  99999, 80".into()));
        assert_eq!(c.forward_ports, Some(vec![20128, 80]));
        assert_eq!(resync(&c, Fk::Ports, "20128,80"), None);
        assert_eq!(resync(&c, Fk::Ports, "1"), Some("20128, 80".into()));
        assert_eq!(resync(&c, Fk::DataRoot, "/x"), Some(String::new()));
    }

    #[test]
    fn validation_lines_match_swift() {
        assert!(summary_ok("21:00") && summary_ok("09:59") && summary_ok("23:59"));
        assert!(!summary_ok("24:00") && !summary_ok("9:00") && !summary_ok("21:60"));
        let mut c = Config::default();
        set(&mut c, Fk::WebLogin, Val::On(true));
        assert!(login_needs_port(&c) && !web_port_bad(&c));
        set(&mut c, Fk::WebPort, Val::Text("80".into()));
        assert!(web_port_bad(&c) && !login_needs_port(&c));
        set(&mut c, Fk::QExclude, Val::Text("codex, gemini".into()));
        assert!(quota_exclude_bad(&c));
        let w = ConfigWorker {
            name: "Mac Book".into(),
            ..ConfigWorker::default()
        };
        assert!(name_bad(&w) && !name_bad(&ConfigWorker::default()));
    }

    #[test]
    fn setup_steps_continue_and_final_draft() {
        let mut s = Setup::new(Some("nope"));
        assert_eq!((s.step, s.steps().len()), (Step::Role, 5));
        assert!(!s.go(-1));
        assert!(!s.go(1));
        assert_eq!(s.step, Step::Workers);
        let mut results = BTreeMap::new();
        assert_eq!(
            s.blocker(&results).as_deref(),
            Some("Give every worker its own name first.")
        );
        set(&mut s.draft, Fk::W(0, Wf::Name), Val::Text("mb".into()));
        set(&mut s.draft, Fk::W(0, Wf::Lan), Val::Text("mb-lan".into()));
        assert_eq!(
            s.blocker(&results).as_deref(),
            Some("Test the LAN alias of mb first.")
        );
        results.extend([ssh("mb-lan", true)]);
        assert!(s.can_continue(&results) && s.blocker(&results).is_none());
        // two workers with one name never pass
        s.draft.workers.as_mut().unwrap().push(ConfigWorker {
            name: "mb".into(),
            lan: "mb-lan".into(),
            ..ConfigWorker::default()
        });
        assert!(!s.can_continue(&results));
        s.draft.workers.as_mut().unwrap().pop();
        s.go(1);
        assert_eq!(
            s.blocker(&results).as_deref(),
            Some("Test the folder first.")
        );
        s.doctor = Some(Doctor {
            ok: true,
            checks: vec![DoctorCheck {
                target: "host".into(),
                check: "dataRoot /Volumes/W".into(),
                ok: true,
                fix: None,
                warn: None,
            }],
        });
        assert!(s.can_continue(&results));
        assert_eq!(s.checks().len(), 1);
        assert!(!s.go(1));
        assert!(s.doctor.is_none(), "a new step drops the old result");
        assert!(s.go(1));
        assert_eq!(s.step, Step::Done);
        // a worker Mac: three steps, and no workers or share in the file
        let mut w = Setup::new(Some("data"));
        set(&mut w.draft, Fk::Role, Val::Int(1));
        set(&mut w.draft, Fk::Share, Val::Text("smb://x/W".into()));
        assert_eq!((w.steps().len(), w.index()), (3, 1));
        let f = w.final_draft();
        assert!(f.workers.is_none() && f.share.is_none());
        assert!(w.go(1));
        w.doctor = Some(Doctor {
            ok: false,
            checks: vec![],
        });
        assert_eq!(
            w.summary().as_deref(),
            Some("Fix the items marked above, or save now and fix them later.")
        );
    }

    #[test]
    fn tools_current_count_and_revive() {
        let mut tl = Tools::default();
        assert!(tl.current().is_none());
        let miss = BTreeMap::from([
            ("brew".to_string(), vec!["ffmpeg".to_string(), "jq".into()]),
            ("npm".to_string(), vec!["x".to_string()]),
        ]);
        tl.report = Some(ToolsReport {
            workers: vec![
                ToolsW {
                    name: "a".into(),
                    state: "on lan".into(),
                    missing: Some(miss),
                },
                ToolsW {
                    name: "b".into(),
                    state: "off manual".into(),
                    missing: None,
                },
            ],
        });
        assert_eq!(tl.current().map(missing_count), Some(3));
        tl.worker = Some("b".into());
        let b = tl.current().unwrap();
        assert_eq!(revive_args(b), ["switch", "b", "on"]);
        tl.worker = Some("gone".into());
        assert_eq!(tl.current().unwrap().name, "a");
    }

    #[test]
    fn settings_moves_workers_within_bounds() {
        let mut s = Settings::default();
        let w = |n: &str| ConfigWorker {
            name: n.into(),
            ..ConfigWorker::default()
        };
        s.draft.workers = Some(vec![w("a"), w("b")]);
        s.move_worker(0, -1);
        s.move_worker(1, 1);
        s.move_worker(0, 1);
        let names: Vec<_> = s
            .draft
            .workers
            .as_ref()
            .unwrap()
            .iter()
            .map(|w| w.name.clone())
            .collect();
        assert_eq!(names, ["b", "a"]);
        assert_eq!(worker_header(&w("")), "New worker");
    }
}
