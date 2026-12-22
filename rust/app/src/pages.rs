//! D4a pages of the main window: S8 Board (Board.swift), S15 Quota (Quota.swift), S16 Workers
//! (Workers.swift), and the board's answer and close dialogs. Same layout style as window.rs:
//! flipped views, frames computed top-down, every control wired through `Cx`.
use crate::canvas::{self, Canvas, Flip, HoverStyle, Shape};
use crate::panel::release_confirm;
use crate::ui::{
    Act, Cx, Wt, attributed, bg, color, digits, digits_w, font, frame, mono, mtm, ns, put, runs,
    symbol_image,
};
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAccessibility, NSAlert, NSAlertFirstButtonReturn, NSAlertSecondButtonReturn, NSButton,
    NSCellImagePosition, NSControlSize, NSScrollView, NSTextAlignment, NSTextField, NSTextView,
    NSView,
};
use objc2_foundation::{
    NSDate, NSDateFormatter, NSLocale, NSNumber, NSNumberFormatter, NSNumberFormatterStyle,
    NSPoint, NSRect, NSSize,
};
use sidekick_app::board::{
    Board, Card, MSt, Machine as Cell, MachineJob, Note, STATES, Session, Tone, Usage, UsageRow,
    action_note, card_note, card_when, column_empty, column_title, fmt_load, fmt_pct, heavy_detail,
};
use sidekick_app::model::{Link, fmt_tokens, fmt_wait, hm};
use sidekick_app::quota::{
    Machine, QState, Source, Window, band, folds_into_host, is_stale, quota_head, reset_lines,
    source_note, source_title, state_line, window_title,
};
use sidekick_app::store::Store;
use sidekick_app::strings::{lang, t, tf};
use sidekick_app::view::{Dev, Rect, in_anchor};
use sidekick_app::workers::{
    Bars, HCardState, actions_why, card_fixes, day_list, fix_tint, health_cells, worker_sub,
};

/// Pending key of `watch install` from the board banner.
pub const WATCH: &str = "watch install";

// ---- shared pieces ----

/// Page heading, 22 pt (DBD §5); the label's 2 pt text inset is taken back so the first glyph sits
/// on the panels' left edge, as SwiftUI's Text does.
pub fn heading(cx: &Cx, doc: &NSView, x: f64, y: f64, title: &str) {
    put(
        doc,
        &cx.label(title, &font(22.0, Wt::Semibold), cx.th.text),
        x - 2.0,
        y + 2.0,
        400.0,
        28.0,
    );
}

/// Right-aligned 14 pt line ending at `rx`, with an optional symbol before it; returns its left edge.
#[allow(clippy::too_many_arguments)]
fn right_label(
    cx: &Cx,
    parent: &NSView,
    rx: f64,
    y: f64,
    text: &str,
    sym: Option<&str>,
    col: u32,
    wt: Wt,
) -> f64 {
    let l = cx.label(text, &font(14.0, wt), col);
    let w = cx.text_w(&l);
    put(parent, &l, rx - w, y, w, 18.0);
    match sym {
        Some(s) => {
            cx.symbol(parent, s, 13.0, col, rx - w - 22.0, y);
            rx - w - 26.0
        }
        None => rx - w,
    }
}

/// Symbol + text, never colour alone; ok stays quiet (Board.swift `NoteLine`). Returns its height.
pub fn note_line(cx: &Cx, parent: &NSView, x: f64, y: f64, w: f64, n: &Note) -> f64 {
    let th = cx.th;
    let (sym, ic, tc) = match n.tone {
        Tone::Ok => ("checkmark.circle", th.text2, th.text),
        Tone::Warn => ("exclamationmark.triangle", th.warn, th.warn),
        Tone::Fail => ("xmark.octagon", th.fail, th.fail),
    };
    cx.symbol(parent, sym, 13.0, ic, x, y);
    let (l, h) = cx.wrap(&n.text, &font(13.0, Wt::Medium), tc, w - 22.0);
    put(parent, &l, x + 22.0, y, w - 22.0, h);
    h.max(17.0)
}

/// Wrapping text cut after `lines` lines with "…".
fn wrap_lines(
    cx: &Cx,
    s: &str,
    f: &objc2_app_kit::NSFont,
    c: u32,
    w: f64,
    lines: isize,
) -> (Retained<NSTextField>, f64) {
    let (l, _) = cx.wrap(s, f, c, w);
    l.setMaximumNumberOfLines(lines);
    if let Some(cell) = l.cell() {
        cell.setTruncatesLastVisibleLine(true);
    }
    let h = l.sizeThatFits(NSSize::new(w, 10_000.0)).height.ceil();
    (l, h)
}

/// Borderless text button (`.buttonStyle(.link)` / `.borderless`) in a token colour.
pub fn link(cx: &mut Cx, title: &str, a: Act, col: u32, size: f64) -> (Retained<NSButton>, f64) {
    let b = cx.button(title, a, false);
    b.setBordered(false);
    b.setAttributedTitle(&attributed(title, &font(size, Wt::Medium), &color(col)));
    let w = cx.button_w(&b);
    (b, w)
}

/// `DevIcon`: the device outline of `kind`, dim when the machine is off.
#[allow(clippy::too_many_arguments)]
fn dev_icon(cx: &Cx, parent: &NSView, kind: &str, x: f64, y: f64, w: f64, h: f64, dim: bool) {
    let mut s = Vec::new();
    canvas::dev(
        &mut s,
        Dev::of(Some(kind)),
        Rect::new(0.0, 0.0, w, h),
        cx.th,
        !dim,
        dim,
        1.2,
    );
    put(parent, &Canvas::new(cx.mtm, w, h, s), x, y, w, h);
}

/// `t` blended over `base` (SwiftUI `.opacity` on a solid background).
fn mix(base: u32, top: u32, a: f64) -> u32 {
    let ch = |s: u32| {
        let (b, t) = (((base >> s) & 255) as f64, ((top >> s) & 255) as f64);
        ((b + (t - b) * a).round() as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

fn date(ts: i64, template: &str) -> String {
    let f = NSDateFormatter::new();
    f.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(&ns(lang()))));
    f.setLocalizedDateFormatFromTemplate(&ns(template));
    f.stringFromDate(&NSDate::dateWithTimeIntervalSince1970(ts as f64))
        .to_string()
}

/// "Sat 5 Dec" (`EEE d MMM`) in the app language.
fn day_time(ts: i64) -> String {
    format!("{} {}", date(ts, "EEEdMMM"), hm(ts))
}

// ---- S8 Board ----

/// Kind of a board machine, as `Board.dev` reads it.
fn board_kind(b: &Board, m: Option<&str>) -> String {
    match m {
        None | Some("host") => b
            .host
            .as_ref()
            .and_then(|h| h.kind.clone())
            .unwrap_or_else(|| "mini".into()),
        Some(m) => b
            .workers
            .iter()
            .flatten()
            .find(|w| w.name == m)
            .and_then(|w| w.kind.clone())
            .unwrap_or_else(|| m.to_string()),
    }
}

/// S8: header, note, the four columns (or the stale cards), the sources line. A worker shows the
/// host's read-only copy, no actions (S22, D-42).
pub fn board(
    cx: &mut Cx,
    doc: &NSView,
    dw: f64,
    all_done: bool,
    stale: bool,
    releasing: Option<&str>,
) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let ro = st.role.as_deref() == Some("worker");
    let (x, cw) = (24.0, dw - 48.0);
    let mut y = 24.0;
    heading(cx, doc, x, y, &t("Board"));
    let b = st.board.as_ref();
    let rx = x + cw;
    if ro {
        if let Some(b) = b {
            let ago = (st.now() - b.ts) / 60;
            if ago > 3 {
                let s = tf(
                    "Board from the main Mac at %@ · %lld min ago",
                    &[&hm(b.ts), &ago],
                );
                right_label(cx, doc, rx, y + 7.0, &s, Some("clock"), th.warn, Wt::Medium);
            } else {
                let s = tf("Board from the main Mac at %@", &[&hm(b.ts)]);
                right_label(cx, doc, rx, y + 7.0, &s, None, th.text, Wt::Regular);
            }
        }
    } else if !st.report_running {
        let busy = cx.busy(WATCH);
        let bt = cx.button(&t("Install background report"), Act::WatchInstall, true);
        bt.setEnabled(!busy && st.demo.is_none());
        let bw = cx.button_w(&bt);
        put(doc, &bt, rx - bw, y + 4.0, bw, 24.0);
        let mut lx = rx - bw - 12.0;
        if busy {
            cx.spinner(doc, lx - 16.0, y + 8.0);
            lx -= 24.0;
        }
        right_label(
            cx,
            doc,
            lx,
            y + 7.0,
            &t("Background report stopped."),
            Some("exclamationmark.triangle"),
            th.warn,
            Wt::Medium,
        );
    } else if let Some(b) = b {
        let s = tf("Updated %@", &[&hm(b.ts)]);
        right_label(cx, doc, rx, y + 7.0, &s, None, th.text, Wt::Regular);
    }
    y += 32.0 + 4.0;
    let line = |cx: &Cx,
                y: &mut f64,
                sym: Option<&str>,
                s: &str,
                f: Retained<objc2_app_kit::NSFont>,
                c: u32| {
        let ix = if sym.is_some() { 22.0 } else { 0.0 };
        if let Some(sym) = sym {
            cx.symbol(doc, sym, 13.0, c, x, *y);
        }
        let (l, h) = cx.wrap(s, &f, c, cw - ix);
        put(doc, &l, x + ix, *y, cw - ix, h);
        *y += h + 4.0;
    };
    if ro {
        // host.title only comes with a copy; without one the sentence leaves the name out
        let s = match b
            .and_then(|b| b.host.as_ref())
            .and_then(|h| h.title.as_deref())
        {
            Some(n) => tf(
                "Read only on this worker. Answer cards and switch workers on the main Mac (%@).",
                &[&n],
            ),
            None => t("Read only on this worker. Answer cards and switch workers on the main Mac."),
        };
        line(
            cx,
            &mut y,
            Some("eye"),
            &s,
            font(13.0, Wt::Regular),
            th.text2,
        );
        if b.is_some_and(|b| b.truncated == Some(true)) {
            y += 12.0;
            line(
                cx,
                &mut y,
                Some("rectangle.stack.badge.minus"),
                &t(
                    "This copy is cut short: some cards were not sent. Column counts only include cards that arrived; the full board is on the main Mac.",
                ),
                font(13.0, Wt::Medium),
                th.warn,
            );
        }
    } else {
        if b.is_some_and(|b| b.hermes == Some(false)) {
            line(
                cx,
                &mut y,
                None,
                &t("Actions off: Hermes CLI not found."),
                font(12.0, Wt::Regular),
                th.text2,
            );
        }
        if !st.report_running {
            line(
                cx,
                &mut y,
                None,
                &t(
                    "The board loads directly while this tab is open. Telegram and the web page stop until the background report runs again.",
                ),
                font(13.0, Wt::Regular),
                th.text2,
            );
        }
    }
    y += 12.0;
    let Some(b) = b else {
        if ro {
            return worker_empty(cx, doc, x, y, cw);
        }
        if let Some(e) = &st.board_error {
            cx.symbol(
                doc,
                "exclamationmark.triangle",
                28.0,
                th.text2,
                x + cw / 2.0 - 16.0,
                y + 30.0,
            );
            let a = cx.label(
                &t("The board could not be read"),
                &font(17.0, Wt::Semibold),
                th.text,
            );
            a.setAlignment(NSTextAlignment::Center);
            put(doc, &a, x, y + 72.0, cw, 22.0);
            let (l, h) = cx.wrap(e, &font(13.0, Wt::Regular), th.text2, 480.0);
            l.setAlignment(NSTextAlignment::Center);
            put(doc, &l, x + cw / 2.0 - 240.0, y + 100.0, 480.0, h);
            return y + 120.0 + h;
        }
        cx.spinner(doc, x + cw / 2.0 - 70.0, y + 60.0);
        let l = cx.label(&t("Loading the board…"), &font(13.0, Wt::Regular), th.text2);
        put(doc, &l, x + cw / 2.0 - 48.0, y + 59.0, 300.0, 17.0);
        return y + 150.0;
    };
    if let Some(n) = &st.board_note {
        y += note_line(cx, doc, x, y, cw, n) + 16.0;
    }
    if let Some(ss) = b.sessions.as_deref().filter(|s| !ro && !s.is_empty()) {
        y += session_rows(cx, doc, x, y, cw, ss) + 16.0;
    }
    if stale {
        return stale_page(cx, doc, x, y, cw, b) + 8.0;
    }
    // 16 + 8 = 24 to the columns (D-40a)
    y += machines_block(cx, doc, x, y, cw, b, ro) + 24.0;
    if let Some(w) = releasing.and_then(|n| st.status.as_ref()?.worker(n)) {
        y += release_confirm(cx, doc, x, y, cw, w, None) + 16.0;
    }
    y += columns(cx, doc, x, y, cw, b, ro, all_done) + 16.0;
    if ro {
        // D-42b: the host's queue, its waitMinutes, waiting counted to the copy's time
        let bg = cx.panel_bg(doc);
        let title = |n: &str| b.title(Some(n));
        let h = crate::window::queue_table(
            cx,
            doc,
            x,
            y,
            cw,
            b.queue.as_deref().unwrap_or(&[]),
            &title,
            b.wait_minutes.unwrap_or(st.wait_minutes),
            b.ts,
        );
        frame(&bg, x, y, cw, h);
        y += h + 16.0;
    } else if let Some(u) = &b.usage {
        y += usage_panel(cx, doc, x, y, cw, u) + 16.0;
    }
    let s = format!(
        "{} · {}",
        tf("%lld sources read", &[&b.sources_read()]),
        t("omp, Codex and Antigravity outside Orca can only report working or done.")
    );
    let (l, h) = cx.wrap(&s, &font(12.0, Wt::Regular), th.text2, cw);
    put(doc, &l, x, y, cw, h);
    y + h + 24.0
}

/// U128: one line per long open Hermes session, same shape as the source note. No actions; a
/// Telegram link only when the chat handle is public.
fn session_rows(cx: &mut Cx, doc: &NSView, x: f64, y: f64, cw: f64, ss: &[Session]) -> f64 {
    let th = cx.th;
    let h = cx.label(
        &t("Long Hermes sessions"),
        &font(12.0, Wt::Semibold),
        th.text2,
    );
    put(doc, &h, x, y, cw, 16.0);
    let mut cy = y + 16.0 + 6.0;
    let (l, lh) = cx.wrap(
        &t("Big by stored message count, not a measure of the model's context."),
        &font(11.0, Wt::Regular),
        th.text2,
        cw,
    );
    put(doc, &l, x, cy, cw, lh);
    cy += lh + 6.0;
    for s in ss {
        cx.symbol(doc, "clock", 12.0, th.warn, x, cy + 1.0);
        let mut tw = cw - 18.0;
        if let Some(u) = s.tg_link() {
            let (bt, bw) = link(
                cx,
                &t("Telegram"),
                Act::OpenUrl(u.to_string()),
                th.text,
                12.0,
            );
            bt.setAccessibilityLabel(Some(&ns(&t("Open in Telegram"))));
            put(doc, &bt, x + cw - bw, cy + 5.0, bw, 22.0);
            tw -= bw + 8.0;
        }
        let (who, what) = (s.who(), s.what());
        let a = cx.label(&who, &font(13.0, Wt::Medium), th.text);
        // one VoiceOver line per session
        a.setAccessibilityLabel(Some(&ns(&format!("{who}, {what}"))));
        put(doc, &a, x + 18.0, cy, tw, 17.0);
        let w = cx.label(&what, &font(11.0, Wt::Regular), th.text2);
        w.setAccessibilityElement(false);
        put(doc, &w, x + 18.0, cy + 18.0, tw, 14.0);
        cy += 32.0 + 6.0;
    }
    cy - 6.0 - y
}

/// S21 Machines block (D-40, D-41): one panel above the four columns, cell i over column i, same
/// grid as the columns. A worker's switch sits outside its cell's VoiceOver element.
fn machines_block(cx: &mut Cx, doc: &NSView, x: f64, y: f64, cw: f64, b: &Board, ro: bool) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let h = cx.label(&t("Machines"), &font(15.0, Wt::Semibold), th.text);
    put(doc, &h, x, y, 200.0, 20.0);
    let rx = x + cw;
    match b.machines_at {
        // Finished fallback for an old/empty board: cells below show "no numbers"; never spin forever.
        None if b.machines.as_ref().is_none_or(|m| m.is_empty()) => {
            let l = cx.label(&t("No machine data"), &font(13.0, Wt::Regular), th.text2);
            let lw = cx.text_w(&l);
            put(doc, &l, rx - lw, y + 2.0, lw, 17.0);
        }
        None => {}
        // S22: on a worker the page head already says the board is old
        Some(at) if st.now() - at > 180 && !(ro && (b.ts - at).abs() < 60) => {
            let s = tf(
                "Machine data from %@ · %lld min ago",
                &[&hm(at), &((st.now() - at) / 60)],
            );
            let l = cx.label(&s, &font(13.0, Wt::Medium), th.warn);
            let lw = cx.text_w(&l).min(cw - 120.0);
            put(doc, &l, rx - lw, y + 2.0, lw, 17.0);
            cx.symbol(doc, "clock", 12.0, th.warn, rx - lw - 20.0, y + 2.0);
        }
        _ => {}
    }
    let n = if cw >= 900.0 {
        4
    } else if cw >= 560.0 {
        2
    } else {
        1
    };
    let colw = (cw - 12.0 * (n - 1) as f64) / n as f64;
    let cells = b.cells();
    let k = cells.len().clamp(1, n);
    let pw = k as f64 * colw + (k - 1) as f64 * 12.0;
    let top = y + 20.0 + 8.0;
    let bg = cx.boxed(th.surface, 8.0);
    bg.setBorderWidth(1.0);
    bg.setBorderColor(&color(th.line));
    doc.addSubview(&bg);
    let mut cy = top;
    for (r, row) in cells.chunks(n).enumerate() {
        if r > 0 {
            cx.hair(doc, x, cy, pw);
            cy += 1.0;
        }
        let views: Vec<_> = row
            .iter()
            .map(|m| machine_cell(cx, b, m, colw, ro))
            .collect();
        let rh = views.iter().map(|(_, h)| *h).fold(0.0, f64::max);
        for (i, ((v, _), m)) in views.iter().zip(row).enumerate() {
            let x0 = x + i as f64 * (colw + 12.0);
            if i > 0 {
                put(doc, &cx.boxed(th.line, 0.0), x0 - 6.5, cy, 1.0, rh);
            }
            put(doc, v, x0, cy, colw, rh);
            if m.is_host() || ro {
                continue;
            }
            let (sx, sy) = (x0 + colw - 12.0 - 38.0, cy + 12.0);
            let on = m.wanted();
            if cx.busy(&Store::pending_key(&[
                "switch",
                &m.name,
                if on { "off" } else { "on" },
            ])) {
                cx.spinner(doc, sx + 11.0, sy + 3.0);
            } else {
                let title = m.title.clone().unwrap_or_else(|| m.name.clone());
                let a = Act::Toggle(m.name.clone(), !on);
                cx.switch(doc, sx, sy, on, true, &tf("%@ as worker", &[&title]), "", a);
            }
        }
        cy += rh;
    }
    frame(&bg, x, top, pw, cy - top);
    cy - y
}

/// The cell's picture: the host's device, or a worker's device with its cable (style = path,
/// colour = state, a gap = not connected, DBD §3).
fn machine_pic(cx: &Cx, v: &NSView, b: &Board, m: &Cell, x: f64, y: f64) {
    let th = cx.th;
    let mut s = Vec::new();
    if m.is_host() {
        let kind = b
            .host
            .as_ref()
            .and_then(|h| h.kind.as_deref())
            .or(m.kind.as_deref());
        let r = Rect::new(0.0, 0.0, 36.0, 24.0);
        canvas::dev(&mut s, Dev::of(kind), r, th, true, false, 1.5);
        put(v, &Canvas::new(cx.mtm, 36.0, 24.0, s), x, y, 36.0, 24.0);
        return;
    }
    let ms = m.st();
    let d = Dev::of(m.kind.as_deref().or(m.title.as_deref()));
    let r = Rect::new(20.0, 0.0, 36.0, 24.0);
    let e = in_anchor(d, r);
    let lw = 2.0;
    if let Some(l) = m.link().or((ms != MSt::Up).then_some(Link::Lan)) {
        let col = match ms {
            MSt::Down => th.fail,
            MSt::Locked => th.warn,
            MSt::Up => th.accent,
            MSt::Off => th.text2,
        };
        let (dash, round) = canvas::dash(l, lw);
        let parts: &[(f64, f64)] = if matches!(ms, MSt::Down | MSt::Locked) {
            &[(0.0, 0.26), (0.64, 1.0)]
        } else {
            &[(0.0, 1.0)]
        };
        for &(a, z) in parts {
            let (p, q) = ((e.0 * a, e.1), (e.0 * z, e.1));
            s.push(Shape::Curve {
                p: [p, p, q, q],
                color: col,
                lw,
                dash: dash.clone(),
                round,
            });
        }
        s.push(Shape::Round {
            r: Rect::new(e.0 - lw * 1.76, e.1 - lw * 1.7, lw * 2.2, lw * 3.4),
            radius: lw * 0.6,
            fill: Some((col, 1.0)),
            stroke: None,
        });
    }
    let dim = ms != MSt::Up;
    canvas::dev(&mut s, d, r, th, !dim, dim, 1.5);
    put(v, &Canvas::new(cx.mtm, 56.0, 24.0, s), x, y, 56.0, 24.0);
}

/// One machine (Machines.swift `MachineCell`), drawn in its own view and read by VoiceOver as one
/// element: name, role, then everything it shows. Returns the view and its height.
fn machine_cell(cx: &Cx, b: &Board, m: &Cell, w: f64, ro: bool) -> (Retained<Flip>, f64) {
    let th = cx.th;
    let v = Flip::new(cx.mtm);
    let (host, ms) = (m.is_host(), m.st());
    let dim = ms != MSt::Up;
    let title = if host {
        b.title(Some("host"))
    } else {
        m.title.clone().unwrap_or_else(|| m.name.clone())
    };
    let (px, iw) = (12.0, w - 24.0);
    let mut y = 12.0;
    machine_pic(cx, &v, b, m, px, y);
    y += 24.0 + 8.0;
    let tl = cx.label(
        &title,
        &font(14.0, Wt::Semibold),
        if dim { th.text2 } else { th.text },
    );
    put(&v, &tl, px, y, iw, 18.0);
    y += 18.0 + 2.0;
    let role = m.role_text();
    let (rf, rc, lock) = match ms {
        _ if host => (font(12.0, Wt::Regular), th.text2, false),
        MSt::Up => (digits(12.0), th.text2, false),
        MSt::Off => (font(12.0, Wt::Regular), th.text2, false),
        MSt::Down => (font(12.0, Wt::Medium), th.fail, false),
        MSt::Locked => (font(12.0, Wt::Medium), th.warn, true),
    };
    let rl = cx.label(&role, &rf, rc);
    if !host && ms == MSt::Up && cx.text_w(&rl) > iw {
        // without the latency when it does not fit, then cut the end
        rl.setStringValue(&ns(&m.role_base()));
    }
    if lock {
        cx.symbol(&v, "lock", 11.0, rc, px, y + 1.0);
        put(&v, &rl, px + 15.0, y, iw - 15.0, 16.0);
    } else {
        put(&v, &rl, px, y, iw, 16.0);
    }
    y += 16.0 + 12.0;
    // "–" keeps the number columns aligned between cells (D-40c)
    let stats = [
        (fmt_load(m.load), "", t("Load"), 0.0, 62.0),
        (fmt_pct(m.cpu_pct), "%", "CPU".to_string(), 62.0, 58.0),
        (
            fmt_pct(m.mem_free_pct),
            "%",
            t("Memory free"),
            120.0,
            iw - 120.0,
        ),
    ];
    for (val, unit, name, sx, sw) in stats {
        let (vc, uc) = (
            color(if val.is_some() { th.text } else { th.text2 }),
            color(th.text2),
        );
        let s = runs(&[
            (
                val.as_deref().unwrap_or("–"),
                &digits_w(15.0, Wt::Semibold),
                &vc,
            ),
            (
                if val.is_some() { unit } else { "" },
                &font(13.0, Wt::Medium),
                &uc,
            ),
        ]);
        let l = cx.label("", &font(15.0, Wt::Semibold), th.text);
        l.setAttributedStringValue(&s);
        put(&v, &l, px + sx, y, sw.max(0.0), 19.0);
        let nl = cx.label(&name, &font(12.0, Wt::Regular), th.text2);
        put(&v, &nl, px + sx, y + 21.0, sw.max(0.0), 16.0);
    }
    y += 19.0 + 2.0 + 16.0 + 12.0;
    let jobs: &[MachineJob] = m.jobs.as_deref().unwrap_or(&[]);
    let at = b.machines_at.is_some();
    let line = |s: &str, f: &objc2_app_kit::NSFont, c: u32, y: f64| {
        put(&v, &cx.label(s, f, c), px, y, iw, 16.0);
    };
    let sh = if host {
        line(&b.agents_text(true), &digits(12.0), th.text2, y);
        if jobs.is_empty() && at {
            line(
                &t("No Sidekick jobs"),
                &font(12.0, Wt::Regular),
                th.text2,
                y + 17.0,
            );
            33.0
        } else {
            16.0
        }
    } else {
        match (ms, m.max_jobs) {
            (MSt::Up, Some(mx)) => {
                let k = m.running.unwrap_or(jobs.len() as i64);
                let full = k >= mx;
                let n = mx.clamp(0, 8) as usize;
                if n > 0 {
                    let bw = ((iw - 3.0 * (n - 1) as f64) / n as f64).min(18.0);
                    let bars = (0..n)
                        .map(|i| Shape::Round {
                            r: Rect::new(i as f64 * (bw + 3.0) + 0.5, 0.5, bw - 1.0, 3.0),
                            radius: 2.0,
                            fill: ((i as i64) < k).then_some((th.accent, 1.0)),
                            stroke: ((i as i64) >= k).then_some((th.text2, 1.0)),
                        })
                        .collect();
                    let bwid = n as f64 * (bw + 3.0);
                    put(&v, &Canvas::new(cx.mtm, bwid, 4.0, bars), px, y, bwid, 4.0);
                }
                let (a, wt) = m.slot_text();
                let f = digits_w(12.0, if full { Wt::Medium } else { Wt::Regular });
                line(&a, &f, if full { th.text } else { th.text2 }, y + 10.0);
                match wt {
                    Some(wt) => {
                        line(&wt, &digits(12.0), th.text2, y + 27.0);
                        43.0
                    }
                    None => 26.0,
                }
            }
            (MSt::Off | MSt::Locked, _) => {
                line(&t("Not taking jobs"), &font(12.0, Wt::Regular), th.text2, y);
                16.0
            }
            _ => {
                line("–", &font(12.0, Wt::Regular), th.text2, y);
                16.0
            }
        }
    };
    y += f64::max(sh, 53.0);
    // B-20: before machines are read there is no job or mark data, so neither part is drawn
    if at && ms == MSt::Up && (!host || !jobs.is_empty()) {
        y += 12.0;
        cx.hair(&v, px, y, iw);
        y += 1.0 + 10.0;
        if jobs.is_empty() {
            line(&t("No jobs"), &font(12.0, Wt::Regular), th.text2, y);
            y += 16.0;
        }
        for (i, j) in jobs.iter().take(3).enumerate() {
            if i > 0 {
                y += 8.0;
            }
            let name = j.label.as_deref().or(j.cmd.as_deref()).unwrap_or("");
            put(
                &v,
                &cx.label(name, &font(13.0, Wt::Medium), th.text),
                px,
                y,
                iw,
                17.0,
            );
            line(&b.job_dur(j), &digits(12.0), th.text2, y + 18.0);
            y += 34.0;
        }
        if jobs.len() > 3 {
            // text, not a button (D-40d)
            let s = if jobs.len() == 4 {
                t("+1 more job in the Working column")
            } else {
                tf(
                    "+%lld more jobs in the Working column",
                    &[&(jobs.len() - 3)],
                )
            };
            let (l, h) = cx.wrap(&s, &font(12.0, Wt::Regular), th.text2, iw);
            put(&v, &l, px, y + 8.0, iw, h);
            y += 8.0 + h;
        }
    }
    if host && at {
        y += 12.0;
        cx.hair(&v, px, y, iw);
        y += 1.0 + 10.0;
        y += marks(cx, &v, px, y, iw, m, ro);
    }
    y += 12.0;
    for s in v.subviews().iter() {
        s.setAccessibilityElement(false);
    }
    tl.setAccessibilityElement(true);
    tl.setAccessibilityLabel(Some(&ns(&format!("{title}, {role}, {}", b.cell_value(m)))));
    (v, y)
}

/// D-41: heavy work outside Sidekick on the host; not an error, no button. Biggest CPU first, 3
/// shown, the rest named on one line. Returns the height.
fn marks(cx: &Cx, v: &NSView, x: f64, y: f64, w: f64, m: &Cell, ro: bool) -> f64 {
    let th = cx.th;
    let heavy = m.heavy_sorted();
    let quiet = if !cx.st.report_running && !ro {
        Some(t("Background report stopped: heavy work is not marked."))
    } else if heavy.is_empty() {
        Some(t("No heavy work outside Sidekick."))
    } else {
        None
    };
    if let Some(s) = quiet {
        let (l, h) = cx.wrap(&s, &font(12.0, Wt::Regular), th.text2, w);
        put(v, &l, x, y, w, h);
        return h;
    }
    cx.symbol(v, "gauge.with.dots.needle.67percent", 12.0, th.warn, x, y);
    let hl = cx.label(
        &t("Heavy work outside Sidekick"),
        &font(12.0, Wt::Semibold),
        th.warn,
    );
    put(v, &hl, x + 17.0, y, w - 17.0, 16.0);
    let mut cy = y + 16.0 + 6.0;
    let rows: Vec<_> = heavy
        .iter()
        .take(3)
        .map(|p| {
            (
                cx.label(&p.name, &mono(12.0), th.text),
                cx.label(&heavy_detail(p), &digits(12.0), th.text2),
            )
        })
        .collect();
    // one line per program when it fits, else the numbers under the name
    let one = rows
        .iter()
        .all(|(n, d)| cx.text_w(n) + 6.0 + cx.text_w(d) <= w);
    for (i, (n, d)) in rows.iter().enumerate() {
        if one {
            if i > 0 {
                cy += 4.0;
            }
            let nw = cx.text_w(n);
            put(v, n, x, cy, nw, 16.0);
            put(v, d, x + nw + 6.0, cy, w - nw - 6.0, 16.0);
            cy += 16.0;
        } else {
            if i > 0 {
                cy += 6.0;
            }
            put(v, n, x, cy, w, 16.0);
            put(v, d, x, cy + 17.0, w, 16.0);
            cy += 33.0;
        }
    }
    if heavy.len() > 3 {
        let rest = &heavy[3..];
        let names = rest
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let s = if rest.len() == 1 {
            tf("and 1 other program: %@", &[&names])
        } else {
            tf("and %lld other programs: %@", &[&rest.len(), &names])
        };
        put(
            v,
            &cx.label(&s, &font(12.0, Wt::Regular), th.text2),
            x,
            cy + 6.0,
            w,
            16.0,
        );
        cy += 6.0 + 16.0;
    }
    cy - y
}

/// R36: today's 9router usage per model under the board; no cost column; rows null = read failed.
fn usage_panel(cx: &Cx, doc: &NSView, x: f64, y: f64, cw: f64, u: &Usage) -> f64 {
    let th = cx.th;
    let bg = cx.panel_bg(doc);
    let (ix, iw) = (x + 16.0, cw - 32.0);
    let mut cy = y + 16.0;
    let title = cx.label(
        &t("9router usage today"),
        &font(15.0, Wt::Semibold),
        th.text,
    );
    let tw = cx.text_w(&title);
    put(doc, &title, ix, cy, tw, 20.0);
    if let Some(s) = u.since {
        let l = cx.label(
            &tf("since %@", &[&hm(s)]),
            &font(13.0, Wt::Regular),
            th.text2,
        );
        put(doc, &l, ix + tw + 8.0, cy + 2.0, 200.0, 17.0);
    }
    cy += 20.0 + 12.0;
    let Some(rows) = &u.rows else {
        let l = cx.label(
            &t("Not available right now."),
            &font(13.0, Wt::Regular),
            th.text2,
        );
        put(doc, &l, ix, cy, iw, 17.0);
        cy += 17.0 + 16.0;
        frame(&bg, x, y, cw, cy - y);
        return cy - y;
    };
    let sum = |f: fn(&UsageRow) -> Option<i64>| rows.iter().filter_map(f).sum::<i64>();
    let nums = |r: [i64; 4]| {
        [
            int(r[0]),
            fmt_tokens(Some(r[1])),
            fmt_tokens(Some(r[2])),
            fmt_tokens(Some(r[3])),
        ]
    };
    let mut grid: Vec<Vec<Retained<NSTextField>>> = vec![
        ["Model", "Provider", "Requests", "Input", "Cache", "Output"]
            .iter()
            .map(|h| cx.label(&t(h), &font(13.0, Wt::Medium), th.text2))
            .collect(),
    ];
    for r in rows {
        let mut l = vec![
            cx.label(r.model.as_deref().unwrap_or(""), &mono(13.0), th.text),
            cx.label(r.provider.as_deref().unwrap_or(""), &digits(13.0), th.text2),
        ];
        let n = nums([
            r.requests.unwrap_or(0),
            r.input.unwrap_or(0),
            r.cached.unwrap_or(0),
            r.output.unwrap_or(0),
        ]);
        l.extend(n.iter().map(|s| cx.label(s, &digits(13.0), th.text)));
        grid.push(l);
    }
    let tot = nums([
        sum(|r| r.requests),
        sum(|r| r.input),
        sum(|r| r.cached),
        sum(|r| r.output),
    ]);
    let bold = digits_w(13.0, Wt::Semibold);
    let mut last = vec![
        cx.label(&t("Total"), &bold, th.text),
        cx.label("", &bold, th.text),
    ];
    last.extend(tot.iter().map(|s| cx.label(s, &bold, th.text)));
    grid.push(last);
    let mut ws = [0.0f64; 6];
    for row in &grid {
        for (i, l) in row.iter().enumerate() {
            ws[i] = ws[i].max(cx.text_w(l));
        }
    }
    let gw = ws.iter().sum::<f64>() + 24.0 * 5.0;
    if gw > iw {
        // shortcut: a too-narrow panel cuts the model column, not the numbers
        ws[0] = (ws[0] - (gw - iw)).max(60.0);
    }
    let gw = gw.min(iw);
    for (r, row) in grid.iter().enumerate() {
        if r > 0 {
            cy += 8.0;
            cx.hair(doc, ix, cy, gw);
            cy += 1.0 + 8.0;
        }
        let mut lx = ix;
        for (i, l) in row.iter().enumerate() {
            if i >= 2 {
                l.setAlignment(NSTextAlignment::Right);
            }
            put(doc, l, lx, cy, ws[i], 17.0);
            lx += ws[i] + 24.0;
        }
        cy += 17.0;
    }
    cy += 16.0;
    frame(&bg, x, y, cw, cy - y);
    cy - y
}

/// A whole number with the app language's grouping ("1,240" / "1.240").
fn int(n: i64) -> String {
    let f = NSNumberFormatter::new();
    f.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(&ns(lang()))));
    f.setNumberStyle(NSNumberFormatterStyle::DecimalStyle);
    f.stringFromNumber(&NSNumber::new_i64(n))
        .map_or_else(|| n.to_string(), |s| s.to_string())
}

/// D-42c: no copy yet, or a broken one; no guessing at the host's version.
fn worker_empty(cx: &Cx, doc: &NSView, x: f64, y: f64, cw: f64) -> f64 {
    let th = cx.th;
    let cy = y + 100.0;
    cx.symbol(doc, "tray", 28.0, th.text2, x + cw / 2.0 - 16.0, cy);
    let a = cx.label(
        &t("No board from the main Mac yet."),
        &font(15.0, Wt::Semibold),
        th.text,
    );
    a.setAlignment(NSTextAlignment::Center);
    put(doc, &a, x, cy + 44.0, cw, 20.0);
    let f = font(13.0, Wt::Regular);
    let c = color(th.text2);
    let s = runs(&[
        (
            &t(
                "The board arrives once the main Mac reaches this Mac. An older main Mac version or a ",
            ),
            &f,
            &c,
        ),
        ("board.toWorkers", &mono(13.0), &c),
        (&t(" setting that is off sends no board."), &f, &c),
    ]);
    let (l, _) = cx.wrap("", &f, th.text2, 470.0);
    l.setAttributedStringValue(&s);
    l.setAlignment(NSTextAlignment::Center);
    let h = l.sizeThatFits(NSSize::new(470.0, 10_000.0)).height.ceil();
    put(doc, &l, x + cw / 2.0 - 235.0, cy + 74.0, 470.0, h);
    cy + 74.0 + h + 100.0
}

/// DESAIN S8: four columns side by side, 2×2 when narrow, one stack when very narrow.
#[allow(clippy::too_many_arguments)]
fn columns(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    cw: f64,
    b: &Board,
    ro: bool,
    all_done: bool,
) -> f64 {
    let n = if cw >= 900.0 {
        4
    } else if cw >= 560.0 {
        2
    } else {
        1
    };
    let colw = (cw - 12.0 * (n - 1) as f64) / n as f64;
    let (mut row_y, mut row_h) = (y, 0.0f64);
    for (i, s) in STATES.iter().enumerate() {
        if i > 0 && i % n == 0 {
            row_y += row_h + 24.0;
            row_h = 0.0;
        }
        let cx0 = x + (i % n) as f64 * (colw + 12.0);
        row_h = row_h.max(column(cx, doc, cx0, row_y, colw, s, b, ro, all_done));
    }
    row_y + row_h - y
}

/// Eight 2×2 dots like the web `s-working` (Board.swift `WorkingDots`).
fn working_dots(cx: &Cx, parent: &NSView, x: f64, y: f64) {
    let shapes = (0..8)
        .map(|k| {
            let a = k as f64 * std::f64::consts::PI / 4.0;
            Shape::Round {
                r: Rect::new(
                    (6.0 + 5.0 * a.cos()).round(),
                    (6.0 + 5.0 * a.sin()).round(),
                    2.0,
                    2.0,
                ),
                radius: 0.0,
                fill: Some((cx.th.accent, 1.0)),
                stroke: None,
            }
        })
        .collect();
    put(
        parent,
        &Canvas::new(cx.mtm, 14.0, 14.0, shapes),
        x,
        y,
        14.0,
        14.0,
    );
}

#[allow(clippy::too_many_arguments)]
fn column(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    s: &str,
    b: &Board,
    ro: bool,
    all_done: bool,
) -> f64 {
    let th = cx.th;
    let cs = b.cards(s);
    let mut cy = y;
    let stale_n = b.cards.iter().filter(|c| c.stale == Some(true)).count();
    if s == "decide" && !ro && stale_n > 0 {
        let d = b.stale_days();
        let txt = if stale_n == 1 {
            tf("1 card waiting over %lld days", &[&d])
        } else {
            tf("%lld cards waiting over %lld days", &[&stale_n, &d])
        };
        let (rb, rw) = link(cx, &t("Review"), Act::Stale(true), th.accent, 13.0);
        cx.symbol(doc, "clock", 13.0, th.warn, x, cy);
        let tw = (w - 20.0 - rw - 6.0).max(40.0);
        let (l, lh) = cx.wrap(&txt, &font(13.0, Wt::Regular), th.text, tw);
        put(doc, &l, x + 20.0, cy, tw, lh);
        put(doc, &rb, x + w - rw, cy - 2.0, rw, 22.0);
        cy += lh.max(17.0) + 12.0;
    }
    match s {
        "working" => working_dots(cx, doc, x, cy + 1.5),
        _ => {
            let (sym, c) = match s {
                "decide" => ("questionmark.circle", th.warn),
                "done" => ("checkmark.circle", th.text2),
                _ => ("exclamationmark.triangle", th.fail),
            };
            cx.symbol(doc, sym, 13.0, c, x - 1.0, cy - 1.0);
        }
    }
    let name = cx.label(&column_title(s), &font(13.0, Wt::Semibold), th.text);
    let nw = cx.text_w(&name).min(w - 60.0);
    put(doc, &name, x + 20.0, cy, nw, 17.0);
    put(
        doc,
        &cx.label(&cs.len().to_string(), &digits(13.0), th.text2),
        x + 26.0 + nw,
        cy,
        40.0,
        17.0,
    );
    cy += 17.0 + 8.0;
    cx.hair(doc, x, cy, w);
    cy += 1.0 + 12.0;
    if s == "stuck" {
        for src in b.sources.iter().filter(|s| !s.ok) {
            let n = b.source_name(src);
            let txt = match src.since {
                Some(t0) => tf("%@ not readable since %@", &[&n, &hm(t0)]),
                None => tf("%@ not readable", &[&n]),
            };
            cx.symbol(doc, "exclamationmark.triangle", 12.0, th.warn, x, cy);
            let (l, lh) = cx.wrap(&txt, &font(12.0, Wt::Regular), th.warn, w - 18.0);
            put(doc, &l, x + 18.0, cy, w - 18.0, lh);
            cy += lh + 12.0;
        }
    }
    if cs.is_empty() {
        let (l, lh) = cx.wrap(&column_empty(s), &font(13.0, Wt::Regular), th.text2, w);
        put(doc, &l, x, cy, w, lh);
        return cy + lh - y;
    }
    if s == "working" {
        // grouped per machine: host first, then workers in config order
        for (i, (m, g)) in b.machine_groups(&cs).iter().enumerate() {
            if i > 0 {
                cy += 8.0;
            }
            dev_icon(
                cx,
                doc,
                &board_kind(b, Some(m)),
                x,
                cy + 1.0,
                22.0,
                14.0,
                b.off(Some(m)),
            );
            let l = cx.label(&b.title(Some(m)), &font(12.0, Wt::Semibold), th.text2);
            let lw = cx.text_w(&l).min(w - 70.0);
            put(doc, &l, x + 28.0, cy, lw, 16.0);
            put(
                doc,
                &cx.label(&g.len().to_string(), &digits(12.0), th.text2),
                x + 34.0 + lw,
                cy,
                40.0,
                16.0,
            );
            cy += 16.0 + 8.0;
            for c in g {
                cy += card(cx, doc, x, cy, w, c, b, false, false, ro) + 8.0;
            }
        }
        return cy - 8.0 - y;
    }
    let shown = if s == "done" && !all_done {
        &cs[..cs.len().min(5)]
    } else {
        &cs[..]
    };
    for c in shown {
        cy += card(cx, doc, x, cy, w, c, b, true, false, ro) + 8.0;
    }
    if s == "done" && cs.len() > 5 && !all_done {
        let (l, lw) = link(
            cx,
            &tf("Show %lld more from today", &[&(cs.len() - 5)]),
            Act::AllDone,
            th.accent,
            13.0,
        );
        put(doc, &l, x - 2.0, cy + 4.0, lw.min(w), 22.0);
        cy += 26.0 + 8.0;
    }
    cy - 8.0 - y
}

/// One card: agent, harness, title, machine and time, then Answer/Resume, Telegram and Close when
/// the card can act (D-9). A card with `open` opens its app on click.
#[allow(clippy::too_many_arguments)]
fn card(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    c: &Card,
    b: &Board,
    machine: bool,
    ask: bool,
    ro: bool,
) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let open = c.open.is_some() && !ro;
    // CardBox (Board.swift): surface, 1 px line, radius 8; hover fills `raised` only when the card
    // opens something
    let style = HoverStyle {
        radius: 8.0,
        off: Some(th.surface),
        on: if open { th.raised } else { th.surface },
        border: Some(th.line),
    };
    let bg = canvas::Hover::new(cx.mtm, style, false);
    doc.addSubview(&bg);
    let (when, tone) = card_when(c, b.ts);
    let (ix, iw) = (x + 12.0, w - 24.0);
    let mut cy = y + 12.0;
    let pad = if open { 18.0 } else { 0.0 };
    let ag = cx.label(
        c.agent.as_deref().unwrap_or(""),
        &font(13.0, Wt::Semibold),
        th.text,
    );
    let aw = cx.text_w(&ag).min(iw - pad);
    put(doc, &ag, ix, cy, aw, 17.0);
    put(
        doc,
        &cx.label(&c.harness, &font(12.0, Wt::Regular), th.text2),
        ix + aw + 6.0,
        cy + 1.0,
        (iw - aw - 6.0 - pad).max(0.0),
        16.0,
    );
    if open {
        cx.symbol(
            doc,
            "arrow.up.forward.app",
            12.0,
            th.text2,
            ix + iw - 16.0,
            cy,
        );
    }
    cy += 17.0 + 6.0;
    let tfont = if c.source == "sidekick" {
        mono(13.0)
    } else {
        font(14.0, Wt::Regular)
    };
    let (tl, h) = wrap_lines(cx, c.title.as_deref().unwrap_or(""), &tfont, th.text, iw, 2);
    put(doc, &tl, ix, cy, iw, h);
    cy += h + 6.0;
    if ask && let Some(a) = c.ask.as_deref() {
        let (l, h) = wrap_lines(cx, a, &font(13.0, Wt::Regular), th.text2, iw, 3);
        put(doc, &l, ix, cy, iw, h);
        cy += h + 6.0;
    }
    // the time or reason is never cut (DESAIN S8): too narrow for one line = it moves under the machine
    let wcol = match tone {
        Some(Tone::Warn) => th.warn,
        Some(Tone::Fail) => th.fail,
        _ => th.text2,
    };
    let wl = cx.label(
        &when,
        &font(
            12.0,
            if tone.is_some() {
                Wt::Medium
            } else {
                Wt::Regular
            },
        ),
        wcol,
    );
    let ww = cx.text_w(&wl);
    let expired = if c.reason.as_deref() == Some("expired") {
        17.0
    } else {
        0.0
    };
    let mut wx = ix;
    if machine {
        dev_icon(
            cx,
            doc,
            &board_kind(b, c.machine.as_deref()),
            ix,
            cy + 2.0,
            18.0,
            12.0,
            b.off(c.machine.as_deref()),
        );
        let ml = cx.label(
            &b.title(c.machine.as_deref()),
            &font(12.0, Wt::Regular),
            th.text2,
        );
        let mw = cx.text_w(&ml).min(iw - 23.0);
        put(doc, &ml, ix + 23.0, cy, mw, 16.0);
        if 23.0 + mw + 15.0 + expired + ww <= iw {
            put(
                doc,
                &cx.label("·", &font(12.0, Wt::Regular), th.text2),
                ix + 28.0 + mw,
                cy,
                8.0,
                16.0,
            );
            wx = ix + 38.0 + mw;
        } else {
            cy += 18.0;
        }
    }
    if expired > 0.0 {
        cx.symbol(doc, "clock.badge.xmark", 11.0, wcol, wx, cy);
        wx += expired;
    }
    put(doc, &wl, wx, cy, (ix + iw - wx).max(0.0), 16.0);
    cy += 16.0;
    let note = card_note(c, b.ts);
    if let Some(n) = note.as_deref() {
        let (l, h) = wrap_lines(cx, n, &font(12.0, Wt::Regular), th.text2, iw, 2);
        put(doc, &l, ix, cy + 2.0, iw, h);
        cy += 2.0 + h;
    }
    let close = c.acts().iter().any(|a| a == "close");
    let acts = !ro && (c.main().is_some() || c.chat_url().is_some() || close);
    let total = cy + if acts { 10.0 + 22.0 } else { 0.0 } + 12.0 - y;
    if open {
        // over the text, under the buttons: the card opens, its buttons keep their own action
        let ax = [
            c.agent.clone(),
            Some(c.harness.clone()),
            c.title.clone(),
            machine.then(|| b.title(c.machine.as_deref())),
            Some(when.clone()),
            note,
        ]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
        let hit = cx.hit(doc, x, y, w, total, &ax, Act::OpenCard(c.id.clone()));
        hit.setAccessibilityHelp(Some(&ns(&tf("Open in %@", &[&c.harness]))));
    }
    if acts {
        cy += 10.0;
        let tip = st.demo.is_some().then(|| ns(&t("Demo: nothing is sent.")));
        let mut bx = ix;
        if let Some(m) = c.main() {
            let label = t(if m == "answer" { "Answer" } else { "Resume" });
            let bt = cx.button(&label, Act::CardMain(c.id.clone()), false);
            bt.setControlSize(NSControlSize::Small);
            bt.setFont(Some(&font(11.0, Wt::Regular)));
            bt.setToolTip(tip.as_deref());
            let bw = cx.button_w(&bt);
            put(doc, &bt, bx, cy, bw, 22.0);
            bx += bw + 6.0;
        }
        if let Some(u) = c.chat_url() {
            let (bt, _) = link(
                cx,
                &t("Telegram"),
                Act::OpenUrl(u.to_string()),
                th.text,
                12.0,
            );
            if let Some(img) = symbol_image("paperplane", 11.0) {
                bt.setImage(Some(&img));
                bt.setImagePosition(NSCellImagePosition::ImageLeading);
                bt.setContentTintColor(Some(&color(th.text)));
            }
            bt.setAccessibilityLabel(Some(&ns(&t("Open in Telegram"))));
            let bw = cx.button_w(&bt);
            put(doc, &bt, bx, cy, bw, 22.0);
        }
        if close {
            let (bt, bw) = link(
                cx,
                &t("Close"),
                Act::CardClose(c.id.clone()),
                th.text2,
                12.0,
            );
            bt.setToolTip(tip.as_deref());
            put(doc, &bt, ix + iw - bw, cy, bw, 22.0);
        }
    }
    frame(&bg, x, y, w, total);
    total
}

/// D-11 S13: replaces the board on the same page, oldest first, one card at a time.
fn stale_page(cx: &mut Cx, doc: &NSView, x: f64, y: f64, cw: f64, b: &Board) -> f64 {
    let th = cx.th;
    let w = cw.min(720.0);
    let mut y = y;
    let (bt, bw) = link(
        cx,
        &format!("‹ {}", t("Board")),
        Act::Stale(false),
        th.accent,
        13.0,
    );
    put(doc, &bt, x - 2.0, y, bw, 22.0);
    y += 22.0 + 12.0;
    let cs = b.stale_cards();
    put(
        doc,
        &cx.label(
            &tf("Stale cards · %lld", &[&cs.len()]),
            &font(17.0, Wt::Semibold),
            th.text,
        ),
        x,
        y,
        w,
        22.0,
    );
    y += 22.0 + 4.0;
    put(
        doc,
        &cx.label(
            &t("Decide each card. Nothing is closed in bulk."),
            &font(13.0, Wt::Regular),
            th.text2,
        ),
        x,
        y,
        w,
        17.0,
    );
    y += 17.0 + 12.0;
    if cs.is_empty() {
        put(
            doc,
            &cx.label(&t("No stale cards."), &font(13.0, Wt::Regular), th.text2),
            x,
            y,
            w,
            17.0,
        );
        return y + 17.0;
    }
    for c in cs {
        y += card(cx, doc, x, y, w, c, b, true, true, false) + 12.0;
    }
    y
}

/// The card behind an action, from the copy on screen.
fn find_card(id: &str) -> Option<(Card, bool)> {
    crate::ui::UI.with_borrow(|u| {
        let u = u.as_ref()?;
        let c = u
            .store
            .board
            .as_ref()?
            .cards
            .iter()
            .find(|c| c.id == id)?
            .clone();
        Some((c, u.store.demo.is_some()))
    })
}

/// Answer, Resume or Close: "Sending…" on the board, the CLI off the main thread, then its note.
/// An answer that Hermes did not take comes back in its dialog, text kept (R51).
fn run(a: &'static str, c: Card, text: Option<String>) {
    crate::ui::UI.with_borrow_mut(|u| {
        if let Some(u) = u.as_mut() {
            u.store.board_note = Some(Note {
                text: t("Sending…"),
                tone: Tone::Ok,
            });
        }
    });
    crate::ui::render_all();
    bg(
        format!("board {a} {}", c.id),
        move |s| {
            s.set_board_note(Some(Note {
                text: t("Sending…"),
                tone: Tone::Ok,
            }));
            let r = s.board_action(a, &c.id, text.as_deref());
            let n = action_note(&r, a, c.agent.as_deref().unwrap_or(""));
            if a == "answer" && r != "ready" && r != "todo" {
                s.set_board_note(None);
                let text = text.unwrap_or_default();
                dispatch2::DispatchQueue::main().exec_async(move || answer(c, text, Some(n)));
            } else {
                s.set_board_note(Some(n));
            }
        },
        None,
    );
}

/// Answer (D-10 S12) or Resume on a card.
pub fn card_main(id: &str) {
    let Some((c, _)) = find_card(id) else { return };
    match c.main() {
        Some("answer") => answer(c, String::new(), None),
        Some(_) => run("resume", c, None),
        None => {}
    }
}

/// D-10 S12: the bot's question, the answer field, Send (⌘Return; Return is a new line).
fn answer(c: Card, text: String, note: Option<Note>) {
    let mtm = mtm();
    let a = NSAlert::new(mtm);
    a.setMessageText(&ns(&format!(
        "{} · {}",
        c.agent.as_deref().unwrap_or(""),
        c.harness
    )));
    let ask = c
        .ask
        .as_deref()
        .filter(|a| !a.is_empty())
        .map_or_else(|| t("The bot's question wasn't recorded."), str::to_string);
    let mut info = vec![
        c.title.clone().unwrap_or_default(),
        String::new(),
        format!("{}:", t("The bot asked")),
        ask,
    ];
    if let Some(n) = &note {
        info.extend([String::new(), n.text.clone()]);
    }
    a.setInformativeText(&ns(&info.join("\n")));
    let send = a.addButtonWithTitle(&ns(&t("Send")));
    send.setKeyEquivalent(&ns("\r"));
    send.setKeyEquivalentModifierMask(objc2_app_kit::NSEventModifierFlags::Command);
    let cancel = a.addButtonWithTitle(&ns(&t("Cancel")));
    cancel.setKeyEquivalent(&ns("\u{1b}"));
    if c.chat_url().is_some() {
        a.addButtonWithTitle(&ns(&t("Open in Telegram")));
    }
    let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(420.0, 120.0));
    let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), rect);
    scroll.setHasVerticalScroller(true);
    scroll.setBorderType(objc2_app_kit::NSBorderType::BezelBorder);
    let tv = NSTextView::initWithFrame(NSTextView::alloc(mtm), rect);
    tv.setRichText(false);
    tv.setFont(Some(&font(14.0, Wt::Regular)));
    tv.setString(&ns(&text));
    tv.setAccessibilityLabel(Some(&ns(&t("Your answer"))));
    scroll.setDocumentView(Some(&tv));
    a.setAccessoryView(Some(&scroll));
    a.layout();
    a.window().setInitialFirstResponder(Some(&tv));
    let r = a.runModal();
    let text = tv.string().to_string();
    if r == NSAlertSecondButtonReturn {
        return;
    }
    if r != NSAlertFirstButtonReturn {
        if let Some(u) = c.chat_url() {
            open_https(u);
        }
        return answer(c, text, note);
    }
    let n = text.chars().count();
    if text.trim().is_empty() {
        let w = Note {
            text: t("Write an answer first."),
            tone: Tone::Warn,
        };
        return answer(c, text, Some(w));
    }
    if n > 2000 {
        let w = Note {
            text: tf("%lld characters over.", &[&(n - 2000)]),
            tone: Tone::Fail,
        };
        return answer(c, text, Some(w));
    }
    run("answer", c, Some(text));
}

/// Close a card: Hermes archives the task and Sidekick can't undo it, so it asks first.
pub fn card_close(id: &str) {
    let Some((c, _)) = find_card(id) else { return };
    let ts = crate::ui::UI.with_borrow(|u| {
        u.as_ref()
            .and_then(|u| u.store.board.as_ref().map(|b| b.ts))
    });
    let ts = ts.unwrap_or(0);
    let a = NSAlert::new(mtm());
    a.setMessageText(&ns(&t("Close this card?")));
    a.setInformativeText(&ns(&tf(
        "%@ · %@ · waiting %@. The task is archived in Hermes. Sidekick can't undo this.",
        &[
            &c.agent.as_deref().unwrap_or(""),
            &c.title.as_deref().unwrap_or(""),
            &sidekick_app::model::fmt_days(ts - c.since.unwrap_or(ts)),
        ],
    )));
    // Cancel first: Return keeps the card
    a.addButtonWithTitle(&ns(&t("Cancel")));
    let close = a.addButtonWithTitle(&ns(&t("Close card")));
    close.setHasDestructiveAction(true);
    let reason = NSTextField::textFieldWithString(&ns(""), mtm());
    reason.setPlaceholderString(Some(&ns(&t("Reason (optional)"))));
    reason.setAccessibilityLabel(Some(&ns(&t("Reason (optional)"))));
    frame(&reason, 0.0, 0.0, 300.0, 24.0);
    a.setAccessoryView(Some(&reason));
    if a.runModal() == NSAlertSecondButtonReturn {
        run("close", c, Some(reason.stringValue().to_string()));
    }
}

/// Only an https URL opens (Telegram links, releases page, update download).
pub fn open_https(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    if let Some(u) = objc2_foundation::NSURL::URLWithString(&ns(url)) {
        objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&u);
    }
}

/// A card's `open` argv; never in demo.
pub fn open_card(id: &str) {
    let found = crate::ui::UI.with_borrow(|u| {
        let u = u.as_ref()?;
        let c = u.store.board.as_ref()?.cards.iter().find(|c| c.id == id)?;
        Some((
            c.open.clone()?,
            u.store.paths.user_home().to_path_buf(),
            u.store.demo.is_some(),
        ))
    });
    if let Some((argv, home, false)) = found {
        sidekick_app::board::open_card(&argv, &home);
    }
}

/// Cancel is the default button (brief D-30); true = the second button was chosen.
pub fn confirm(title: &str, msg: &str, ok: &str) -> bool {
    let a = NSAlert::new(mtm());
    a.setMessageText(&ns(title));
    a.setInformativeText(&ns(msg));
    a.addButtonWithTitle(&ns(&t("Cancel")));
    a.addButtonWithTitle(&ns(ok));
    a.runModal() == NSAlertSecondButtonReturn
}

// ---- S15 Quota ----

/// S15: header, the quota panel (per machine, per source, per window), the read error.
pub fn quota(cx: &mut Cx, doc: &NSView, dw: f64) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let (x, cw) = (24.0, dw - 48.0);
    let mut y = 24.0;
    heading(cx, doc, x, y, &t("Quota"));
    if st.role.as_deref() == Some("worker") {
        let s = tf("This Mac is a worker · %@", &[&st.host_title()]);
        right_label(cx, doc, x + cw, y + 7.0, &s, None, th.text2, Wt::Regular);
    } else {
        let n = st.quota_problems();
        if n > 0 {
            let s = if n == 1 {
                t("1 source to look at")
            } else {
                tf("%lld sources to look at", &[&n])
            };
            right_label(
                cx,
                doc,
                x + cw,
                y + 7.0,
                &s,
                Some("exclamationmark.triangle.fill"),
                th.warn,
                Wt::Medium,
            );
        }
    }
    y += 32.0 + 16.0;
    let bg = cx.panel_bg(doc);
    let h = quota_panel(cx, doc, x, y, cw);
    frame(&bg, x, y, cw, h);
    y += h + 16.0;
    if let Some(e) = &st.quota_error {
        let n = Note {
            text: e.clone(),
            tone: Tone::Fail,
        };
        y += note_line(cx, doc, x, y, cw, &n) + 16.0;
    }
    y + 8.0
}

fn machine_name(st: &Store, m: &Machine) -> String {
    if m.name == "local" {
        t("This Mac")
    } else {
        st.title(Some(&m.name))
    }
}

fn quota_panel(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let q = st.quota.as_ref();
    let low = q.and_then(|q| q.low_pct).unwrap_or(st.quota_low);
    let mins = q.and_then(|q| q.minutes).unwrap_or(st.quota_minutes);
    let mut cy = y;
    let a = cx.label(&t("Model quota"), &font(15.0, Wt::Semibold), th.text);
    let aw = cx.text_w(&a);
    put(doc, &a, x + 20.0, cy + 13.0, aw, 19.0);
    let r = cx.label(
        &tf("Read every %lld min", &[&mins]),
        &font(12.0, Wt::Regular),
        th.text2,
    );
    let rw = cx.text_w(&r);
    put(doc, &r, x + w - 20.0 - rw, cy + 15.0, rw, 16.0);
    let head = quota_head(low);
    let hl = cx.label(&head, &font(13.0, Wt::Regular), th.text2);
    hl.setToolTip(Some(&ns(&head)));
    put(
        doc,
        &hl,
        x + 28.0 + aw,
        cy + 14.0,
        (w - 56.0 - aw - rw).max(0.0),
        17.0,
    );
    cy += 44.0;
    let empty = |cx: &Cx, cy: &mut f64, s: &str| {
        let (l, h) = cx.wrap(s, &font(13.0, Wt::Regular), th.text2, w - 40.0);
        put(doc, &l, x + 20.0, *cy + 12.0, w - 40.0, h);
        *cy += h + 24.0;
    };
    match q.filter(|q| !q.machines.is_empty()) {
        Some(q) => {
            let host_at = q
                .machines
                .iter()
                .position(|m| m.name == "host" || m.name == "local");
            let host = host_at.map(|i| &q.machines[i]);
            for (i, m) in q.machines.iter().enumerate() {
                cx.hair(doc, x, cy, w);
                cy += 1.0;
                cy += machine_band(cx, doc, x, cy, w, m);
                let local = m.name == "local" || m.name == "host";
                if m.sources.is_empty() {
                    let s = if m.state == "none" || m.state == "off" {
                        tf(
                            "No quota data yet. The first read runs within %lld min.",
                            &[&mins],
                        )
                    } else if local {
                        t("Log in to Claude Code or Codex on this Mac and its quota shows up here.")
                    } else {
                        tf(
                            "Log in to Claude Code or Codex on %@ and its quota shows up here.",
                            &[&machine_name(st, m)],
                        )
                    };
                    empty(cx, &mut cy, &s);
                } else if folds_into_host(m, host, host_at.is_some_and(|h| h < i)) {
                    // D-25 / C-4: a worker with the host's login and the very same numbers is one line
                    let names: Vec<String> =
                        m.sources.iter().map(|s| source_title(&s.name)).collect();
                    put(
                        doc,
                        &cx.label(&names.join(" · "), &font(14.0, Wt::Semibold), th.text),
                        x + 20.0,
                        cy + 12.0,
                        110.0,
                        18.0,
                    );
                    let hn = host.map(|h| machine_name(st, h)).unwrap_or_default();
                    put(
                        doc,
                        &cx.label(
                            &tf("Same numbers as %@, see above.", &[&hn]),
                            &font(13.0, Wt::Regular),
                            th.text2,
                        ),
                        x + 150.0,
                        cy + 13.0,
                        w - 170.0,
                        17.0,
                    );
                    cy += 42.0;
                } else {
                    for (i, s) in m.sources.iter().enumerate() {
                        if i > 0 {
                            cx.hair(doc, x + 12.0, cy, w - 24.0);
                            cy += 1.0;
                        }
                        cy += source_row(cx, doc, x, cy, w, m, s, low, mins, local);
                    }
                }
            }
        }
        None => {
            cx.hair(doc, x, cy, w);
            cy += 1.0;
            let s = if !st.quota_auto {
                t("Quota reading is off. Turn it on in Settings.")
            } else {
                tf(
                    "No quota data yet. The first read runs within %lld min.",
                    &[&mins],
                )
            };
            empty(cx, &mut cy, &s);
        }
    }
    cx.hair(doc, x, cy, w);
    cy += 1.0;
    let (l, h) = cx.wrap(
        &t("Read only. Not the same as 9router usage on the Board, which counts today's requests."),
        &font(12.0, Wt::Regular),
        th.text2,
        w - 40.0,
    );
    let rowh = (h + 20.0).max(36.0);
    put(doc, &l, x + 20.0, cy + (rowh - h) / 2.0, w - 40.0, h);
    cy + rowh - y
}

/// D-25 band: device, name, read time; a worker that is off says why (locked = warn).
fn machine_band(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64, m: &Machine) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let wk = st.status.as_ref().and_then(|s| s.worker(&m.name));
    let off = m.state == "off";
    let local = m.name == "local" || m.name == "host";
    let kind = if local {
        st.status
            .as_ref()
            .and_then(|s| s.host.as_ref())
            .and_then(|h| h.kind.clone())
    } else {
        wk.and_then(|w| w.kind.clone())
    };
    put(
        doc,
        &cx.boxed(
            mix(th.surface, th.raised, if cx.dark { 0.35 } else { 0.45 }),
            0.0,
        ),
        x + 1.0,
        y,
        w - 2.0,
        34.0,
    );
    dev_icon(
        cx,
        doc,
        kind.as_deref().unwrap_or("mini"),
        x + 20.0,
        y + 10.0,
        22.0,
        14.0,
        off,
    );
    let f = font(13.0, Wt::Semibold);
    let s = runs(&[
        (
            &machine_name(st, m),
            &f,
            &color(if off { th.text2 } else { th.text }),
        ),
        (
            &if m.name == "host" {
                t(" · Host")
            } else {
                String::new()
            },
            &f,
            &color(th.text2),
        ),
    ]);
    let l = cx.label("", &f, th.text);
    l.setAttributedStringValue(&s);
    put(doc, &l, x + 50.0, y + 8.0, w / 2.0, 17.0);
    let locked = wk.is_some_and(|w| w.locked());
    let head = match (wk, locked) {
        (Some(w), true) => tf(
            "Locked since %@",
            &[&w.since
                .as_deref()
                .and_then(sidekick_app::model::parse_ts)
                .map_or("?".into(), hm)],
        ),
        (Some(w), false) if off => st
            .status
            .as_ref()
            .map(|s| worker_sub(w, s))
            .unwrap_or_default(),
        _ => m.ts.map(|ts| tf("read %@", &[&hm(ts)])).unwrap_or_default(),
    };
    let col = if locked { th.warn } else { th.text2 };
    let hl = cx.label(&head, &font(12.0, Wt::Regular), col);
    let hw = cx.text_w(&hl).min(w / 2.0 - 40.0);
    put(doc, &hl, x + w - 20.0 - hw, y + 9.0, hw, 16.0);
    if locked {
        cx.symbol(doc, "lock", 11.0, col, x + w - 20.0 - hw - 17.0, y + 9.0);
    }
    34.0
}

#[allow(clippy::too_many_arguments)]
fn source_row(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    m: &Machine,
    s: &Source,
    low: i64,
    mins: i64,
    local: bool,
) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let ts = s.ok_at.or(m.ts);
    let qs = s.state(
        low,
        is_stale(m, s, mins, st.now()),
        st.quota_reading && local,
    );
    let dim = matches!(qs, QState::Error | QState::Stale);
    let who = if local {
        t("this Mac")
    } else {
        st.title(Some(&m.name))
    };
    let note = source_note(s, qs, local, &who, mins);
    let mut cy = y + 12.0;
    let lx = x + 20.0;
    put(
        doc,
        &cx.label(&source_title(&s.name), &font(14.0, Wt::Semibold), th.text),
        lx,
        cy,
        110.0,
        18.0,
    );
    if let Some(p) = &s.plan {
        put(
            doc,
            &cx.label(p, &font(12.0, Wt::Regular), th.text2),
            lx,
            cy + 20.0,
            110.0,
            16.0,
        );
    }
    let mut left_h: f64 = if s.plan.is_some() { 36.0 } else { 18.0 };
    // the state word on the right
    let mut sx = x + w - 20.0;
    if let Some((sym, col, txt)) = state_line(qs, s, ts, cx.dark) {
        let wt = if matches!(qs, QState::Stale | QState::Reading) {
            Wt::Regular
        } else {
            Wt::Medium
        };
        let l = cx.label(&txt, &font(12.0, wt), col);
        let lw = cx.text_w(&l);
        put(doc, &l, sx - lw, cy + 1.0, lw, 16.0);
        cx.symbol(doc, sym, 12.0, col, sx - lw - 19.0, cy);
        sx -= lw + 19.0 + 12.0;
    }
    let mx = lx + 130.0;
    let mw = (sx - mx).max(120.0);
    let wins = s.wins();
    if !wins.is_empty() {
        let mut wx = mx;
        for win in wins {
            left_h = left_h.max(window_cell(cx, doc, wx, cy, win, low, dim));
            wx += 200.0 + 22.0;
        }
        if let Some(n) = &note {
            let (l, h) = cx.wrap(n, &font(12.0, Wt::Regular), th.text2, w - 170.0);
            put(doc, &l, mx, cy + left_h + 8.0, w - 170.0, h);
            left_h += 8.0 + h;
        }
    } else if let Some(b) = s.credits.as_ref().and_then(|c| c.balance) {
        let v = if lang() == "id" {
            format!("{b:.2}").replace('.', ",")
        } else {
            format!("{b:.2}")
        };
        put(
            doc,
            &cx.label(&tf("Credit balance %@", &[&v]), &digits(13.0), th.text),
            mx,
            cy + 1.0,
            mw,
            17.0,
        );
    } else if let Some(n) = &note {
        let (l, h) = cx.wrap(n, &font(13.0, Wt::Regular), th.text, mw);
        put(doc, &l, mx, cy + 1.0, mw, h);
        left_h = left_h.max(h + 1.0);
    }
    cy += left_h;
    if qs == QState::Permit && local {
        let b = cx.button(&t("Allow Keychain…"), Act::Keychain, false);
        if let Some(img) = symbol_image("key", 12.0) {
            b.setImage(Some(&img));
            b.setImagePosition(NSCellImagePosition::ImageLeading);
        }
        b.setEnabled(!st.quota_reading && !cx.busy("quota keychain"));
        let bw = cx.button_w(&b);
        put(doc, &b, mx, cy + 8.0, bw, 24.0);
        cy += 8.0 + 24.0;
    }
    cy + 12.0 - y
}

/// D-22: label + "n% left", a 6 pt bar filled by what is left, reset time and countdown.
fn window_cell(cx: &Cx, doc: &NSView, x: f64, y: f64, w: &Window, low: i64, dim: bool) -> f64 {
    let th = cx.th;
    let w_ = 200.0;
    let left = (100.0 - w.used_pct).clamp(0.0, 100.0);
    let out = left <= 0.0;
    let is_low = !out && low > 0 && left < low as f64;
    let bnd = band(left);
    let col = if dim {
        th.text2
    } else {
        match bnd {
            sidekick_app::quota::Band::Ok => th.ok,
            sidekick_app::quota::Band::Caution => th.caution,
            sidekick_app::quota::Band::Fail => th.fail,
        }
    };
    put(
        doc,
        &cx.label(&window_title(&w.name), &font(12.0, Wt::Regular), th.text2),
        x,
        y + 2.0,
        90.0,
        16.0,
    );
    let v = if out {
        t("Used up")
    } else {
        tf("%lld%% left", &[&(left.round() as i64)])
    };
    let vl = cx.label(&v, &digits_w(14.0, Wt::Semibold), col);
    let vw = cx.text_w(&vl);
    put(doc, &vl, x + w_ - vw, y, vw, 18.0);
    if !dim && (is_low || out) {
        let (sym, c) = if out {
            ("xmark.octagon.fill", th.fail)
        } else {
            ("exclamationmark.triangle.fill", col)
        };
        cx.symbol(doc, sym, 11.0, c, x + w_ - vw - 19.0, y + 2.0);
    }
    let fill = if dim {
        mix(th.surface, th.text2, 0.55)
    } else if bnd == sidekick_app::quota::Band::Caution {
        th.caution_fill
    } else {
        col
    };
    let mut shapes = vec![Shape::Round {
        r: Rect::new(0.0, 0.0, w_, 6.0),
        radius: 3.0,
        fill: Some((th.raised, 1.0)),
        stroke: out.then_some((th.fail, 1.0)),
    }];
    if left > 0.0 {
        shapes.push(Shape::Round {
            r: Rect::new(0.0, 0.0, w_ * left / 100.0, 6.0),
            radius: 3.0,
            fill: Some((fill, 1.0)),
            stroke: None,
        });
    }
    put(
        doc,
        &Canvas::new(cx.mtm, w_, 6.0, shapes),
        x,
        y + 23.0,
        w_,
        6.0,
    );
    let mut h = 23.0 + 6.0;
    if let Some(r) = w.reset_at {
        let (a, b) = reset_lines(r, cx.st.now());
        put(
            doc,
            &cx.label(&a, &digits(12.0), th.text2),
            x,
            y + h + 5.0,
            w_,
            16.0,
        );
        put(
            doc,
            &cx.label(
                &b,
                &digits(12.0),
                if out && !dim { th.fail } else { th.text2 },
            ),
            x,
            y + h + 22.0,
            w_,
            16.0,
        );
        h += 5.0 + 33.0;
    }
    // one VoiceOver line per window: name, left, reset
    let ax = [
        window_title(&w.name),
        if out {
            t("Used up")
        } else {
            tf("%lld percent left", &[&(left.round() as i64)])
        },
    ]
    .join(", ");
    vl.setAccessibilityLabel(Some(&ns(&ax)));
    h
}

// ---- S16 Workers ----

/// S16: header with the count to look at, one HealthCard per worker (worst first), stats, the
/// macOS update list.
pub fn workers(cx: &mut Cx, doc: &NSView, dw: f64) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let (x, cw) = (24.0, dw - 48.0);
    let mut y = 24.0;
    heading(cx, doc, x, y, &t("Workers"));
    let n = st.worker_problems();
    if n > 0 {
        let s = if n == 1 {
            t("1 worker to look at")
        } else {
            tf("%lld workers to look at", &[&n])
        };
        right_label(
            cx,
            doc,
            x + cw,
            y + 7.0,
            &s,
            Some("exclamationmark.triangle"),
            th.warn,
            Wt::Medium,
        );
    }
    y += 32.0 + 16.0;
    let mut ws: Vec<_> = st.workers().to_vec();
    if ws.is_empty() {
        put(
            doc,
            &cx.label(
                &t("No workers yet. Add one in Settings."),
                &font(14.0, Wt::Regular),
                th.text2,
            ),
            x,
            y,
            cw,
            18.0,
        );
        y += 18.0 + 16.0;
    }
    ws.sort_by_key(|w| st.card_state(w));
    for w in &ws {
        let bg = cx.panel_bg(doc);
        let h = health_card(cx, doc, x, y, cw, w);
        frame(&bg, x, y, cw, h);
        y += h + 16.0;
    }
    if !ws.is_empty() {
        let bg = cx.panel_bg(doc);
        let h = stats_panel(cx, doc, x, y, cw);
        frame(&bg, x, y, cw, h);
        y += h + 16.0;
    }
    if let Some(u) = &st.updates {
        let bg = cx.panel_bg(doc);
        let h = updates_panel(cx, doc, x, y, cw, u);
        frame(&bg, x, y, cw, h);
        y += h + 16.0;
    }
    y + 8.0
}

fn health_card(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    wk: &sidekick_app::model::Worker,
) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let cs = st.card_state(wk);
    let h = st.health.get(&wk.name);
    let dim = matches!(
        cs,
        HCardState::Locked | HCardState::Off | HCardState::Lost | HCardState::Failed
    );
    let grey = matches!(cs, HCardState::Locked | HCardState::Off);
    let since = wk.since.as_deref().and_then(sidekick_app::model::parse_ts);
    let at = |v: Option<i64>| v.map_or_else(|| "?".to_string(), hm);
    let app = st.app_version.clone();
    let mut cy = y;
    // head row
    dev_icon(
        cx,
        doc,
        wk.kind.as_deref().unwrap_or(&wk.name),
        x + 20.0,
        cy + 14.0,
        30.0,
        20.0,
        grey,
    );
    let nl = cx.label(
        wk.title(),
        &font(15.0, Wt::Semibold),
        if grey { th.text2 } else { th.text },
    );
    let nw = cx.text_w(&nl).min(w / 3.0);
    put(doc, &nl, x + 60.0, cy + 14.0, nw, 20.0);
    let head: Option<(&str, String, u32)> = match cs {
        HCardState::Healthy => Some(("checkmark.circle", t("Healthy"), th.text2)),
        HCardState::Problems => {
            let n = sidekick_app::workers::look_count(
                h.map_or(0, |h| h.warns().len()),
                st.sync.get(&wk.name),
            );
            let s = if n == 1 {
                t("1 item to look at")
            } else {
                tf("%lld items to look at", &[&n])
            };
            Some(("exclamationmark.triangle", s, th.warn))
        }
        HCardState::Locked => Some(("lock", t("Waiting for its password"), th.warn)),
        HCardState::Lost => Some(("network.slash", tf("Lost %@", &[&at(since)]), th.fail)),
        HCardState::Failed => Some((
            "exclamationmark.circle",
            tf("Read failed %@", &[&at(h.and_then(|h| h.checked_at))]),
            th.fail,
        )),
        HCardState::Off => Some((
            "power",
            since.map_or_else(|| t("Off"), |s| tf("Off since %@", &[&hm(s)])),
            th.text2,
        )),
        HCardState::None => None,
    };
    if let Some((sym, s, c)) = head {
        let hx = x + 60.0 + nw + 10.0;
        cx.symbol(doc, sym, 12.0, c, hx, cy + 15.0);
        put(
            doc,
            &cx.label(&s, &font(13.0, Wt::Medium), c),
            hx + 19.0,
            cy + 16.0,
            w / 3.0,
            17.0,
        );
    }
    if let Some(c) = h.and_then(|h| h.checked_at) {
        let s = if matches!(cs, HCardState::Healthy | HCardState::Problems) {
            tf("checked %@", &[&hm(c)])
        } else {
            tf("data from %@", &[&hm(c)])
        };
        let l = cx.label(&s, &font(12.0, Wt::Regular), th.text2);
        let lw = cx.text_w(&l);
        put(doc, &l, x + w - 20.0 - lw, cy + 16.0, lw, 16.0);
    }
    cy += 48.0;
    // fix lines
    let fixes = card_fixes(
        cs,
        wk.title(),
        since,
        h,
        st.sync.get(&wk.name),
        &app,
        st.clean_gb,
    );
    if !fixes.is_empty() {
        cx.hair(doc, x, cy, w);
        cy += 1.0 + 12.0;
        let tw = w - 40.0 - 26.0;
        for (i, (sym, title, hint)) in fixes.iter().enumerate() {
            if i > 0 {
                cy += 10.0;
            }
            let tint = fix_tint(sym, cx.dark);
            cx.symbol(doc, sym, 13.0, tint, x + 20.0, cy);
            let (a, ah) = cx.wrap(title, &font(13.0, Wt::Medium), tint, tw);
            put(doc, &a, x + 46.0, cy, tw, ah);
            cy += ah;
            if !hint.is_empty() {
                let (b, bh) = cx.wrap(hint, &font(12.0, Wt::Regular), th.text2, tw);
                put(doc, &b, x + 46.0, cy + 2.0, tw, bh);
                cy += 2.0 + bh;
            }
        }
        cy += 12.0;
    }
    cx.hair(doc, x, cy, w);
    cy += 1.0;
    // health cells, two rows of five
    match h {
        Some(h) => {
            let running = wk.running.unwrap_or(i64::from(wk.busy == Some(true)));
            let cells = health_cells(h, cs, running, &app, st.clean_gb, &day_time);
            let cw = (w - 40.0 - 4.0 * 16.0) / 5.0;
            cy += 14.0;
            for row in cells.chunks(5) {
                let mut rh: f64 = 0.0;
                for (i, c) in row.iter().enumerate() {
                    let hx = x + 20.0 + i as f64 * (cw + 16.0);
                    rh = rh.max(health_cell(cx, doc, hx, cy, cw, c, dim));
                }
                cy += rh + 14.0;
            }
        }
        None => {
            put(
                doc,
                &cx.label(
                    &t("No health data yet. The first check runs within 5 min."),
                    &font(13.0, Wt::Regular),
                    th.text2,
                ),
                x + 20.0,
                cy + 14.0,
                w - 40.0,
                17.0,
            );
            cy += 14.0 + 17.0 + 14.0;
        }
    }
    cx.hair(doc, x, cy, w);
    cy += 1.0;
    cy += card_actions(cx, doc, x, cy, w, wk, cs);
    cy - y
}

fn health_cell(
    cx: &Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    c: &sidekick_app::workers::HCell,
    dim: bool,
) -> f64 {
    let th = cx.th;
    let k = cx.label(&c.k, &font(12.0, Wt::Regular), th.text2);
    put(doc, &k, x, y, w, 16.0);
    let warn = c.warn && !dim;
    let mut vx = x;
    if warn {
        cx.symbol(
            doc,
            "exclamationmark.triangle.fill",
            11.0,
            th.warn,
            x,
            y + 19.0,
        );
        vx += 17.0;
    }
    let v = cx.label(
        &c.v,
        &digits_w(13.0, if warn { Wt::Semibold } else { Wt::Regular }),
        if dim {
            th.text2
        } else if warn {
            th.warn
        } else {
            th.text
        },
    );
    v.setToolTip(Some(&ns(&c.v)));
    put(doc, &v, vx, y + 19.0, x + w - vx, 17.0);
    let ax = [
        Some(c.k.clone()),
        Some(c.v.clone()),
        c.sub.clone(),
        warn.then(|| t("over the limit")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ");
    v.setAccessibilityLabel(Some(&ns(&ax)));
    k.setAccessibilityElement(false);
    let mut h = 19.0 + 17.0;
    if let Some(s) = &c.sub {
        let l = cx.label(s, &font(11.0, Wt::Regular), th.text2);
        l.setAccessibilityElement(false);
        put(doc, &l, x, y + h + 3.0, w, 14.0);
        h += 3.0 + 14.0;
    }
    h
}

/// Try again (lost), Check macOS updates, Update app (only when the versions differ), then why
/// they are off or the push result.
fn card_actions(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    wk: &sidekick_app::model::Worker,
    cs: HCardState,
) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let busy = wk.running.unwrap_or(i64::from(wk.busy == Some(true)));
    let why = actions_why(cs, busy);
    let older = st
        .health
        .get(&wk.name)
        .and_then(|h| h.app.as_deref())
        .is_some_and(|a| a != st.app_version);
    let any = cx.busy_any("updates ");
    let mut bx = x + 20.0;
    let by = y + 12.0;
    let title = wk.title().to_string();
    if cs == HCardState::Lost {
        let key = Store::pending_key(&["check", &wk.name]);
        let b = cx.button(&t("Try again"), Act::Check(wk.name.clone()), false);
        b.setEnabled(!cx.busy(&key));
        b.setAccessibilityLabel(Some(&ns(&tf("Try again to reach %@", &[&title]))));
        let bw = cx.button_w(&b);
        put(doc, &b, bx, by, bw, 24.0);
        bx += bw + 10.0;
    }
    let mine = cx.busy(&format!("updates {}", wk.name));
    let b = cx.button(
        &t("Check macOS updates"),
        Act::CheckUpdates(wk.name.clone()),
        false,
    );
    b.setEnabled(why.is_none() && !any);
    b.setAccessibilityLabel(Some(&ns(&tf("Check macOS updates on %@", &[&title]))));
    let hint = why
        .clone()
        .unwrap_or_else(|| t("Lists macOS updates. Sidekick installs nothing."));
    b.setAccessibilityHelp(Some(&ns(&hint)));
    let bw = cx.button_w(&b);
    put(doc, &b, bx, by, bw, 24.0);
    bx += bw + 10.0;
    if mine {
        cx.spinner(doc, bx - 6.0, by + 4.0);
        bx += 20.0;
    }
    if older {
        let label = tf("Update app to %@…", &[&st.app_version]);
        let b = cx.button(&label, Act::PushApp(wk.name.clone()), false);
        b.setEnabled(why.is_none() && !any);
        // the action's name for VoiceOver (brief: "Update app"); the ellipsis stays visible
        b.setAccessibilityLabel(Some(&ns(&t("Update app"))));
        let hint = why.clone().unwrap_or_else(|| {
            tf(
                "Copies the Sidekick app from this Mac to %@. The old app is kept next to it.",
                &[&title],
            )
        });
        b.setAccessibilityHelp(Some(&ns(&hint)));
        let bw = cx.button_w(&b);
        put(doc, &b, bx, by, bw, 24.0);
        bx += bw + 10.0;
    }
    let tw = (x + w - 20.0 - bx).max(0.0);
    if let Some(why) = why {
        let (l, h) = cx.wrap(&why, &font(12.0, Wt::Regular), th.text2, tw);
        put(doc, &l, bx, by + 12.0 - h / 2.0, tw, h);
    } else if let Some(n) = &st.push_note {
        note_line(cx, doc, bx, by + 4.0, tw, n);
    }
    48.0
}

/// S17: "Job time on worker" (Q39), never "saved"; one bar scale for every row (B-5).
fn stats_panel(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let s = st.stats.as_ref();
    let end = s.and_then(|s| s.until).unwrap_or_else(|| st.now());
    let days = day_list(end);
    let mut cy = y;
    let a = cx.label(&t("Worker statistics"), &font(15.0, Wt::Semibold), th.text);
    let aw = cx.text_w(&a);
    put(doc, &a, x + 20.0, cy + 13.0, aw, 19.0);
    if let Some(since) = s.and_then(|s| s.since) {
        let same = sidekick_app::model::local_ymd(end) == sidekick_app::model::local_ymd(st.now());
        let to = if same {
            tf("today %@", &[&hm(end)])
        } else {
            format!("{} {}", date(end, "dMMM"), hm(end))
        };
        let r = format!(
            "{} {} – {to} · {}",
            date(since, "dMMM"),
            hm(since),
            t("as far back as the history goes")
        );
        put(
            doc,
            &cx.label(&r, &font(13.0, Wt::Regular), th.text2),
            x + 28.0 + aw,
            cy + 14.0,
            w - 48.0 - aw,
            17.0,
        );
    }
    cy += 44.0;
    cx.hair(doc, x, cy, w);
    cy += 1.0;
    // Worker 120 · Jobs 44 · OK 60 · Failed 44 · Job time 140 · Longest flexible · Hours per day 140
    let fixed = 120.0 + 44.0 + 60.0 + 44.0 + 140.0 + 140.0 + 6.0 * 16.0;
    let flex = (w - 40.0 - fixed).max(80.0);
    let widths = [120.0, 44.0, 60.0, 44.0, 140.0, flex, 140.0];
    let mut cols = Vec::new();
    let mut cx0 = x + 20.0;
    for cw in widths {
        cols.push((cx0, cw));
        cx0 += cw + 16.0;
    }
    let ok_word = match t("stats.ok") {
        k if k == "stats.ok" => "OK".to_string(),
        s => s,
    };
    let names = [
        t("Worker"),
        t("Jobs"),
        ok_word,
        t("Failed"),
        t("Job time on worker"),
        t("Longest job"),
        t("Hours per day"),
    ];
    for (i, n) in names.iter().enumerate() {
        let l = cx.label(n, &font(12.0, Wt::Semibold), th.text);
        if (1..=4).contains(&i) {
            l.setAlignment(NSTextAlignment::Right);
        }
        put(doc, &l, cols[i].0, cy + 8.0, cols[i].1, 16.0);
    }
    cy += 32.0;
    let rows: Vec<(&sidekick_app::model::Worker, &sidekick_app::workers::StatsW)> = st
        .workers()
        .iter()
        .filter_map(|w| s?.workers.iter().find(|r| r.name == w.name).map(|r| (w, r)))
        .collect();
    let all: Vec<_> = rows.iter().map(|(_, r)| (*r).clone()).collect();
    let top = Bars::top(&days, &all);
    if rows.is_empty() {
        cx.hair(doc, x, cy, w);
        cy += 1.0;
        put(
            doc,
            &cx.label(
                &t("No jobs on this worker in that range yet."),
                &font(13.0, Wt::Regular),
                th.text2,
            ),
            x + 20.0,
            cy + 12.0,
            w - 40.0,
            17.0,
        );
        cy += 41.0;
    }
    for (wk, r) in &rows {
        cx.hair(doc, x, cy, w);
        cy += 1.0;
        let rh = 8.0 + 52.0 + 8.0;
        let mid = cy + (rh - 17.0) / 2.0;
        let cell = |i: usize, s: &str, f: Retained<objc2_app_kit::NSFont>, c: u32, right: bool| {
            let l = cx.label(s, &f, c);
            if right {
                l.setAlignment(NSTextAlignment::Right);
            }
            l.setAccessibilityElement(false);
            put(doc, &l, cols[i].0, mid, cols[i].1, 17.0);
            l
        };
        let first = cell(0, wk.title(), font(13.0, Wt::Medium), th.text, false);
        cell(1, &r.jobs.to_string(), digits(13.0), th.text, true);
        cell(2, &r.ok.to_string(), digits(13.0), th.text, true);
        cell(
            3,
            &r.failed.to_string(),
            digits(13.0),
            if r.failed > 0 { th.fail } else { th.text },
            true,
        );
        if r.failed > 0 {
            let l = cx.label(&r.failed.to_string(), &digits(13.0), th.fail);
            let fw = cx.text_w(&l);
            cx.symbol(
                doc,
                "xmark.circle",
                11.0,
                th.fail,
                cols[3].0 + cols[3].1 - fw - 18.0,
                mid + 1.0,
            );
        }
        cell(
            4,
            &fmt_wait(r.seconds),
            digits_w(13.0, Wt::Semibold),
            th.text,
            true,
        );
        let longest = longest(r.longest.as_ref());
        cell(5, &longest, font(13.0, Wt::Regular), th.text2, false);
        bars(cx, doc, cols[6].0, cy + 8.0, &days, r, top);
        // one VoiceOver line per row, on the worker's name
        let ax = format!(
            "{}, {}, {longest}",
            wk.title(),
            tf(
                "%lld jobs, %lld OK, %lld failed, job time on worker %@",
                &[&r.jobs, &r.ok, &r.failed, &fmt_wait(r.seconds)]
            )
        );
        first.setAccessibilityElement(true);
        first.setAccessibilityLabel(Some(&ns(&ax)));
        cy += rh;
    }
    cx.hair(doc, x, cy, w);
    cy += 1.0;
    let (l, h) = cx.wrap(
        &t("Job time on worker = total run time of jobs that ran on that worker. Waiting in the queue is not counted."),
        &font(12.0, Wt::Regular),
        th.text2,
        w - 40.0,
    );
    let rowh = (h + 20.0).max(36.0);
    put(doc, &l, x + 20.0, cy + (rowh - h) / 2.0, w - 40.0, h);
    cy + rowh - y
}

fn longest(l: Option<&sidekick_app::workers::Longest>) -> String {
    let Some(l) = l else { return "–".into() };
    let Some(s) = l.seconds else {
        return "–".into();
    };
    let day = l
        .day
        .as_deref()
        .and_then(|d| sidekick_app::model::parse_ts(&format!("{d}T12:00:00Z")))
        .map(|ts| date(ts, "dMMM"));
    [l.label.clone(), Some(fmt_wait(s)), day]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Hours per day: eight 14 pt bars, 36 pt tall at the shared top, the day number under each.
fn bars(
    cx: &Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    days: &[String],
    r: &sidekick_app::workers::StatsW,
    top: f64,
) {
    let th = cx.th;
    let shapes = days
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let h = Bars::hours(r, d);
            let bh = if h == 0.0 {
                2.0
            } else {
                (36.0 * h / top).max(3.0)
            };
            Shape::Round {
                r: Rect::new(i as f64 * 18.0, 36.0 - bh, 14.0, bh),
                radius: 2.0,
                fill: Some((if h == 0.0 { th.line } else { th.text2 }, 1.0)),
                stroke: None,
            }
        })
        .collect();
    let c = Canvas::new(cx.mtm, 140.0, 36.0, shapes);
    put(doc, &c, x, y, 140.0, 36.0);
    for (i, d) in days.iter().enumerate() {
        let n = d.get(8..).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
        let l = cx.label(&n.to_string(), &digits(10.0), th.text2);
        l.setAlignment(NSTextAlignment::Center);
        l.setAccessibilityElement(false);
        put(doc, &l, x + i as f64 * 18.0 - 6.0, y + 38.0, 26.0, 14.0);
    }
}

/// Q33: the update list and a button that opens System Settings there; Sidekick installs nothing.
fn updates_panel(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    u: &sidekick_app::workers::Updates,
) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let name = st.title(Some(&u.worker));
    let mut cy = y;
    put(
        doc,
        &cx.label(
            &tf("Updates for %@", &[&name]),
            &font(15.0, Wt::Semibold),
            th.text,
        ),
        x + 20.0,
        cy + 13.0,
        w - 80.0,
        19.0,
    );
    let b = cx.button("", Act::CloseUpdates, false);
    b.setBordered(false);
    if let Some(img) = symbol_image("xmark", 12.0) {
        b.setImage(Some(&img));
        b.setContentTintColor(Some(&color(th.text2)));
    }
    b.setAccessibilityLabel(Some(&ns(&t("Close the update list"))));
    put(doc, &b, x + w - 48.0, cy + 8.0, 28.0, 28.0);
    cy += 44.0;
    cx.hair(doc, x, cy, w);
    cy += 1.0;
    if let Some(e) = &u.error {
        let n = Note {
            text: e.clone(),
            tone: Tone::Fail,
        };
        cy += 10.0 + note_line(cx, doc, x + 20.0, cy + 10.0, w - 40.0, &n) + 10.0;
    } else if u.items.is_empty() {
        put(
            doc,
            &cx.label(&t("No updates."), &font(13.0, Wt::Regular), th.text2),
            x + 20.0,
            cy + 12.0,
            w - 40.0,
            17.0,
        );
        cy += 41.0;
    }
    if !u.items.is_empty() {
        cy += 6.0;
    }
    for i in &u.items {
        put(
            doc,
            &cx.label(i, &font(13.0, Wt::Regular), th.text),
            x + 20.0,
            cy + 6.0,
            w - 40.0,
            17.0,
        );
        cy += 29.0;
    }
    cx.hair(doc, x, cy, w);
    cy += 1.0 + 12.0;
    let (l, h) = cx.wrap(
        &tf(
            "Sidekick does not install updates. Install them on %@; a restart stops at the FileVault password there.",
            &[&name],
        ),
        &font(12.0, Wt::Regular),
        th.text2,
        w - 40.0,
    );
    put(doc, &l, x + 20.0, cy, w - 40.0, h);
    cy += h + 8.0;
    let b = cx.button(
        &tf("Open System Settings on %@", &[&name]),
        Act::OpenUpdateSettings(u.worker.clone()),
        false,
    );
    if let Some(img) = symbol_image("arrow.up.forward.app", 12.0) {
        b.setImage(Some(&img));
        b.setImagePosition(NSCellImagePosition::ImageLeading);
    }
    b.setAccessibilityHelp(Some(&ns(&t(
        "Opens Software Update in System Settings on that Mac's screen.",
    ))));
    let bw = cx.button_w(&b);
    put(doc, &b, x + 20.0, cy, bw, 24.0);
    cy + 24.0 + 12.0 - y
}
