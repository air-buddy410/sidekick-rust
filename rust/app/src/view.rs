//! What the windows show, without AppKit (wave D3): pages, the S2 keyboard order, the history
//! filter, the window height and the topology geometry of `App.swift` / `Window.swift` / `Theme.swift`.
use crate::board::Tone;
use crate::model::{JobRecord, Outcome, Problem, ProblemKind, hm};
use crate::strings::{t, tf};
use crate::workers::UpdateInfo;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    Board,
    Quota,
    Workers,
    History,
    Tools,
    Settings,
    /// S7 is its own window in 1.4.5; D3 shows it as a placeholder page, never in the sidebar
    Setup,
}

impl Page {
    /// `-open` values, as 1.4.5.
    pub fn parse(s: &str) -> Option<Page> {
        Some(match s {
            "ringkasan" => Page::Overview,
            "papan" => Page::Board,
            "kuota" => Page::Quota,
            "worker" => Page::Workers,
            "riwayat" => Page::History,
            "alat" => Page::Tools,
            "pengaturan" => Page::Settings,
            "setup" => Page::Setup,
            _ => return None,
        })
    }

    pub fn title(self) -> String {
        t(match self {
            Page::Overview => "Overview",
            Page::Board => "Board",
            Page::Quota => "Quota",
            Page::Workers => "Workers",
            Page::History => "History",
            Page::Tools => "Tools",
            Page::Settings => "Settings",
            Page::Setup => "Set up Sidekick",
        })
    }

    /// D-20 order; a worker has no Tools and no Workers page (R15, D-42d).
    pub fn sidebar(worker: bool) -> Vec<Page> {
        [
            Page::Overview,
            Page::Board,
            Page::Quota,
            Page::Workers,
            Page::History,
            Page::Tools,
            Page::Settings,
        ]
        .into_iter()
        .filter(|p| !worker || !matches!(p, Page::Tools | Page::Workers))
        .collect()
    }
}

/// One stop of the S2 arrow-key order (`MenuPanel.entries`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Fix,
    Worker(usize),
    Cancel,
    Release,
    Open,
    Refresh,
    Update,
    About,
    Quit,
}

/// Problem button, one row per worker (none on a worker Mac), Cancel then Release while the
/// confirm is open, then the menu items in screen order (review #8, v3 S2-b).
pub fn entries(top: bool, workers: usize, releasing: bool) -> Vec<Entry> {
    let mut e = Vec::new();
    if top {
        e.push(Entry::Fix);
    }
    e.extend((0..workers).map(Entry::Worker));
    if releasing {
        e.extend([Entry::Cancel, Entry::Release]);
    }
    e.extend([
        Entry::Open,
        Entry::Refresh,
        Entry::Update,
        Entry::About,
        Entry::Quit,
    ]);
    e
}

/// Arrow key: next or previous stop, wrapping; nothing focused yet = first (down) or last (up).
pub fn step(e: &[Entry], cur: Option<Entry>, down: bool) -> Option<Entry> {
    let n = e.len();
    match cur.and_then(|c| e.iter().position(|x| *x == c)) {
        None if down => e.first().copied(),
        None => e.last().copied(),
        Some(i) => Some(e[if down { (i + 1) % n } else { (i + n - 1) % n }]),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Failed,
    OnHost,
}

pub fn matches(r: &JobRecord, f: Filter) -> bool {
    match f {
        Filter::All => true,
        Filter::Failed => r.is_problem(),
        Filter::OnHost => r.outcome() == Outcome::OnHost,
    }
}

/// S4 opens on the newest problem, else the newest job (`History.pickDefault`).
pub fn pick_default(h: &[JobRecord]) -> Option<String> {
    h.iter()
        .find(|r| r.is_problem())
        .or(h.first())
        .map(|r| r.id.clone())
}

/// S4: the selected job stays inside the filter; when it left the rows, take the first row.
pub fn visible_selection(h: &[JobRecord], f: Filter, sel: Option<&str>) -> Option<String> {
    shown_job(h, f, sel).map(|r| r.id.clone())
}

/// S4 detail and its Copy command come from the row the filter shows, never a hidden job.
pub fn shown_job<'a>(h: &'a [JobRecord], f: Filter, sel: Option<&str>) -> Option<&'a JobRecord> {
    if let Some(id) = sel
        && let Some(r) = h.iter().find(|r| r.id == id && matches(r, f))
    {
        return Some(r);
    }
    h.iter().find(|r| matches(r, f))
}

/// What the 200 ms topology crossfade follows (App.swift `Topology.key`, DBD §3): each line's
/// worker, state and path. Live numbers (CPU, RAM, latency) are not in it.
pub fn topology_key(st: &crate::store::Store) -> String {
    st.workers()
        .iter()
        .map(|w| format!("{}{:?}{:?};", w.name, w.up(), st.link(w)))
        .collect()
}

/// What the 200 ms Board crossfade follows: the card order (Board.swift `order`) and each machine
/// cell's state and job count (Machines.swift).
pub fn board_key(b: &crate::board::Board) -> String {
    let mut k: String = crate::board::STATES
        .iter()
        .flat_map(|s| b.cards(s))
        .map(|c| format!("{},", c.id))
        .collect();
    k.push('|');
    for m in b.cells() {
        k.push_str(&format!(
            "{}{:?}{};",
            m.name,
            m.st(),
            m.running.unwrap_or(0)
        ));
    }
    k
}

/// One running action per key: a duplicate leaves the existing claim busy.
pub fn claim_pending(pending: &mut BTreeSet<String>, key: &str) -> bool {
    pending.insert(key.to_string())
}

/// Pending key of `Store::refresh` from Refresh, ⌘R or a fix without CLI args: one gate for all.
pub const REFRESH: &str = "refresh";

/// Pending key a fix runs under (`perform`): its CLI args, else a refresh; Setup only opens a page.
pub fn fix_key(p: &Problem) -> Option<String> {
    match (p.kind, &p.args) {
        (ProblemKind::Setup, _) => None,
        (_, Some(a)) => Some(a.join(" ")),
        (_, None) => Some(REFRESH.into()),
    }
}

/// R105: the landing page behind "All releases", never a data source.
pub const RELEASES: &str = "https://labs.perumnet.id/sidekick";

/// S20 buttons after "All releases", left to right (Update.swift `UpdateSheet`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UBtn {
    Cancel,
    CheckNow,
    Later,
    Close,
    Install,
    Download(String),
}

/// While installing only Cancel; Check now hides once a newer version is found without an error
/// (v1.3.5 B-6); Install only on a host that can replace itself, else Download (https only).
pub fn update_buttons(u: Option<&UpdateInfo>, worker: bool, installing: bool) -> Vec<UBtn> {
    if installing {
        return vec![UBtn::Cancel];
    }
    let newer = u.is_some_and(UpdateInfo::newer);
    let mut b = Vec::new();
    if !newer || u.is_some_and(|u| u.error.is_some()) {
        b.push(UBtn::CheckNow);
    }
    b.push(if newer { UBtn::Later } else { UBtn::Close });
    if let Some(u) = u.filter(|_| newer && !worker) {
        if u.blocked.as_deref().is_none_or(|b| b == "git") {
            b.push(UBtn::Install);
        } else if let Some(url) = u.url.as_deref().filter(|x| x.starts_with("https://")) {
            b.push(UBtn::Download(url.to_string()));
        }
    }
    b
}

/// A failed check says so with its time and reason.
pub fn update_error(u: &UpdateInfo) -> Option<String> {
    let e = u.error.as_deref()?;
    let at = u.checked_at.map_or_else(|| "?".to_string(), hm);
    Some(tf(
        "Check failed at %@: %@",
        &[&at, &crate::quota::err_text(e)],
    ))
}

/// "Latest version" only for a check that worked and found nothing newer.
pub fn update_latest(u: &UpdateInfo) -> Option<String> {
    if u.newer() || u.latest.is_none() || u.error.is_some() {
        return None;
    }
    let at = u.checked_at.map_or_else(|| "?".to_string(), hm);
    Some(tf(
        "Sidekick %@ is the latest version. Checked %@.",
        &[&u.current.as_deref().unwrap_or(""), &at],
    ))
}

/// Under a newer version: who installs it. Some(Ok) = text, Some(Warn) = warn, None = text2.
pub fn update_hint(u: &UpdateInfo, worker: bool) -> Option<(String, Option<Tone>)> {
    if !u.newer() {
        return None;
    }
    if worker {
        return Some((
            t(
                "The host copies this version to this Mac by itself. To install it here now: `sidekick update` in Terminal.",
            ),
            Some(Tone::Ok),
        ));
    }
    match u.blocked.as_deref() {
        Some("git") | None => {}
        Some("no-app") => {
            return Some((
                t(
                    "Sidekick is not in Applications on this Mac, so it cannot replace itself. Download the new version yourself.",
                ),
                Some(Tone::Warn),
            ));
        }
        Some(_) => {
            return Some((
                t(
                    "Sidekick cannot replace the app on this Mac (no write access to Applications). Download the new version yourself.",
                ),
                Some(Tone::Warn),
            ));
        }
    }
    (u.dev_cli == Some(true)).then(|| {
        (
            t("The sidekick CLI in your PATH runs from a git checkout and is not updated by this; run git pull there."),
            None,
        )
    })
}

/// DBD §5 (`App.swift windowHeight`): S3 header + topology + services + jobs + live log, at least
/// 600 so S4 (10 rows + detail) fits, at most the screen minus the title bar.
pub fn window_height(workers: usize, jobs: usize, is_worker: bool, screen: f64) -> f64 {
    let n = workers.max(1) as f64;
    let j = jobs as f64;
    let topo = (92.0 * n).max(196.0) + 40.0;
    let table = if jobs == 0 { 40.0 } else { 32.0 + 28.0 * j };
    let logs = if jobs == 0 || is_worker {
        0.0
    } else {
        16.0 + 56.0 + (j / 2.0).ceil() * 151.0
    };
    let want = 52.0 + 48.0 + 32.0 + 48.0 + topo + 81.0 + table + 37.0 + 8.0 + logs;
    (screen - 28.0).min(want.max(600.0))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn max_x(&self) -> f64 {
        self.x + self.w
    }
    pub fn max_y(&self) -> f64 {
        self.y + self.h
    }
    pub fn mid_y(&self) -> f64 {
        self.y + self.h / 2.0
    }
}

pub type Pt = (f64, f64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dev {
    Mini,
    Laptop,
    Studio,
}

impl Dev {
    pub fn of(kind: Option<&str>) -> Dev {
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

/// Topology strip: host left, one row per worker right (`Topology` in App.swift). Top-left origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Topo {
    pub big: bool,
    pub n: usize,
    pub row_h: f64,
    pub h: f64,
}

impl Topo {
    /// `tall`: S2 v1.3, a job line can take two lines in the menu.
    pub fn new(big: bool, workers: usize, tall: bool) -> Topo {
        let n = workers.max(1);
        let row_h = if big {
            92.0
        } else if tall {
            62.0
        } else {
            50.0
        };
        let rows = row_h * n as f64;
        let h = if big {
            rows.max(196.0) + 40.0
        } else {
            rows.max(92.0) + 8.0
        };
        Topo { big, n, row_h, h }
    }
    pub fn host(&self) -> Rect {
        if self.big {
            Rect::new(24.0, self.h / 2.0 - 104.0, 150.0, 92.0)
        } else {
            Rect::new(16.0, self.h / 2.0 - 30.0, 54.0, 32.0)
        }
    }
    pub fn worker(&self, i: usize) -> Rect {
        let top = (self.h - self.row_h * self.n as f64) / 2.0;
        let (x, w, h) = if self.big {
            (330.0, 78.0, 48.0)
        } else {
            (104.0, 38.0, 24.0)
        };
        Rect::new(x, top + self.row_h * (i as f64 + 0.5) - h / 2.0, w, h)
    }
    /// Where a worker's text row starts (right of its icon).
    pub fn row_x(&self) -> f64 {
        self.worker(0).max_x() + if self.big { 18.0 } else { 8.0 }
    }
}

/// Line origins spread along the host's right side so lines never stack on one point.
pub fn out_anchor(r: Rect, i: usize, n: usize) -> Pt {
    let bh = r.w * 0.92 / 2.5;
    let top = r.y + r.h * 0.86 - bh;
    let f = if n <= 1 {
        0.5
    } else {
        0.25 + 0.5 * i as f64 / (n - 1) as f64
    };
    (r.x + r.w * 0.96, top + bh * f)
}

pub fn in_anchor(d: Dev, r: Rect) -> Pt {
    match d {
        Dev::Mini => (r.x + r.w * 0.04, r.y + r.h * 0.7),
        Dev::Laptop => (r.x, r.y + r.h * 0.77),
        Dev::Studio => (r.x + r.w * 0.18, r.y + r.h * 0.7),
    }
}

/// The S-shaped cable from `a` to `b` (`drawLink`).
pub fn link_curve(a: Pt, b: Pt) -> [Pt; 4] {
    let dx = ((b.0 - a.0) * 0.55).max(20.0);
    [a, (a.0 + dx, a.1), (b.0 - dx, b.1), b]
}

/// The part of a cubic between parameters t0 and t1 (de Casteljau): the gap of a cable that is
/// not connected (`trimmedPath` 0–0.42 and 0.58–1).
pub fn sub_cubic(p: [Pt; 4], t0: f64, t1: f64) -> [Pt; 4] {
    let lerp = |a: Pt, b: Pt, t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    let split = |p: [Pt; 4], t: f64| -> ([Pt; 4], [Pt; 4]) {
        let (ab, bc, cd) = (
            lerp(p[0], p[1], t),
            lerp(p[1], p[2], t),
            lerp(p[2], p[3], t),
        );
        let (abc, bcd) = (lerp(ab, bc, t), lerp(bc, cd, t));
        let m = lerp(abc, bcd, t);
        ([p[0], ab, abc, m], [m, bcd, cd, p[3]])
    };
    let right = split(p, t0).1;
    if t0 >= 1.0 {
        return right;
    }
    split(right, ((t1 - t0) / (1.0 - t0)).clamp(0.0, 1.0)).0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str, status: Option<&str>, fallback: bool) -> JobRecord {
        JobRecord {
            id: id.into(),
            status: status.map(String::from),
            fallback,
            ..Default::default()
        }
    }

    #[test]
    fn menu_order_follows_swift_entries() {
        use Entry::*;
        assert_eq!(
            entries(true, 2, false),
            [
                Fix,
                Worker(0),
                Worker(1),
                Open,
                Refresh,
                Update,
                About,
                Quit
            ]
        );
        // the confirm sits right under the strip: Cancel, Release, then the menu
        assert_eq!(
            entries(false, 1, true),
            [
                Worker(0),
                Cancel,
                Release,
                Open,
                Refresh,
                Update,
                About,
                Quit
            ]
        );
        let e = entries(false, 0, false);
        assert_eq!(step(&e, None, true), Some(Open));
        assert_eq!(step(&e, None, false), Some(Quit));
        assert_eq!(step(&e, Some(Quit), true), Some(Open), "wraps");
        assert_eq!(step(&e, Some(Open), false), Some(Quit), "wraps back");
        // a stop that left the list (the confirm closed) starts over
        assert_eq!(step(&e, Some(Release), true), Some(Open));
    }

    #[test]
    fn history_selection_and_detail_follow_the_filter() {
        let job = |id: &str, status: Option<&str>, fallback: bool, cmd: &str| JobRecord {
            id: id.into(),
            cmd: cmd.into(),
            status: status.map(String::from),
            fallback,
            ..Default::default()
        };
        let h = vec![
            job("ok", Some("ok"), false, "make"),
            job("onhost", Some("ok"), true, "rsync"),
            job("failed", Some("failed"), false, "cargo test"),
        ];
        assert_eq!(
            visible_selection(&h, Filter::Failed, Some("failed")).as_deref(),
            Some("failed")
        );
        assert_eq!(
            visible_selection(&h, Filter::OnHost, Some("failed")).as_deref(),
            Some("onhost")
        );
        let detail = shown_job(&h, Filter::OnHost, Some("failed")).unwrap();
        assert_eq!(
            (detail.id.as_str(), detail.cmd.as_str()),
            ("onhost", "rsync")
        );
        let none = vec![job("ok", Some("ok"), false, "make")];
        assert_eq!(visible_selection(&none, Filter::Failed, Some("ok")), None);
        assert!(shown_job(&none, Filter::Failed, Some("ok")).is_none());
    }

    #[test]
    fn pending_gate_rejects_duplicate_and_allows_distinct_actions() {
        let mut pending = BTreeSet::new();
        assert!(claim_pending(&mut pending, "refresh"));
        assert!(!claim_pending(&mut pending, "refresh"));
        assert_eq!(pending.len(), 1);
        assert!(claim_pending(&mut pending, "switch macbook off"));
        assert_eq!(pending.len(), 2);
        pending.remove("refresh");
        assert!(claim_pending(&mut pending, "refresh"));
    }

    #[test]
    fn s2_fix_and_refresh_share_the_refresh_busy_gate() {
        let p = |kind, args: Option<Vec<String>>| Problem {
            kind,
            worker: None,
            title: String::new(),
            body: String::new(),
            button: String::new(),
            args,
        };
        let cli = p(ProblemKind::Cli, None);
        let ssd = p(
            ProblemKind::Ssd,
            Some(vec!["remount".into(), "mini".into()]),
        );
        assert_eq!(fix_key(&p(ProblemKind::Setup, None)), None);
        assert_eq!(fix_key(&cli).as_deref(), Some(REFRESH));
        assert_eq!(fix_key(&ssd).as_deref(), Some("remount mini"));
        // menu Refresh / ⌘R running: Refresh row and the arg-less Fix draw busy, a second click is a no-op
        let mut pending = BTreeSet::new();
        assert!(claim_pending(&mut pending, REFRESH));
        assert!(pending.contains(&fix_key(&cli).unwrap()));
        assert!(!claim_pending(&mut pending, &fix_key(&cli).unwrap()));
        assert!(!pending.contains(&fix_key(&ssd).unwrap()));
        pending.remove(REFRESH);
        assert!(!pending.contains(REFRESH));
    }

    #[test]
    fn update_sheet_error_available_latest_and_buttons() {
        let update = |error: Option<&str>,
                      current: Option<&str>,
                      latest: Option<&str>,
                      available: Option<bool>,
                      checked_at: Option<i64>| UpdateInfo {
            checked_at,
            ok_at: None,
            error: error.map(String::from),
            current: current.map(String::from),
            latest: latest.map(String::from),
            available,
            published_at: None,
            url: None,
            notes: None,
            blocked: None,
            dev_cli: None,
        };
        // a failed check is never drawn as "latest version"
        let failed = update(
            Some("offline"),
            Some("1.4.5"),
            Some("1.4.5"),
            Some(false),
            Some(0),
        );
        assert_eq!(
            update_error(&failed),
            Some(tf("Check failed at %@: %@", &[&hm(0), &"offline."]))
        );
        assert_eq!(update_latest(&failed), None);
        assert_eq!(
            update_buttons(Some(&failed), false, false),
            [UBtn::CheckNow, UBtn::Close]
        );
        let failed_newer = update(
            Some("timeout"),
            Some("1.4.5"),
            Some("1.4.6"),
            Some(true),
            Some(0),
        );
        assert!(update_error(&failed_newer).unwrap().ends_with("Timed out."));
        assert_eq!(
            update_buttons(Some(&failed_newer), false, false),
            [UBtn::CheckNow, UBtn::Later, UBtn::Install]
        );
        let mut available = update(None, Some("1.4.5"), Some("1.4.6"), Some(true), Some(0));
        assert_eq!(
            update_buttons(Some(&available), false, false),
            [UBtn::Later, UBtn::Install]
        );
        assert_eq!(update_hint(&available, false), None);
        assert_eq!(update_buttons(Some(&available), true, false), [UBtn::Later]);
        assert_eq!(update_hint(&available, true).unwrap().1, Some(Tone::Ok));
        assert_eq!(
            update_buttons(Some(&available), false, true),
            [UBtn::Cancel]
        );
        available.blocked = Some("not-writable".into());
        available.url = Some("http://example.com".into());
        assert_eq!(
            update_buttons(Some(&available), false, false),
            [UBtn::Later],
            "only an https url becomes Download"
        );
        available.url = Some("https://x/y".into());
        assert_eq!(
            update_buttons(Some(&available), false, false),
            [UBtn::Later, UBtn::Download("https://x/y".into())]
        );
        assert_eq!(update_hint(&available, false).unwrap().1, Some(Tone::Warn));
        available.blocked = Some("git".into());
        available.dev_cli = Some(true);
        assert_eq!(
            update_buttons(Some(&available), false, false),
            [UBtn::Later, UBtn::Install]
        );
        assert_eq!(update_hint(&available, false).unwrap().1, None);
        let current = update(None, Some("1.4.5"), Some("1.4.5"), Some(false), Some(0));
        assert_eq!(
            update_latest(&current),
            Some(tf(
                "Sidekick %@ is the latest version. Checked %@.",
                &[&"1.4.5", &hm(0)]
            ))
        );
        assert_eq!(
            update_buttons(None, false, false),
            [UBtn::CheckNow, UBtn::Close]
        );
    }

    #[test]
    fn history_filter_counts_and_default_selection() {
        let h = vec![
            rec("a", Some("ok"), false),
            rec("b", Some("ok"), true),
            rec("c", Some("failed"), false),
            rec("d", Some("expired"), false),
            rec("e", None, false),
        ];
        let n = |f| h.iter().filter(|r| matches(r, f)).count();
        assert_eq!(
            (n(Filter::All), n(Filter::Failed), n(Filter::OnHost)),
            (5, 2, 1)
        );
        assert_eq!(
            pick_default(&h).as_deref(),
            Some("c"),
            "newest problem first"
        );
        assert_eq!(
            pick_default(&h[..2]).as_deref(),
            Some("a"),
            "else the newest job"
        );
        assert_eq!(pick_default(&[]), None);
    }

    #[test]
    fn window_height_has_floor_and_screen_cap() {
        assert_eq!(window_height(1, 0, false, 2000.0), 600.0);
        let three = window_height(3, 3, false, 2000.0);
        assert!(three > 600.0 && three < 1972.0, "{three}");
        assert_eq!(window_height(3, 9, false, 900.0), 872.0);
        assert!(
            window_height(3, 3, true, 2000.0) < three,
            "a worker has no live log"
        );
    }

    #[test]
    fn topology_geometry_matches_swift() {
        // S2, one worker: H = max(92, 50) + 8, host box under the middle, icon at x 104
        let s = Topo::new(false, 1, false);
        assert_eq!(s.h, 100.0);
        assert_eq!(s.host(), Rect::new(16.0, 20.0, 54.0, 32.0));
        assert_eq!(s.worker(0), Rect::new(104.0, 38.0, 38.0, 24.0));
        assert_eq!(s.row_x(), 150.0);
        // S3, three workers: rows of 92, H = 276 + 40
        let b = Topo::new(true, 3, false);
        assert_eq!((b.h, b.row_x()), (316.0, 426.0));
        assert_eq!(b.worker(2).mid_y(), 20.0 + 92.0 * 2.5);
        assert_eq!(Dev::of(Some("Mac Studio")), Dev::Studio);
        assert_eq!(Dev::of(Some("Mac mini")), Dev::Mini);
        assert_eq!(Dev::of(None), Dev::Laptop);
    }

    #[test]
    fn cable_gap_pieces_lie_on_the_curve() {
        let c = link_curve((0.0, 0.0), (100.0, 40.0));
        assert_eq!(sub_cubic(c, 0.0, 1.0), c);
        let (a, b) = (sub_cubic(c, 0.0, 0.42), sub_cubic(c, 0.58, 1.0));
        assert_eq!(a[0], c[0]);
        assert_eq!(b[3], c[3]);
        // the S curve is point-symmetric, so the gap is centred on (50, 20)
        let mid = ((a[3].0 + b[0].0) / 2.0, (a[3].1 + b[0].1) / 2.0);
        assert!(
            (mid.0 - 50.0).abs() < 1e-9 && (mid.1 - 20.0).abs() < 1e-9,
            "{mid:?}"
        );
        assert!(a[3].0 < 50.0 && b[0].0 > 50.0);
    }
}
