//! S2 menu panel (`MenuPanel` in App.swift) and the parts S3 shares with it: problem block,
//! topology with switches, release confirm, services, running jobs.
use crate::canvas::{self, Canvas, Flip, Hover, HoverStyle};
use crate::ui::{
    Act, Cx, PANEL_BASE, Surface, UI, Ui, Wt, attributed, color, digits, digits_w, font,
    key_equivalent, mono, mtm, ns, perform, put, reduce_motion, runs,
};
use objc2::rc::Retained;
use objc2_app_kit::{NSAccessibility, NSLineBreakMode, NSTextAlignment, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use sidekick_app::demo::Demo;
use sidekick_app::model::{
    Metrics, Problem, Status, Up, Worker, and_list, bytes_parts, compact_jobs, fmt_bytes, fmt_dur,
    hm, jobs_line, parse_ts, short_dir, wrap_at_last_dot,
};
use sidekick_app::store::Store;
use sidekick_app::strings::{lang, t, tf};
use sidekick_app::view::{
    Dev, Entry, REFRESH, Topo, entries, fix_key, in_anchor, out_anchor, step, topology_key,
};
use sidekick_app::workers::worker_sub;
use std::cell::RefCell;

/// Status item click: open (with a refresh now, as D1) or close the panel.
pub fn toggle() {
    let open = UI.with_borrow_mut(|u| {
        let u = u.as_mut()?;
        if u.panel.isVisible() {
            u.panel.orderOut(None);
            return Some(false);
        }
        u.poke_now();
        u.focus = None;
        u.releasing = None;
        Some(true)
    });
    if open == Some(true) {
        render_if_visible_or(true);
        UI.with_borrow(|u| u.as_ref().map(|u| u.panel.makeKeyAndOrderFront(None)));
    }
}

pub fn render_if_visible() {
    render_if_visible_or(false);
}

fn render_if_visible_or(force: bool) {
    UI.with_borrow_mut(|u| {
        if let Some(u) = u
            && (force || u.panel.isVisible())
        {
            render(u);
        }
    });
}

/// Worker rows in the arrow order: none on a worker Mac.
fn rows(st: &Store) -> usize {
    if st.status.as_ref().is_some_and(Status::is_worker) {
        0
    } else {
        st.workers().len()
    }
}

/// Arrows, Return and Tab (inside the confirm). Escape comes through `escape`.
pub fn key(code: u16) -> bool {
    let r = UI.with_borrow_mut(|u| {
        let u = u.as_mut()?;
        let e = entries(
            u.store.top().is_some(),
            rows(&u.store),
            u.releasing.is_some(),
        );
        match code {
            125 | 126 => {
                u.focus = step(&e, u.focus, code == 125);
                Some(None)
            }
            36 | 76 => Some(activate(u)),
            48 if u.releasing.is_some() => {
                u.focus = Some(if u.focus == Some(Entry::Cancel) {
                    Entry::Release
                } else {
                    Entry::Cancel
                });
                Some(None)
            }
            _ => None,
        }
    });
    match r {
        None => false,
        Some(a) => {
            if let Some(a) = a {
                perform(Surface::Panel, a);
            }
            render_if_visible();
            true
        }
    }
}

/// Escape cancels an open release confirm; otherwise the panel closes.
pub fn escape() -> bool {
    let open = UI.with_borrow(|u| u.as_ref().is_some_and(|u| u.releasing.is_some()));
    if open {
        perform(Surface::Panel, Act::Cancel);
    }
    open
}

/// Return: with the confirm open, Release unless Cancel holds focus; a menu item with focus runs.
fn activate(u: &Ui) -> Option<Act> {
    let menu = matches!(
        u.focus,
        Some(Entry::Open | Entry::Refresh | Entry::Update | Entry::About | Entry::Quit)
    );
    if let Some(n) = &u.releasing
        && !menu
    {
        return Some(if u.focus == Some(Entry::Cancel) {
            Act::Cancel
        } else {
            Act::Release(n.clone())
        });
    }
    Some(match u.focus? {
        Entry::Fix => Act::Fix(u.store.top()?),
        Entry::Worker(i) => {
            let w = u.store.workers().get(i)?;
            Act::Toggle(w.name.clone(), !w.wanted())
        }
        Entry::Open => Act::Open,
        Entry::Refresh => Act::Refresh,
        Entry::Update => Act::Update,
        Entry::About => Act::About,
        Entry::Quit => Act::Quit,
        Entry::Cancel => Act::Cancel,
        Entry::Release => Act::Release(u.releasing.clone()?),
    })
}

fn render(u: &mut Ui) {
    let width = if lang() == "id" { 360.0 } else { 340.0 };
    let root = Flip::new(mtm());
    let mut cx = Cx::new(u, PANEL_BASE);
    let th = cx.th;
    let st = cx.st;
    let bg = cx.boxed(th.surface, 10.0);
    bg.setBorderWidth(1.0);
    bg.setBorderColor(&color(th.line));
    root.addSubview(&bg);
    let focus = u.focus;

    // header: name left, last check right
    let mut y = 14.0;
    let checked = if st.checking() {
        t("Checking…")
    } else {
        tf(
            "Checked %@",
            &[&hm(st.checked_at.unwrap_or_else(|| st.now()))],
        )
    };
    let r = cx.label(&checked, &font(12.0, Wt::Regular), th.text2);
    r.setAlignment(NSTextAlignment::Right);
    put(&root, &r, width / 2.0, y + 3.0, width / 2.0 - 16.0, 16.0);
    let name = cx.label("Sidekick", &font(15.0, Wt::Semibold), th.text);
    put(&root, &name, 16.0, y, width / 2.0 - 16.0, 20.0);
    y += 20.0 + 6.0;

    if let Some(p) = st.top() {
        y += problem_block(
            &mut cx,
            &root,
            8.0,
            y,
            width - 16.0,
            &p,
            focus == Some(Entry::Fix),
        ) + 2.0;
    } else if let Some(e) = &st.action_error {
        let (l, h) = cx.wrap(e, &font(13.0, Wt::Regular), th.fail, width - 32.0);
        put(&root, &l, 16.0, y, width - 32.0, h);
        y += h + 4.0;
    }

    if let Some(s) = &st.status {
        if s.is_worker() {
            // S10: what the host runs here, read from running.json (R23)
            let l = cx.label(
                &t("This Mac is a worker"),
                &font(13.0, Wt::Regular),
                th.text2,
            );
            put(&root, &l, 16.0, y, width - 32.0, 17.0);
            y += 17.0 + 8.0;
            cx.hair(&root, 12.0, y, width - 24.0);
            y += 1.0;
            y += menu_jobs(&mut cx, &root, y, width, s);
            if s.host.as_ref().and_then(|h| h.ssd).is_some() {
                cx.hair(&root, 12.0, y, width - 24.0);
                y += 1.0 + 4.0;
                y += services(&mut cx, &root, 0.0, y, width, s, true) + 4.0;
            }
        } else {
            let fw = match focus {
                Some(Entry::Worker(i)) => Some(i),
                _ => None,
            };
            y += topology(&mut cx, &root, 0.0, y, width, s, false, fw);
            if let Some(w) = u.releasing.as_ref().and_then(|n| s.worker(n)) {
                // right under the strip, next to the switch that opened it (review v3 S2-c)
                y += release_confirm(&mut cx, &root, 8.0, y, width - 16.0, w, Some(focus)) + 6.0;
            }
            cx.hair(&root, 12.0, y, width - 24.0);
            y += 1.0 + 4.0;
            y += services(&mut cx, &root, 0.0, y, width, s, true) + 4.0;
            cx.hair(&root, 12.0, y, width - 24.0);
            y += 1.0;
            y += menu_jobs(&mut cx, &root, y, width, s);
        }
    } else if st.checking() {
        cx.spinner(&root, 16.0, y + 14.0);
        let l = cx.label(&t("Checking…"), &font(14.0, Wt::Regular), th.text2);
        put(&root, &l, 40.0, y + 13.0, width - 56.0, 18.0);
        y += 44.0;
    }

    cx.hair(&root, 12.0, y, width - 24.0);
    y += 1.0 + 6.0;
    let upd = st.update.as_ref().filter(|u| u.newer());
    let (upd_key, upd_ax) = match upd {
        Some(u) => {
            let v = u.latest.as_deref().unwrap_or("");
            (
                tf("%@ available", &[&v]),
                tf("Check for Updates, Sidekick %@ available", &[&v]),
            )
        }
        None => (String::new(), t("Check for Updates…")),
    };
    for (title, key, act, e, ax) in [
        (
            t("Open Sidekick"),
            "⌘O".to_string(),
            Act::Open,
            Entry::Open,
            None,
        ),
        (
            t("Refresh"),
            "⌘R".into(),
            Act::Refresh,
            Entry::Refresh,
            None,
        ),
        (
            t("Check for Updates…"),
            upd_key,
            Act::Update,
            Entry::Update,
            Some(upd_ax),
        ),
        (
            t("About Sidekick"),
            String::new(),
            Act::About,
            Entry::About,
            None,
        ),
        (t("Quit"), "⌘Q".into(), Act::Quit, Entry::Quit, None),
    ] {
        menu_row(
            &mut cx,
            &root,
            y,
            width,
            &title,
            &key,
            act,
            focus == Some(e),
            ax.as_deref(),
        );
        y += 26.0;
    }
    y += 6.0;

    let height = y;
    crate::ui::frame(&bg, 0.0, 0.0, width, height);
    root.setFrame(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(width, height),
    ));
    root.setAccessibilityLabel(Some(&ns("Sidekick")));
    let acts = cx.acts;
    u.panel_acts = acts;
    // a topology fade still running moves to the new content view
    crate::ui::keep_fading(&root, u.panel.contentView().as_deref());
    u.panel.setContentView(Some(&root));
    // right under the status item, kept on its screen; an item the full menu bar hides (its window
    // is not up in the menu bar) puts the panel at the top right of the main screen instead
    let win = u.item.button(mtm()).and_then(|b| b.window());
    let shown = win
        .as_ref()
        .and_then(|w| Some((w.frame(), w.screen()?.visibleFrame())));
    let origin = match shown.filter(|(f, v)| f.origin.y >= v.origin.y + v.size.height - 1.0) {
        Some((f, v)) => {
            let x = f
                .origin
                .x
                .min(v.origin.x + v.size.width - width - 6.0)
                .max(v.origin.x + 6.0);
            NSPoint::new(x, f.origin.y - height - 2.0)
        }
        None => objc2_app_kit::NSScreen::mainScreen(mtm()).map_or(NSPoint::new(0.0, 0.0), |s| {
            let v = s.visibleFrame();
            NSPoint::new(
                v.origin.x + v.size.width - width - 6.0,
                v.origin.y + v.size.height - height - 2.0,
            )
        }),
    };
    u.panel
        .setFrame_display(NSRect::new(origin, NSSize::new(width, height)), true);
    u.panel.invalidateShadow();
}

/// S3 headline: the fix button right-aligned at `rx`; returns the width it takes.
pub fn fix_button(cx: &mut Cx, parent: &NSView, rx: f64, y: f64, p: &Problem) -> f64 {
    let busy = fix_key(p).is_some_and(|k| cx.busy(&k));
    let b = cx.button(&p.button, Act::Fix(p.clone()), true);
    b.setEnabled(!busy);
    let bw = cx.button_w(&b);
    put(parent, &b, rx - bw, y, bw, 24.0);
    if busy {
        cx.spinner(parent, rx - bw - 24.0, y + 4.0);
        return bw + 24.0;
    }
    bw
}

/// Top problem with its single fix (DBD §5 S2). The button keeps its label and width while the CLI
/// runs, with a spinner next to it (review #7).
pub fn problem_block(
    cx: &mut Cx,
    parent: &NSView,
    x: f64,
    y: f64,
    w: f64,
    p: &Problem,
    focused: bool,
) -> f64 {
    let th = cx.th;
    let bg = cx.boxed(th.fail_bg, 8.0);
    parent.addSubview(&bg);
    let inner = w - 24.0;
    let mut cy = y + 12.0;
    cx.symbol(
        parent,
        "exclamationmark.triangle.fill",
        13.0,
        th.fail,
        x + 10.0,
        cy,
    );
    let title = cx.label(&p.title, &font(14.0, Wt::Semibold), th.fail);
    put(parent, &title, x + 34.0, cy, inner - 22.0, 18.0);
    cy += 18.0 + 8.0;
    let (body, h) = cx.wrap(&p.body, &font(13.0, Wt::Regular), th.text, inner);
    put(parent, &body, x + 12.0, cy, inner, h);
    cy += h + 8.0;
    if let Some(e) = &cx.st.action_error {
        let (l, h) = cx.wrap(e, &font(12.0, Wt::Regular), th.fail, inner);
        put(parent, &l, x + 12.0, cy, inner, h);
        cy += h + 8.0;
    }
    let busy = fix_key(p).is_some_and(|k| cx.busy(&k));
    let b = cx.button(&p.button, Act::Fix(p.clone()), true);
    b.setEnabled(!busy);
    let bw = cx.button_w(&b);
    put(parent, &b, x + 12.0, cy, bw, 24.0);
    if busy {
        cx.spinner(parent, x + 12.0 + bw + 8.0, cy + 4.0);
    }
    if focused {
        cx.ring(parent, x + 9.0, cy - 3.0, bw + 6.0, 30.0, 7.0);
    }
    cy += 24.0 + 12.0;
    crate::ui::frame(&bg, x, y, w, cy - y);
    cy - y
}

/// Host left, workers right, one cable per worker; the switch on each row releases or takes back
/// that worker. `big` = the S3 panel. Returns the height.
#[allow(clippy::too_many_arguments)]
pub fn topology(
    cx: &mut Cx,
    parent: &NSView,
    x0: f64,
    y0: f64,
    width: f64,
    s: &Status,
    big: bool,
    focus: Option<usize>,
) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let tall = !big
        && s.workers.iter().any(|w| {
            w.max_jobs.is_some() && (w.running.unwrap_or(0) > 0 || w.waiting.unwrap_or(0) > 0)
        });
    let tp = Topo::new(big, s.workers.len(), tall);
    let n = tp.n;
    let host = tp.host();
    let mut shapes = Vec::new();
    canvas::dev(
        &mut shapes,
        Dev::Mini,
        host,
        th,
        true,
        false,
        if big { 2.0 } else { 1.5 },
    );
    for (i, w) in s.workers.iter().enumerate() {
        let r = tp.worker(i);
        let d = Dev::of(w.kind.as_deref());
        let lw = if big { 3.5 } else { 2.5 };
        canvas::link(
            &mut shapes,
            out_anchor(host, i, n),
            in_anchor(d, r),
            st.link(w),
            w.up(),
            th,
            lw,
            w.locked(),
        );
        let up = w.up() == Up::Up;
        canvas::dev(&mut shapes, d, r, th, up, !up, if big { 2.0 } else { 1.5 });
    }
    if big {
        for i in 1..n {
            let r = sidekick_app::view::Rect::new(
                426.0,
                tp.worker(i).mid_y() - tp.row_h / 2.0,
                width - 450.0,
                1.0,
            );
            shapes.push(canvas::Shape::Round {
                r,
                radius: 0.0,
                fill: Some((th.line, 1.0)),
                stroke: None,
            });
        }
    }
    let cv = Canvas::new(cx.mtm, width, tp.h, shapes);
    put(parent, &cv, x0, y0, width, tp.h);
    crossfade_topology(parent, &cv, big, topology_key(st));

    // host label under the host box, left of where the cables start
    if big {
        let title = runs(&[
            (&st.host_title(), &font(15.0, Wt::Semibold), &color(th.text)),
            (
                &format!(" · {}", t("Host")),
                &font(15.0, Wt::Semibold),
                &color(th.text2),
            ),
        ]);
        let l = cx.label("", &font(15.0, Wt::Semibold), th.text);
        l.setAttributedStringValue(&title);
        let ly = y0 + host.max_y() + 10.0;
        put(parent, &l, x0 + 24.0, ly, 290.0, 20.0);
        stats(
            cx,
            parent,
            x0 + 24.0,
            ly + 32.0,
            s.host.as_ref(),
            18.0,
            false,
        );
    } else {
        let ly = y0 + host.max_y() + 6.0;
        let l = cx.label(&st.host_title(), &font(13.0, Wt::Medium), th.text);
        put(parent, &l, x0 + 16.0, ly, 84.0, 17.0);
        let h = cx.label(&t("Host"), &font(12.0, Wt::Regular), th.text2);
        put(parent, &h, x0 + 16.0, ly + 18.0, 84.0, 16.0);
    }

    for (i, w) in s.workers.iter().enumerate() {
        let r = tp.worker(i);
        let rx = x0 + tp.row_x();
        let rw = width - if big { 24.0 } else { 12.0 } - tp.row_x();
        let ry = y0 + r.mid_y() - tp.row_h / 2.0;
        worker_row(
            cx,
            parent,
            rx,
            ry,
            rw,
            tp.row_h,
            w,
            s,
            big,
            focus == Some(i),
        );
    }
    tp.h
}

/// A topology drawing with the `topology_key` it showed.
type Drawn = Option<(String, Retained<Canvas>)>;

thread_local! {
    /// last topology drawing of S2 and of the Overview
    static LAST_TOPO: RefCell<[Drawn; 2]> = const { RefCell::new([None, None]) };
}

/// Swift `.id(key).transition(.opacity)` + `.animation(.easeInOut(duration: 0.2), value: key)`: a
/// line that changes state or path fades from the old drawing to the new one. Numbers alone redraw
/// in place; Reduce motion swaps at once.
fn crossfade_topology(parent: &NSView, cv: &Retained<Canvas>, big: bool, key: String) {
    let old = LAST_TOPO.with_borrow_mut(|l| l[big as usize].replace((key.clone(), cv.clone())));
    let Some((k, old)) = old else { return };
    if k == key || reduce_motion() {
        return;
    }
    old.setFrameOrigin(cv.frame().origin);
    crate::ui::fade_view(parent, Retained::into_super(old));
}

#[allow(clippy::too_many_arguments)]
fn worker_row(
    cx: &mut Cx,
    parent: &NSView,
    rx: f64,
    ry: f64,
    rw: f64,
    row_h: f64,
    w: &Worker,
    s: &Status,
    big: bool,
    focused: bool,
) {
    let (th, st) = (cx.th, cx.st);
    let up = w.up() == Up::Up;
    let busy = cx.busy(&Store::pending_key(&[
        "switch",
        &w.name,
        if w.wanted() { "off" } else { "on" },
    ]));
    let compact = !big && compact_jobs(w);
    let sub = if compact {
        jobs_line(w, s)
    } else if w.locked() && !big {
        t("Waiting for password")
    } else {
        sub_line(st, w, s)
    };
    let jl = jobs_line(w, s);
    let (sw_w, sw_h) = if big { (38.0, 22.0) } else { (26.0, 15.0) };
    let stats_w = 288.0;
    let text_w = if big {
        (rw - stats_w - sw_w - 28.0).clamp(150.0, 230.0)
    } else {
        rw - sw_w - 8.0
    };
    // the sub line: one line, or for a job count that does not fit, two lines broken at the last " · "
    let sub_font = if w.locked() {
        font(12.0, Wt::Medium)
    } else {
        digits(12.0)
    };
    let sub_c = if w.locked() {
        th.warn
    } else if w.up() == Up::Down {
        th.fail
    } else if compact && w.full() {
        th.text
    } else {
        th.text2
    };
    let lock_dx = if w.locked() { 14.0 } else { 0.0 };
    let sub_l = cx.label(&sub, &sub_font, sub_c);
    let two = compact && cx.text_w(&sub_l) > text_w - lock_dx;
    let sub_l = if two {
        cx.wrap(&wrap_at_last_dot(&sub), &sub_font, sub_c, text_w - lock_dx)
            .0
    } else {
        sub_l
    };
    let (name_h, sub_h) = (if big { 19.0 } else { 18.0 }, if two { 32.0 } else { 16.0 });
    let gap = if big { 3.0 } else { 2.0 };
    let text_h = name_h + gap + sub_h + if big { gap + 16.0 } else { 0.0 };
    let mut ty = ry + (row_h - text_h) / 2.0;
    let name = cx.label(
        w.title(),
        &font(
            if big { 15.0 } else { 14.0 },
            if big { Wt::Semibold } else { Wt::Medium },
        ),
        if up { th.text } else { th.text2 },
    );
    put(parent, &name, rx, ty, text_w, name_h);
    ty += name_h + gap;
    if w.locked() {
        cx.symbol(
            parent,
            "lock",
            if big { 11.0 } else { 10.0 },
            th.warn,
            rx - 2.0,
            ty,
        );
    }
    put(parent, &sub_l, rx + lock_dx, ty, text_w - lock_dx, sub_h);
    ty += sub_h + gap;
    if big {
        let l = cx.label(
            &jl,
            &font(12.0, if w.full() { Wt::Medium } else { Wt::Regular }),
            if w.full() { th.text } else { th.text2 },
        );
        put(parent, &l, rx, ty, text_w, 16.0);
        let free = rw - text_w - stats_w - sw_w;
        let m = up.then_some(Metrics {
            kind: None,
            ssd: None,
            ports: None,
            cpu_pct: w.cpu_pct,
            mem_free_bytes: w.mem_free_bytes,
            disk_free_bytes: w.disk_free_bytes,
        });
        stats(
            cx,
            parent,
            rx + text_w + free / 2.0,
            ry + (row_h - 40.0) / 2.0,
            m.as_ref(),
            18.0,
            true,
        );
    }
    // the row is one switch for VoiceOver: name + state first (T6), path and numbers as help
    let label = if w.wanted() {
        tf("%@, worker active", &[&w.title()])
    } else {
        tf("%@, worker released", &[&w.title()])
    };
    let help = [sub_line(st, w, s), if big { jl } else { String::new() }]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let (sx, sy) = (rx + rw - sw_w, ry + (row_h - sw_h) / 2.0);
    if busy {
        cx.spinner(parent, sx + sw_w / 2.0 - 8.0, sy + sw_h / 2.0 - 8.0);
    } else {
        let a = Act::Toggle(w.name.clone(), !w.wanted());
        cx.switch(parent, sx, sy, w.wanted(), big, &label, &help, a);
    }
    if focused {
        cx.ring(parent, rx - 6.0, ry + 1.0, rw + 12.0, row_h - 2.0, 6.0);
    }
}

/// `workerSub`: a connected worker without a path this poll shows the last one seen (Store.lastLink).
fn sub_line(st: &Store, w: &Worker, s: &Status) -> String {
    let sub = worker_sub(w, s);
    match (w.up(), w.link(), st.last_link.get(&w.name)) {
        (Up::Up, None, Some(l)) => sub.strip_prefix("LAN").map_or(sub.clone(), |rest| {
            format!("{}{rest}", sidekick_app::model::link_name(*l))
        }),
        _ => sub,
    }
}

/// CPU / RAM free / disk free as raw numbers, "–" when the node is not reachable (review v3 S3-a).
/// `fixed`: worker rows keep columns aligned; the host's fit their text so no cable crosses them.
pub fn stats(
    cx: &Cx,
    parent: &NSView,
    x: f64,
    y: f64,
    m: Option<&Metrics>,
    size: f64,
    fixed: bool,
) {
    let th = cx.th;
    let cpu = m
        .and_then(|m| m.cpu_pct)
        .map(|c| (format!("{c:.0}"), "%".to_string()));
    let cols = [
        (cpu, "CPU".to_string(), 64.0),
        (
            bytes_parts(m.and_then(|m| m.mem_free_bytes)),
            t("RAM free"),
            96.0,
        ),
        (
            bytes_parts(m.and_then(|m| m.disk_free_bytes)),
            t("Disk free"),
            96.0,
        ),
    ];
    let mut cx0 = x;
    for (vu, name, w) in cols {
        let num = vu.as_ref().map_or("–".to_string(), |v| v.0.clone());
        let unit = vu.as_ref().map_or(String::new(), |v| {
            if v.1 == "%" {
                "%".into()
            } else {
                format!(" {}", v.1)
            }
        });
        let s = runs(&[
            (
                &num,
                &digits_w(size, Wt::Semibold),
                &color(if vu.is_none() { th.text2 } else { th.text }),
            ),
            (&unit, &font(13.0, Wt::Medium), &color(th.text2)),
        ]);
        let l = cx.label("", &font(size, Wt::Semibold), th.text);
        l.setAttributedStringValue(&s);
        let n = cx.label(&name, &font(12.0, Wt::Regular), th.text2);
        let w = if fixed {
            w
        } else {
            cx.text_w(&l).max(cx.text_w(&n))
        };
        put(parent, &l, cx0, y, w, size + 5.0);
        put(parent, &n, cx0, y + size + 7.0, w, 16.0);
        cx0 += w + 16.0;
    }
}

/// "Release <worker>?" with Cancel / Release; `focus` = the panel's keyboard focus (S2 only).
pub fn release_confirm(
    cx: &mut Cx,
    parent: &NSView,
    x: f64,
    y: f64,
    w: f64,
    wk: &Worker,
    focus: Option<Option<Entry>>,
) -> f64 {
    let th = cx.th;
    let bg = cx.boxed(th.canvas, 8.0);
    parent.addSubview(&bg);
    let inner = w - 24.0;
    let mut cy = y + 12.0;
    let title = cx.label(
        &tf("Release %@?", &[&wk.title()]),
        &font(14.0, Wt::Semibold),
        th.text,
    );
    put(parent, &title, x + 12.0, cy, inner, 18.0);
    cy += 18.0 + 8.0;
    let body = tf(
        "Jobs already running on %@ keep running until they finish. New jobs go to the host or another worker.",
        &[&wk.title()],
    );
    let (l, h) = cx.wrap(&body, &font(13.0, Wt::Regular), th.text, inner);
    put(parent, &l, x + 12.0, cy, inner, h);
    cy += h + 8.0;
    let rel = cx.button(&t("Release"), Act::Release(wk.name.clone()), true);
    let cancel = cx.button(&t("Cancel"), Act::Cancel, false);
    let (rw, cw) = (cx.button_w(&rel), cx.button_w(&cancel));
    let rx = x + w - 12.0 - rw;
    let cxx = rx - 12.0 - cw;
    put(parent, &cancel, cxx, cy, cw, 24.0);
    put(parent, &rel, rx, cy, rw, 24.0);
    if let Some(f) = focus {
        if f == Some(Entry::Cancel) {
            cx.ring(parent, cxx - 3.0, cy - 3.0, cw + 6.0, 30.0, 7.0);
        }
        if f == Some(Entry::Release) {
            cx.ring(parent, rx - 3.0, cy - 3.0, rw + 6.0, 30.0, 7.0);
        }
    }
    cy += 24.0 + 12.0;
    crate::ui::frame(&bg, x, y, w, cy - y);
    cy - y
}

/// When the Store first saw a worker's shared SSD lost (`ssdSince`).
fn ssd_when(st: &Store, w: &Worker) -> i64 {
    if st.demo.is_some() {
        return Demo::ssd_lost();
    }
    st.notify_state
        .first_seen
        .get(&format!("ssd-{}", w.name))
        .copied()
        .unwrap_or_else(|| st.now())
}

/// Shared SSD and model proxy rows: S2 compact, S3 full width. Returns the height.
pub fn services(
    cx: &mut Cx,
    parent: &NSView,
    x: f64,
    y: f64,
    w: f64,
    s: &Status,
    compact: bool,
) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let (row_h, pad) = if compact { (30.0, 16.0) } else { (40.0, 20.0) };
    let up_vpn = |w: &&Worker, vpn: bool| {
        w.up() == Up::Up && w.ssd == Some(false) && (w.path.as_deref() == Some("vpn")) == vpn
    };
    let lost = s.workers.iter().find(|w| up_vpn(w, false));
    let unmounted = s.workers.iter().find(|w| up_vpn(w, true));
    let many = s.workers.len() > 1;
    let (fs, fm) = (font(13.0, Wt::Regular), font(13.0, Wt::Medium));
    let free = fmt_bytes(s.data_free_bytes).unwrap_or_else(|| "–".into());
    let value: objc2::rc::Retained<objc2_foundation::NSMutableAttributedString> = if s.is_worker() {
        // worker status has no free space of the share (BSD §6.7)
        if s.host.as_ref().and_then(|h| h.ssd) == Some(false) {
            runs(&[(&t("Disconnected"), &fm, &color(th.fail))])
        } else {
            runs(&[(&t("Mounted"), &fs, &color(th.text2))])
        }
    } else if let Some(w) = lost {
        let when = hm(ssd_when(st, w));
        let txt = if many {
            tf("Disconnected on %@ %@", &[&w.title(), &when])
        } else {
            tf("Disconnected %@", &[&when])
        };
        runs(&[(&txt, &fm, &color(th.fail))])
    } else if let Some(w) = unmounted {
        let txt = if many {
            tf("Not mounted on %@ (vpn path)", &[&w.title()])
        } else {
            t("Not mounted (vpn path)")
        };
        runs(&[(&txt, &fs, &color(th.text2))])
    } else if compact {
        runs(&[(&tf("Mounted · %@ free", &[&free]), &fs, &color(th.text2))])
    } else {
        runs(&[
            (&t("Mounted at "), &fs, &color(th.text2)),
            (
                s.data_root.as_deref().unwrap_or(""),
                &mono(13.0),
                &color(th.text2),
            ),
            (&tf(" · %@ free", &[&free]), &fs, &color(th.text2)),
        ])
    };
    let mut cy = y;
    let row = |cx: &mut Cx, cy: f64, name: &str, v: &objc2_foundation::NSAttributedString| {
        let n = cx.label(name, &font(14.0, Wt::Regular), th.text);
        let l = cx.label("", &fs, th.text2);
        l.setAttributedStringValue(v);
        if compact {
            let nw = cx.text_w(&n);
            put(parent, &n, x + pad, cy + (row_h - 18.0) / 2.0, nw, 18.0);
            // App.swift `row`: Spacer, then the value, so it ends at the right edge (an attributed
            // value ignores the field's alignment, so it is placed by its width)
            let lx = (x + w - pad - cx.text_w(&l)).max(x + pad + nw + 12.0);
            put(
                parent,
                &l,
                lx,
                cy + (row_h - 17.0) / 2.0,
                x + w - pad - lx,
                17.0,
            );
        } else {
            put(parent, &n, x + pad, cy + (row_h - 18.0) / 2.0, 160.0, 18.0);
            let lx = x + pad + 172.0;
            put(
                parent,
                &l,
                lx,
                cy + (row_h - 17.0) / 2.0,
                x + w - pad - lx,
                17.0,
            );
        }
    };
    row(cx, cy, &t("Shared SSD"), &value);
    cy += row_h;
    let port = s
        .host
        .as_ref()
        .and_then(|h| h.ports.as_ref()?.keys().next().cloned())
        .or_else(|| {
            s.workers
                .iter()
                .find_map(|w| w.ports.as_ref()?.keys().next().cloned())
        });
    if let Some(p) = port.filter(|_| !s.is_worker()) {
        let ok: Vec<&Worker> = s
            .workers
            .iter()
            .filter(|w| {
                w.up() == Up::Up
                    && w.ports
                        .as_ref()
                        .is_none_or(|p| p.values().all(|v| *v == Some(true)))
            })
            .collect();
        let to = if ok.is_empty() {
            st.host_title()
        } else if compact && ok.len() > 1 {
            tf("%lld workers", &[&ok.len()])
        } else {
            and_list(&ok.iter().map(|w| w.title()).collect::<Vec<_>>())
        };
        let txt = if compact {
            format!("{p} → {to}")
        } else {
            format!("127.0.0.1:{p} → {to}")
        };
        if !compact {
            cx.hair(parent, x + 12.0, cy, w - 24.0);
        }
        let v = attributed(
            &txt,
            &mono(if compact { 12.0 } else { 13.0 }),
            &color(th.text2),
        );
        row(cx, cy, &t("Model proxy"), &v);
        cy += row_h;
    }
    cy - y
}

/// MenuJobs: what runs now, two jobs at most while a queue waits (S2 v1.3). Returns the height.
fn menu_jobs(cx: &mut Cx, parent: &NSView, y0: f64, width: f64, s: &Status) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let on_host = !s.is_worker() && s.all_off() && !s.jobs.is_empty();
    let idle = s.jobs.is_empty() && s.queue.is_empty();
    let mut head = if idle {
        t("No jobs running")
    } else if on_host {
        tf("%lld running on host", &[&s.jobs.len()])
    } else {
        tf("%lld running", &[&s.jobs.len()])
    };
    if !s.queue.is_empty() {
        head += &format!(" · {}", tf("%lld in queue", &[&s.queue.len()]));
    }
    let hc = if on_host {
        th.warn
    } else if idle {
        th.text2
    } else {
        th.text
    };
    let mut y = y0 + 10.0;
    let l = cx.label(&head, &font(12.0, Wt::Semibold), hc);
    put(parent, &l, 16.0, y, width - 32.0, 16.0);
    y += 16.0 + 2.0;
    if s.is_worker() && s.jobs.is_empty() {
        let l = cx.label(
            &t("Jobs sent from the host show up here."),
            &font(12.0, Wt::Regular),
            th.text2,
        );
        put(parent, &l, 16.0, y, width - 32.0, 16.0);
        y += 16.0 + 4.0;
    }
    let shown = if s.queue.is_empty() {
        s.jobs.len()
    } else {
        s.jobs.len().min(2)
    };
    let ts = parse_ts(&s.ts);
    let now = st.now();
    for j in &s.jobs[..shown] {
        // R20: a label leads, the command goes under it; a worker shows no machine
        let pre = if !s.is_worker() && (s.workers.len() > 1 || j.machine.as_deref() == Some("host"))
        {
            format!("{} · ", st.title(j.machine.as_deref()))
        } else {
            String::new()
        };
        y += 5.0;
        let dur = j
            .start(ts)
            .map(|a| fmt_dur((now - a).max(0)))
            .unwrap_or_default();
        let d = cx.label(&dur, &digits(12.0), th.text);
        d.setAlignment(NSTextAlignment::Right);
        put(parent, &d, width - 16.0 - 110.0, y + 1.0, 110.0, 16.0);
        let (first, f) = match &j.label {
            Some(l) => (l.as_str(), font(13.0, Wt::Medium)),
            None => (j.cmd.as_str(), mono(13.0)),
        };
        let l = cx.label(first, &f, th.text);
        put(parent, &l, 16.0, y, width - 32.0 - 118.0, 17.0);
        y += 17.0 + 2.0;
        let dir = short_dir(j.dir.as_deref().unwrap_or(""), s.data_root.as_deref());
        if j.label.is_some() {
            let l = cx.label(&format!("{pre}{}", j.cmd), &mono(12.0), th.text2);
            put(parent, &l, 16.0, y, width - 32.0, 16.0);
            y += 16.0;
        } else if !dir.is_empty() {
            let l = cx.label(&format!("{pre}{dir}"), &font(12.0, Wt::Regular), th.text2);
            l.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
            put(parent, &l, 16.0, y, width - 32.0, 16.0);
            y += 16.0;
        }
        y += 5.0;
    }
    if !s.queue.is_empty() {
        let more = s.jobs.len() - shown;
        let q = if more > 0 {
            tf("+ %lld more running · queue in Overview", &[&more])
        } else {
            t("Queue in Overview")
        };
        y += 6.0;
        let l = cx.label(&q, &font(12.0, Wt::Regular), th.text2);
        put(parent, &l, 16.0, y, width - 32.0, 16.0);
        y += 16.0 + 6.0;
    }
    y + 6.0 - y0
}

/// A menu item: title left, shortcut (or "1.4.6 available") right; highlighted while focused.
/// Refresh while one runs: disabled, spinner in place of ⌘R (Return/⌘R still hit the pending gate).
#[allow(clippy::too_many_arguments)]
fn menu_row(
    cx: &mut Cx,
    parent: &NSView,
    y: f64,
    width: f64,
    title: &str,
    key: &str,
    a: Act,
    focused: bool,
    ax: Option<&str>,
) {
    let th = cx.th;
    let busy = matches!(a, Act::Refresh) && cx.busy(REFRESH);
    // MenuRow (App.swift): the accent highlight on hover and on keyboard focus; a running Refresh
    // is disabled, so it does not light up
    let hl = (!busy).then(|| {
        let style = HoverStyle {
            radius: 5.0,
            off: None,
            on: th.accent,
            border: None,
        };
        let h = Hover::new(cx.mtm, style, focused);
        put(parent, &h, 6.0, y, width - 12.0, 26.0);
        h
    });
    let b = cx.button(title, a, false);
    b.setBordered(false);
    b.setAlignment(NSTextAlignment::Left);
    key_equivalent(&b, key);
    b.setAccessibilityLabel(Some(&ns(ax.unwrap_or(title))));
    b.setEnabled(!busy);
    put(parent, &b, 16.0, y, width - 32.0, 26.0);
    let Some(hl) = hl else {
        b.setAttributedTitle(&attributed(
            title,
            &font(14.0, Wt::Regular),
            &color(th.text2),
        ));
        cx.spinner(parent, width - 16.0 - 16.0, y + 5.0);
        return;
    };
    let k = cx.label(key, &font(13.0, Wt::Regular), th.text2);
    k.setAlignment(NSTextAlignment::Right);
    k.setAccessibilityElement(false);
    put(parent, &k, width - 16.0 - 140.0, y + 4.0, 140.0, 18.0);
    let (title, on_accent, text, text2) = (title.to_string(), th.on_accent, th.text, th.text2);
    hl.follow(move |lit| {
        b.setAttributedTitle(&attributed(
            &title,
            &font(14.0, Wt::Regular),
            &color(if lit { on_accent } else { text }),
        ));
        k.setTextColor(Some(&color(if lit { on_accent } else { text2 })));
    });
}
