//! AppKit shell (wave D1): the status item and the S2 panel under it. Main thread only; the CLI runs
//! on a poll thread that hands each snapshot back through the main dispatch queue.
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSBackingStoreType, NSBox, NSBoxType, NSButton,
    NSCellImagePosition, NSColor, NSEventModifierFlags, NSFont, NSFontAttributeName, NSFontWeight,
    NSFontWeightMedium, NSFontWeightRegular, NSFontWeightSemibold, NSForegroundColorAttributeName,
    NSLineBreakMode, NSPanel, NSPopUpMenuWindowLevel, NSResponder, NSStatusBar, NSStatusItem,
    NSTextAlignment, NSTextField, NSTitlePosition, NSVariableStatusItemLength, NSView, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{
    NSAttributedString, NSDate, NSDateFormatter, NSDateFormatterStyle, NSDictionary,
    NSMutableAttributedString, NSNumber, NSNumberFormatter, NSNumberFormatterStyle, NSObject,
    NSPoint, NSRect, NSSize, NSString,
};
use sidekick_app::glyph;
use sidekick_app::model::{
    Link, Paths, Snapshot, Status, Up, Worker, compact_jobs, fmt_dur, jobs_line, link_name,
    parse_ts, short_dir,
};
use sidekick_app::strings::{lang, t, tf};
use sidekick_app::theme::{Tokens, tokens};
use std::cell::RefCell;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

define_class!(
    /// Target of the status item click.
    // SAFETY: NSObject has no subclassing requirements.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickMenuTarget"]
    struct Target;

    impl Target {
        // SAFETY: an action method: takes the sender, returns nothing.
        #[unsafe(method(toggle:))]
        fn toggle(&self, _sender: Option<&AnyObject>) {
            toggle(self.mtm());
        }
    }
);

define_class!(
    /// Borderless panel that takes keys (Escape closes it) and closes when it loses them (a click
    /// outside, another app).
    // SAFETY: NSPanel can be subclassed; the overrides below keep NSWindow's signatures.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickMenuPanel"]
    struct Panel;

    impl Panel {
        // SAFETY: same signature as NSWindow's canBecomeKeyWindow (BOOL, no arguments).
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }

        // SAFETY: same signature as NSResponder's cancelOperation: (sender, no result).
        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _sender: Option<&AnyObject>) {
            self.orderOut(None);
        }

        // SAFETY: same signature as NSWindow's resignKeyWindow (no arguments, no result).
        #[unsafe(method(resignKeyWindow))]
        fn resign_key(&self) {
            // SAFETY: NSWindow's own resignKeyWindow, no arguments, no result.
            let _: () = unsafe { msg_send![super(self), resignKeyWindow] };
            self.orderOut(None);
        }
    }
);

struct Ui {
    item: Retained<NSStatusItem>,
    panel: Retained<Panel>,
    _target: Retained<Target>,
    snap: Snapshot,
    /// asks the poll thread for a refresh now (panel opened)
    poke: Sender<()>,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

pub fn start(mtm: MainThreadMarker, paths: Paths) {
    let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    // SAFETY: a plain NSObject subclass without ivars; `init` is NSObject's.
    let target: Retained<Target> = unsafe { msg_send![Target::alloc(mtm), init] };
    if let Some(b) = item.button(mtm) {
        // SAFETY: the target lives in UI for the whole run; toggle: takes the sender.
        unsafe {
            b.setTarget(Some(&target));
            b.setAction(Some(sel!(toggle:)));
        }
    }
    let (poke, rx) = mpsc::channel::<()>();
    UI.set(Some(Ui {
        item,
        panel: panel(mtm),
        _target: target,
        snap: Snapshot::new(),
        poke,
    }));
    UI.with_borrow(|u| u.as_ref().map(|u| update_item(mtm, u)));
    // Store.refresh, then sleep pollSeconds; a poke (panel opened) cuts the sleep short.
    std::thread::spawn(move || {
        let mut snap = Snapshot::new();
        loop {
            snap.refresh(&paths, now());
            let s = snap.clone();
            DispatchQueue::main().exec_async(move || show(s));
            match rx.recv_timeout(Duration::from_secs(snap.poll_seconds())) {
                Err(RecvTimeoutError::Disconnected) => return,
                _ => while rx.try_recv().is_ok() {},
            }
        }
    });
}

fn show(s: Snapshot) {
    let mtm = MainThreadMarker::new().expect("main queue runs on the main thread");
    UI.with_borrow_mut(|u| {
        let Some(u) = u else { return };
        u.snap = s;
        update_item(mtm, u);
        if u.panel.isVisible() {
            render(mtm, u);
        }
    });
}

fn toggle(mtm: MainThreadMarker) {
    UI.with_borrow(|u| {
        let Some(u) = u else { return };
        if u.panel.isVisible() {
            u.panel.orderOut(None);
            return;
        }
        let _ = u.poke.send(());
        render(mtm, u);
        u.panel.makeKeyAndOrderFront(None);
    });
}

fn panel(mtm: MainThreadMarker) -> Retained<Panel> {
    let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(340.0, 100.0));
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    // SAFETY: NSPanel's designated initializer with valid arguments.
    let p: Retained<Panel> = unsafe {
        msg_send![Panel::alloc(mtm), initWithContentRect: rect, styleMask: style,
            backing: NSBackingStoreType::Buffered, defer: false]
    };
    // SAFETY: the panel is owned by UI and only ever ordered out, never closed.
    unsafe { p.setReleasedWhenClosed(false) };
    p.setOpaque(false);
    p.setBackgroundColor(Some(&NSColor::clearColor()));
    p.setHasShadow(true);
    p.setHidesOnDeactivate(false);
    p.setLevel(NSPopUpMenuWindowLevel);
    p.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    p
}

fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

fn color(hex: u32) -> Retained<NSColor> {
    let c = |s: u32| ((hex >> s) & 255) as f64 / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(c(16), c(8), c(0), 1.0)
}

#[derive(Clone, Copy)]
enum Wt {
    Regular,
    Medium,
    Semibold,
}

fn weight(w: Wt) -> NSFontWeight {
    // SAFETY: AppKit's font weight constants are immutable statics.
    unsafe {
        match w {
            Wt::Regular => NSFontWeightRegular,
            Wt::Medium => NSFontWeightMedium,
            Wt::Semibold => NSFontWeightSemibold,
        }
    }
}

fn font(size: f64, w: Wt) -> Retained<NSFont> {
    NSFont::systemFontOfSize_weight(size, weight(w))
}

/// Numbers that keep their width (counts, times).
fn digits(size: f64) -> Retained<NSFont> {
    NSFont::monospacedDigitSystemFontOfSize_weight(size, weight(Wt::Regular))
}

/// Commands.
fn mono(size: f64) -> Retained<NSFont> {
    NSFont::monospacedSystemFontOfSize_weight(size, weight(Wt::Regular))
}

fn attributed(text: &str, f: &NSFont, c: &NSColor) -> Retained<NSAttributedString> {
    // SAFETY: the attribute keys are immutable statics, and each value has the type its key wants.
    unsafe {
        let attrs = NSDictionary::<NSString, AnyObject>::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[f as &AnyObject, c as &AnyObject],
        );
        NSAttributedString::new_with_attributes(&ns(text), &attrs)
    }
}

/// Local time like `hm()` in Theme.swift: the user's short time style.
fn hm(secs: i64) -> String {
    let f = NSDateFormatter::new();
    f.setDateStyle(NSDateFormatterStyle::NoStyle);
    f.setTimeStyle(NSDateFormatterStyle::ShortStyle);
    f.stringFromDate(&NSDate::dateWithTimeIntervalSince1970(secs as f64))
        .to_string()
}

fn num(v: f64, frac: usize) -> String {
    let f = NSNumberFormatter::new();
    f.setNumberStyle(NSNumberFormatterStyle::DecimalStyle);
    f.setMinimumFractionDigits(frac);
    f.setMaximumFractionDigits(frac);
    f.stringFromNumber(&NSNumber::new_f64(v))
        .map_or_else(|| format!("{v:.frac$}"), |s| s.to_string())
}

/// Glyph, a red "!" when there is a problem (DBD §5 S1), the running job count, one VoiceOver label.
fn update_item(mtm: MainThreadMarker, u: &Ui) {
    let Some(b) = u.item.button(mtm) else { return };
    let s = &u.snap;
    let (k, n) = glyph::menu_bar_state(s.workers());
    b.setImage(Some(&glyph::image(k, n, s.checking())));
    let top = s.top();
    let size = b.font().map_or(13.0, |f| f.pointSize());
    let title = NSMutableAttributedString::new();
    if top.is_some() {
        title.appendAttributedString(&attributed(
            "!",
            &NSFont::boldSystemFontOfSize(size),
            &NSColor::systemRedColor(),
        ));
    }
    if s.job_count() > 0 {
        let f = digits(size);
        title.appendAttributedString(&attributed(
            &format!(" {}", s.job_count()),
            &f,
            &NSColor::labelColor(),
        ));
    }
    b.setImagePosition(if title.length() == 0 {
        NSCellImagePosition::ImageOnly
    } else {
        NSCellImagePosition::ImageLeft
    });
    b.setAttributedTitle(&title);
    let state = if s.checking() {
        t("checking")
    } else {
        top.map_or_else(|| t("all normal"), |p| p.title)
    };
    b.setAccessibilityLabel(Some(&ns(&tf(
        "Sidekick, %@, %lld jobs",
        &[&state, &s.job_count()],
    ))));
}

/// Views placed top-down, then flipped into AppKit's bottom-up frames.
struct Col {
    width: f64,
    y: f64,
    views: Vec<(Retained<NSView>, f64, f64, f64, f64)>,
}

impl Col {
    fn put(&mut self, v: &NSView, x: f64, w: f64, h: f64) {
        self.views.push((v.retain(), x, self.y, w, h));
    }
    /// One line, cut with "…" at the end (or the middle, for folders).
    fn text(&mut self, s: &str, f: &NSFont, c: &NSColor, x: f64, mtm: MainThreadMarker) -> f64 {
        let l = label(s, f, c, mtm);
        let h = l
            .sizeThatFits(NSSize::new(self.width, 1000.0))
            .height
            .ceil();
        self.put(&l, x, self.width - x - 16.0, h);
        h
    }
    fn hair(&mut self, t: &Tokens, mtm: MainThreadMarker) {
        let b = boxed(t.line, 0.0, mtm);
        self.put(&b, 12.0, self.width - 24.0, 1.0);
        self.y += 1.0;
    }
}

fn label(s: &str, f: &NSFont, c: &NSColor, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let l = NSTextField::labelWithString(&ns(s), mtm);
    l.setFont(Some(f));
    l.setTextColor(Some(c));
    l.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    l
}

fn boxed(fill: u32, radius: f64, mtm: MainThreadMarker) -> Retained<NSBox> {
    let b = NSBox::new(mtm);
    b.setBoxType(NSBoxType::Custom);
    b.setTitlePosition(NSTitlePosition::NoTitle);
    b.setBorderWidth(0.0);
    b.setCornerRadius(radius);
    b.setFillColor(&color(fill));
    b
}

/// Second line of a worker row: path · latency, or why it is not connected, with a time (DBD §3).
fn worker_sub(w: &Worker, s: &Status) -> String {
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
            // shortcut: no memory of the last path yet (Store.lastLink), LAN until one is known; D2 topology adds it
            let l = link_name(w.link().unwrap_or(Link::Lan));
            if s.used_elsewhere(w) {
                return tf("%@ · in use by another process", &[&l]);
            }
            w.latency_ms.map_or_else(
                || l.to_string(),
                |ms| format!("{l} · {} ms", num(ms, if ms < 10.0 { 1 } else { 0 })),
            )
        }
    }
}

fn render(mtm: MainThreadMarker, u: &Ui) {
    let app = NSApplication::sharedApplication(mtm);
    let th = tokens(
        app.effectiveAppearance()
            .name()
            .to_string()
            .contains("Dark"),
    );
    let width = if lang() == "id" { 360.0 } else { 340.0 };
    let s = &u.snap;
    let mut col = Col {
        width,
        y: 14.0,
        views: Vec::new(),
    };
    let (text, text2) = (color(th.text), color(th.text2));

    // header: name left, last check right
    let checked = if s.checking() {
        t("Checking…")
    } else {
        tf("Checked %@", &[&hm(s.checked_at.unwrap_or_else(now))])
    };
    let right = label(&checked, &font(12.0, Wt::Regular), &text2, mtm);
    right.setAlignment(NSTextAlignment::Right);
    col.put(&right, width / 2.0, width / 2.0 - 16.0, 18.0);
    col.y += col.text("Sidekick", &font(15.0, Wt::Semibold), &text, 16.0, mtm) + 6.0;

    if let Some(p) = s.top() {
        // top problem (DBD §5 S2); its one fix button comes with the full S2 (D2)
        let (top, inner) = (col.y, width - 16.0 - 24.0);
        col.y += 12.0;
        let title = label(&p.title, &font(14.0, Wt::Semibold), &color(th.fail), mtm);
        col.put(&title, 20.0, inner, 18.0);
        col.y += 18.0 + 6.0;
        let body = NSTextField::wrappingLabelWithString(&ns(&p.body), mtm);
        body.setFont(Some(&font(13.0, Wt::Regular)));
        body.setTextColor(Some(&text));
        body.setPreferredMaxLayoutWidth(inner);
        let h = body.sizeThatFits(NSSize::new(inner, 1000.0)).height.ceil();
        col.put(&body, 20.0, inner, h);
        col.y += h + 12.0;
        let bg = boxed(th.fail_bg, 8.0, mtm);
        col.views.insert(
            0,
            (
                Retained::into_super(bg),
                8.0,
                top,
                width - 16.0,
                col.y - top,
            ),
        );
        col.y += 8.0;
    }

    if let Some(st) = &s.status {
        if st.is_worker() {
            col.y += col.text(
                &t("This Mac is a worker"),
                &font(13.0, Wt::Regular),
                &text2,
                16.0,
                mtm,
            ) + 8.0;
        } else if st.workers.is_empty() {
            col.y += col.text(
                &t("No workers"),
                &font(13.0, Wt::Regular),
                &text2,
                16.0,
                mtm,
            ) + 8.0;
        } else {
            for w in &st.workers {
                worker_row(&mut col, w, st, th, mtm);
            }
            col.y += 4.0;
        }
        col.hair(th, mtm);
        jobs(&mut col, st, th, mtm);
    } else if s.checking() {
        col.y += col.text(&t("Checking…"), &font(14.0, Wt::Regular), &text2, 16.0, mtm) + 12.0;
    }

    col.hair(th, mtm);
    col.y += 6.0;
    // D1: there is no main window yet, so Open Sidekick is shown disabled (S3 comes in D2)
    menu_row(&mut col, &t("Open Sidekick"), "⌘O", None, th, mtm);
    menu_row(&mut col, &t("Quit"), "⌘Q", Some(&app), th, mtm);
    col.y += 6.0;

    let height = col.y;
    let root = boxed(th.surface, 10.0, mtm);
    root.setBorderWidth(1.0);
    root.setBorderColor(&color(th.line));
    root.setContentViewMargins(NSSize::new(0.0, 0.0));
    root.setFrame(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(width, height),
    ));
    let content = root.contentView().expect("NSBox has a content view");
    for (v, x, top, w, h) in &col.views {
        v.setFrame(NSRect::new(
            NSPoint::new(*x, height - top - h),
            NSSize::new(*w, *h),
        ));
        content.addSubview(v);
    }
    u.panel.setContentView(Some(&root));
    // right under the status item, kept on its screen
    let mut origin = NSPoint::new(0.0, 0.0);
    if let Some(win) = u.item.button(mtm).and_then(|b| b.window()) {
        let f = win.frame();
        origin = NSPoint::new(f.origin.x, f.origin.y - height - 2.0);
        if let Some(scr) = win.screen() {
            let v = scr.visibleFrame();
            origin.x = origin
                .x
                .min(v.origin.x + v.size.width - width - 6.0)
                .max(v.origin.x + 6.0);
        }
    }
    u.panel
        .setFrame_display(NSRect::new(origin, NSSize::new(width, height)), true);
    u.panel.invalidateShadow();
}

fn worker_row(col: &mut Col, w: &Worker, s: &Status, th: &Tokens, mtm: MainThreadMarker) {
    let up = w.up() == Up::Up;
    let name_color = color(if up { th.text } else { th.text2 });
    col.y += col.text(w.title(), &font(14.0, Wt::Medium), &name_color, 16.0, mtm) + 2.0;
    let compact = compact_jobs(w);
    let sub = if compact {
        jobs_line(w, s)
    } else if w.locked() {
        t("Waiting for password")
    } else {
        worker_sub(w, s)
    };
    let c = if w.locked() {
        th.warn
    } else if w.up() == Up::Down {
        th.fail
    } else if compact && w.full() {
        th.text
    } else {
        th.text2
    };
    let f = if w.locked() {
        font(12.0, Wt::Medium)
    } else {
        digits(12.0)
    };
    col.y += col.text(&sub, &f, &color(c), 16.0, mtm) + 8.0;
}

/// MenuJobs: what runs now, two jobs at most while a queue waits (S2 v1.3).
fn jobs(col: &mut Col, s: &Status, th: &Tokens, mtm: MainThreadMarker) {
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
    col.y += 10.0;
    col.y += col.text(&head, &font(12.0, Wt::Semibold), &color(hc), 16.0, mtm) + 2.0;
    let text2 = color(th.text2);
    if s.is_worker() && s.jobs.is_empty() {
        col.y += col.text(
            &t("Jobs sent from the host show up here."),
            &font(12.0, Wt::Regular),
            &text2,
            16.0,
            mtm,
        ) + 4.0;
    }
    let shown = if s.queue.is_empty() {
        s.jobs.len()
    } else {
        s.jobs.len().min(2)
    };
    let ts = parse_ts(&s.ts);
    for j in &s.jobs[..shown] {
        // R20: a label leads, the command goes under it; a worker shows no machine
        let machine = match j.machine.as_deref() {
            None | Some("host") => t("Mac mini"),
            Some(m) => s
                .workers
                .iter()
                .find(|w| w.name == m)
                .map_or(m.to_string(), |w| w.title().to_string()),
        };
        let pre = if !s.is_worker() && (s.workers.len() > 1 || j.machine.as_deref() == Some("host"))
        {
            format!("{machine} · ")
        } else {
            String::new()
        };
        col.y += 5.0;
        let dur = j
            .start(ts)
            .map(|st| fmt_dur((now() - st).max(0)))
            .unwrap_or_default();
        let d = label(&dur, &digits(12.0), &color(th.text), mtm);
        d.setAlignment(NSTextAlignment::Right);
        col.put(&d, col.width - 16.0 - 110.0, 110.0, 17.0);
        let (first, f) = match &j.label {
            Some(l) => (l.as_str(), font(13.0, Wt::Medium)),
            None => (j.cmd.as_str(), mono(13.0)),
        };
        let l = label(first, &f, &color(th.text), mtm);
        col.put(&l, 16.0, col.width - 32.0 - 118.0, 17.0);
        col.y += 17.0 + 2.0;
        let dir = short_dir(j.dir.as_deref().unwrap_or(""), s.data_root.as_deref());
        if j.label.is_some() {
            col.y += col.text(&format!("{pre}{}", j.cmd), &mono(12.0), &text2, 16.0, mtm);
        } else if !dir.is_empty() {
            let l = label(
                &format!("{pre}{dir}"),
                &font(12.0, Wt::Regular),
                &text2,
                mtm,
            );
            l.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
            col.put(&l, 16.0, col.width - 32.0, 16.0);
            col.y += 16.0;
        }
        col.y += 5.0;
    }
    if !s.queue.is_empty() {
        let more = s.jobs.len() - shown;
        let q = if more > 0 {
            tf("+ %lld more running · queue in Overview", &[&more])
        } else {
            t("Queue in Overview")
        };
        col.y += 6.0;
        col.y += col.text(&q, &font(12.0, Wt::Regular), &text2, 16.0, mtm) + 6.0;
    }
    col.y += 6.0;
}

/// A menu item: title left, shortcut right. No target = disabled.
fn menu_row(
    col: &mut Col,
    title: &str,
    key: &str,
    target: Option<&NSApplication>,
    th: &Tokens,
    mtm: MainThreadMarker,
) {
    let c = color(if target.is_some() { th.text } else { th.text2 });
    let action = target.map(|_| sel!(terminate:));
    // SAFETY: the target is NSApp, alive for the whole run; terminate: takes the sender.
    let b = unsafe {
        NSButton::buttonWithTitle_target_action(
            &ns(title),
            target.map(|a| a as &AnyObject),
            action,
            mtm,
        )
    };
    b.setBordered(false);
    b.setAlignment(NSTextAlignment::Left);
    b.setAttributedTitle(&attributed(title, &font(14.0, Wt::Regular), &c));
    b.setEnabled(target.is_some());
    if let Some(k) = key.strip_prefix('⌘') {
        b.setKeyEquivalent(&ns(&k.to_lowercase()));
        b.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
    }
    col.put(&b, 16.0, col.width - 32.0, 26.0);
    let k = label(key, &font(13.0, Wt::Regular), &color(th.text2), mtm);
    k.setAlignment(NSTextAlignment::Right);
    col.y += 4.0;
    col.put(&k, col.width - 16.0 - 60.0, 60.0, 18.0);
    col.y += 22.0;
}
