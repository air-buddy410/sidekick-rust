//! Main window (`MainWindow` in Window.swift): sidebar pages, S3 Overview, S4 History, the D4a
//! pages (pages.rs), the D4b pages S5 Tools, S6 Settings and S7 Setup (screens.rs) and the S20
//! sheet (update.rs).
use crate::canvas::{Chip, Flip, Root, accent_fill};
use crate::panel::{fix_button, release_confirm, services, topology};
use crate::ui::{
    Act, Cx, Surface, UI, Ui, WINDOW_BASE, Wt, animate, color, digits, font, frame, fresh,
    key_equivalent, mark_failures_seen, mono, mtm, ns, perform, put, reduce_motion, runs,
    symbol_tinted,
};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAnimatablePropertyContainer, NSBackingStoreType, NSBox, NSControlSize,
    NSEvent, NSLineBreakMode, NSProgressIndicator, NSProgressIndicatorStyle, NSResponder, NSScreen,
    NSScrollView, NSTextAlignment, NSTextField, NSTitlebarSeparatorStyle, NSToolbar, NSView,
    NSWindow, NSWindowStyleMask, NSWindowTitleVisibility, NSWindowToolbarStyle,
};
use objc2_foundation::{NSDate, NSDateFormatter, NSLocale, NSObject, NSPoint, NSRect, NSSize};
use sidekick_app::demo::Demo;
use sidekick_app::model::{
    JobRecord, Outcome, Queued, RunningJob, Status, fmt_dur, fmt_wait, fmt_waited, hm, parse_ts,
    short_dir,
};
use sidekick_app::store::Store;
use sidekick_app::strings::{lang, t, tf};
use sidekick_app::view::{
    Filter, Page, REFRESH, matches, shown_job, visible_selection, window_height,
};
use std::cell::Cell;
use std::collections::BTreeSet;

define_class!(
    /// The main window: arrow keys move the S4 selection, Return/Escape answer the release confirm.
    // SAFETY: NSWindow can be subclassed; the overrides keep NSResponder's signatures.
    #[unsafe(super(NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickMainWindow"]
    pub struct MainWin;

    impl MainWin {
        // SAFETY: same signature as NSResponder's keyDown: (event, no result).
        #[unsafe(method(keyDown:))]
        fn key_down(&self, e: &NSEvent) {
            if !key(e.keyCode()) {
                // SAFETY: NSWindow's own keyDown:, same argument.
                let _: () = unsafe { msg_send![super(self), keyDown: e] };
            }
        }

        // SAFETY: same signature as NSResponder's cancelOperation: (sender, no result).
        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _sender: Option<&AnyObject>) {
            escape();
        }
    }
);

/// Height of the unified toolbar band the traffic lights sit in (1.4.5: 52 pt); pages start under it.
pub const BAR: f64 = 52.0;
/// Sidebar width (Window.swift `navigationSplitViewColumnWidth(200)`).
const SIDE: f64 = 200.0;

pub struct Win {
    pub win: Retained<MainWin>,
    root: Retained<Root>,
    /// canvas under everything, the toolbar band included
    bg: Retained<Flip>,
    side: Retained<Flip>,
    /// round toolbar buttons (U132/U134): sidebar toggle, Refresh with its spinner
    toggle: Retained<Chip>,
    refresh: Retained<Chip>,
    spin: Retained<NSProgressIndicator>,
    /// "Checked hh:mm" capsule, top centre (Window.swift overlay), faded in and out
    toast: Retained<Flip>,
    toast_bg: Retained<NSBox>,
    toast_text: Retained<NSTextField>,
    toast_on: Cell<bool>,
    side_open: Cell<bool>,
    /// the next layout slides the sidebar (a toggle, not a poll)
    slide: Cell<bool>,
    /// `board_key` of the Board as last drawn; None after another page
    board_key: std::cell::RefCell<Option<String>>,
    scroll: Retained<NSScrollView>,
    doc: Retained<Flip>,
    /// S6/S7 button bar under the scrolling form (Save, Continue)
    foot: Retained<Flip>,
    /// size of the last layout: a resize to another size lays out again
    size: Cell<(f64, f64)>,
    /// S20 sheet window and its content
    pub sheet: Retained<NSWindow>,
    sheet_doc: Retained<Flip>,
}

fn create(st: &Store) -> Win {
    let mtm = mtm();
    let screen = NSScreen::mainScreen(mtm).map_or(900.0, |s| s.visibleFrame().size.height);
    let worker = st.status.as_ref().is_some_and(Status::is_worker);
    let h = window_height(st.workers().len(), st.job_count(), worker, screen);
    let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1220.0, h));
    // 1.4.5 chrome: the sidebar runs under a transparent, title-less toolbar band
    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable
        | NSWindowStyleMask::FullSizeContentView;
    // SAFETY: NSWindow's designated initializer with valid arguments.
    let win: Retained<MainWin> = unsafe {
        msg_send![MainWin::alloc(mtm), initWithContentRect: rect, styleMask: style,
            backing: NSBackingStoreType::Buffered, defer: false]
    };
    // SAFETY: the window is owned by UI; a close only orders it out.
    unsafe { win.setReleasedWhenClosed(false) };
    // an empty unified toolbar gives the 52 pt band and puts the traffic lights in it; the page
    // heading is in the content, so the title is hidden but kept for Mission Control and VoiceOver
    let bar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), &ns("main"));
    win.setToolbar(Some(&bar));
    win.setToolbarStyle(NSWindowToolbarStyle::Unified);
    win.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    win.setTitlebarAppearsTransparent(true);
    win.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
    // topology rows need about 480 pt next to the host column (Window.swift minWidth 1180)
    win.setContentMinSize(NSSize::new(1180.0, 560.0));
    let root = Root::new(mtm);
    let bg = Flip::new(mtm);
    let side = Flip::new(mtm);
    side.setWantsLayer(true);
    let toggle = Chip::new(mtm);
    let refresh = Chip::new(mtm);
    let spin = NSProgressIndicator::new(mtm);
    spin.setStyle(NSProgressIndicatorStyle::Spinning);
    spin.setControlSize(NSControlSize::Small);
    spin.setDisplayedWhenStopped(false);
    let toast = Flip::new(mtm);
    toast.setWantsLayer(true);
    toast.setAlphaValue(0.0);
    let toast_bg = NSBox::new(mtm);
    toast_bg.setBoxType(objc2_app_kit::NSBoxType::Custom);
    toast_bg.setTitlePosition(objc2_app_kit::NSTitlePosition::NoTitle);
    toast_bg.setBorderWidth(1.0);
    let toast_text = NSTextField::labelWithString(&ns(""), mtm);
    toast_text.setFont(Some(&font(12.0, Wt::Medium)));
    // VoiceOver: the capsule repeats what the button already did
    for v in [&*toast_bg as &NSView, &toast_text] {
        v.setAccessibilityElement(false);
        toast.addSubview(v);
    }
    let scroll = NSScrollView::new(mtm);
    scroll.setHasVerticalScroller(true);
    // the frame already starts under the toolbar band; no inset for it
    scroll.setAutomaticallyAdjustsContentInsets(false);
    scroll.setAutohidesScrollers(true);
    scroll.setDrawsBackground(true);
    let doc = Flip::new(mtm);
    scroll.setDocumentView(Some(&doc));
    let foot = Flip::new(mtm);
    for v in [
        &*bg as &NSView,
        &scroll,
        &foot,
        &side,
        &toggle,
        &refresh,
        &spin,
        &toast,
    ] {
        root.addSubview(v);
    }
    win.setContentView(Some(&root));
    // Tab walks the form fields of S6/S7, which are rebuilt with every render
    win.setAutorecalculatesKeyViewLoop(true);
    win.center();
    let srect = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(crate::update::WIDTH, 200.0),
    );
    // SAFETY: NSWindow's designated initializer with valid arguments.
    let sheet: Retained<NSWindow> = unsafe {
        msg_send![NSWindow::alloc(mtm), initWithContentRect: srect, styleMask: NSWindowStyleMask::Titled,
            backing: NSBackingStoreType::Buffered, defer: false]
    };
    // SAFETY: the sheet is owned by Win and only ever ended, never closed.
    unsafe { sheet.setReleasedWhenClosed(false) };
    let sheet_doc = Flip::new(mtm);
    sheet.setContentView(Some(&sheet_doc));
    Win {
        win,
        root,
        bg,
        side,
        toggle,
        refresh,
        spin,
        toast,
        toast_bg,
        toast_text,
        toast_on: Cell::new(false),
        side_open: Cell::new(true),
        slide: Cell::new(false),
        board_key: Default::default(),
        scroll,
        doc,
        foot,
        size: Cell::new((0.0, 0.0)),
        sheet,
        sheet_doc,
    }
}

/// Opens (or brings forward) the main window, on `page` when given.
pub fn open(page: Option<Page>) {
    let Some((win, history)) = UI.with_borrow_mut(|u| {
        let u = u.as_mut()?;
        u.panel.orderOut(None);
        if let Some(p) = page {
            u.page = p;
        }
        if u.win.is_none() {
            u.win = Some(create(&u.store));
        }
        Some((u.win.as_ref()?.win.clone(), u.page))
    }) else {
        return;
    };
    if history == Page::History {
        mark_failures_seen();
    }
    crate::ui::load_page(history);
    render(true);
    if win.isMiniaturized() {
        win.deminiaturize(None);
    }
    win.makeKeyAndOrderFront(None);
    objc2_app_kit::NSApplication::sharedApplication(mtm()).activate();
}

pub fn render_if_visible() {
    render(false);
}

/// The sidebar toggle in the toolbar: the sidebar slides away (pages take the width) or back.
pub fn toggle_sidebar() {
    UI.with_borrow(|u| {
        if let Some(w) = u.as_ref().and_then(|u| u.win.as_ref()) {
            w.side_open.set(!w.side_open.get());
            w.slide.set(true);
        }
    });
    render_if_visible();
}

fn render(force: bool) {
    UI.with_borrow_mut(|u| {
        if let Some(u) = u
            && u.win.as_ref().is_some_and(|w| force || w.win.isVisible())
        {
            layout(u);
        }
    });
}

/// The content view changed size: lay out again, once the resize settles in this run loop turn.
pub fn resized() {
    dispatch2::DispatchQueue::main().exec_async(|| {
        let changed = UI.with_borrow(|u| {
            u.as_ref().and_then(|u| u.win.as_ref()).is_some_and(|w| {
                let b = w.root.bounds().size;
                w.size.get() != (b.width, b.height)
            })
        });
        if changed {
            render_if_visible();
        }
    });
}

pub fn set_filter(f: Filter) {
    UI.with_borrow_mut(|u| {
        if let Some(u) = u.as_mut() {
            u.filter = f;
            let sel = visible_selection(&u.store.history, f, u.sel.as_deref());
            u.sel = sel;
        }
    });
    render_if_visible();
}

/// Arrows move the S4 selection; Return releases while the S3 confirm is open.
fn key(code: u16) -> bool {
    match code {
        125 | 126 => {
            let moved = UI.with_borrow_mut(|u| {
                let u = u.as_mut()?;
                if u.page != Page::History {
                    return None;
                }
                let ids: Vec<&String> = u
                    .store
                    .history
                    .iter()
                    .filter(|r| matches(r, u.filter))
                    .map(|r| &r.id)
                    .collect();
                let n = ids.len();
                if n == 0 {
                    u.sel = None;
                    return Some(());
                }
                let j = match ids.iter().position(|id| Some(*id) == u.sel.as_ref()) {
                    None => 0,
                    Some(i) if code == 125 => (i + 1).min(n - 1),
                    Some(i) => i.saturating_sub(1),
                };
                u.sel = Some(ids[j].clone());
                Some(())
            });
            if moved.is_some() {
                render_if_visible();
            }
            moved.is_some()
        }
        36 | 76 => {
            let name = UI.with_borrow(|u| u.as_ref()?.w_releasing.clone());
            if let Some(n) = &name {
                perform(Surface::Window, Act::Release(n.clone()));
            }
            name.is_some()
        }
        _ => false,
    }
}

fn escape() {
    let (releasing, setup) = UI
        .with_borrow(|u| {
            u.as_ref()
                .map(|u| (u.w_releasing.is_some(), u.page == Page::Setup))
        })
        .unwrap_or_default();
    if releasing {
        perform(Surface::Window, Act::Cancel);
    } else if setup {
        crate::screens::perform(crate::screens::Op::Cancel);
    }
}

fn layout(u: &mut Ui) {
    crate::screens::harvest(u);
    let acts = {
        let u: &Ui = u;
        let Some(wn) = &u.win else { return };
        let mut cx = Cx::new(u, WINDOW_BASE);
        let b = wn.root.bounds().size;
        let (w, h) = (b.width, b.height);
        wn.size.set((w, h));
        frame(&wn.bg, 0.0, 0.0, w, h);
        let bg = fresh(&wn.bg, w, h);
        put(&bg, &cx.boxed(cx.th.canvas, 0.0), 0.0, 0.0, w, h);
        sidebar(&mut cx, &fresh(&wn.side, SIDE, h), h, u.page);
        let open = wn.side_open.get();
        let sw = if open { SIDE } else { 0.0 };
        let dw = w - sw;
        // S6/S7 keep their buttons in a bar under the form (Settings footer, Setup button row)
        let foot_h = if crate::screens::has_footer(u) {
            53.0
        } else {
            0.0
        };
        let body_h = h - BAR - foot_h;
        chrome(
            &mut cx,
            wn,
            w,
            h,
            (dw, body_h, foot_h),
            u.refresh_note.as_deref(),
        );
        wn.scroll.setBackgroundColor(&color(cx.th.canvas));
        let foot = fresh(&wn.foot, dw, foot_h);
        if foot_h > 0.0 {
            crate::screens::footer(&mut cx, &foot, dw, u);
        }
        // the field being typed in stays on the page, so its editor (cursor, IME) survives
        let fields = u.fields.borrow().clone();
        let editing = fields
            .values()
            .map(|(f, _)| f)
            .find(|f| f.currentEditor().is_some())
            .cloned();
        // Board.swift/Machines.swift animate card order and machine cells over 200 ms; here the
        // visible board crossfades from the old picture when either changes (DECISIONS.md)
        let bkey = (u.page == Page::Board)
            .then(|| u.store.board.as_ref().map(sidekick_app::view::board_key))
            .flatten();
        let last = wn.board_key.replace(bkey.clone());
        let old = match (&last, &bkey) {
            (Some(a), Some(b)) if a != b => crate::ui::capture(&wn.doc),
            _ => None,
        };
        let last_page = wn.doc.subviews().firstObject();
        let doc: Retained<NSView> = match (&last_page, editing.as_deref()) {
            // shortcut: a field loses its editor when it changes superview, so renders while one is
            // typed in refill the same container and pile up (see `fresh`); the first render after
            // the editor ends frees it. Redraw only what changed if typing sessions get long.
            (Some(p), Some(e)) => {
                let e: &NSView = e;
                for s in p.subviews().iter() {
                    if !crate::ui::is_fading(&s) && !std::ptr::eq(e, &*s) {
                        s.removeFromSuperview();
                    }
                }
                p.clone()
            }
            _ => Retained::into_super(fresh(&wn.doc, dw, body_h)),
        };
        let ch = match u.page {
            Page::Overview => overview(&mut cx, &doc, dw, u.w_releasing.as_deref()),
            Page::History => history(&mut cx, &doc, dw, u.filter, u.sel.as_deref()),
            Page::Board => crate::pages::board(
                &mut cx,
                &doc,
                dw,
                u.all_done,
                u.stale,
                u.w_releasing.as_deref(),
            ),
            Page::Quota => crate::pages::quota(&mut cx, &doc, dw),
            Page::Workers => crate::pages::workers(&mut cx, &doc, dw),
            Page::Tools => crate::screens::tools(&mut cx, &doc, dw, &u.forms.tools),
            Page::Settings => crate::screens::settings(&mut cx, &doc, dw, &u.forms),
            Page::Setup => crate::screens::setup(&mut cx, &doc, dw, &u.forms),
        };
        for v in [&*wn.doc as &NSView, &doc] {
            frame(v, 0.0, 0.0, dw, ch.max(body_h));
        }
        crate::ui::keep_fading(&doc, last_page.as_deref());
        crate::ui::fade_out(&doc, old);
        // fields this render did not place leave the page and the cache
        for (k, (f, _)) in &fields {
            if !cx.used.contains(k) {
                f.removeFromSuperview();
                u.fields.borrow_mut().remove(k);
            }
        }
        // the page heading is in the content (DBD §5); the title stays for Mission Control and VoiceOver
        wn.win.setTitle(&ns(&u.page.title()));
        // S20 over the main window (Window.swift `.sheet`)
        let attached = wn.win.attachedSheet().is_some();
        if u.update_sheet {
            let doc = fresh(&wn.sheet_doc, crate::update::WIDTH, 0.0);
            let sh = crate::update::sheet(&mut cx, &doc);
            for v in [&wn.sheet_doc, &doc] {
                frame(v, 0.0, 0.0, crate::update::WIDTH, sh);
            }
            wn.sheet
                .setContentSize(NSSize::new(crate::update::WIDTH, sh));
            if !attached {
                let none: Option<&block2::DynBlock<dyn Fn(isize)>> = None;
                let (win, sheet) = (&*wn.win, &*wn.sheet);
                // SAFETY: beginSheet:completionHandler: takes the sheet and an optional block; nil = no handler.
                let _: () = unsafe { msg_send![win, beginSheet: sheet, completionHandler: none] };
            }
        } else if attached {
            wn.win.endSheet(&wn.sheet);
        }
        cx.acts
    };
    u.win_acts = acts;
}

/// Toolbar band of 1.4.5: the round sidebar toggle at the sidebar's right edge (after the traffic
/// lights once folded) and Refresh next to it (U134: spinner and disabled while it runs, ⌘R); the
/// "Checked hh:mm" capsule; sidebar, page and footer frames. A toggle slides them (0.25 s).
fn chrome(
    cx: &mut Cx,
    wn: &Win,
    w: f64,
    h: f64,
    (dw, body_h, foot_h): (f64, f64, f64),
    note: Option<&str>,
) {
    let th = cx.th;
    let open = wn.side_open.get();
    let sw = w - dw;
    let tx = if open { 155.0 } else { 88.0 };
    let label = t(if open { "Hide Sidebar" } else { "Show Sidebar" });
    wn.toggle
        .setImage(symbol_tinted("sidebar.left", 15.0, Wt::Regular, th.text).as_deref());
    wn.toggle.setAccessibilityLabel(Some(&ns(&label)));
    wn.toggle.setToolTip(Some(&ns(&label)));
    cx.wire(&wn.toggle, Act::Sidebar);
    let busy = cx.busy(REFRESH);
    let label = t("Refresh");
    let img = if busy {
        None
    } else {
        symbol_tinted("arrow.clockwise", 15.0, Wt::Medium, th.text)
    };
    wn.refresh.setImage(img.as_deref());
    wn.refresh.setAccessibilityLabel(Some(&ns(&label)));
    wn.refresh.setToolTip(Some(&ns(&label)));
    key_equivalent(&wn.refresh, "⌘R");
    wn.refresh.setEnabled(!busy);
    cx.wire(&wn.refresh, Act::Refresh);
    if busy {
        // SAFETY: startAnimation: takes an optional sender.
        unsafe { wn.spin.startAnimation(None) };
    } else {
        // SAFETY: stopAnimation: takes an optional sender.
        unsafe { wn.spin.stopAnimation(None) };
    }
    let r = |x: f64, y: f64, w: f64, h: f64| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
    let frames: [(&NSView, NSRect); 6] = [
        (&wn.side, r(if open { 0.0 } else { -SIDE }, 0.0, SIDE, h)),
        (&wn.scroll, r(sw, BAR, dw, body_h)),
        (&wn.foot, r(sw, BAR + body_h, dw, foot_h)),
        (&wn.toggle, r(tx, 7.0, 38.0, 38.0)),
        (&wn.refresh, r(tx + 52.0, 7.0, 38.0, 38.0)),
        (&wn.spin, r(tx + 52.0 + 11.0, 7.0 + 11.0, 16.0, 16.0)),
    ];
    if wn.slide.replace(false) && !reduce_motion() {
        wn.side.setHidden(false);
        animate(
            0.25,
            "easeInEaseOut",
            || {
                for (v, f) in &frames {
                    v.animator().setFrame(*f);
                }
            },
            // a folded sidebar leaves the VoiceOver order once it is out of sight
            Some(Box::new(|| {
                UI.with_borrow(|u| {
                    if let Some(w) = u.as_ref().and_then(|u| u.win.as_ref()) {
                        w.side.setHidden(!w.side_open.get());
                    }
                })
            })),
        );
    } else {
        for (v, f) in &frames {
            v.setFrame(*f);
        }
        wn.side.setHidden(!open);
    }
    // the capsule keeps its last text while it fades out
    if let Some(n) = note {
        wn.toast_text.setStringValue(&ns(n));
        wn.toast_text.setTextColor(Some(&color(th.text)));
        wn.toast_bg.setFillColor(&color(th.raised));
        wn.toast_bg.setBorderColor(&color(th.line));
        let tw = cx.text_w(&wn.toast_text);
        let (bw, bh) = (tw + 24.0, 28.0);
        frame(&wn.toast, ((w - bw) / 2.0).round(), BAR + 10.0, bw, bh);
        frame(&wn.toast_bg, 0.0, 0.0, bw, bh);
        wn.toast_bg.setCornerRadius(bh / 2.0);
        frame(&wn.toast_text, 12.0, 6.0, tw, 16.0);
    }
    let on = note.is_some();
    if wn.toast_on.replace(on) != on {
        let a = if on { 1.0 } else { 0.0 };
        if reduce_motion() {
            wn.toast.setAlphaValue(a);
        } else {
            animate(
                0.15,
                "easeOut",
                || wn.toast.animator().setAlphaValue(a),
                None,
            );
        }
    }
}

/// Pages with their counts in text2, hidden on the selected row (review T6 A-5, D B-2). 1.4.5
/// sidebar: full height under the toolbar band, warm fill, a taupe pill with semibold text.
fn sidebar(cx: &mut Cx, side: &NSView, h: f64, page: Page) {
    let (th, st) = (cx.th, cx.st);
    put(side, &cx.boxed(th.sidebar, 0.0), 0.0, 0.0, SIDE, h);
    let worker = st.role.as_deref() == Some("worker");
    let mut y = BAR;
    for p in Page::sidebar(worker) {
        let n = match p {
            Page::History if page != Page::History => st.unseen_failures(),
            Page::Board if !worker => st.decide_count(),
            Page::Quota => st.quota_problems(),
            Page::Workers => st.worker_problems(),
            _ => 0,
        };
        let sel = p == page;
        if sel {
            put(side, &cx.boxed(th.pill, 8.0), 10.0, y, 180.0, 32.0);
        }
        let title = p.title();
        let ax = match (n, p) {
            (0, _) => title.clone(),
            (_, Page::Board) => tf("%@, %lld need your decision", &[&title, &n]),
            (_, Page::Quota | Page::Workers) => tf("%@, %lld to look at", &[&title, &n]),
            _ => tf("%@, %lld failed", &[&title, &n]),
        };
        let b = cx.button(&title, Act::Page(p), false);
        b.setBordered(false);
        b.setAlignment(NSTextAlignment::Left);
        let wt = if sel { Wt::Semibold } else { Wt::Regular };
        b.setAttributedTitle(&crate::ui::attributed(
            &title,
            &font(14.0, wt),
            &color(th.text),
        ));
        b.setAccessibilityLabel(Some(&ns(&ax)));
        put(side, &b, 16.0, y, 168.0, 32.0);
        if n > 0 && !sel {
            let c = cx.label(
                &n.to_string(),
                &crate::ui::digits_w(12.0, Wt::Medium),
                th.text2,
            );
            c.setAlignment(NSTextAlignment::Right);
            c.setAccessibilityElement(false);
            put(side, &c, 134.0, y + 8.0, 50.0, 16.0);
        }
        y += 32.0;
    }
}

/// S3 Overview: headline, things to look at, topology, services, jobs, live log.
fn overview(cx: &mut Cx, doc: &NSView, dw: f64, releasing: Option<&str>) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let (x, cw) = (24.0, dw - 48.0);
    let mut y = 24.0;
    let look = st.look_at();
    crate::pages::heading(cx, doc, x, y, &t("Overview"));
    let mut rx = x + cw;
    if let Some(p) = st.top() {
        rx -= fix_button(cx, doc, rx, y + 4.0, &p);
        let l = cx.label(&format!("{}.", p.title), &font(14.0, Wt::Medium), th.fail);
        let lw = cx.text_w(&l).min(cw - 360.0);
        put(doc, &l, rx - 12.0 - lw, y + 7.0, lw, 18.0);
    } else if !look.is_empty() {
        let n = look.len();
        let txt = if n == 1 {
            t("1 thing to look at")
        } else {
            tf("%lld things to look at", &[&n])
        };
        let l = cx.label(&txt, &font(14.0, Wt::Medium), th.warn);
        let lw = cx.text_w(&l);
        put(doc, &l, rx - lw, y + 7.0, lw, 18.0);
        cx.symbol(
            doc,
            "exclamationmark.triangle",
            13.0,
            th.warn,
            rx - lw - 22.0,
            y + 6.0,
        );
        rx -= lw + 26.0;
    } else if st.status.is_some() {
        let l = cx.label(&t("All normal."), &font(14.0, Wt::Regular), th.text);
        let lw = cx.text_w(&l);
        put(doc, &l, rx - lw, y + 7.0, lw, 18.0);
        rx -= lw;
    }
    if let (Some(e), None) = (&st.action_error, st.top()) {
        let l = cx.label(e, &font(13.0, Wt::Regular), th.fail);
        let lw = cx.text_w(&l).min(rx - x - 320.0).max(0.0);
        put(doc, &l, rx - 12.0 - lw, y + 8.0, lw, 17.0);
    }
    y += 32.0 + 16.0;

    let Some(s) = &st.status else {
        if st.checking() {
            cx.spinner(doc, x + cw / 2.0 - 50.0, y + 60.0);
            put(
                doc,
                &cx.label(&t("Checking…"), &font(13.0, Wt::Regular), th.text2),
                x + cw / 2.0 - 28.0,
                y + 59.0,
                200.0,
                17.0,
            );
        } else {
            let l = cx.label(&t("No status"), &font(17.0, Wt::Semibold), th.text);
            l.setAlignment(NSTextAlignment::Center);
            put(doc, &l, x, y + 40.0, cw, 22.0);
            let body = t(
                "Sidekick could not read `sidekick status --json`. Check that the CLI is installed and the config exists, then refresh.",
            );
            let (b, h) = cx.wrap(&body, &font(13.0, Wt::Regular), th.text2, 480.0);
            b.setAlignment(NSTextAlignment::Center);
            put(doc, &b, x + cw / 2.0 - 240.0, y + 70.0, 480.0, h);
        }
        return y + 150.0;
    };
    if !look.is_empty() {
        let bg = cx.panel_bg(doc);
        let mut cy = y + 16.0;
        let tw = cw - 32.0 - 26.0;
        for l in &look {
            cx.symbol(doc, &l.sym, 13.0, th.warn, x + 16.0, cy);
            let (a, ah) = cx.wrap(&l.title, &font(13.0, Wt::Medium), th.warn, tw);
            put(doc, &a, x + 42.0, cy, tw, ah);
            cy += ah;
            if !l.hint.is_empty() {
                let (b, bh) = cx.wrap(&l.hint, &font(12.0, Wt::Regular), th.text2, tw);
                put(doc, &b, x + 42.0, cy + 2.0, tw, bh);
                cy += 2.0 + bh;
            }
            cy += 12.0;
        }
        cy += 4.0;
        frame(&bg, x, y, cw, cy - y);
        y = cy + 16.0;
    }
    if !s.is_worker() {
        let bg = cx.panel_bg(doc);
        let h = topology(cx, doc, x, y, cw, s, true, None);
        frame(&bg, x, y, cw, h);
        y += h + 16.0;
    }
    if let Some(w) = releasing.and_then(|n| s.worker(n)) {
        // under the topology, like S2 (review v3 S2-c)
        y += release_confirm(cx, doc, x, y, cw, w, None) + 16.0;
    }
    let bg = cx.panel_bg(doc);
    let h = services(cx, doc, x, y, cw, s, false);
    frame(&bg, x, y, cw, h);
    y += h + 16.0;
    let bg = cx.panel_bg(doc);
    let h = job_table(cx, doc, x, y, cw, s);
    frame(&bg, x, y, cw, h);
    y += h + 16.0;
    // external jobs have no log (R22)
    let logged: Vec<&RunningJob> = s
        .jobs
        .iter()
        .filter(|j| j.kind.as_deref() != Some("external") && !s.is_worker())
        .collect();
    if !logged.is_empty() {
        let bg = cx.panel_bg(doc);
        let h = live_log(cx, doc, x, y, cw, &logged);
        frame(&bg, x, y, cw, h);
        y += h + 16.0;
    }
    y + 8.0
}

/// Column frames inside `w`: fixed widths, one flexible column (`None`) takes the rest.
fn columns(x: f64, w: f64, spec: &[Option<f64>]) -> Vec<(f64, f64)> {
    let gap = 8.0;
    let fixed: f64 = spec.iter().flatten().sum();
    let flex = (w - fixed - gap * (spec.len() - 1) as f64).max(80.0);
    let mut cx = x;
    spec.iter()
        .map(|s| {
            let cw = s.unwrap_or(flex);
            let r = (cx, cw);
            cx += cw + gap;
            r
        })
        .collect()
}

struct Cell2<'a> {
    text: String,
    font: Retained<objc2_app_kit::NSFont>,
    color: u32,
    right: bool,
    middle: bool,
    tip: Option<&'a str>,
}

fn c<'a>(text: impl Into<String>, font: Retained<objc2_app_kit::NSFont>, color: u32) -> Cell2<'a> {
    Cell2 {
        text: text.into(),
        font,
        color,
        right: false,
        middle: false,
        tip: None,
    }
}

fn row_cells(cx: &Cx, parent: &NSView, y: f64, h: f64, cols: &[(f64, f64)], cells: Vec<Cell2>) {
    for ((x, w), cell) in cols.iter().zip(cells) {
        if cell.text.is_empty() {
            continue;
        }
        let l = cx.label(&cell.text, &cell.font, cell.color);
        if cell.right {
            l.setAlignment(NSTextAlignment::Right);
        }
        if cell.middle {
            l.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        }
        if let Some(tip) = cell.tip {
            l.setToolTip(Some(&ns(tip)));
        }
        put(parent, &l, *x, y + (h - 17.0) / 2.0, *w, 17.0);
    }
}

/// Column titles in `text` (DBD §5 S4), then a hairline.
fn header(
    cx: &Cx,
    parent: &NSView,
    y: f64,
    h: f64,
    cols: &[(f64, f64)],
    names: &[String],
    right_from: usize,
) {
    let cells = names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut cell = c(n.clone(), font(12.0, Wt::Semibold), cx.th.text);
            cell.right = i >= right_from;
            cell
        })
        .collect();
    row_cells(cx, parent, y, h, cols, cells);
}

/// S18: what runs now, the queue under it (D-33), and how to send a job.
fn job_table(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64, s: &Status) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let limits: BTreeSet<i64> = s.workers.iter().filter_map(|w| w.max_jobs).collect();
    let per_worker = (limits.len() == 1 && !s.is_worker()).then(|| *limits.first().unwrap_or(&0));
    let head = !s.is_worker() && (!s.queue.is_empty() || per_worker.is_some());
    let mut cy = y;
    if head {
        cx.symbol(doc, "circle.dotted", 12.0, th.accent, x + 18.0, cy + 10.0);
        let a = cx.label(&t("Running"), &font(13.0, Wt::Semibold), th.text);
        let aw = cx.text_w(&a);
        put(doc, &a, x + 40.0, cy + 10.0, aw, 17.0);
        let n = match per_worker {
            Some(m) => format!("{} · {}", s.jobs.len(), tf("up to %lld per worker", &[&m])),
            None => s.jobs.len().to_string(),
        };
        put(
            doc,
            &cx.label(&n, &font(12.0, Wt::Regular), th.text2),
            x + 48.0 + aw,
            cy + 11.0,
            400.0,
            16.0,
        );
        cy += 36.0;
        cx.hair(doc, x + 12.0, cy, w - 24.0);
        cy += 1.0;
    }
    if s.jobs.is_empty() {
        put(
            doc,
            &cx.label(&t("No jobs running."), &font(13.0, Wt::Regular), th.text),
            x + 20.0,
            cy + 11.0,
            w - 40.0,
            17.0,
        );
        cy += 40.0;
    } else {
        // same fixed grid as the queue (D-33, review D B-1)
        let cols = columns(
            x + 20.0,
            w - 40.0,
            &[
                Some(18.0),
                Some(116.0),
                Some(210.0),
                None,
                Some(110.0),
                Some(72.0),
                Some(94.0),
            ],
        );
        let names = [
            "",
            "Label",
            "Command",
            "Folder",
            "Worker",
            "Started",
            "Running for",
        ]
        .map(|n| if n.is_empty() { String::new() } else { t(n) });
        header(cx, doc, cy, 32.0, &cols, &names, 6);
        cy += 32.0;
        let ts = parse_ts(&s.ts);
        let now = st.now();
        for j in &s.jobs {
            let start = j.start(ts);
            let dir = j.dir.as_deref().unwrap_or("");
            let mut folder = c(
                short_dir(dir, s.data_root.as_deref()),
                font(13.0, Wt::Regular),
                th.text2,
            );
            folder.middle = true;
            folder.tip = Some(dir);
            let host = j.machine.as_deref().is_none_or(|m| m == "host");
            let mut dur = c(
                start.map(|a| fmt_dur((now - a).max(0))).unwrap_or_default(),
                digits(13.0),
                th.text,
            );
            dur.right = true;
            row_cells(
                cx,
                doc,
                cy,
                28.0,
                &cols,
                vec![
                    c("", font(13.0, Wt::Regular), th.text),
                    c(
                        j.label.clone().unwrap_or_default(),
                        font(13.0, Wt::Regular),
                        th.text,
                    ),
                    c(j.cmd.clone(), mono(13.0), th.text),
                    folder,
                    c(
                        st.title(j.machine.as_deref()),
                        font(13.0, Wt::Regular),
                        if host && j.machine.is_some() {
                            th.warn
                        } else {
                            th.text2
                        },
                    ),
                    c(start.map(hm).unwrap_or_default(), mono(13.0), th.text2),
                    dur,
                ],
            );
            cy += 28.0;
        }
    }
    if head {
        cx.hair(doc, x + 12.0, cy, w - 24.0);
        cy += 1.0;
        let title = |n: &str| st.title(Some(n));
        cy += queue_table(
            cx,
            doc,
            x,
            cy,
            w,
            &s.queue,
            &title,
            st.wait_minutes,
            st.now(),
        );
    }
    cx.hair(doc, x + 12.0, cy, w - 24.0);
    cy += 1.0;
    let mut parts: Vec<(String, Retained<objc2_app_kit::NSFont>)> = vec![
        (t("Send a job: "), font(13.0, Wt::Regular)),
        ("sidekick run <command>".into(), mono(13.0)),
    ];
    if st.wait_minutes > 0 && !s.is_worker() && per_worker.is_some() {
        parts.push((
            t(" · it waits here when every worker is full"),
            font(13.0, Wt::Regular),
        ));
    }
    let col = color(th.text2);
    let txt = runs(
        &parts
            .iter()
            .map(|(s, f)| (s.as_str(), &**f, &*col))
            .collect::<Vec<_>>(),
    );
    let l = cx.label("", &font(13.0, Wt::Regular), th.text2);
    l.setAttributedStringValue(&txt);
    put(doc, &l, x + 20.0, cy + 10.0, w - 40.0, 17.0);
    cy += 36.0;
    cy - y
}

/// S18 queue (D-33): oldest first, read only; the panel grows with the list. A worker's board
/// copy passes the host's waitMinutes and its own time (D-42b).
#[allow(clippy::too_many_arguments)]
pub fn queue_table(
    cx: &mut Cx,
    doc: &NSView,
    x: f64,
    y: f64,
    w: f64,
    queue: &[Queued],
    title: &dyn Fn(&str) -> String,
    lim: i64,
    now: i64,
) -> f64 {
    let th = cx.th;
    let mut cy = y;
    cx.symbol(doc, "hourglass", 12.0, th.text2, x + 18.0, cy + 10.0);
    let mut lx = x + 40.0;
    let mut tail = format!("· {}", t("oldest first"));
    if lim > 0 {
        // C-6: the limit comes from queue.waitMinutes; 0 = no sentence about a limit
        tail += &format!(" · {}", tf("not run after %lld min", &[&lim]));
    }
    for (txt, f, col) in [
        (t("Waiting for a slot"), font(13.0, Wt::Semibold), th.text),
        (queue.len().to_string(), digits(13.0), th.text2),
        (tail, font(12.0, Wt::Regular), th.text2),
    ] {
        let l = cx.label(&txt, &f, col);
        let lw = cx.text_w(&l);
        put(doc, &l, lx, cy + 10.0, lw, 17.0);
        lx += lw + 8.0;
    }
    cy += 36.0;
    cx.hair(doc, x + 12.0, cy, w - 24.0);
    cy += 1.0;
    if queue.is_empty() {
        put(
            doc,
            &cx.label(&t("No jobs waiting."), &font(13.0, Wt::Regular), th.text2),
            x + 20.0,
            cy + 10.0,
            w - 40.0,
            17.0,
        );
        return cy + 36.0 - y;
    }
    let cols = columns(
        x + 20.0,
        w - 40.0,
        &[
            Some(18.0),
            Some(116.0),
            Some(210.0),
            None,
            Some(110.0),
            Some(72.0),
            Some(94.0),
        ],
    );
    let names = [
        "#",
        "Label",
        "Command",
        "Waiting for",
        "",
        "Since",
        "Waiting",
    ]
    .map(|n| {
        if n.is_empty() || n == "#" {
            n.to_string()
        } else {
            t(n)
        }
    });
    header(cx, doc, cy, 32.0, &cols, &names, 6);
    cy += 32.0;
    for q in queue {
        let since = parse_ts(&q.since);
        let mut pos = c(q.pos.to_string(), digits(13.0), th.text2);
        pos.right = true;
        let names: Vec<String> = q.workers.iter().map(|w| title(w)).collect();
        let mut wf = c(names.join(", "), font(13.0, Wt::Regular), th.text2);
        wf.middle = true;
        let mut wait = c(
            since.map(|a| fmt_wait(now - a)).unwrap_or_default(),
            digits(13.0),
            th.text,
        );
        wait.right = true;
        row_cells(
            cx,
            doc,
            cy,
            28.0,
            &cols,
            vec![
                pos,
                c(
                    q.label.clone().unwrap_or_default(),
                    font(13.0, Wt::Regular),
                    th.text,
                ),
                c(q.cmd.clone(), mono(13.0), th.text),
                wf,
                c("", font(13.0, Wt::Regular), th.text),
                c(since.map(hm).unwrap_or_default(), mono(13.0), th.text2),
                wait,
            ],
        );
        cy += 28.0;
    }
    cy + 4.0 - y
}

/// R22: last 5 lines of each running job's log; 1 job = full width, 2+ = two columns.
fn live_log(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64, jobs: &[&RunningJob]) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let mut cy = y + 16.0;
    put(
        doc,
        &cx.label(
            &t("Live log · last 5 lines"),
            &font(13.0, Wt::Semibold),
            th.text,
        ),
        x + 16.0,
        cy,
        w - 32.0,
        17.0,
    );
    cy += 17.0 + 12.0;
    let ts = parse_ts(st.status.as_ref().map_or("", |s| s.ts.as_str()));
    let now = st.now();
    for pair in jobs.chunks(2) {
        let bw = if pair.len() == 2 {
            (w - 32.0 - 12.0) / 2.0
        } else {
            w - 32.0
        };
        for (k, j) in pair.iter().enumerate() {
            let bx = x + 16.0 + k as f64 * (bw + 12.0);
            let id = j.id.as_deref().unwrap_or("");
            let lines: Vec<String> = if st.demo.is_some() {
                Demo::live_log(id)
            } else {
                st.job_log(id, 5)
            };
            let lines = &lines[lines.len().saturating_sub(5)..];
            let (first, f) = match &j.label {
                Some(l) => (l.as_str(), font(13.0, Wt::Medium)),
                None => (j.cmd.as_str(), mono(13.0)),
            };
            let head = runs(&[
                (first, &f, &color(th.text)),
                (
                    &format!(" · {}", st.title(j.machine.as_deref())),
                    &font(12.0, Wt::Regular),
                    &color(th.text2),
                ),
            ]);
            let l = cx.label("", &f, th.text);
            l.setAttributedStringValue(&head);
            put(doc, &l, bx, cy, bw - 98.0, 17.0);
            let dur = j
                .start(ts)
                .map(|a| fmt_dur((now - a).max(0)))
                .unwrap_or_default();
            let d = cx.label(&dur, &digits(12.0), th.text2);
            d.setAlignment(NSTextAlignment::Right);
            put(doc, &d, bx + bw - 90.0, cy + 1.0, 90.0, 16.0);
            let by = cy + 17.0 + 8.0;
            put(doc, &cx.boxed(th.raised, 8.0), bx, by, bw, 105.0);
            // fixed 5 rows, newest at the bottom, empty rows on top
            let pad = 5 - lines.len();
            for (i, line) in lines.iter().enumerate() {
                let last = i + 1 == lines.len();
                let ll = cx.label(line, &mono(12.0), if last { th.text } else { th.text2 });
                put(
                    doc,
                    &ll,
                    bx + 10.0,
                    by + 10.0 + (pad + i) as f64 * 17.0,
                    bw - 20.0,
                    17.0,
                );
            }
        }
        cy += 17.0 + 8.0 + 105.0 + 12.0;
    }
    cy - 12.0 + 16.0 - y
}

/// Result cell: empty for a plain success (DBD §5 S4); otherwise icon + word, never colour alone.
fn spec(r: &JobRecord, big: bool, cx: &Cx) -> Option<(&'static str, String, u32)> {
    let th = cx.th;
    Some(match r.outcome() {
        Outcome::Ok if big => ("checkmark.circle.fill", t("Finished"), th.text),
        Outcome::Ok => return None,
        Outcome::Running => ("circle.dotted", t("Running"), th.text),
        Outcome::OnHost => ("arrow.uturn.backward", t("On host"), th.warn),
        Outcome::Failed => (
            "xmark.octagon.fill",
            tf("Exit %lld", &[&r.exit.unwrap_or(1)]),
            th.fail,
        ),
        Outcome::Interrupted => ("bolt.horizontal.circle", t("Interrupted"), th.fail),
        Outcome::PullFailed => ("arrow.down.circle", t("Results not pulled"), th.fail),
        Outcome::Rejected => ("nosign", t("Rejected"), th.fail),
        // never ran, so warn, not fail (K24)
        Outcome::Expired => ("clock.badge.xmark", t("Expired"), th.warn),
    })
}

/// "27 Nov, 14:30" in the app's language.
fn started(ts: i64) -> String {
    let f = NSDateFormatter::new();
    f.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(&ns(lang()))));
    f.setLocalizedDateFormatFromTemplate(&ns("dMMMHHmm"));
    f.stringFromDate(&NSDate::dateWithTimeIntervalSince1970(ts as f64))
        .to_string()
}

/// S4 History: filter, table (10 rows, then it scrolls), detail of the selected job.
fn history(cx: &mut Cx, doc: &NSView, dw: f64, filter: Filter, sel: Option<&str>) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let (x, cw) = (24.0, dw - 48.0);
    let mut y = 24.0;
    let h = &st.history;
    let n = |f| h.iter().filter(|r| matches(r, f)).count();
    let seg = cx.segmented(
        &[
            t("All"),
            tf("Failed %lld", &[&n(Filter::Failed)]),
            tf("On host %lld", &[&n(Filter::OnHost)]),
        ],
        match filter {
            Filter::All => 0,
            Filter::Failed => 1,
            Filter::OnHost => 2,
        },
    );
    seg.setAccessibilityLabel(Some(&ns(&t("Filter"))));
    let sw = seg.sizeThatFits(NSSize::new(1000.0, 30.0)).width.ceil();
    put(doc, &seg, x, y, sw, 24.0);
    let k = cx.label(&t("Last 200 jobs kept"), &font(12.0, Wt::Regular), th.text2);
    k.setAlignment(NSTextAlignment::Right);
    put(doc, &k, x + cw - 300.0, y + 4.0, 300.0, 16.0);
    y += 28.0 + 16.0;
    if h.is_empty() {
        cx.symbol(doc, "clock", 28.0, th.text2, x + cw / 2.0 - 16.0, y + 30.0);
        let a = cx.label(&t("No jobs yet"), &font(17.0, Wt::Semibold), th.text);
        a.setAlignment(NSTextAlignment::Center);
        put(doc, &a, x, y + 72.0, cw, 22.0);
        let b = cx.label(
            &t("Jobs sent with `sidekick run` appear here when they start."),
            &font(13.0, Wt::Regular),
            th.text2,
        );
        b.setAlignment(NSTextAlignment::Center);
        put(doc, &b, x, y + 100.0, cw, 17.0);
        return y + 150.0;
    }
    let rows: Vec<&JobRecord> = h.iter().filter(|r| matches(r, filter)).collect();
    let shown = shown_job(h, filter, sel);
    let sel_id = shown.map(|r| r.id.as_str());
    let body_h = (rows.len().clamp(1, 10)) as f64 * 28.0;
    let table_h = 30.0 + 1.0 + body_h;
    let bg = cx.panel_bg(doc);
    frame(&bg, x, y, cw, table_h + 1.0);
    let spec_cols = [
        Some(120.0),
        Some(120.0),
        Some(220.0),
        None,
        Some(110.0),
        Some(96.0),
        Some(80.0),
    ];
    let cols = columns(x + 12.0, cw - 24.0, &spec_cols);
    let names = [
        "Result", "Label", "Command", "Folder", "Started", "Duration", "Waited",
    ]
    .map(t);
    header(cx, doc, y, 30.0, &cols, &names, 5);
    cx.hair(doc, x + 1.0, y + 30.0, cw - 2.0);
    let scroll = NSScrollView::new(cx.mtm);
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setDrawsBackground(false);
    let inner = Flip::new(cx.mtm);
    let iw = cw - 2.0;
    frame(&inner, 0.0, 0.0, iw, (rows.len() as f64 * 28.0).max(body_h));
    scroll.setDocumentView(Some(&inner));
    put(doc, &scroll, x + 1.0, y + 31.0, iw, body_h);
    let icols: Vec<(f64, f64)> = cols.iter().map(|(cx0, w)| (cx0 - x - 1.0, *w)).collect();
    let mut sel_rect = None;
    for (i, r) in rows.iter().enumerate() {
        let ry = i as f64 * 28.0;
        let on = sel_id == Some(r.id.as_str());
        if on {
            put(
                &inner,
                &cx.boxed(accent_fill(cx.dark), 5.0),
                4.0,
                ry + 1.0,
                iw - 8.0,
                26.0,
            );
            sel_rect = Some(NSRect::new(NSPoint::new(0.0, ry), NSSize::new(iw, 28.0)));
        }
        // white on the accent selection; status still carried by icon + word (review v3 S4-a)
        let tint = |c: u32| if on { 0xFFFFFF } else { c };
        let sp = spec(r, false, cx);
        if let Some((sym, word, col)) = &sp {
            let (rx, _) = icols[0];
            cx.symbol(&inner, sym, 12.0, tint(*col), rx, ry + 5.0);
            put(
                &inner,
                &cx.label(word, &font(13.0, Wt::Medium), tint(*col)),
                rx + 20.0,
                ry + 5.5,
                icols[0].1 - 20.0,
                17.0,
            );
        }
        let mut label = r.label.clone().unwrap_or_default();
        if r.auto {
            label += &t(" · auto");
        }
        let mut folder = c(
            short_dir(&r.dir, s_root(st)),
            font(13.0, Wt::Regular),
            tint(th.text2),
        );
        folder.middle = true;
        folder.tip = Some(&r.dir);
        let dur = match (r.outcome(), r.duration_ms) {
            (Outcome::Expired, _) => "–".to_string(),
            (_, Some(ms)) => fmt_dur(ms / 1000),
            _ => "…".into(),
        };
        let mut d = c(dur, digits(13.0), tint(th.text));
        d.right = true;
        let mut wt = c(
            r.wait_ms.map_or("–".into(), |m| fmt_waited(Some(m))),
            digits(13.0),
            tint(th.text2),
        );
        wt.right = true;
        row_cells(
            cx,
            &inner,
            ry,
            28.0,
            &icols,
            vec![
                c("", font(13.0, Wt::Regular), th.text),
                c(label, font(13.0, Wt::Regular), tint(th.text)),
                c(r.cmd.clone(), mono(13.0), tint(th.text)),
                folder,
                c(started(r.start), digits(13.0), tint(th.text2)),
                d,
                wt,
            ],
        );
        let word = sp.map_or_else(|| t("Finished"), |s| s.1);
        cx.hit(
            &inner,
            0.0,
            ry,
            iw,
            28.0,
            &format!("{}, {word}", r.name()),
            Act::Select(r.id.clone()),
        );
    }
    if rows.is_empty() {
        let l = cx.label(
            &t("No jobs match this filter."),
            &font(13.0, Wt::Regular),
            th.text2,
        );
        l.setAlignment(NSTextAlignment::Center);
        put(&inner, &l, 0.0, (body_h - 17.0) / 2.0, iw, 17.0);
    }
    if let Some(r) = sel_rect {
        inner.scrollRectToVisible(r);
    }
    y += table_h + 1.0 + 16.0;
    if let Some(r) = shown {
        y += detail(cx, doc, x, y, cw, r) + 16.0;
    }
    y + 8.0
}

fn s_root(st: &Store) -> Option<&str> {
    st.status.as_ref().and_then(|s| s.data_root.as_deref())
}

/// The selected job: outcome, how long, the last log lines, copy command, open the full log.
fn detail(cx: &mut Cx, doc: &NSView, x: f64, y: f64, w: f64, r: &JobRecord) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let bg = cx.panel_bg(doc);
    let mut cy = y + 16.0;
    let o = r.outcome();
    let what = match o {
        Outcome::Ok => t("Finished"),
        Outcome::OnHost => t("Finished on host"),
        Outcome::Running => t("Running"),
        Outcome::Failed => tf("Failed · exit %lld", &[&r.exit.unwrap_or(1)]),
        Outcome::Interrupted => t("Interrupted"),
        Outcome::PullFailed => t("Results not pulled"),
        Outcome::Rejected if r.exit == Some(4) => t("Rejected · worker disk almost full"),
        Outcome::Rejected => t("Rejected · folder outside the data root"),
        Outcome::Expired => t("Expired · not run"),
    };
    let head = if o == Outcome::Expired {
        // shortcut: the workers are joined with ", " (Swift: a localized "or" list); add one with an "or" key in the catalog
        let ws: Vec<String> = r
            .workers
            .iter()
            .flatten()
            .map(|w| st.title(Some(w)))
            .collect();
        format!(
            "{what} · {}",
            tf(
                "waited %@ for %@",
                &[&fmt_waited(r.wait_ms), &ws.join(", ")]
            )
        )
    } else {
        match r.duration_ms {
            Some(ms) if o != Outcome::Rejected => format!("{what} · {}", fmt_dur(ms / 1000)),
            _ => what,
        }
    };
    let mut lx = x + 16.0;
    if let Some((sym, _, col)) = spec(r, true, cx) {
        cx.symbol(doc, sym, 14.0, col, lx, cy + 2.0);
        lx += 24.0;
    }
    let hl = cx.label(&head, &font(15.0, Wt::Semibold), th.text);
    let hw = cx.text_w(&hl).min(w * 0.5);
    put(doc, &hl, lx, cy + 2.0, hw, 20.0);
    lx += hw + 8.0;
    let mut meta: Vec<String> = r.label.iter().cloned().collect();
    if o != Outcome::Expired {
        meta.push(st.title(r.machine.as_deref()));
    }
    let meta = meta
        .iter()
        .map(|m| format!("· {m}"))
        .collect::<Vec<_>>()
        .join(" ");
    // buttons right: Copy command, and Open full log only when there is one (review #18)
    let log = st.paths.log(&r.id);
    let exists = st.demo.is_none() && log.exists();
    let mut bx = x + w - 16.0;
    if exists {
        let b = cx.button(
            &t("Open full log"),
            Act::OpenLog(log.to_string_lossy().into()),
            false,
        );
        let bw = cx.button_w(&b);
        bx -= bw;
        put(doc, &b, bx, cy, bw, 24.0);
        bx -= 8.0;
    }
    let b = cx.button(&t("Copy command"), Act::Copy(r.cmd.clone()), false);
    let bw = cx.button_w(&b);
    bx -= bw;
    put(doc, &b, bx, cy, bw, 24.0);
    let ml = cx.label(&meta, &font(13.0, Wt::Regular), th.text2);
    put(doc, &ml, lx, cy + 4.0, (bx - 12.0 - lx).max(0.0), 17.0);
    cy += 24.0 + 12.0;
    let lines: Vec<String> = if st.demo.is_some() {
        if r.is_problem() && o != Outcome::Rejected && o != Outcome::Expired {
            Demo::log().lines().map(String::from).collect()
        } else {
            Vec::new()
        }
    } else {
        st.job_log(&r.id, 4)
    };
    if lines.is_empty() {
        let msg = if matches!(o, Outcome::Rejected | Outcome::Expired) {
            t("Nothing ran, so there is no log.")
        } else {
            t("No log was saved for this job.")
        };
        put(
            doc,
            &cx.label(&msg, &font(13.0, Wt::Regular), th.text2),
            x + 16.0,
            cy,
            w - 32.0,
            17.0,
        );
        cy += 17.0;
        if o == Outcome::Expired {
            let l = cx.label(
                &t("Run it again, or raise the wait limit or jobs at once in Settings."),
                &font(13.0, Wt::Regular),
                th.text2,
            );
            put(doc, &l, x + 16.0, cy + 4.0, w - 32.0, 17.0);
            cy += 21.0;
        }
    } else {
        let bh = 24.0 + lines.len() as f64 * 21.0 - 4.0;
        put(doc, &cx.boxed(th.raised, 8.0), x + 16.0, cy, w - 32.0, bh);
        for (i, line) in lines.iter().enumerate() {
            let last = i + 1 == lines.len();
            let l = cx.label(
                line,
                &mono(12.0),
                if last && r.is_problem() {
                    th.fail
                } else {
                    th.text
                },
            );
            l.setSelectable(true);
            put(
                doc,
                &l,
                x + 28.0,
                cy + 12.0 + i as f64 * 21.0,
                w - 56.0,
                17.0,
            );
        }
        cy += bh;
    }
    cy += 16.0;
    frame(&bg, x, y, w, cy - y);
    cy - y
}
