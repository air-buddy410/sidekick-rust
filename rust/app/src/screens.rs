//! D4b pages of the main window (Screens.swift 1.4.5): S5 Tools, S6 Settings, S7 Setup and the
//! button bar under S6/S7. Same layout style as pages.rs: flipped views, frames computed top-down,
//! every control wired through `Cx`; text fields are kept across renders (`Cx::field`).
use crate::canvas::Flip;
use crate::pages::{heading, link};
use crate::ui::{
    Act, Cx, Ui, Wt, bg, bg_then, font, frame, key_equivalent, mono, mtm, ns, put, symbol_image,
    with_ui,
};
use crate::window::{self, render_if_visible};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAccessibility, NSBox, NSButton, NSCellImagePosition, NSLineBreakMode, NSModalResponseOK,
    NSOpenPanel, NSPasteboard, NSPasteboardTypeString, NSScrollView, NSTextAlignment, NSView,
};
use objc2_foundation::{NSPoint, NSUserDefaults, ns_string};
use sidekick_app::config::{Config, ConfigWorker};
use sidekick_app::demo::Demo;
use sidekick_app::forms::{
    Fk, Form, Forms, MAC_KINDS, Setup, Step, TOOL_KINDS, Tools, Val, Wf, kind_index,
    login_needs_port, missing_count, name_bad, quota_exclude_bad, resync, revive_args, set,
    summary_bad, web_port_bad, worker_header,
};
use sidekick_app::live::{Cancel, LiveRun};
use sidekick_app::model::hm;
use sidekick_app::platform;
use sidekick_app::store::Store;
use sidekick_app::strings::{t, tf};
use sidekick_app::view::Page;
use sidekick_app::workers::{DoctorCheck, ToolsW};
use std::time::Duration;

/// What a D4b control does (`Act::Screen`).
#[derive(Clone, Debug)]
pub enum Op {
    /// text field, stepper, pop-up or segmented control writing one draft value
    Edit(Form, Fk),
    /// a switch: the state it moves to
    Set(Form, Fk, bool),
    ToolsPick,
    ToolsLoad,
    ToolsSync(String),
    ToolsStop,
    ToolsRevive(Vec<String>),
    Revert,
    Save,
    Choose(Form),
    AddWorker(Form),
    RemoveWorker(Form, usize),
    Move(usize, isize),
    Ssh(Form, usize, Wf),
    Telegram(&'static str),
    Suhu,
    Awake,
    Login(bool),
    LoginItems,
    Back,
    Continue,
    Test,
    SaveCheck,
    Finish,
    Cancel,
    Copy(String),
}

// pending keys: the control shows a spinner while its job runs
const TOOLS: &str = "tools";
const SAVE: &str = "settings save";
const DOCTOR: &str = "setup doctor";
const TELEGRAM: &str = "telegram";
const SUHU: &str = "install suhu";
const AWAKE: &str = "install awake";
const KEYCHAIN: &str = "quota keychain";

fn ssh_key(alias: &str) -> String {
    format!("ssh {alias}")
}

const PAD: f64 = 14.0;
const ROW: f64 = 40.0;

// ---- grouped-form pieces (`Form { Section }` with `.formStyle(.grouped)`) ----

/// One section being laid out: optional header, rows in a rounded panel with hairlines between.
struct Sec<'v> {
    doc: &'v NSView,
    x: f64,
    w: f64,
    top: f64,
    y: f64,
    n: usize,
    bg: Retained<NSBox>,
}

impl<'v> Sec<'v> {
    fn new(cx: &Cx, doc: &'v NSView, x: f64, y: f64, w: f64, head: Option<&str>) -> Sec<'v> {
        let mut y = y;
        if let Some(h) = head {
            let l = cx.label(h, &font(13.0, Wt::Semibold), cx.th.text);
            put(doc, &l, x + 4.0, y, w - 8.0, 17.0);
            y += 25.0;
        }
        Sec {
            doc,
            x,
            w,
            top: y,
            y,
            n: 0,
            bg: cx.panel_bg(doc),
        }
    }

    /// Top of the next row (a hairline above every row but the first).
    fn row(&mut self, cx: &Cx) -> f64 {
        if self.n > 0 {
            cx.hair(self.doc, self.x + PAD, self.y, self.w - 2.0 * PAD);
        }
        self.n += 1;
        self.y
    }

    fn lw(&self) -> f64 {
        (self.w * 0.34).clamp(180.0, 280.0)
    }

    /// Closes the panel and draws the section footer; returns the y of the next section.
    fn end(self, cx: &Cx, foot: &[String]) -> f64 {
        frame(
            &self.bg,
            self.x,
            self.top,
            self.w,
            (self.y - self.top).max(2.0),
        );
        let mut y = self.y + 8.0;
        for f in foot {
            let (l, h) = cx.wrap(f, &font(12.0, Wt::Regular), cx.th.text2, self.w - 8.0);
            put(self.doc, &l, self.x + 4.0, y, self.w - 8.0, h);
            y += h + 4.0;
        }
        y + 18.0
    }
}

/// A push button as the pages build them; `ax` is the VoiceOver label when the title is not enough.
struct Btn {
    title: String,
    op: Op,
    ax: Option<String>,
    on: bool,
    sym: Option<&'static str>,
    prominent: bool,
}

fn btn(title: String, op: Op) -> Btn {
    Btn {
        title,
        op,
        ax: None,
        on: true,
        sym: None,
        prominent: false,
    }
}

fn make(cx: &mut Cx, b: Btn) -> Retained<NSButton> {
    let bt = cx.button(&b.title, Act::Screen(b.op), b.prominent);
    if let Some(img) = b.sym.and_then(|s| symbol_image(s, 12.0)) {
        bt.setImage(Some(&img));
        bt.setImagePosition(NSCellImagePosition::ImageLeading);
    }
    bt.setAccessibilityLabel(Some(&ns(b.ax.as_deref().unwrap_or(&b.title))));
    bt.setEnabled(b.on);
    bt
}

/// Places `b` so it ends at `rx`; returns its left edge.
fn place(cx: &mut Cx, parent: &NSView, b: Btn, rx: f64, y: f64) -> f64 {
    let bt = make(cx, b);
    let w = cx.button_w(&bt);
    put(parent, &bt, rx - w, y, w, 24.0);
    rx - w
}

/// Borderless SF Symbol button (worker order arrows, copy fix).
fn icon(cx: &mut Cx, sym: &str, ax: &str, op: Op, on: bool) -> Retained<NSButton> {
    let b = cx.button("", Act::Screen(op), false);
    b.setBordered(false);
    if let Some(img) = symbol_image(sym, 12.0) {
        b.setImage(Some(&img));
    }
    b.setImagePosition(NSCellImagePosition::ImageOnly);
    b.setContentTintColor(Some(&crate::ui::color(cx.th.text2)));
    b.setAccessibilityLabel(Some(&ns(ax)));
    b.setEnabled(on);
    if !on {
        b.setAlphaValue(0.4);
    }
    b
}

/// Label column of a row, with an optional explanation under it; returns the row height.
fn row_label(cx: &Cx, s: &Sec, y: f64, title: &str, sub: Option<&str>, w: f64) -> f64 {
    put(
        s.doc,
        &cx.label(title, &font(13.0, Wt::Regular), cx.th.text),
        s.x + PAD,
        y + 11.0,
        w,
        17.0,
    );
    let mut h = 17.0;
    if let Some(sub) = sub {
        let (l, sh) = cx.wrap(sub, &font(12.0, Wt::Regular), cx.th.text2, w);
        put(s.doc, &l, s.x + PAD, y + 30.0, w, sh);
        h += 2.0 + sh;
    }
    (h + 22.0).max(ROW)
}

/// `TextField` row (a `ListField` for comma lists), with an optional button after it.
#[allow(clippy::too_many_arguments)]
fn row_field(
    cx: &mut Cx,
    s: &mut Sec,
    title: &str,
    key: (Form, Fk),
    prompt: &str,
    monof: bool,
    draft: &Config,
    b: Option<Btn>,
) {
    let y = s.row(cx);
    let lw = s.lw();
    row_label(cx, s, y, title, None, lw - 12.0);
    let mut right = s.x + s.w - PAD;
    if let Some(b) = b {
        right = place(cx, s.doc, b, right, y + 8.0) - 8.0;
    }
    let f = if monof {
        mono(13.0)
    } else {
        font(13.0, Wt::Regular)
    };
    let fld = cx.field(key, prompt, title, &f, false, |typed| {
        resync(draft, key.1, typed)
    });
    let fx = s.x + PAD + lw;
    put(s.doc, &fld, fx, y + 9.0, right - fx, 22.0);
    s.y = y + ROW;
}

/// Switch row (DBD §4 drawn switch; VoiceOver reads a checkbox).
fn row_switch(cx: &mut Cx, s: &mut Sec, title: &str, sub: Option<&str>, on: bool, op: Op) {
    let y = s.row(cx);
    let h = row_label(cx, s, y, title, sub, s.w - 2.0 * PAD - 60.0);
    let help = sub.unwrap_or("");
    cx.switch(
        s.doc,
        s.x + s.w - PAD - 38.0,
        y + 9.0,
        on,
        true,
        title,
        help,
        Act::Screen(op),
    );
    s.y = y + h;
}

/// `Stepper` row: the value with its unit, then the stepper.
#[allow(clippy::too_many_arguments)]
fn row_stepper(
    cx: &mut Cx,
    s: &mut Sec,
    title: &str,
    said: &str,
    shown: Option<&str>,
    range: (i64, i64, i64),
    v: i64,
    key: (Form, Fk),
) {
    let y = s.row(cx);
    row_label(cx, s, y, title, None, s.w - 2.0 * PAD - 200.0);
    let st = cx.stepper(
        range.0,
        range.1,
        range.2,
        v,
        title,
        said,
        Act::Screen(Op::Edit(key.0, key.1)),
    );
    let rx = s.x + s.w - PAD;
    put(s.doc, &st, rx - 15.0, y + 9.0, 15.0, 22.0);
    if let Some(shown) = shown {
        let l = cx.label(shown, &crate::ui::digits(13.0), cx.th.text);
        l.setAlignment(NSTextAlignment::Right);
        l.setAccessibilityElement(false);
        put(s.doc, &l, rx - 175.0, y + 11.5, 152.0, 17.0);
    }
    s.y = y + ROW;
}

/// `Picker` row as a pop-up menu.
fn row_popup(cx: &mut Cx, s: &mut Sec, title: &str, items: &[String], sel: usize, key: (Form, Fk)) {
    let y = s.row(cx);
    row_label(cx, s, y, title, None, s.lw() - 12.0);
    let p = cx.popup(items, sel, title, Act::Screen(Op::Edit(key.0, key.1)));
    let w = cx.button_w(&p).min(s.w - 2.0 * PAD - s.lw());
    put(s.doc, &p, s.x + s.w - PAD - w, y + 8.0, w, 25.0);
    s.y = y + ROW;
}

/// Row with a label (and explanation) and one button on the right.
fn row_button(cx: &mut Cx, s: &mut Sec, title: &str, sub: Option<&str>, b: Btn, busy: bool) {
    let y = s.row(cx);
    let h = row_label(cx, s, y, title, sub, s.w - 2.0 * PAD - 260.0);
    let lx = place(cx, s.doc, b, s.x + s.w - PAD, y + 8.0);
    if busy {
        cx.spinner(s.doc, lx - 24.0, y + 12.0);
    }
    s.y = y + h;
}

/// A line under the row it belongs to, without a hairline (validation, results).
fn row_note(cx: &Cx, s: &mut Sec, text: &str, col: u32, sym: Option<&str>) {
    let x = s.x + PAD;
    let w = s.w - 2.0 * PAD;
    let y = s.y - 6.0;
    let tx = if let Some(sym) = sym {
        cx.symbol(s.doc, sym, 11.0, col, x, y);
        x + 20.0
    } else {
        x
    };
    let (l, h) = cx.wrap(text, &font(12.0, Wt::Medium), col, w - (tx - x));
    put(s.doc, &l, tx, y, w - (tx - x), h);
    s.y = y + h + 10.0;
}

/// `FixLine`: "Run:" or "You:" (a step for the user), the command, and Copy with a checkmark.
fn fix_line(cx: &mut Cx, parent: &NSView, x: f64, y: f64, w: f64, fix: &str, copied: bool) -> f64 {
    let user = fix.starts_with("(user) ");
    let cmd = fix.strip_prefix("(user) ").unwrap_or(fix);
    let l = cx.label(
        &t(if user { "You:" } else { "Run:" }),
        &font(12.0, Wt::Medium),
        cx.th.text2,
    );
    let lw = cx.text_w(&l);
    put(parent, &l, x, y, lw, 16.0);
    let cw = w - lw - 6.0 - 28.0;
    let (c, h) = cx.wrap(cmd, &mono(12.0), cx.th.text, cw);
    c.setSelectable(true);
    put(parent, &c, x + lw + 6.0, y, cw, h);
    let b = icon(
        cx,
        if copied { "checkmark" } else { "doc.on.doc" },
        &t("Copy fix"),
        Op::Copy(cmd.to_string()),
        true,
    );
    b.setToolTip(Some(&ns(&t("Copy fix"))));
    put(parent, &b, x + w - 22.0, y - 3.0, 22.0, 22.0);
    h.max(16.0)
}

fn fix_row(cx: &mut Cx, s: &mut Sec, fix: &str, copied: Option<&str>) {
    let cmd = fix.strip_prefix("(user) ").unwrap_or(fix);
    let y = s.y - 4.0;
    let h = fix_line(
        cx,
        s.doc,
        s.x + PAD,
        y,
        s.w - 2.0 * PAD,
        fix,
        copied == Some(cmd),
    );
    s.y = y + h + 10.0;
}

// ---- S5 Tools ----

/// S5: missing tools per worker (`sidekick tools --json`), Install (`tools sync <w>` streamed into
/// the log panel, Stop sends SIGTERM), a released or unreachable worker comes back with one click.
pub fn tools(cx: &mut Cx, doc: &NSView, dw: f64, tl: &Tools) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let (x, cw) = (24.0, dw - 48.0);
    let mut y = 24.0;
    heading(cx, doc, x, y, &t("Tools"));
    let loading = cx.busy(TOOLS);
    let running = tl.live.running;
    let mut rx = x + cw;
    if let Some(w) = tl.current()
        && w.missing.is_some()
        && missing_count(w) > 0
    {
        let n = missing_count(w);
        let mut b = btn(
            tf("Install %lld on %@", &[&n, &st.title(Some(&w.name))]),
            Op::ToolsSync(w.name.clone()),
        );
        b.prominent = true;
        b.on = !running && !loading;
        rx = place(cx, doc, b, rx, y + 4.0) - 8.0;
        if running {
            cx.spinner(doc, rx - 16.0, y + 8.0);
            rx -= 24.0;
        }
    }
    if running {
        rx = place(cx, doc, btn(t("Stop"), Op::ToolsStop), rx, y + 4.0) - 8.0;
    }
    let mut b = btn(t("Compare again"), Op::ToolsLoad);
    b.sym = Some("arrow.clockwise");
    b.on = !loading && !running;
    place(cx, doc, b, rx, y + 4.0);
    y += 32.0 + 12.0;
    let (l, h) = cx.wrap(
        &t("Tools installed on this Mac but missing on a worker, from `sidekick tools`. Tools listed in Settings > Tools not to install are left out."),
        &font(13.0, Wt::Regular),
        th.text2,
        cw,
    );
    put(doc, &l, x, y, cw, h);
    y += h + 16.0;
    if let Some(r) = &tl.report
        && r.workers.len() > 1
    {
        let labels: Vec<String> = r
            .workers
            .iter()
            .map(|w| {
                let name = st.title(Some(&w.name));
                if w.missing.is_none() {
                    name
                } else {
                    format!("{name} ({})", missing_count(w))
                }
            })
            .collect();
        let sel = tl
            .current()
            .and_then(|c| r.workers.iter().position(|w| w.name == c.name))
            .unwrap_or(0);
        let p = cx.picker(&labels, sel, &t("Worker"), Act::Screen(Op::ToolsPick));
        let pw = p
            .sizeThatFits(objc2_foundation::NSSize::new(cw, 30.0))
            .width;
        put(doc, &p, x, y, pw.min(cw), 26.0);
        y += 26.0 + 16.0;
    }
    if loading && tl.report.is_none() {
        let l = cx.label(
            &t("Comparing tools on each worker…"),
            &font(14.0, Wt::Regular),
            th.text2,
        );
        let lw = cx.text_w(&l);
        let lx = x + (cw - lw - 24.0) / 2.0;
        cx.spinner(doc, lx, y + 67.0);
        put(doc, &l, lx + 24.0, y + 66.0, lw, 18.0);
        y += 150.0 + 16.0;
    } else if let Some(e) = &tl.error {
        y = unavailable(
            cx,
            doc,
            x,
            y,
            cw,
            "exclamationmark.triangle",
            &t("Could not compare tools"),
            e,
            Some(btn(t("Try again"), Op::ToolsLoad)),
        );
    } else if let Some(w) = tl.current() {
        let bg = cx.panel_bg(doc);
        let h = diff(cx, doc, x, y, cw, w);
        frame(&bg, x, y, cw, h);
        y += h + 16.0;
    } else if tl.report.is_some() {
        y = unavailable(
            cx,
            doc,
            x,
            y,
            cw,
            "laptopcomputer",
            &t("No workers"),
            &t("Add a worker in Settings first."),
            None,
        );
    }
    if running || tl.live.exit.is_some() {
        let bg = cx.panel_bg(doc);
        let h = live_panel(cx, doc, x, y, cw, &tl.live, &tl.syncing);
        frame(&bg, x, y, cw, h);
        y += h + 16.0;
    }
    y + 8.0
}

/// `ContentUnavailableView`: symbol, title, text, an optional button, centred.
#[allow(clippy::too_many_arguments)]
fn unavailable(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    sym: &str,
    title: &str,
    text: &str,
    b: Option<Btn>,
) -> f64 {
    let th = cx.th;
    let mut cy = y + 24.0;
    cx.symbol(doc, sym, 26.0, th.text2, x + w / 2.0 - 15.0, cy);
    cy += 42.0;
    let l = cx.label(title, &font(17.0, Wt::Semibold), th.text);
    l.setAlignment(NSTextAlignment::Center);
    put(doc, &l, x, cy, w, 22.0);
    cy += 28.0;
    let tw = w.min(520.0);
    let (d, h) = cx.wrap(text, &font(13.0, Wt::Regular), th.text2, tw);
    d.setAlignment(NSTextAlignment::Center);
    put(doc, &d, x + (w - tw) / 2.0, cy, tw, h);
    cy += h + 12.0;
    if let Some(b) = b {
        let bt = make(cx, b);
        let bw = cx.button_w(&bt);
        put(doc, &bt, x + (w - bw) / 2.0, cy, bw, 24.0);
        cy += 24.0;
    }
    cy + 24.0
}

/// The picked worker: missing tools per kind, or why they cannot be read.
fn diff(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64, wk: &ToolsW) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let title = st.title(Some(&wk.name));
    let Some(m) = &wk.missing else {
        // AFD §4: a released worker comes back with one click, an unreachable one is checked again
        let args = revive_args(wk);
        let released = args[0] == "switch";
        let words = t(if released { "released" } else { "unreachable" });
        let pend = cx.busy(&Store::pending_key(
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
        ));
        let label = if released {
            tf("Use %@ again", &[&title])
        } else {
            t("Check again")
        };
        let mut b = btn(label, Op::ToolsRevive(args));
        b.on = !pend;
        let bx = place(cx, doc, b, x + w - 20.0, y + 18.0);
        if pend {
            cx.spinner(doc, bx - 24.0, y + 22.0);
        }
        let (l, h) = cx.wrap(
            &tf("%@ is %@, so its tools cannot be read.", &[&title, &words]),
            &font(13.0, Wt::Regular),
            th.text,
            bx - x - 52.0,
        );
        put(doc, &l, x + 20.0, y + 21.0, bx - x - 52.0, h);
        return (h + 42.0).max(60.0);
    };
    let n = missing_count(wk);
    let name = cx.label(&title, &font(15.0, Wt::Semibold), th.text);
    let nw = cx.text_w(&name).min(w / 2.0);
    put(doc, &name, x + 20.0, y + 12.0, nw, 20.0);
    let sub = if n == 0 {
        t("has every tool this Mac has")
    } else {
        tf("%lld tools missing", &[&n])
    };
    put(
        doc,
        &cx.label(&sub, &font(13.0, Wt::Regular), th.text2),
        x + 28.0 + nw,
        y + 14.0,
        w - nw - 48.0,
        17.0,
    );
    let mut cy = y + 44.0;
    if n == 0 {
        // nothing missing: the head already says so (review T6 B-6)
        return cy - y;
    }
    for k in TOOL_KINDS {
        cx.hair(doc, x + 1.0, cy, w - 2.0);
        let names = m.get(k).cloned().unwrap_or_default();
        put(
            doc,
            &cx.label(k, &mono(13.0), th.text),
            x + 20.0,
            cy + 12.0,
            60.0,
            17.0,
        );
        let tx = x + 92.0;
        let tw = w - 112.0;
        let row_h = if names.is_empty() {
            put(
                doc,
                &cx.label(&t("Same as this Mac"), &font(13.0, Wt::Regular), th.text2),
                tx,
                cy + 12.0,
                tw,
                17.0,
            );
            41.0
        } else {
            let c = names.len();
            put(
                doc,
                &cx.label(&tf("%lld missing", &[&c]), &font(13.0, Wt::Medium), th.text),
                tx,
                cy + 12.0,
                tw,
                17.0,
            );
            let (l, h) = cx.wrap(&names.join("  "), &mono(13.0), th.text, tw);
            l.setSelectable(true);
            put(doc, &l, tx, cy + 35.0, tw, h);
            h + 47.0
        };
        cy += row_h;
    }
    cy - y
}

/// The install log: title, then the streamed output in a 180 pt box that follows the end.
fn live_panel(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64, live: &LiveRun, who: &str) -> f64 {
    let th = cx.th;
    let (title, col) = match live.exit {
        None => (tf("Installing on %@…", &[&who]), th.text),
        Some(0) => (tf("Installed on %@", &[&who]), th.text),
        Some(e) => (tf("Install on %@ failed · exit %d", &[&who, &e]), th.fail),
    };
    put(
        doc,
        &cx.label(&title, &font(15.0, Wt::Semibold), col),
        x + 16.0,
        y + 16.0,
        w - 32.0,
        20.0,
    );
    let (bx, by, bw, bh) = (x + 16.0, y + 44.0, w - 32.0, 204.0);
    put(doc, &cx.boxed(th.raised, 8.0), bx, by, bw, bh);
    // shortcut: only the last 400 lines are drawn; the full output stays in LiveRun.log
    let lines: Vec<&str> = live.log.lines().collect();
    let text = lines[lines.len().saturating_sub(400)..].join("\n");
    let iw = bw - 24.0;
    let sv = NSScrollView::new(cx.mtm);
    sv.setHasVerticalScroller(true);
    sv.setAutohidesScrollers(true);
    sv.setDrawsBackground(false);
    let inner = Flip::new(cx.mtm);
    let (l, h) = cx.wrap(
        if text.is_empty() { " " } else { &text },
        &mono(12.0),
        th.text,
        iw - 14.0,
    );
    l.setSelectable(true);
    l.setLineBreakMode(NSLineBreakMode::ByCharWrapping);
    frame(&inner, 0.0, 0.0, iw, h.max(180.0));
    put(&inner, &l, 0.0, 0.0, iw - 14.0, h);
    sv.setDocumentView(Some(&inner));
    put(doc, &sv, bx + 12.0, by + 12.0, iw, 180.0);
    inner.scrollPoint(NSPoint::new(0.0, (h - 180.0).max(0.0)));
    44.0 + bh + 16.0
}

/// Page opened: compare once (`.task { if report == nil }`).
pub fn tools_open() {
    if with_ui(|u| u.forms.tools.report.is_none()).unwrap_or(false) {
        tools_load();
    }
}

fn tools_done(r: Result<sidekick_app::workers::ToolsReport, String>) {
    with_ui(|u| match r {
        Ok(rep) => {
            u.forms.tools.report = Some(rep);
            u.forms.tools.error = None;
        }
        Err(e) => u.forms.tools.error = Some(e),
    });
}

fn tools_load() {
    bg_then(TOOLS.into(), Store::tools, tools_done);
}

/// `tools sync <w>` streamed chunk by chunk into the log panel (Swift `LiveRun.run`); the demo
/// prints `Demo::sync_log` a line every 400 ms. Afterwards the tools are compared again.
fn tools_sync(name: String) {
    let Some((paths, demo, cancel)) = with_ui(|u| {
        let tl = &mut u.forms.tools;
        if tl.live.running {
            return None;
        }
        tl.syncing = u.store.title(Some(&name));
        tl.live = LiveRun {
            log: String::new(),
            running: true,
            exit: None,
        };
        let c = Cancel::new();
        tl.cancel = Some(c.clone());
        Some((u.store.paths.clone(), u.store.demo.is_some(), c))
    })
    .flatten() else {
        return;
    };
    render_if_visible();
    std::thread::spawn(move || {
        let push = |chunk: &str| {
            let c = chunk.to_string();
            DispatchQueue::main().exec_async(move || {
                with_ui(|u| u.forms.tools.live.log.push_str(&c));
                render_if_visible();
            });
        };
        let mut live = LiveRun::new();
        let code = if demo {
            let c = live.demo(&Demo::sync_log(), Duration::from_millis(400), &cancel, push);
            // a stopped demo ends like a run killed by SIGTERM
            if cancel.cancelled() { 15 } else { c }
        } else {
            live.run(&paths, &["tools", "sync", &name], &cancel, push)
        };
        DispatchQueue::main().exec_async(move || {
            with_ui(|u| {
                let tl = &mut u.forms.tools;
                tl.live.running = false;
                tl.live.exit = Some(code);
                tl.cancel = None;
            });
            bg_then(
                TOOLS.into(),
                move |s| {
                    if s.demo.is_some() && code == 0 {
                        s.demo_synced.insert(name);
                    }
                    s.tools()
                },
                tools_done,
            );
        });
    });
}

// ---- S6 Settings ----

/// S6: the whole config as one draft (`SettingsPage`); Save writes it with `config set`.
pub fn settings(cx: &mut Cx, doc: &NSView, dw: f64, f: &Forms) -> f64 {
    let st = cx.st;
    let s = &f.settings;
    let d = &s.draft;
    let (x, cw) = (24.0, dw - 48.0);
    let mut y = 24.0;
    heading(cx, doc, x, y, &t("Settings"));
    y += 32.0 + 16.0;
    let host = d.role == "host";
    let k = |fk| (Form::Settings, fk);

    let mut sec = Sec::new(cx, doc, x, y, cw, Some(&t("General")));
    row_popup(
        cx,
        &mut sec,
        &t("This Mac is"),
        &[
            t("Host: sends jobs to workers"),
            t("Worker: runs jobs from a host"),
        ],
        usize::from(!host),
        k(Fk::Role),
    );
    row_switch(
        cx,
        &mut sec,
        &t("Open Sidekick at login"),
        None,
        s.login,
        Op::Login(!s.login),
    );
    if let Some(n) = &s.login_note {
        row_button(
            cx,
            &mut sec,
            n,
            None,
            btn(t("Open Login Items"), Op::LoginItems),
            false,
        );
    }
    y = sec.end(cx, &[]);

    if !host {
        y = worker_self(cx, doc, x, y, cw, f);
    } else {
        let ws = d.workers.as_deref().unwrap_or(&[]);
        for (i, w) in ws.iter().enumerate() {
            y = worker_head(cx, doc, x, y, cw, i, ws.len(), &worker_header(w));
            let mut sec = Sec::new(cx, doc, x, y, cw, None);
            worker_fields(cx, &mut sec, Form::Settings, i, w, "macbook", f);
            y = sec.end(cx, &[]);
        }
        let mut sec = Sec::new(cx, doc, x, y, cw, None);
        let ry = sec.row(cx);
        let bt = make(cx, btn(t("Add worker"), Op::AddWorker(Form::Settings)));
        let bw = cx.button_w(&bt);
        put(doc, &bt, x + PAD, ry + 8.0, bw, 24.0);
        sec.y = ry + ROW;
        let mut foot = Vec::new();
        if ws.len() > 1 {
            foot.push(t(
                "Order is the tie-break when two workers are equally loaded.",
            ));
        }
        foot.push(t("Aliases are Host names from ~/.ssh/config. Sidekick stores only the names, never keys. Each path is tried Thunderbolt, then LAN, then VPN."));
        y = sec.end(cx, &foot);

        let wm = d.queue.as_ref().and_then(|q| q.wait_minutes).unwrap_or(60);
        let shown = if wm == 0 {
            t("No queue")
        } else {
            tf("%lld min", &[&wm])
        };
        let mut sec = Sec::new(cx, doc, x, y, cw, Some(&t("Queue")));
        row_stepper(
            cx,
            &mut sec,
            &t("Wait at most"),
            &shown,
            Some(&shown),
            (0, 1440, 5),
            wm,
            k(Fk::WaitMin),
        );
        y = sec.end(cx, &[t("A job that waits longer does not run and is listed as Expired. With no queue, a job runs on this Mac when every worker is full.")]);
    }

    let mut sec = Sec::new(cx, doc, x, y, cw, Some(&t("Data")));
    data_rows(cx, &mut sec, Form::Settings, d, true);
    row_field(
        cx,
        &mut sec,
        &t("Skip when copying"),
        k(Fk::SyncExclude),
        "node_modules, .DS_Store",
        false,
        d,
        None,
    );
    y = sec.end(cx, &[t("Jobs only run from inside the data folder. Workers mount the shared drive at the same path.")]);

    let mut sec = Sec::new(cx, doc, x, y, cw, Some(&t("Ports and tools")));
    row_field(
        cx,
        &mut sec,
        &t("Forwarded ports"),
        k(Fk::Ports),
        "20128",
        true,
        d,
        None,
    );
    row_field(
        cx,
        &mut sec,
        &t("Tools not to install"),
        k(Fk::ToolsExclude),
        "docker, nginx",
        false,
        d,
        None,
    );
    y = sec.end(
        cx,
        &[t(
            "Each forwarded port on this Mac is reachable as 127.0.0.1:<port> on the workers.",
        )],
    );

    let mut sec = Sec::new(cx, doc, x, y, cw, Some(&t("Checks and notifications")));
    let ps = d.poll_seconds as i64;
    let said = tf("%lld s", &[&ps]);
    row_stepper(
        cx,
        &mut sec,
        &t("Check every"),
        &said,
        Some(&said),
        (10, 300, 5),
        ps,
        k(Fk::Poll),
    );
    let lj = d.notify.long_job_seconds;
    let said = tf("%lld s", &[&lj]);
    row_stepper(
        cx,
        &mut sec,
        &t("Notify when a job ran longer than"),
        &said,
        Some(&said),
        (10, 3600, 10),
        lj,
        k(Fk::LongJob),
    );
    y = sec.end(
        cx,
        &[t(
            "Lost workers, a lost shared drive and failed jobs always notify once.",
        )],
    );

    // v1.3.3 R95, R99: both on by default; copying to workers is the host's
    let u = d.update.clone().unwrap_or_default();
    let mut sec = Sec::new(cx, doc, x, y, cw, Some(&t("Sidekick updates")));
    let auto = u.auto.unwrap_or(true);
    row_switch(
        cx,
        &mut sec,
        &t("Check for updates automatically"),
        None,
        auto,
        Op::Set(Form::Settings, Fk::UpdAuto, !auto),
    );
    if host {
        let sync = u.sync_workers.unwrap_or(true);
        row_switch(
            cx,
            &mut sec,
            &t("Copy new versions to workers"),
            None,
            sync,
            Op::Set(Form::Settings, Fk::UpdSync, !sync),
        );
    }
    y = sec.end(cx, &[t(if host {
        "One request a day to GitHub, without any of your data. Installing always waits for your click or `sidekick update`. Workers with an older app get this Mac's app once they have no job."
    } else {
        "One request a day to GitHub, without any of your data. The host copies new versions to this Mac."
    })]);

    if host {
        y = quota_section(cx, doc, x, y, cw, d);
        y = telegram_section(cx, doc, x, y, cw, f, st.telegram_chat.as_deref());
        y = board_web(cx, doc, x, y, cw, d);
    }
    y + 8.0
}

/// Header line of one worker block in S6: name, up/down, Remove.
#[allow(clippy::too_many_arguments)]
fn worker_head(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    i: usize,
    n: usize,
    title: &str,
) -> f64 {
    let th = cx.th;
    put(
        doc,
        &cx.label(title, &font(13.0, Wt::Semibold), th.text),
        x + 4.0,
        y + 3.0,
        w - 200.0,
        17.0,
    );
    // text2 on canvas: system secondary measured 3.87:1, token text2 5.37:1 (review T6 B-1)
    let (r, rw) = link(
        cx,
        &t("Remove"),
        Act::Screen(Op::RemoveWorker(Form::Settings, i)),
        th.text2,
        13.0,
    );
    r.setAccessibilityLabel(Some(&ns(&tf("Remove %@", &[&title]))));
    let mut rx = x + w - 4.0 - rw;
    put(doc, &r, rx, y, rw, 22.0);
    let last = i + 1 == n;
    let down = icon(
        cx,
        "chevron.down",
        &tf("Move %@ down", &[&title]),
        Op::Move(i, 1),
        !last,
    );
    down.setToolTip(Some(&ns(&t("Move down"))));
    rx -= 30.0;
    put(doc, &down, rx, y, 24.0, 22.0);
    let up = icon(
        cx,
        "chevron.up",
        &tf("Move %@ up", &[&title]),
        Op::Move(i, -1),
        i > 0,
    );
    up.setToolTip(Some(&ns(&t("Move up"))));
    rx -= 28.0;
    put(doc, &up, rx, y, 24.0, 22.0);
    y + 28.0
}

/// `WorkerFields`, shared by S6 and S7: name, Mac, tags, jobs at once, the three ssh aliases with Test.
fn worker_fields(
    cx: &mut Cx,
    s: &mut Sec,
    form: Form,
    i: usize,
    w: &ConfigWorker,
    example: &str,
    f: &Forms,
) {
    let Some(d) = f.draft_ref(form) else { return };
    let k = |wf| (form, Fk::W(i, wf));
    row_field(cx, s, &t("Name"), k(Wf::Name), example, false, d, None);
    if name_bad(w) {
        row_note(
            cx,
            s,
            &t("Use lowercase letters, digits and - only."),
            cx.th.fail,
            None,
        );
    }
    let mut kinds = vec![t("Not set")];
    kinds.extend(MAC_KINDS.iter().map(|m| m.to_string()));
    row_popup(cx, s, &t("Mac"), &kinds, kind_index(w), k(Wf::Kind));
    row_field(cx, s, &t("Tags"), k(Wf::Tags), "render, 3d", false, d, None);
    // workers[].maxJobs 1-8, nil = 2 (BSD 9.1)
    let mj = w.max_jobs.unwrap_or(2);
    let said = mj.to_string();
    row_stepper(
        cx,
        s,
        &t("Jobs at once"),
        &said,
        Some(&said),
        (1, 8, 1),
        mj,
        k(Wf::MaxJobs),
    );
    // the example alias follows the worker's own name
    let n = if w.name.is_empty() { example } else { &w.name };
    for (title, ax, wf, suffix) in [
        (
            "Thunderbolt alias",
            "Test Thunderbolt alias",
            Wf::Cable,
            "cable",
        ),
        ("LAN alias (required)", "Test LAN alias", Wf::Lan, "lan"),
        ("VPN alias", "Test VPN alias", Wf::Vpn, "vpn"),
    ] {
        let alias = sidekick_app::forms::text(d, Fk::W(i, wf))
            .trim()
            .to_string();
        let mut b = btn(t("Test"), Op::Ssh(form, i, wf));
        b.ax = Some(t(ax));
        b.on = !alias.is_empty();
        row_field(
            cx,
            s,
            &t(title),
            k(wf),
            &format!("{n}-{suffix}"),
            true,
            d,
            Some(b),
        );
        ssh_badge(cx, s, &alias, f.copied.as_deref());
    }
}

/// `SSHBadge` under an alias row: icon + word, never colour alone; the fix can be copied.
fn ssh_badge(cx: &mut Cx, s: &mut Sec, alias: &str, copied: Option<&str>) {
    if alias.is_empty() {
        return;
    }
    let th = cx.th;
    if cx.busy(&ssh_key(alias)) {
        let y = s.y - 6.0;
        cx.spinner(s.doc, s.x + PAD, y);
        put(
            s.doc,
            &cx.label(&t("Testing…"), &font(12.0, Wt::Regular), th.text2),
            s.x + PAD + 22.0,
            y,
            200.0,
            16.0,
        );
        s.y = y + 26.0;
        return;
    }
    let Some(r) = cx.st.ssh_results.get(alias).cloned() else {
        return;
    };
    if r.ok {
        row_note(
            cx,
            s,
            &t("Connected"),
            th.text,
            Some("checkmark.circle.fill"),
        );
        return;
    }
    row_note(
        cx,
        s,
        &t("No connection"),
        th.fail,
        Some("xmark.octagon.fill"),
    );
    if let Some(e) = &r.error {
        s.y += 4.0;
        row_note(cx, s, e, th.text2, None);
    }
    if let Some(fx) = &r.fix {
        fix_row(cx, s, fx, copied);
    }
}

/// Data folder (+ Choose…) and, on a host, the shared drive: S6 Data and S7 step 3.
fn data_rows(cx: &mut Cx, s: &mut Sec, form: Form, d: &Config, share: bool) {
    row_field(
        cx,
        s,
        &t("Data folder"),
        (form, Fk::DataRoot),
        "/Volumes/Work",
        true,
        d,
        Some(btn(t("Choose…"), Op::Choose(form))),
    );
    if share {
        row_field(
            cx,
            s,
            &t("Shared drive (SMB)"),
            (form, Fk::Share),
            "smb://my-host.local/Work",
            true,
            d,
            None,
        );
    }
}

/// v1.3 AFD §15 S6 on a worker: "This Mac as a worker" (U62 keepAwake, R82 temperature reader,
/// R91 sleep rule, the Keychain for the quota).
fn worker_self(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64, f: &Forms) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let s = &f.settings;
    let d = &s.draft;
    let rule = st.awake.as_ref().and_then(|a| a.rule) == Some(true);
    let mut sec = Sec::new(cx, doc, x, y, w, Some(&t("This Mac as a worker")));
    let auto = d.sleep_off();
    let ry = sec.row(cx);
    let lw = sec.w - 2.0 * PAD - 220.0;
    let mut h = row_label(
        cx,
        &sec,
        ry,
        &t("Stay awake while a worker"),
        Some(&t(
            "Automatic: while the host has this Mac switched on as a worker and it is plugged in, macOS does not sleep, even with the lid closed. On battery it sleeps as usual, except while a job runs here. Back to normal when it is switched off, when Sidekick quits, or below 20% battery.",
        )),
        lw,
    );
    let p = cx.picker(
        &[t("Automatic"), t("setting.off")],
        usize::from(!auto),
        &t("Stay awake while a worker"),
        Act::Screen(Op::Edit(Form::Settings, Fk::SleepOff)),
    );
    let pw = p
        .sizeThatFits(objc2_foundation::NSSize::new(220.0, 30.0))
        .width;
    put(doc, &p, x + w - PAD - pw, ry + 8.0, pw, 26.0);
    if auto && !rule {
        let (l, lh) = cx.wrap(
            &t("Not working yet: the sudo rule is not installed. Until then this Mac sleeps when the lid closes."),
            &font(12.0, Wt::Regular),
            th.warn,
            lw,
        );
        put(doc, &l, x + PAD, ry + h - 9.0, lw, lh);
        h += lh + 2.0;
    }
    sec.y = ry + h;
    if !rule {
        let mut b = btn(t("Install sleep rule…"), Op::Awake);
        b.sym = Some("moon.zzz");
        b.on = !cx.busy(AWAKE);
        let busy = cx.busy(AWAKE);
        row_button(
            cx,
            &mut sec,
            &t("Sleep rule"),
            Some(&t(
                "Installs one sudo rule that lets Sidekick run only “pmset -a disablesleep 0” and “… 1” without a password. macOS asks for an admin password once. To remove it: sudo rm /etc/sudoers.d/sidekick-awake",
            )),
            b,
            busy,
        );
        if let Some(n) = &s.rule_note {
            row_note(cx, &mut sec, n, th.fail, None);
        }
    }
    let on = d
        .worker
        .as_ref()
        .and_then(|w| w.keep_awake)
        .unwrap_or(false);
    row_switch(
        cx,
        &mut sec,
        &t("Stay awake on power"),
        Some(&t(
            "Keeps this Mac from sleeping while Sidekick runs and it is plugged in. On battery it sleeps as usual.",
        )),
        on,
        Op::Set(Form::Settings, Fk::KeepAwake, !on),
    );
    let sub = t(
        "Now the host only sees the macOS slowdown signal for this Mac. With the reader it also sees heat level and CPU power. macOS asks for an admin password once.",
    );
    if st.suhu_installed() {
        done_row(cx, &mut sec, &t("Temperature reading"), &sub, &t("On"));
    } else {
        let busy = cx.busy(SUHU);
        let mut b = btn(t("Turn on temperature reading…"), Op::Suhu);
        b.sym = Some("thermometer.medium");
        b.on = !busy;
        row_button(cx, &mut sec, &t("Temperature reading"), Some(&sub), b, busy);
    }
    if let Some(n) = &s.suhu_note {
        row_note(cx, &mut sec, n, th.fail, None);
    }
    let sub = t("Needed to read the Claude quota on this Mac. Sidekick only reads it.");
    let q = st
        .quota
        .as_ref()
        .and_then(|q| q.machines.first())
        .and_then(|m| m.sources.iter().find(|s| s.name == "claude"));
    if q.is_none_or(|q| q.state == "permit") {
        let busy = cx.busy(KEYCHAIN) || st.quota_reading;
        let bt = cx.button(&t("Allow Keychain…"), Act::Keychain, false);
        if let Some(img) = symbol_image("key", 12.0) {
            bt.setImage(Some(&img));
            bt.setImagePosition(NSCellImagePosition::ImageLeading);
        }
        bt.setEnabled(!busy);
        let ry = sec.row(cx);
        let h = row_label(
            cx,
            &sec,
            ry,
            &t("Claude Code login in the Keychain"),
            Some(&sub),
            sec.w - 2.0 * PAD - 260.0,
        );
        let bw = cx.button_w(&bt);
        put(doc, &bt, x + w - PAD - bw, ry + 8.0, bw, 24.0);
        if busy {
            cx.spinner(doc, x + w - PAD - bw - 24.0, ry + 12.0);
        }
        sec.y = ry + h;
    } else {
        done_row(
            cx,
            &mut sec,
            &t("Claude Code login in the Keychain"),
            &sub,
            &t("Allowed"),
        );
    }
    sec.end(cx, &[])
}

/// A row whose thing is already done: the label and a checkmark with the word.
fn done_row(cx: &mut Cx, s: &mut Sec, title: &str, sub: &str, word: &str) {
    let ry = s.row(cx);
    let h = row_label(cx, s, ry, title, Some(sub), s.w - 2.0 * PAD - 260.0);
    let l = cx.label(word, &font(13.0, Wt::Regular), cx.th.text2);
    let lw = cx.text_w(&l);
    let rx = s.x + s.w - PAD;
    put(s.doc, &l, rx - lw, ry + 11.0, lw, 17.0);
    cx.symbol(
        s.doc,
        "checkmark.circle",
        12.0,
        cx.th.text2,
        rx - lw - 20.0,
        ry + 11.0,
    );
    s.y = ry + h;
}

/// v1.3 B3: Model quota (BSD 9.1 ranges).
fn quota_section(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64, d: &Config) -> f64 {
    let q = d.quota.clone().unwrap_or_default();
    let k = |fk| (Form::Settings, fk);
    let mut sec = Sec::new(cx, doc, x, y, w, Some(&t("Model quota")));
    let auto = q.auto.unwrap_or(true);
    row_switch(
        cx,
        &mut sec,
        &t("Read quota automatically"),
        None,
        auto,
        Op::Set(Form::Settings, Fk::QAuto, !auto),
    );
    let mins = q.minutes.unwrap_or(5);
    let said = tf("%lld min", &[&mins]);
    row_stepper(
        cx,
        &mut sec,
        &t("Read every"),
        &said,
        Some(&said),
        (5, 1440, 5),
        mins,
        k(Fk::QMinutes),
    );
    let low = q.low_pct.unwrap_or(10);
    let said = if low == 0 {
        t("Off")
    } else {
        format!("{low}%")
    };
    row_stepper(
        cx,
        &mut sec,
        &t("Flag when left is below"),
        &said,
        Some(&said),
        (0, 99, 1),
        low,
        k(Fk::QLow),
    );
    row_field(
        cx,
        &mut sec,
        &t("Sources not to read"),
        k(Fk::QExclude),
        "openrouter",
        false,
        d,
        None,
    );
    if quota_exclude_bad(d) {
        row_note(
            cx,
            &mut sec,
            &t("Use codex, claude or openrouter."),
            cx.th.fail,
            None,
        );
    }
    sec.end(cx, &[t("Read from the Claude Code and Codex logins on each Mac. One limit flags the screen and sends Telegram; 0 turns both off.")])
}

/// Telegram (R25 R26 U12): the token goes to `sidekick telegram set` on stdin and lives only in the
/// Keychain; the app never reads it back.
fn telegram_section(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    f: &Forms,
    chat: Option<&str>,
) -> f64 {
    let th = cx.th;
    let s = &f.settings;
    let d = &s.draft;
    let busy = cx.busy(TELEGRAM);
    let mut sec = Sec::new(cx, doc, x, y, w, Some(&t("Telegram")));
    // bot token: a secure field and Save token
    let ry = sec.row(cx);
    let lw = sec.lw();
    row_label(cx, &sec, ry, &t("Bot token"), None, lw - 12.0);
    let mut b = btn(t("Save token"), Op::Telegram("set"));
    b.on = !s.token.is_empty() && !busy;
    let right = place(cx, doc, b, x + w - PAD, ry + 8.0) - 8.0;
    let token = s.token.clone();
    let fld = cx.field(
        (Form::Settings, Fk::Token),
        "123456:ABC…",
        &t("Bot token"),
        &mono(13.0),
        true,
        move |typed| (typed != token).then_some(token),
    );
    put(
        doc,
        &fld,
        x + PAD + lw,
        ry + 9.0,
        right - x - PAD - lw,
        22.0,
    );
    sec.y = ry + ROW;
    // chat
    let ry = sec.row(cx);
    row_label(cx, &sec, ry, &t("Chat"), None, lw - 12.0);
    let mut b = btn(t("Send test"), Op::Telegram("test"));
    b.on = chat.is_some() && !busy;
    let mut rx = place(cx, doc, b, x + w - PAD, ry + 8.0) - 8.0;
    let mut b = btn(t("Link chat"), Op::Telegram("link"));
    b.on = !busy;
    rx = place(cx, doc, b, rx, ry + 8.0) - 8.0;
    let (txt, col) = match chat {
        Some(c) => (c.to_string(), th.text),
        None => (t("Not linked"), th.text2),
    };
    put(
        doc,
        &cx.label(&txt, &crate::ui::digits(13.0), col),
        x + PAD + lw,
        ry + 11.0,
        rx - x - PAD - lw,
        17.0,
    );
    sec.y = ry + ROW;
    if busy {
        let ny = sec.y - 6.0;
        cx.spinner(doc, x + PAD, ny);
        put(
            doc,
            &cx.label(&t("Asking Telegram…"), &font(12.0, Wt::Regular), th.text2),
            x + PAD + 22.0,
            ny,
            300.0,
            16.0,
        );
        sec.y = ny + 26.0;
    } else if let Some((ok, text)) = &s.tg_result {
        let (sym, col) = if *ok {
            ("checkmark.circle.fill", th.text)
        } else {
            ("xmark.octagon.fill", th.fail)
        };
        row_note(cx, &mut sec, text, col, Some(sym));
    }
    row_field(
        cx,
        &mut sec,
        &t("Daily summary at"),
        (Form::Settings, Fk::Summary),
        "21:00",
        true,
        d,
        None,
    );
    if summary_bad(d) {
        row_note(
            cx,
            &mut sec,
            &t("Use HH:MM, for example 21:00."),
            th.fail,
            None,
        );
    }
    let id = d.telegram.as_ref().and_then(|t| t.lang.as_deref()) == Some("id");
    row_popup(
        cx,
        &mut sec,
        &t("Message language"),
        &["English".to_string(), "Bahasa Indonesia".to_string()],
        usize::from(id),
        (Form::Settings, Fk::Lang),
    );
    sec.end(cx, &[t("Make a bot with @BotFather, save its token, send the bot any message, then press Link chat. The token is kept in the Keychain, not in config.json.")])
}

/// Board and web page: port 1024-65535, hidden sources, bots, stale days, phone sign-in.
fn board_web(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64, d: &Config) -> f64 {
    let th = cx.th;
    let k = |fk| (Form::Settings, fk);
    let mut sec = Sec::new(cx, doc, x, y, w, Some(&t("Board and web page")));
    row_field(
        cx,
        &mut sec,
        &t("Web page port"),
        k(Fk::WebPort),
        "8765",
        true,
        d,
        None,
    );
    if web_port_bad(d) {
        row_note(
            cx,
            &mut sec,
            &t("Use a port from 1024 to 65535."),
            th.fail,
            None,
        );
    }
    row_field(
        cx,
        &mut sec,
        &t("Hide from the board"),
        k(Fk::BoardExclude),
        "hermes-chat:private, antigravity",
        true,
        d,
        None,
    );
    row_field(
        cx,
        &mut sec,
        &t("Telegram bots"),
        k(Fk::Bots),
        "infra=MyInfraBot, perumnet=MyAppBot",
        true,
        d,
        None,
    );
    let sd = d.board.as_ref().and_then(|b| b.stale_days).unwrap_or(7);
    let said = tf("Stale after %lld days", &[&sd]);
    row_stepper(
        cx,
        &mut sec,
        &said,
        &said,
        None,
        (1, 365, 1),
        sd,
        k(Fk::StaleDays),
    );
    let login = d.web.as_ref().and_then(|w| w.login) == Some(true);
    row_switch(
        cx,
        &mut sec,
        &t("Sign in on the web page to act from the phone"),
        None,
        login,
        Op::Set(Form::Settings, Fk::WebLogin, !login),
    );
    if login_needs_port(d) {
        row_note(
            cx,
            &mut sec,
            &t("Set a web page port first."),
            th.fail,
            None,
        );
    }
    sec.end(
        cx,
        &[
            t("The page is served on 127.0.0.1 only while the background report runs. Your phone reaches it through Tailscale. Hidden entries are a source, or source:agent, and never reach board.json."),
            t("Telegram bots: Hermes profile = bot username, so a card gets Open in Telegram. Sign-in uses your Mac account and password; without it the page stays read-only."),
        ],
    )
}

/// Page opened (`load`): the saved file, unless an unsaved draft is still open; the login state;
/// the linked Telegram chat (`readChat`).
pub fn settings_open() {
    with_ui(|u| {
        let demo = u.store.demo.is_some();
        let c = u.store.load_config().unwrap_or_default();
        let home = u.store.paths.user_home().to_path_buf();
        let s = &mut u.forms.settings;
        s.open(c);
        s.login = demo || platform::login_on(&home);
        note_login(s, demo, &home);
    });
    bg("chat".into(), |s| s.read_chat(), None);
}

/// A clean draft follows the file (the demo's config comes from the first status); an unsaved
/// edit is never replaced.
pub fn settings_follow(u: &mut Ui) {
    let s = &mut u.forms.settings;
    if s.saved.is_none() || s.dirty() {
        return;
    }
    let c = u.store.load_config().unwrap_or_default();
    if s.saved.as_ref() != Some(&c) {
        s.saved = Some(c.clone());
        s.draft = c;
    }
}

fn note_login(s: &mut sidekick_app::forms::Settings, demo: bool, home: &std::path::Path) {
    if !demo && platform::login_status().requires_approval() && !platform::login_agent_on(home) {
        s.login_note = Some(t(
            "macOS is waiting for your approval in System Settings > General > Login Items.",
        ));
    } else if s.login_note.is_some() && s.login {
        s.login_note = None;
    }
}

/// U130: SMAppService first, the LaunchAgent when macOS refuses; the demo only flips the switch.
fn set_login(on: bool) {
    with_ui(|u| {
        let demo = u.store.demo.is_some();
        let home = u.store.paths.user_home().to_path_buf();
        let s = &mut u.forms.settings;
        if demo {
            s.login = on;
            return;
        }
        match platform::set_login(on) {
            Ok(platform::LoginChange::Agent) => {
                s.login_note = Some(t(
                    "macOS refused the login item, so Sidekick registered a login agent instead.",
                ))
            }
            Ok(_) => {}
            Err(e) => s.login_note = Some(e),
        }
        s.login = platform::login_on(&home);
        note_login(s, demo, &home);
    });
    render_if_visible();
}

fn settings_save() {
    end_editing();
    let Some(draft) = with_ui(|u| {
        u.forms.settings.error = None;
        u.forms.settings.draft.clone()
    }) else {
        return;
    };
    bg_then(
        SAVE.into(),
        move |s| {
            s.save(&draft)?;
            let c = if s.demo.is_some() {
                draft
            } else {
                s.load_config().unwrap_or(draft)
            };
            Ok((c, s.now()))
        },
        |r: Result<(Config, i64), String>| {
            with_ui(|u| {
                let s = &mut u.forms.settings;
                match r {
                    Ok((c, at)) => {
                        s.saved = Some(c.clone());
                        s.draft = c;
                        s.saved_at = Some(at);
                    }
                    Err(e) => s.error = Some(e),
                }
            });
        },
    );
}

fn telegram(verb: &'static str) {
    end_editing();
    let Some(token) = with_ui(|u| {
        u.forms.settings.tg_result = None;
        (verb == "set").then(|| u.forms.settings.token.clone())
    }) else {
        return;
    };
    bg_then(
        TELEGRAM.into(),
        move |s| s.telegram_action(verb, token.as_deref()),
        move |r| {
            with_ui(|u| {
                let s = &mut u.forms.settings;
                if r.is_ok() && verb == "set" {
                    s.token.clear();
                }
                s.tg_result = Some(match r {
                    Ok(t) => (true, t),
                    Err(e) => (false, e),
                });
            });
        },
    );
}

/// The window's field editor goes, so a field shows the draft again (Revert, a moved worker).
fn end_editing() {
    let w = with_ui(|u| u.win.as_ref().map(|w| w.win.clone())).flatten();
    if let Some(w) = w {
        w.makeFirstResponder(None);
    }
}

fn choose(form: Form) {
    let p = NSOpenPanel::openPanel(mtm());
    p.setCanChooseDirectories(true);
    p.setCanChooseFiles(false);
    p.setCanCreateDirectories(true);
    if p.runModal() == NSModalResponseOK
        && let Some(path) = p.URL().and_then(|u| u.path())
    {
        end_editing();
        with_ui(|u| {
            if let Some(d) = u.forms.draft(form) {
                d.data_root = path.to_string();
            }
        });
        render_if_visible();
    }
}

// ---- S7 Setup ----

/// S7 (`SetupView`): one step at a time, Continue only once the step's test passed, then save and
/// `sidekick doctor`. Shown as a page of the main window, opened from "Set up Sidekick".
pub fn setup(cx: &mut Cx, doc: &NSView, dw: f64, f: &Forms) -> f64 {
    let Some(s) = &f.setup else { return 0.0 };
    let th = cx.th;
    let (x, cw) = (24.0, (dw - 48.0).min(640.0));
    let mut y = 24.0;
    let n = s.steps().len();
    let i = s.index() + 1;
    put(
        doc,
        &cx.label(
            &tf("Step %lld of %lld", &[&i, &n]),
            &font(12.0, Wt::Medium),
            th.text2,
        ),
        x,
        y,
        cw,
        16.0,
    );
    y += 20.0;
    put(
        doc,
        &cx.label(&s.title(), &font(20.0, Wt::Semibold), th.text),
        x,
        y,
        cw,
        26.0,
    );
    y += 32.0;
    let (l, h) = cx.wrap(&s.lead(), &font(13.0, Wt::Regular), th.text2, cw);
    put(doc, &l, x, y, cw, h);
    y += h + 20.0;
    let d = &s.draft;
    let testing = cx.busy(DOCTOR);
    match s.step {
        Step::Role => {
            // segmented, not radio: the unselected radio ring is 1.24:1 and cannot be restyled
            let mut sec = Sec::new(cx, doc, x, y, cw, None);
            let ry = sec.row(cx);
            let p = cx.picker(
                &[t("Host"), t("Worker")],
                usize::from(d.role != "host"),
                &t("This Mac is"),
                Act::Screen(Op::Edit(Form::Setup, Fk::Role)),
            );
            put(doc, &p, x + PAD, ry + 12.0, cw - 2.0 * PAD, 26.0);
            let cap = t(if d.role == "host" {
                "Sends jobs to workers."
            } else {
                "Runs jobs from a host."
            });
            put(
                doc,
                &cx.label(&cap, &font(12.0, Wt::Regular), th.text2),
                x + PAD,
                ry + 46.0,
                cw - 2.0 * PAD,
                16.0,
            );
            sec.y = ry + 74.0;
            y = sec.end(cx, &[]);
        }
        Step::Workers => {
            let ws = d.workers.as_deref().unwrap_or(&[]);
            for (i, w) in ws.iter().enumerate() {
                let head = if w.name.is_empty() {
                    tf("Worker %lld", &[&(i + 1)])
                } else {
                    w.name.clone()
                };
                put(
                    doc,
                    &cx.label(&head, &font(13.0, Wt::Semibold), th.text),
                    x + 4.0,
                    y + 3.0,
                    cw - 100.0,
                    17.0,
                );
                if ws.len() > 1 {
                    let (r, rw) = link(
                        cx,
                        &t("Remove"),
                        Act::Screen(Op::RemoveWorker(Form::Setup, i)),
                        th.text2,
                        13.0,
                    );
                    r.setAccessibilityLabel(Some(&ns(&tf("Remove %@", &[&head]))));
                    put(doc, &r, x + cw - 4.0 - rw, y, rw, 22.0);
                }
                y += 28.0;
                let mut sec = Sec::new(cx, doc, x, y, cw, None);
                let example = if i == 0 { "macbook" } else { "studio" };
                worker_fields(cx, &mut sec, Form::Setup, i, w, example, f);
                y = sec.end(cx, &[]);
            }
            let mut sec = Sec::new(cx, doc, x, y, cw, None);
            let ry = sec.row(cx);
            let bt = make(cx, btn(t("Add another worker"), Op::AddWorker(Form::Setup)));
            let bw = cx.button_w(&bt);
            put(doc, &bt, x + PAD, ry + 8.0, bw, 24.0);
            sec.y = ry + ROW;
            y = sec.end(cx, &[]);
        }
        Step::Data => {
            let mut sec = Sec::new(cx, doc, x, y, cw, None);
            data_rows(cx, &mut sec, Form::Setup, d, d.role == "host");
            test_row(
                cx,
                &mut sec,
                &t("Test folder"),
                !testing && !d.data_root.is_empty(),
                testing,
            );
            y = sec.end(cx, &[]);
            y = checks(cx, doc, x, y, cw, s, f.copied.as_deref());
        }
        Step::Ports => {
            let mut sec = Sec::new(cx, doc, x, y, cw, None);
            row_field(
                cx,
                &mut sec,
                &t("Forwarded ports"),
                (Form::Setup, Fk::Ports),
                "20128",
                true,
                d,
                None,
            );
            if d.forward_ports.as_ref().is_some_and(|p| !p.is_empty()) {
                test_row(
                    cx,
                    &mut sec,
                    &t("Test ports"),
                    !testing && !d.data_root.is_empty(),
                    testing,
                );
            }
            y = sec.end(cx, &[t("A port that fails here usually needs its tunnel started; the last step shows the command.")]);
            y = checks(cx, doc, x, y, cw, s, f.copied.as_deref());
        }
        Step::Done => {
            if testing && s.doctor.is_none() {
                let mut sec = Sec::new(cx, doc, x, y, cw, None);
                let ry = sec.row(cx);
                cx.spinner(doc, x + PAD, ry + 12.0);
                put(
                    doc,
                    &cx.label(
                        &t("Running sidekick doctor…"),
                        &font(13.0, Wt::Regular),
                        th.text2,
                    ),
                    x + PAD + 24.0,
                    ry + 11.0,
                    cw - 60.0,
                    17.0,
                );
                sec.y = ry + ROW;
                y = sec.end(cx, &[]);
            }
            y = checks(cx, doc, x, y, cw, s, f.copied.as_deref());
            if let Some(sum) = s.summary() {
                let ok = s.doctor.as_ref().is_some_and(|d| d.ok);
                let mut sec = Sec::new(cx, doc, x, y, cw, None);
                let ry = sec.row(cx);
                let (l, h) = cx.wrap(
                    &sum,
                    &font(13.0, Wt::Medium),
                    if ok { th.text } else { th.text2 },
                    cw - 2.0 * PAD,
                );
                put(doc, &l, x + PAD, ry + 11.0, cw - 2.0 * PAD, h);
                sec.y = ry + h + 22.0;
                y = sec.end(cx, &[]);
            }
        }
    }
    y + 8.0
}

fn test_row(cx: &mut Cx, s: &mut Sec, label: &str, on: bool, testing: bool) {
    let ry = s.row(cx);
    let mut b = btn(label.to_string(), Op::Test);
    b.on = on;
    let bt = make(cx, b);
    let bw = cx.button_w(&bt);
    put(s.doc, &bt, s.x + PAD, ry + 8.0, bw, 24.0);
    if testing {
        cx.spinner(s.doc, s.x + PAD + bw + 8.0, ry + 12.0);
    }
    s.y = ry + ROW;
}

/// The step's `sidekick doctor` rows: icon + CLI check name + word, and the fix to copy.
fn checks(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    s: &Setup,
    copied: Option<&str>,
) -> f64 {
    let rows: Vec<DoctorCheck> = s.checks().into_iter().cloned().collect();
    if rows.is_empty() {
        return y;
    }
    let th = cx.th;
    let mut sec = Sec::new(cx, doc, x, y, w, Some(&t("sidekick doctor")));
    for c in &rows {
        let ry = sec.row(cx);
        // passes, but has a fix (no VPN path yet)
        let warn = c.warn == Some(true);
        let (sym, col, word) = if warn {
            ("exclamationmark.triangle.fill", th.warn, t("Warning"))
        } else if c.ok {
            ("checkmark.circle.fill", th.text2, t("OK"))
        } else {
            ("xmark.octagon.fill", th.fail, t("Failed"))
        };
        cx.symbol(doc, sym, 12.0, col, x + PAD, ry + 11.0);
        let wl = cx.label(&word, &font(12.0, Wt::Medium), col);
        let ww = cx.text_w(&wl);
        put(doc, &wl, x + w - PAD - ww, ry + 11.0, ww, 16.0);
        let name = if c.target == "host" {
            c.check.clone()
        } else {
            format!("{}: {}", c.target, c.check)
        };
        // check names are CLI ids, so mono; a long path stays on one line, cut in the middle (B-11)
        let nl = cx.label(&name, &mono(12.0), th.text);
        nl.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        nl.setToolTip(Some(&ns(&c.check)));
        nl.setAccessibilityLabel(Some(&ns(&format!("{name}, {word}"))));
        put(
            doc,
            &nl,
            x + PAD + 22.0,
            ry + 11.0,
            w - 2.0 * PAD - 34.0 - ww,
            16.0,
        );
        sec.y = ry + 38.0;
        if let Some(fx) = &c.fix {
            fix_row(cx, &mut sec, fx, copied);
        }
    }
    sec.end(cx, &[])
}

/// Page opened: a new setup unless one is open; `-setupStep` picks the step. The demo opens it
/// filled in, as if the user had typed it, and runs the step's test.
pub fn setup_open() {
    let Some(demo_step) = with_ui(|u| {
        if u.forms.setup.is_some() {
            return None;
        }
        let step = NSUserDefaults::standardUserDefaults()
            .stringForKey(ns_string!("setupStep"))
            .map(|s| s.to_string());
        let mut s = Setup::new(step.as_deref());
        let demo = u.store.demo.is_some();
        if demo {
            s.draft = Demo::config(&["macbook".to_string()]);
            s.draft.forward_ports = Some(vec![20128]);
        }
        let step = s.step;
        u.forms.setup = Some(s);
        Some(demo.then_some(step))
    })
    .flatten() else {
        return;
    };
    match demo_step {
        Some(Step::Workers) => ssh_test("macbook-lan".into()),
        Some(Step::Data | Step::Done) => setup_check(),
        _ => {}
    }
}

fn ssh_test(alias: String) {
    if alias.is_empty() {
        return;
    }
    bg(
        ssh_key(&alias),
        move |s| {
            s.ssh_test(&alias);
        },
        None,
    );
}

/// `sidekick doctor` on the draft (before saving) or on the saved file.
fn setup_check() {
    let Some((draft, saved)) = with_ui(|u| {
        let s = u.forms.setup.as_mut()?;
        s.error = None;
        Some((s.final_draft(), s.saved))
    })
    .flatten() else {
        return;
    };
    bg_then(
        DOCTOR.into(),
        move |s| s.doctor((!saved).then_some(&draft)),
        |r| {
            with_ui(|u| {
                if let Some(s) = u.forms.setup.as_mut() {
                    match r {
                        Ok(d) => s.doctor = Some(d),
                        Err(e) => s.error = Some(e),
                    }
                }
            });
        },
    );
}

fn setup_save_check() {
    end_editing();
    let Some(draft) = with_ui(|u| {
        let s = u.forms.setup.as_mut()?;
        s.error = None;
        Some(s.final_draft())
    })
    .flatten() else {
        return;
    };
    bg_then(
        DOCTOR.into(),
        move |s| match s.save(&draft) {
            Err(e) => Err(e),
            Ok(()) => Ok(s.doctor(None)),
        },
        |r| {
            with_ui(|u| {
                let Some(s) = u.forms.setup.as_mut() else {
                    return;
                };
                match r {
                    Err(e) => s.error = Some(e),
                    Ok(d) => {
                        s.saved = true;
                        s.doctor = None;
                        match d {
                            Ok(d) => s.doctor = Some(d),
                            Err(e) => s.error = Some(e),
                        }
                    }
                }
            });
        },
    );
}

// ---- the button bar under S6 and S7 ----

pub fn has_footer(u: &Ui) -> bool {
    match u.page {
        Page::Settings => true,
        Page::Setup => u.forms.setup.is_some(),
        _ => false,
    }
}

pub fn footer(cx: &mut Cx, bar: &NSView, w: f64, u: &Ui) {
    let th = cx.th;
    put(bar, &cx.boxed(th.surface, 0.0), 0.0, 0.0, w, 53.0);
    cx.hair(bar, 0.0, 0.0, w);
    let mut rx = w - 20.0;
    let y = 15.0;
    let note: Option<(String, u32)> = if u.page == Page::Settings {
        let s = &u.forms.settings;
        let busy = cx.busy(SAVE);
        let dirty = s.dirty();
        let save = make(
            cx,
            Btn {
                on: dirty && !busy,
                prominent: true,
                ..btn(t("Save"), Op::Save)
            },
        );
        key_equivalent(&save, "⌘S");
        let bw = cx.button_w(&save);
        rx -= bw;
        put(bar, &save, rx, y, bw, 24.0);
        if busy {
            cx.spinner(bar, rx - 24.0, y + 4.0);
            rx -= 24.0;
        }
        let mut b = btn(t("Revert"), Op::Revert);
        b.on = dirty && !busy;
        rx = place(cx, bar, b, rx - 10.0, y);
        s.footer(hm)
            .map(|(t, fail)| (t, if fail { th.fail } else { th.text2 }))
    } else {
        let Some(s) = &u.forms.setup else { return };
        let testing = cx.busy(DOCTOR);
        let ok = s.doctor.as_ref().is_some_and(|d| d.ok);
        let primary = match (s.step, s.saved, ok) {
            (Step::Done, true, true) => btn(t("Open Sidekick"), Op::Finish),
            (Step::Done, true, false) => Btn {
                on: !testing,
                ..btn(t("Check again"), Op::Test)
            },
            (Step::Done, false, _) => Btn {
                on: !testing,
                ..btn(t("Save and check"), Op::SaveCheck)
            },
            _ => Btn {
                on: s.can_continue(&cx.st.ssh_results),
                ..btn(t("Continue"), Op::Continue)
            },
        };
        let p = make(
            cx,
            Btn {
                prominent: true,
                ..primary
            },
        );
        p.setKeyEquivalent(&ns("\r"));
        let bw = cx.button_w(&p);
        rx -= bw;
        put(bar, &p, rx, y, bw, 24.0);
        if s.index() > 0 && !s.saved {
            rx = place(cx, bar, btn(t("Back"), Op::Back), rx - 10.0, y);
        }
        if !(s.saved && ok) {
            rx = place(cx, bar, btn(t("Cancel"), Op::Cancel), rx - 10.0, y);
        }
        s.error
            .clone()
            .map(|e| (e, th.fail))
            .or_else(|| s.blocker(&cx.st.ssh_results).map(|b| (b, th.text2)))
    };
    if let Some((text, col)) = note {
        let lw = rx - 20.0 - 16.0;
        let (l, h) = cx.wrap(&text, &font(13.0, Wt::Regular), col, lw);
        let h = h.min(36.0);
        l.setMaximumNumberOfLines(2);
        put(bar, &l, 20.0, (53.0 - h) / 2.0, lw, h);
    }
}

// ---- actions ----

/// Text the fields got since the last render (typed, pasted, set by VoiceOver) goes into the
/// drafts. Runs before every render and every action, so a draft is never behind its field.
pub fn harvest(u: &mut Ui) {
    let changed: Vec<((Form, Fk), String)> = u
        .fields
        .borrow_mut()
        .iter_mut()
        .filter_map(|(k, (f, last))| {
            let cur = f.stringValue().to_string();
            (cur != *last).then(|| {
                *last = cur.clone();
                (*k, cur)
            })
        })
        .collect();
    for ((form, k), s) in changed {
        if k == Fk::Token {
            u.forms.settings.token = s;
        } else if let Some(d) = u.forms.draft(form) {
            set(d, k, Val::Text(s));
        }
    }
}

pub fn value(op: Op, v: i64) {
    with_ui(harvest);
    match op {
        Op::Edit(form, k) => {
            with_ui(|u| {
                if let Some(d) = u.forms.draft(form) {
                    set(d, k, Val::Int(v));
                }
            });
        }
        Op::ToolsPick => {
            with_ui(|u| {
                let name = u
                    .forms
                    .tools
                    .report
                    .as_ref()
                    .and_then(|r| r.workers.get(usize::try_from(v).ok()?))
                    .map(|w| w.name.clone());
                u.forms.tools.worker = name;
            });
        }
        _ => return,
    }
    render_if_visible();
}

fn edit_workers(form: Form, f: impl FnOnce(&mut Vec<ConfigWorker>)) {
    end_editing();
    with_ui(|u| {
        if let Some(d) = u.forms.draft(form) {
            f(d.workers.get_or_insert_with(Vec::new));
        }
    });
    render_if_visible();
}

pub fn perform(op: Op) {
    with_ui(harvest);
    match op {
        Op::Edit(..) | Op::ToolsPick => {}
        Op::Set(form, k, on) => {
            with_ui(|u| {
                if let Some(d) = u.forms.draft(form) {
                    set(d, k, Val::On(on));
                }
            });
            render_if_visible();
        }
        Op::ToolsLoad => tools_load(),
        Op::ToolsSync(name) => tools_sync(name),
        Op::ToolsStop => {
            with_ui(|u| {
                if let Some(c) = &u.forms.tools.cancel {
                    c.cancel();
                }
            });
        }
        Op::ToolsRevive(args) => {
            let key = Store::pending_key(&args.iter().map(String::as_str).collect::<Vec<_>>());
            bg_then(
                key,
                move |s| {
                    s.act(&args.iter().map(String::as_str).collect::<Vec<_>>());
                    s.tools()
                },
                tools_done,
            );
        }
        Op::Revert => {
            end_editing();
            with_ui(|u| u.forms.settings.revert());
            render_if_visible();
        }
        Op::Save => settings_save(),
        Op::Choose(form) => choose(form),
        Op::AddWorker(form) => edit_workers(form, |ws| ws.push(ConfigWorker::default())),
        Op::RemoveWorker(form, i) => edit_workers(form, |ws| {
            if i < ws.len() {
                ws.remove(i);
            }
        }),
        Op::Move(i, d) => {
            end_editing();
            with_ui(|u| u.forms.settings.move_worker(i, d));
            render_if_visible();
        }
        Op::Ssh(form, i, wf) => {
            let alias = with_ui(|u| {
                u.forms.draft_ref(form).map(|d| {
                    sidekick_app::forms::text(d, Fk::W(i, wf))
                        .trim()
                        .to_string()
                })
            })
            .flatten()
            .unwrap_or_default();
            ssh_test(alias);
        }
        Op::Telegram(verb) => telegram(verb),
        // AC53/R91: only on click; macOS asks for the admin password itself
        Op::Suhu => bg_then(SUHU.into(), Store::install_suhu, |n| {
            with_ui(|u| u.forms.settings.suhu_note = n);
        }),
        Op::Awake => bg_then(AWAKE.into(), Store::install_awake, |n| {
            with_ui(|u| u.forms.settings.rule_note = n);
        }),
        Op::Login(on) => set_login(on),
        Op::LoginItems => platform::open_login_items(),
        Op::Back | Op::Continue => {
            end_editing();
            let check = with_ui(|u| {
                let s = u.forms.setup.as_mut()?;
                Some(s.go(if matches!(op, Op::Back) { -1 } else { 1 }))
            })
            .flatten()
            .unwrap_or(false);
            render_if_visible();
            if check {
                setup_check();
            }
        }
        Op::Test => setup_check(),
        Op::SaveCheck => setup_save_check(),
        Op::Finish | Op::Cancel => {
            end_editing();
            with_ui(|u| u.forms.setup = None);
            window::open(Some(Page::Overview));
        }
        Op::Copy(cmd) => {
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            // SAFETY: NSPasteboardTypeString is an immutable static.
            pb.setString_forType(&ns(&cmd), unsafe { NSPasteboardTypeString });
            with_ui(|u| u.forms.copied = Some(cmd.clone()));
            render_if_visible();
            // checkmark for 1.5 s, so the copy is seen (review T6 B-9)
            if let Ok(when) = DispatchTime::try_from(Duration::from_millis(1500)) {
                let _ = DispatchQueue::main().after(when, move || {
                    with_ui(|u| {
                        if u.forms.copied.as_deref() == Some(&cmd) {
                            u.forms.copied = None;
                        }
                    });
                    render_if_visible();
                });
            }
        }
    }
}
