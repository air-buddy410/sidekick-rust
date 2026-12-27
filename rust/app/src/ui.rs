//! AppKit shell (waves D1 + D3): the status item, the S2 panel and the main window share one
//! `Store`. The poll thread and every action work on the shared Store and hand a copy back through the
//! main dispatch queue; the views are rebuilt from that copy, on the main thread only.
use crate::canvas::{Canvas, Flip, accent_fill};
use crate::{canvas, pages, panel, screens, update, window};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, Sel};
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAboutPanelOptionCredits, NSAccessibility, NSAnimatablePropertyContainer, NSAnimationContext,
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType, NSBox,
    NSBoxType, NSButton, NSButtonType, NSCellImagePosition, NSColor, NSControl, NSControlSize,
    NSControlStateValueOff, NSControlStateValueOn, NSControlTextEditingDelegate, NSEvent,
    NSEventModifierFlags, NSFont, NSFontAttributeName, NSFontWeight, NSFontWeightMedium,
    NSFontWeightRegular, NSFontWeightSemibold, NSForegroundColorAttributeName, NSImage,
    NSImageSymbolConfiguration, NSImageView, NSLineBreakMode, NSLinkAttributeName, NSMenu,
    NSMenuItem, NSMutableParagraphStyle, NSPanel, NSParagraphStyleAttributeName, NSPasteboard,
    NSPasteboardTypeString, NSPopUpButton, NSPopUpMenuWindowLevel, NSProgressIndicator,
    NSProgressIndicatorStyle, NSResponder, NSSecureTextField, NSStatusBar, NSStatusItem, NSStepper,
    NSTextAlignment, NSTextField, NSTextFieldDelegate, NSTitlePosition, NSVariableStatusItemLength,
    NSView, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSDictionary, NSMutableAttributedString, NSObject, NSPoint,
    NSRange, NSRect, NSSize, NSString, NSURL,
};
use sidekick_app::forms::{Fk, Form, Forms};
use sidekick_app::glyph;
use sidekick_app::model::{Problem, hm};
use sidekick_app::platform::post_notification;
use sidekick_app::store::{SharedStore, Store};
use sidekick_app::strings::{t, tf};
use sidekick_app::theme::{Tokens, tokens};
use sidekick_app::view::{
    Entry, Filter, Page, REFRESH, claim_pending, fix_key, pick_default, visible_selection,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

define_class!(
    /// Target of every button, switch and menu item: the sender's tag names the action.
    // SAFETY: NSObject has no subclassing requirements.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickMenuTarget"]
    pub struct Target;

    impl Target {
        // SAFETY: an action method: takes the sender, returns nothing.
        #[unsafe(method(toggle:))]
        fn toggle(&self, _sender: Option<&AnyObject>) {
            panel::toggle();
        }

        // SAFETY: an action method: takes the sender, returns nothing.
        #[unsafe(method(act:))]
        fn act(&self, sender: Option<&AnyObject>) {
            // SAFETY: every sender wired to act: is an NSView or NSMenuItem, both answer `tag`.
            let tag: isize = sender.map_or(0, |s| unsafe { msg_send![s, tag] });
            act_tag(tag);
        }

        // SAFETY: NSControl's text delegate method: takes the notification, returns nothing.
        #[unsafe(method(controlTextDidChange:))]
        fn text_changed(&self, _note: &AnyObject) {
            // the next render reads the field into its draft (`screens::harvest`)
            window::render_if_visible();
        }

        // SAFETY: an action method: takes the sender, returns nothing.
        #[unsafe(method(value:))]
        fn value(&self, sender: Option<&AnyObject>) {
            let Some(s) = sender else { return };
            // SAFETY: steppers, pop-ups and segmented controls are wired to value:; each answers
            // tag and the selector checked with respondsToSelector: before it is sent.
            let v: isize = unsafe {
                if msg_send![s, respondsToSelector: sel!(selectedSegment)] {
                    msg_send![s, selectedSegment]
                } else if msg_send![s, respondsToSelector: sel!(indexOfSelectedItem)] {
                    msg_send![s, indexOfSelectedItem]
                } else {
                    msg_send![s, integerValue]
                }
            };
            // SAFETY: as above, every sender is an NSControl.
            let tag: isize = unsafe { msg_send![s, tag] };
            if let Some(Act::Screen(op)) = win_act(tag) {
                screens::value(op, v as i64);
            }
        }
    }

    // SAFETY: NSObject's protocol is implemented by the NSObject superclass.
    unsafe impl NSObjectProtocol for Target {}

    // SAFETY: the protocols' methods are all optional; controlTextDidChange: above keeps the
    // delegate signature.
    unsafe impl NSControlTextEditingDelegate for Target {}

    // SAFETY: as above, every NSTextFieldDelegate method is optional.
    unsafe impl NSTextFieldDelegate for Target {}

    impl Target {
        // SAFETY: an action method: takes the sender, returns nothing.
        #[unsafe(method(filter:))]
        fn filter(&self, sender: Option<&AnyObject>) {
            // SAFETY: only the S4 NSSegmentedControl is wired to filter:; it answers selectedSegment.
            let i: isize = sender.map_or(0, |s| unsafe { msg_send![s, selectedSegment] });
            window::set_filter(match i {
                1 => Filter::Failed,
                2 => Filter::OnHost,
                _ => Filter::All,
            });
        }
    }
);

define_class!(
    /// U131 (Swift `AppDelegate`): the Dock tile from launch, and a Dock click that reaches the window.
    // SAFETY: NSObject has no subclassing requirements.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickAppDelegate"]
    pub struct AppDelegate;

    // SAFETY: NSObject's protocol is implemented by the NSObject superclass.
    unsafe impl NSObjectProtocol for AppDelegate {}

    // SAFETY: both methods keep NSApplicationDelegate's signatures; the others are optional.
    unsafe impl NSApplicationDelegate for AppDelegate {
        // The bundle stays an agent (Info.plist LSUIElement), so a launch never pops a window by
        // itself; the Dock tile is asked for at run time, so menu bar and Dock both show it.
        // SAFETY: same signature as the delegate method (notification, no result).
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _note: &NSObject) {
            NSApplication::sharedApplication(self.mtm())
                .setActivationPolicy(NSApplicationActivationPolicy::Regular);
        }

        // A Dock click with no window on screen (closed or minimized) brings the main window back.
        // SAFETY: same signature as the delegate method (application, BOOL; BOOL result).
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _app: &NSApplication, visible: bool) -> bool {
            if !visible {
                window::open(None);
            }
            true
        }
    }
);

define_class!(
    /// Borderless panel that takes keys (arrows, Return, Escape) and closes when it loses them (a
    /// click outside, another app).
    // SAFETY: NSPanel can be subclassed; the overrides below keep NSWindow's signatures.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SidekickMenuPanel"]
    pub struct Panel;

    impl Panel {
        // SAFETY: same signature as NSWindow's canBecomeKeyWindow (BOOL, no arguments).
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }

        // SAFETY: same signature as NSResponder's cancelOperation: (sender, no result).
        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _sender: Option<&AnyObject>) {
            if !panel::escape() {
                self.orderOut(None);
            }
        }

        // SAFETY: same signature as NSResponder's keyDown: (event, no result).
        #[unsafe(method(keyDown:))]
        fn key_down(&self, e: &NSEvent) {
            if !panel::key(e.keyCode()) {
                // SAFETY: NSWindow's own keyDown:, same argument.
                let _: () = unsafe { msg_send![super(self), keyDown: e] };
            }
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

/// One thing a control does. Rebuilt with every render; a control's tag indexes the list of its
/// surface (panel or main window).
#[derive(Clone, Debug)]
pub enum Act {
    Fix(Problem),
    Toggle(String, bool),
    Cancel,
    Release(String),
    Open,
    Refresh,
    Update,
    About,
    Settings,
    Quit,
    Page(Page),
    /// the round toolbar button left of Refresh: fold the sidebar away or back
    Sidebar,
    Select(String),
    Copy(String),
    OpenLog(String),
    // S8 Board
    CardMain(String),
    CardClose(String),
    OpenCard(String),
    OpenUrl(String),
    WatchInstall,
    AllDone,
    Stale(bool),
    // S15 Quota
    Keychain,
    // S16 Workers
    Check(String),
    CheckUpdates(String),
    PushApp(String),
    OpenUpdateSettings(String),
    CloseUpdates,
    // S20 update sheet
    UpdateCheck,
    UpdateClose(bool),
    Install,
    CancelInstall,
    // D4b: S5 Tools, S6 Settings, S7 Setup
    Screen(screens::Op),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Panel,
    Window,
}

/// Text fields by form and value, with the text each had at the last render.
pub type Fields = BTreeMap<(Form, Fk), (Retained<NSTextField>, String)>;

pub const PANEL_BASE: isize = 1_000;
pub const WINDOW_BASE: isize = 100_000;
/// Fixed tags of the main menu items.
const MENU: [(isize, fn() -> Act); 5] = [
    (1, || Act::Open),
    (2, || Act::Refresh),
    (3, || Act::Update),
    (4, || Act::About),
    (5, || Act::Settings),
];

pub struct Ui {
    pub item: Retained<NSStatusItem>,
    pub panel: Retained<Panel>,
    pub target: Retained<Target>,
    /// NSApplication holds its delegate weakly
    _delegate: Retained<AppDelegate>,
    pub win: Option<window::Win>,
    /// what the views draw: a copy of the shared Store from the last refresh or action
    pub store: Store,
    shared: SharedStore,
    /// asks the poll thread for a refresh now (panel opened)
    poke: Sender<()>,
    /// actions still running (switch, fix, refresh): their controls show a spinner
    pub pending: BTreeSet<String>,
    pub panel_acts: Vec<Act>,
    pub win_acts: Vec<Act>,
    /// S2 keyboard focus and the worker whose release waits for a confirm
    pub focus: Option<Entry>,
    pub releasing: Option<String>,
    pub page: Page,
    pub w_releasing: Option<String>,
    pub filter: Filter,
    pub sel: Option<String>,
    pub refresh_note: Option<String>,
    refresh_note_seq: u64,
    /// S8: all of today's done cards, and the stale-cards view (D-11)
    pub all_done: bool,
    pub stale: bool,
    /// S20 over the main window
    pub update_sheet: bool,
    /// S5/S6/S7 page state and drafts
    pub forms: Forms,
    /// text fields of the last render with the text they had then; reused so the one being typed
    /// in keeps its editor
    pub fields: RefCell<Fields>,
    /// `-open <page>` held until the first refresh lands (`release_open`)
    pending_open: Option<Page>,
}

/// The window takes its height once, when created (1.4.5), so `-open <page>` waits until the first
/// status or CLI error arrives; hands the page back once, then nothing.
fn release_open(pending: &mut Option<Page>, checking: bool) -> Option<Page> {
    if checking { None } else { pending.take() }
}

impl Ui {
    pub fn poke_now(&self) {
        let _ = self.poke.send(());
    }
}

thread_local! {
    pub static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

pub fn mtm() -> MainThreadMarker {
    MainThreadMarker::new().expect("UI code runs on the main thread")
}

/// Install stages are read every 500 ms while `sidekick update` runs (Swift `Update.swift`).
const STAGE_POLL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PollDue {
    refresh: bool,
    stage: bool,
    wait: Duration,
}

/// Poll-thread due checks: the regular status/board refresh follows `pollSeconds`, while an
/// installer's stage is read every 500 ms without stopping or delaying refresh (Swift
/// `Update.swift` runs `stageFromLog` in its own task while the Store keeps polling).
fn poll_due(
    since_refresh: Duration,
    since_stage: Duration,
    installing: bool,
    poll_seconds: u64,
) -> PollDue {
    let refresh_every = Duration::from_secs(poll_seconds);
    let refresh = since_refresh >= refresh_every;
    let stage = installing && since_stage >= STAGE_POLL;
    let to_refresh = refresh_every.saturating_sub(since_refresh);
    let to_stage = STAGE_POLL.saturating_sub(since_stage);
    let wait = if installing {
        to_refresh.min(to_stage)
    } else {
        to_refresh
    };
    PollDue {
        refresh,
        stage,
        wait,
    }
}

pub fn start(mtm: MainThreadMarker, store: Store, open: Option<String>, snapshot: Option<String>) {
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
    main_menu(mtm, &target);
    // SAFETY: a plain NSObject subclass without ivars; `init` is NSObject's.
    let delegate: Retained<AppDelegate> = unsafe { msg_send![AppDelegate::alloc(mtm), init] };
    NSApplication::sharedApplication(mtm).setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    let (poke, rx) = mpsc::channel::<()>();
    // readInstallResult found a result: S20 shows it once (Update.swift)
    let update_sheet = store.show_update;
    let demo = store.demo.is_some();
    let no_setup = demo || store.paths.config().exists();
    let copy = store.clone();
    let shared = SharedStore::with_publisher(
        store,
        Arc::new(|copy: Store| {
            static NEXT: Mutex<Option<Store>> = Mutex::new(None);
            if put_next(&NEXT, copy) {
                DispatchQueue::main().exec_async(|| {
                    let copy = NEXT.lock().unwrap().take();
                    if let Some(copy) = copy {
                        autoreleasepool(|_| show(copy));
                    }
                });
            }
        }),
    );
    let poll = shared.clone();
    UI.set(Some(Ui {
        item,
        panel: new_panel(mtm),
        target,
        _delegate: delegate,
        win: None,
        store: copy,
        shared,
        poke,
        pending: BTreeSet::new(),
        panel_acts: Vec::new(),
        win_acts: Vec::new(),
        focus: None,
        releasing: None,
        page: Page::Overview,
        w_releasing: None,
        filter: Filter::All,
        sel: None,
        refresh_note: None,
        refresh_note_seq: 0,
        all_done: false,
        stale: false,
        update_sheet,
        forms: Forms::default(),
        fields: RefCell::new(BTreeMap::new()),
        pending_open: None,
    }));
    UI.with_borrow(|u| u.as_ref().map(update_item));
    // Store.refresh on pollSeconds; while `sidekick update` runs, poll_install reads the stage
    // every 500 ms and refresh keeps its own interval; a poke (panel opened, action done) refreshes.
    std::thread::spawn(move || {
        let mut last_refresh: Option<Instant> = None;
        let mut last_stage: Option<Instant> = None;
        let refreshing = Arc::new(AtomicBool::new(false));
        loop {
            let now = Instant::now();
            let since =
                |t: Option<Instant>| t.map_or(Duration::MAX, |t| now.saturating_duration_since(t));
            let due = poll_due(
                since(last_refresh),
                since(last_stage),
                poll.installing(),
                poll.poll_seconds(),
            );
            if due.stage {
                poll.poll_install();
                last_stage = Some(Instant::now());
            }
            if due.refresh && !refreshing.load(Ordering::SeqCst) {
                refreshing.store(true, Ordering::SeqCst);
                last_refresh = Some(Instant::now());
                let r = poll.clone();
                let flag = refreshing.clone();
                std::thread::spawn(move || {
                    r.refresh();
                    flag.store(false, Ordering::SeqCst);
                });
            }
            for n in poll.take_outgoing() {
                post_notification(&n.id, &n.title, &n.body);
            }
            let now = Instant::now();
            let since =
                |t: Option<Instant>| t.map_or(Duration::MAX, |t| now.saturating_duration_since(t));
            let mut wait = poll_due(
                since(last_refresh),
                since(last_stage),
                poll.installing(),
                poll.poll_seconds(),
            )
            .wait;
            if refreshing.load(Ordering::SeqCst) {
                wait = Duration::from_millis(100);
            }
            wait = wait.min(Duration::from_millis(500));
            match rx.recv_timeout(wait) {
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
                Ok(()) => {
                    while rx.try_recv().is_ok() {}
                    last_refresh = None;
                }
            }
        }
    });
    // review without Screen Recording: `-demo <scene> -snapshot <file.png>` draws the surface `-open`
    // names itself after 3 s (cacheDisplay, window frame included), then quits (Swift App.swift)
    if let (true, Some(path)) = (demo, snapshot) {
        let what = open.clone();
        let when = DispatchTime::try_from(Duration::from_secs(3)).expect("3 s");
        let _ = DispatchQueue::main().after(when, move || {
            if !self::snapshot(what.as_deref(), &path) {
                eprintln!(
                    "sidekick: no {} to snapshot",
                    what.as_deref().unwrap_or("window")
                );
                std::process::exit(1);
            }
            // terminate: waits forever while the S20 sheet is attached; a demo holds nothing to
            // clean up (no CLI, no caffeinate) and the PNG is already written
            std::process::exit(0);
        });
    }
    // review/screenshots: `-open ringkasan|riwayat|…|setup|about|menu|update` opens that surface at launch
    DispatchQueue::main().exec_async(move || match open.as_deref() {
        None if update_sheet => window::open(None),
        // AFD §4: no config = S7 at once
        None if !no_setup => window::open(Some(Page::Setup)),
        None => {}
        Some("menu") => panel::toggle(),
        Some("about") => about(self::mtm()),
        Some("update") => perform(Surface::Window, Act::Update),
        Some(p) => {
            let page = Page::parse(p).unwrap_or(Page::Overview);
            let now = UI.with_borrow_mut(|u| {
                let u = u.as_mut()?;
                u.pending_open = Some(page);
                release_open(&mut u.pending_open, u.store.checking())
            });
            if let Some(p) = now {
                window::open(Some(p));
            }
        }
    });
}

/// `-snapshot`: S2 for `menu`, the S20 sheet for `update`, the About panel for `about`, else the
/// main window with its frame. False = nothing on screen to draw or the file was not written.
fn snapshot(open: Option<&str>, path: &str) -> bool {
    let mtm = mtm();
    let view = match open {
        Some("about") => NSApplication::sharedApplication(mtm)
            .windows()
            .iter()
            .find(|w| w.isVisible() && w.isKindOfClass(<NSPanel as objc2::ClassType>::class()))
            .and_then(|w| w.contentView())
            // SAFETY: the content view's superview is the window's frame view, read on the main thread.
            .and_then(|c| unsafe { c.superview() }),
        _ => UI.with_borrow(|u| {
            let u = u.as_ref()?;
            match open {
                Some("menu") => u.panel.contentView(),
                Some("update") => u.win.as_ref()?.sheet.contentView(),
                // SAFETY: as above, the frame view (titlebar included).
                _ => unsafe { u.win.as_ref()?.win.contentView()?.superview() },
            }
        }),
    };
    let Some(v) = view else { return false };
    v.layoutSubtreeIfNeeded();
    let b = v.bounds();
    let Some(rep) = v.bitmapImageRepForCachingDisplayInRect(b) else {
        return false;
    };
    v.cacheDisplayInRect_toBitmapImageRep(b, &rep);
    // SAFETY: an empty property dictionary is valid for PNG.
    let png = unsafe {
        rep.representationUsingType_properties(
            objc2_app_kit::NSBitmapImageFileType::PNG,
            &NSDictionary::new(),
        )
    };
    png.is_some_and(|d| d.writeToFile_atomically(&ns(path), true))
}

/// Leaves `copy` for the main thread in place of one it has not drawn yet; true = nothing was
/// waiting, so a draw must be queued. A poll publishes about 6 copies: drawn one by one on a busy
/// Mac they queue up, and AppKit frees the replaced pages only once the whole queue is empty.
fn put_next<T>(next: &Mutex<Option<T>>, copy: T) -> bool {
    next.lock().unwrap().replace(copy).is_none()
}

fn show(mut copy: Store) {
    let open = UI.with_borrow_mut(|u| {
        let u = u.as_mut()?;
        // History marks failures seen on the UI copy at once; a copy taken before must not undo it
        copy.seen_failures_at = copy.seen_failures_at.max(u.store.seen_failures_at);
        u.store = copy;
        let sel = if u.sel.is_none() && u.filter == Filter::All {
            pick_default(&u.store.history)
        } else {
            visible_selection(&u.store.history, u.filter, u.sel.as_deref())
        };
        u.sel = sel;
        if u.page == Page::Settings {
            screens::settings_follow(u);
        }
        update_item(u);
        release_open(&mut u.pending_open, u.store.checking())
    });
    render_all();
    if let Some(p) = open {
        window::open(Some(p));
    }
}

pub fn render_all() {
    panel::render_if_visible();
    window::render_if_visible();
}

/// Runs `job` on the shared Store off the main thread; `key` marks the controls busy meanwhile.
pub fn bg(key: String, job: impl FnOnce(SharedStore) + Send + 'static, after: Option<fn()>) {
    bg_min(key, job, after, Duration::ZERO);
}

fn bg_min(
    key: String,
    job: impl FnOnce(SharedStore) + Send + 'static,
    after: Option<fn()>,
    min_busy: Duration,
) {
    let started = Instant::now();
    let Some(shared) = UI.with_borrow_mut(|u| {
        let u = u.as_mut()?;
        if !claim_pending(&mut u.pending, &key) {
            return None;
        }
        Some(u.shared.clone())
    }) else {
        return;
    };
    render_all();
    std::thread::spawn(move || {
        job(shared.clone());
        shared.publish();
        let delay = min_busy.saturating_sub(started.elapsed());
        DispatchQueue::main().exec_async(move || {
            if delay.is_zero() {
                UI.with_borrow_mut(|u| u.as_mut().map(|u| u.pending.remove(&key)));
                render_all();
                if let Some(f) = after {
                    f();
                }
            } else {
                let finish = move || {
                    UI.with_borrow_mut(|u| u.as_mut().map(|u| u.pending.remove(&key)));
                    match after {
                        Some(f) => f(),
                        None => render_all(),
                    }
                };
                match DispatchTime::try_from(delay) {
                    Ok(when) => {
                        let _ = DispatchQueue::main().after(when, finish);
                    }
                    Err(()) => finish(),
                }
            }
        });
    });
}

/// `bg` whose job returns a result: the job uses SharedStore lock-short methods, `then_publish`
/// queues its snapshot in mutation order, and `done` gets the result on the main thread.
pub fn bg_then<R: Send + 'static>(
    key: String,
    job: impl FnOnce(SharedStore) -> R + Send + 'static,
    done: impl FnOnce(R) + Send + 'static,
) {
    let Some(shared) = UI.with_borrow_mut(|u| {
        let u = u.as_mut()?;
        if !claim_pending(&mut u.pending, &key) {
            return None;
        }
        Some(u.shared.clone())
    }) else {
        return;
    };
    render_all();
    std::thread::spawn(move || {
        let r = shared.then_publish(job);
        DispatchQueue::main().exec_async(move || {
            UI.with_borrow_mut(|u| u.as_mut().map(|u| u.pending.remove(&key)));
            done(r);
            render_all();
        });
    });
}

/// History opened: failures count as seen, on the copy now and on the shared Store.
pub fn mark_failures_seen() {
    let shared = UI.with_borrow_mut(|u| {
        let u = u.as_mut()?;
        u.store.mark_failures_seen();
        Some(u.shared.clone())
    });
    if let Some(s) = shared {
        std::thread::spawn(move || s.mark_failures_seen());
    }
}

fn act_tag(tag: isize) {
    let found = UI.with_borrow(|u| {
        let u = u.as_ref()?;
        if tag >= WINDOW_BASE {
            let a = u.win_acts.get((tag - WINDOW_BASE) as usize)?;
            Some((Surface::Window, a.clone()))
        } else if tag >= PANEL_BASE {
            let a = u.panel_acts.get((tag - PANEL_BASE) as usize)?;
            Some((Surface::Panel, a.clone()))
        } else {
            let f = MENU.iter().find(|(t, _)| *t == tag)?.1;
            Some((Surface::Window, f()))
        }
    });
    if let Some((s, a)) = found {
        perform(s, a);
    }
}

pub fn with_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with_borrow_mut(|u| u.as_mut().map(f))
}

fn win_act(tag: isize) -> Option<Act> {
    UI.with_borrow(|u| {
        u.as_ref()?
            .win_acts
            .get(usize::try_from(tag - WINDOW_BASE).ok()?)
            .cloned()
    })
}

fn switch_key(name: &str, on: bool) -> String {
    Store::pending_key(&["switch", name, if on { "on" } else { "off" }])
}

fn set_worker(name: String, on: bool) {
    bg(
        switch_key(&name, on),
        move |s| {
            if let Some(w) = s.worker(&name) {
                s.set_worker(&w, on);
            }
        },
        None,
    );
}

pub fn refresh_now() {
    UI.with_borrow_mut(|u| {
        if let Some(u) = u.as_mut() {
            u.refresh_note = None;
            u.refresh_note_seq += 1;
        }
    });
    // U134: the button answers for at least 0.6 s, then shows "Checked hh:mm" briefly.
    bg_min(
        REFRESH.into(),
        |s| s.refresh(),
        Some(refresh_done),
        Duration::from_millis(600),
    );
}

fn refresh_done() {
    let Some(seq) = UI.with_borrow_mut(|u| {
        let u = u.as_mut()?;
        u.refresh_note_seq += 1;
        let seq = u.refresh_note_seq;
        let at = u.store.checked_at.unwrap_or_else(|| u.store.now());
        u.refresh_note = Some(tf("Checked %@", &[&hm(at)]));
        Some(seq)
    }) else {
        return;
    };
    render_all();
    if let Ok(when) = DispatchTime::try_from(Duration::from_millis(2500)) {
        let _ = DispatchQueue::main().after(when, move || {
            let cleared = UI.with_borrow_mut(|u| {
                let u = u.as_mut()?;
                if u.refresh_note_seq != seq {
                    return None;
                }
                u.refresh_note = None;
                Some(())
            });
            if cleared.is_some() {
                render_all();
            }
        });
    }
}

/// A page on screen reads its own data once (Swift `.task` on BoardPage, QuotaPage, WorkersPage);
/// the poll thread keeps it fresh after that.
pub fn load_page(p: Page) {
    match p {
        Page::Board => bg("board".into(), |s| s.load_board(true, false), None),
        Page::Quota => bg("quota".into(), |s| s.load_quota(false), None),
        Page::Workers => bg("health".into(), |s| s.load_health(true), None),
        Page::Tools => screens::tools_open(),
        Page::Settings => screens::settings_open(),
        Page::Setup => screens::setup_open(),
        _ => {}
    }
}

fn worker_job(
    key: String,
    name: String,
    job: impl FnOnce(&SharedStore, &sidekick_app::model::Worker) + Send + 'static,
) {
    bg(
        key,
        move |s| {
            if let Some(w) = s.worker(&name) {
                job(&s, &w);
            }
        },
        None,
    );
}

fn poke() {
    UI.with_borrow(|u| u.as_ref().map(Ui::poke_now));
}

pub fn perform(s: Surface, a: Act) {
    let mtm = mtm();
    match a {
        Act::Fix(p) => match (fix_key(&p), p.args) {
            (None, _) => window::open(Some(Page::Setup)),
            (Some(key), Some(args)) => bg(
                key,
                move |st| {
                    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                    st.act(&refs);
                },
                None,
            ),
            _ => refresh_now(),
        },
        Act::Toggle(name, true) => set_worker(name, true),
        Act::Toggle(name, false) => {
            with_ui(|u| match s {
                Surface::Panel => {
                    u.releasing = Some(name);
                    u.focus = Some(Entry::Release);
                }
                Surface::Window => u.w_releasing = Some(name),
            });
            render_all();
        }
        Act::Cancel | Act::Release(_) => {
            with_ui(|u| match s {
                Surface::Panel => {
                    let name = u.releasing.take();
                    u.focus = name
                        .and_then(|n| u.store.workers().iter().position(|w| w.name == n))
                        .map(Entry::Worker);
                }
                Surface::Window => u.w_releasing = None,
            });
            if let Act::Release(name) = a {
                set_worker(name, false);
            } else {
                render_all();
            }
        }
        Act::Open => window::open(None),
        Act::Refresh => refresh_now(),
        // A45: S20 over the main window, then one check (a request: no --auto)
        Act::Update => {
            with_ui(|u| u.update_sheet = true);
            window::open(None);
            bg(update::CHECK.into(), |st| st.load_update(true), None);
        }
        Act::UpdateCheck => bg(update::CHECK.into(), |st| st.load_update(true), None),
        Act::UpdateClose(later) => {
            with_ui(|u| u.update_sheet = false);
            if later {
                bg("update later".into(), |st| st.set_update_later(), None);
            }
            window::render_if_visible();
        }
        Act::Install => {
            let latest = UI.with_borrow(|u| {
                u.as_ref()
                    .and_then(|u| u.store.update.as_ref()?.latest.clone())
            });
            // DBD §15: replaces the running app, so it asks first; Cancel is the default
            if pages::confirm(
                &tf("Install Sidekick %@?", &[&latest.unwrap_or_default()]),
                &t(
                    "Sidekick quits and opens again with the new version. The current app is kept as Sidekick.app.old, so you can go back.",
                ),
                &t("Install"),
            ) {
                // the poll thread follows the stages every 500 ms once it sees the installer
                bg(
                    "update install".into(),
                    |st| st.install_update(),
                    Some(poke),
                );
            }
        }
        Act::CancelInstall => bg("update cancel".into(), |st| st.cancel_install(), None),
        Act::CardMain(id) => pages::card_main(&id),
        Act::CardClose(id) => pages::card_close(&id),
        Act::OpenCard(id) => pages::open_card(&id),
        Act::OpenUrl(url) => pages::open_https(&url),
        Act::WatchInstall => bg(pages::WATCH.into(), |s| s.watch_install(), None),
        Act::AllDone => {
            with_ui(|u| u.all_done = true);
            window::render_if_visible();
        }
        Act::Stale(on) => {
            with_ui(|u| u.stale = on);
            window::render_if_visible();
        }
        Act::Keychain => bg("quota keychain".into(), |s| s.load_quota(true), None),
        Act::Check(name) => bg(
            Store::pending_key(&["check", &name]),
            move |s| s.act(&["check", &name]),
            None,
        ),
        Act::CheckUpdates(name) => {
            worker_job(format!("updates {name}"), name, |s, w| s.check_updates(w))
        }
        Act::PushApp(name) => {
            let (title, have, app) = UI
                .with_borrow(|u| {
                    let u = u.as_ref()?;
                    let w = u.store.status.as_ref()?.worker(&name)?;
                    let have = u.store.health.get(&name).and_then(|h| h.app.clone());
                    Some((
                        w.title().to_string(),
                        have.unwrap_or_else(|| "?".into()),
                        u.store.app_version.clone(),
                    ))
                })
                .unwrap_or_default();
            if pages::confirm(
                &tf("Update the Sidekick app on %@?", &[&title]),
                &tf(
                    "Version %@ is replaced by %@ from this Mac. The old app is kept next to it, so you can go back.",
                    &[&have, &app],
                ),
                &t("Update app"),
            ) {
                worker_job(format!("updates push {name}"), name, |s, w| s.push_app(w));
            }
        }
        Act::OpenUpdateSettings(name) => bg(
            format!("settings {name}"),
            move |s| s.open_update_settings(&name),
            None,
        ),
        Act::CloseUpdates => bg("close updates".into(), |s| s.close_updates(), None),
        Act::About => about(mtm),
        Act::Settings => window::open(Some(Page::Settings)),
        Act::Quit => NSApplication::sharedApplication(mtm).terminate(None),
        Act::Page(p) => window::open(Some(p)),
        Act::Sidebar => window::toggle_sidebar(),
        Act::Select(id) => {
            with_ui(|u| u.sel = Some(id));
            window::render_if_visible();
        }
        Act::Copy(cmd) => {
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            // SAFETY: NSPasteboardTypeString is an immutable static.
            pb.setString_forType(&ns(&cmd), unsafe { NSPasteboardTypeString });
        }
        Act::OpenLog(path) => {
            NSWorkspace::sharedWorkspace().openURL(&NSURL::fileURLWithPath(&ns(&path)));
        }
        Act::Screen(op) => screens::perform(op),
    }
}

/// The CLI the app runs, as `sidekick version` tells it; a demo shows its own version (the app and
/// its CLI ship together). Local and quick: `version` reads no config and no network.
fn about_cli(st: &Store) -> String {
    if st.demo.is_some() {
        return format!("CLI {}", st.app_version);
    }
    match st
        .paths
        .run_cli_with_timeout(&["version"], None, &[], &[0], Some(Duration::from_secs(2)))
    {
        Ok(d) => format!(
            "CLI {}",
            sidekick_app::workers::cli_version(&d).unwrap_or_else(|| "?".into())
        ),
        Err(e) => e,
    }
}

/// macOS's own About panel: name, icon and version from Info.plist; the CLI version and the
/// credits as README §Credits.
pub fn about(mtm: MainThreadMarker) {
    let cli = UI.with_borrow(|u| {
        let u = u.as_ref()?;
        u.panel.orderOut(None);
        Some(about_cli(&u.store))
    });
    let lines = [
        cli.unwrap_or_default(),
        t("Made by Bruno + @Air_Buddy"),
        t("Built with Hermes Agent"),
        // README keeps this line in English in both languages; U+00A0 keeps each name on one line
        "Powered by PerumNet\u{00A0}Labs by PerumNet\u{00A0}Enterprise".to_string(),
    ];
    let s = NSMutableAttributedString::from_nsstring(&ns(&lines.join("\n")));
    let p = NSMutableParagraphStyle::new();
    p.setAlignment(NSTextAlignment::Center);
    let all = NSRange::new(0, s.length());
    // SAFETY: each attribute key is an immutable static and each value has the type its key wants.
    unsafe {
        s.addAttribute_value_range(NSFontAttributeName, &NSFont::systemFontOfSize(11.0), all);
        s.addAttribute_value_range(NSForegroundColorAttributeName, &NSColor::labelColor(), all);
        s.addAttribute_value_range(NSParagraphStyleAttributeName, &p, all);
        for (word, url) in [
            ("@Air_Buddy", "https://www.instagram.com/air_buddy/"),
            (
                "Hermes Agent",
                "https://github.com/NousResearch/hermes-agent",
            ),
            ("PerumNet\u{00A0}Labs", "https://labs.perumnet.id"),
            (
                "PerumNet\u{00A0}Enterprise",
                "https://enterprise.perumnet.id",
            ),
        ] {
            let r = s.string().rangeOfString(&ns(word));
            if let (true, Some(u)) = (r.length > 0, NSURL::URLWithString(&ns(url))) {
                s.addAttribute_value_range(NSLinkAttributeName, &u, r);
            }
        }
    }
    let app = NSApplication::sharedApplication(mtm);
    app.activate();
    // SAFETY: the credits key is an immutable static; its value is an attributed string.
    unsafe {
        let opts = NSDictionary::<NSString, AnyObject>::from_slices(
            &[NSAboutPanelOptionCredits],
            &[&*s as &AnyObject],
        );
        app.orderFrontStandardAboutPanelWithOptions(&opts);
    }
}

fn main_menu(mtm: MainThreadMarker, target: &Target) {
    let item = |title: &str, action: Sel, key: &str, tag: Option<isize>| {
        // SAFETY: a fresh NSMenuItem with a selector the target (or the responder chain) answers.
        let i = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &ns(title),
                Some(action),
                &ns(key),
            )
        };
        if let Some(tag) = tag {
            i.setTag(tag);
            // SAFETY: the target lives in UI for the whole run.
            unsafe { i.setTarget(Some(target)) };
        }
        i
    };
    let m = NSMenu::initWithTitle(NSMenu::alloc(mtm), &ns("Sidekick"));
    for i in [
        item(&t("About Sidekick"), sel!(act:), "", Some(4)),
        item(&t("Check for Updates…"), sel!(act:), "", Some(3)),
        NSMenuItem::separatorItem(mtm),
        item(&t("Settings…"), sel!(act:), ",", Some(5)),
        NSMenuItem::separatorItem(mtm),
        item(&t("Open Sidekick"), sel!(act:), "o", Some(1)),
        item(&t("Refresh"), sel!(act:), "r", Some(2)),
        item(&t("Close"), sel!(performClose:), "w", None),
        NSMenuItem::separatorItem(mtm),
        item(&t("Quit"), sel!(terminate:), "q", None),
    ] {
        m.addItem(&i);
    }
    let top = NSMenu::initWithTitle(NSMenu::alloc(mtm), &ns(""));
    let app_item = NSMenuItem::new(mtm);
    app_item.setSubmenu(Some(&m));
    top.addItem(&app_item);
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&top));
}

fn new_panel(mtm: MainThreadMarker) -> Retained<Panel> {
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
    p.setTitle(&ns("Sidekick"));
    p.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    p
}

/// Glyph, a red "!" when there is a problem (DBD §5 S1), the running job count, one VoiceOver label.
fn update_item(u: &Ui) {
    let Some(b) = u.item.button(mtm()) else {
        return;
    };
    let s = &u.store;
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
        title.appendAttributedString(&attributed(
            &format!(" {}", s.job_count()),
            &digits(size),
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

// ---- drawing helpers shared by the panel and the window ----

pub fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

pub fn color(hex: u32) -> Retained<NSColor> {
    let c = |s: u32| ((hex >> s) & 255) as f64 / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(c(16), c(8), c(0), 1.0)
}

#[derive(Clone, Copy)]
pub enum Wt {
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

pub fn font(size: f64, w: Wt) -> Retained<NSFont> {
    NSFont::systemFontOfSize_weight(size, weight(w))
}

/// Numbers that keep their width (counts, times).
pub fn digits(size: f64) -> Retained<NSFont> {
    NSFont::monospacedDigitSystemFontOfSize_weight(size, weight(Wt::Regular))
}

pub fn digits_w(size: f64, w: Wt) -> Retained<NSFont> {
    NSFont::monospacedDigitSystemFontOfSize_weight(size, weight(w))
}

/// Commands.
pub fn mono(size: f64) -> Retained<NSFont> {
    NSFont::monospacedSystemFontOfSize_weight(size, weight(Wt::Regular))
}

pub fn attributed(text: &str, f: &NSFont, c: &NSColor) -> Retained<NSAttributedString> {
    // SAFETY: the attribute keys are immutable statics, and each value has the type its key wants.
    unsafe {
        let attrs = NSDictionary::<NSString, AnyObject>::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[f as &AnyObject, c as &AnyObject],
        );
        NSAttributedString::new_with_attributes(&ns(text), &attrs)
    }
}

/// Runs of text in their own font and colour, as one string.
pub fn runs(parts: &[(&str, &NSFont, &NSColor)]) -> Retained<NSMutableAttributedString> {
    let s = NSMutableAttributedString::new();
    for (text, f, c) in parts {
        s.appendAttributedString(&attributed(text, f, c));
    }
    s
}

pub fn is_dark(mtm: MainThreadMarker) -> bool {
    NSApplication::sharedApplication(mtm)
        .effectiveAppearance()
        .name()
        .to_string()
        .contains("Dark")
}

pub fn frame(v: &NSView, x: f64, y: f64, w: f64, h: f64) {
    v.setFrame(NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)));
}

pub fn put(parent: &NSView, v: &NSView, x: f64, y: f64, w: f64, h: f64) {
    frame(v, x, y, w, h);
    parent.addSubview(v);
}

/// A new container in `v` for one render; the last render's leaves with everything in it. On
/// macOS 27 a view keeps an `NSKeyValueDependency` per subview it ever had, until it is freed
/// itself: refilling the views that live as long as the window grew the app to 12 GB
/// (app/tools/memory.sh).
pub fn fresh(v: &NSView, w: f64, h: f64) -> Retained<Flip> {
    for s in v.subviews().iter() {
        s.removeFromSuperview();
    }
    let page = Flip::new(mtm());
    put(v, &page, 0.0, 0.0, w, h);
    page
}

/// What one render needs: the copy to draw, the tokens, and the list the controls' tags index.
pub struct Cx<'a> {
    pub mtm: MainThreadMarker,
    pub st: &'a Store,
    pub th: &'static Tokens,
    pub dark: bool,
    target: &'a Target,
    pending: &'a BTreeSet<String>,
    pub acts: Vec<Act>,
    base: isize,
    fields: &'a RefCell<Fields>,
    /// text fields this render placed; the window drops the others afterwards
    pub used: Vec<(Form, Fk)>,
}

impl<'a> Cx<'a> {
    pub fn new(u: &'a Ui, base: isize) -> Cx<'a> {
        let mtm = mtm();
        let dark = is_dark(mtm);
        Cx {
            mtm,
            st: &u.store,
            th: tokens(dark),
            dark,
            target: &u.target,
            pending: &u.pending,
            acts: Vec::new(),
            base,
            fields: &u.fields,
            used: Vec::new(),
        }
    }

    /// Text field `key`, reused from the last render. The one being typed in is left as it is;
    /// the others get the text `sync` asks for (a Revert, a moved worker). Whatever changes the
    /// text (keys, paste, VoiceOver) is read back before the next render (`screens::harvest`).
    pub fn field(
        &mut self,
        key: (Form, Fk),
        placeholder: &str,
        ax: &str,
        f: &NSFont,
        secure: bool,
        sync: impl FnOnce(&str) -> Option<String>,
    ) -> Retained<NSTextField> {
        let cached = self.fields.borrow().get(&key).map(|(f, _)| f.clone());
        let fld = cached.unwrap_or_else(|| {
            let fld: Retained<NSTextField> = if secure {
                Retained::into_super(NSSecureTextField::new(self.mtm))
            } else {
                NSTextField::new(self.mtm)
            };
            fld.setPlaceholderString(Some(&ns(placeholder)));
            fld.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
            if let Some(c) = fld.cell() {
                c.setScrollable(true);
            }
            // SAFETY: the target lives in UI for the whole run, longer than any field.
            unsafe { fld.setDelegate(Some(ProtocolObject::from_ref(self.target))) };
            fld
        });
        if fld.currentEditor().is_none()
            && let Some(s) = sync(&fld.stringValue().to_string())
        {
            fld.setStringValue(&ns(&s));
        }
        fld.setFont(Some(f));
        fld.setAccessibilityLabel(Some(&ns(ax)));
        self.fields
            .borrow_mut()
            .insert(key, (fld.clone(), fld.stringValue().to_string()));
        self.used.push(key);
        fld
    }

    /// Pop-up menu (`Picker` in a Form); the picked index goes to `a` through `value:`.
    pub fn popup(
        &mut self,
        items: &[String],
        sel: usize,
        ax: &str,
        a: Act,
    ) -> Retained<NSPopUpButton> {
        let p = NSPopUpButton::initWithFrame_pullsDown(
            NSPopUpButton::alloc(self.mtm),
            NSRect::ZERO,
            false,
        );
        for i in items {
            p.addItemWithTitle(&ns(i));
        }
        p.selectItemAtIndex(sel as isize);
        p.setAccessibilityLabel(Some(&ns(ax)));
        self.wire_sel(&p, a, sel!(value:));
        p
    }

    /// `Stepper` from `min` to `max`; the new value goes to `a` through `value:`. VoiceOver reads
    /// `ax` and `said` (the value with its unit).
    #[allow(clippy::too_many_arguments)]
    pub fn stepper(
        &mut self,
        min: i64,
        max: i64,
        step: i64,
        v: i64,
        ax: &str,
        said: &str,
        a: Act,
    ) -> Retained<NSStepper> {
        let s = NSStepper::new(self.mtm);
        s.setMinValue(min as f64);
        s.setMaxValue(max as f64);
        s.setIncrement(step as f64);
        s.setValueWraps(false);
        s.setIntegerValue(v as isize);
        s.setAccessibilityLabel(Some(&ns(ax)));
        s.setAccessibilityValueDescription(Some(&ns(said)));
        self.wire_sel(&s, a, sel!(value:));
        s
    }

    /// Segmented picker whose picked segment goes to `a` through `value:`.
    pub fn picker(
        &mut self,
        labels: &[String],
        selected: usize,
        ax: &str,
        a: Act,
    ) -> Retained<objc2_app_kit::NSSegmentedControl> {
        let c = self.segmented(labels, selected);
        c.setAccessibilityLabel(Some(&ns(ax)));
        self.wire_sel(&c, a, sel!(value:));
        c
    }

    pub fn busy(&self, key: &str) -> bool {
        self.pending.contains(key)
    }

    /// Any running action whose key starts with `prefix`.
    pub fn busy_any(&self, prefix: &str) -> bool {
        self.pending.iter().any(|k| k.starts_with(prefix))
    }

    pub fn wire(&mut self, c: &NSControl, a: Act) {
        self.wire_sel(c, a, sel!(act:));
    }

    fn wire_sel(&mut self, c: &NSControl, a: Act, action: Sel) {
        self.acts.push(a);
        c.setTag(self.base + self.acts.len() as isize - 1);
        // SAFETY: the target lives in UI for the whole run; each of its actions takes the sender.
        unsafe {
            c.setTarget(Some(self.target));
            c.setAction(Some(action));
        }
    }

    /// Single line, cut with "…" at the end.
    pub fn label(&self, s: &str, f: &NSFont, c: u32) -> Retained<NSTextField> {
        let l = NSTextField::labelWithString(&ns(s), self.mtm);
        l.setFont(Some(f));
        l.setTextColor(Some(&color(c)));
        l.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        l
    }

    /// Wrapping text of width `w`; returns the label and its height.
    pub fn wrap(&self, s: &str, f: &NSFont, c: u32, w: f64) -> (Retained<NSTextField>, f64) {
        let l = NSTextField::wrappingLabelWithString(&ns(s), self.mtm);
        l.setFont(Some(f));
        l.setTextColor(Some(&color(c)));
        l.setPreferredMaxLayoutWidth(w);
        l.setSelectable(false);
        let h = l.sizeThatFits(NSSize::new(w, 10_000.0)).height.ceil();
        (l, h)
    }

    pub fn text_w(&self, l: &NSTextField) -> f64 {
        l.sizeThatFits(NSSize::new(10_000.0, 100.0)).width.ceil()
    }

    pub fn boxed(&self, fill: u32, radius: f64) -> Retained<NSBox> {
        let b = NSBox::new(self.mtm);
        b.setBoxType(NSBoxType::Custom);
        b.setTitlePosition(NSTitlePosition::NoTitle);
        b.setBorderWidth(0.0);
        b.setCornerRadius(radius);
        b.setFillColor(&color(fill));
        b
    }

    /// Visible keyboard focus: a 2 pt ring in the token accent (review v3 S2-d).
    pub fn ring(&self, parent: &NSView, x: f64, y: f64, w: f64, h: f64, radius: f64) {
        let b = self.boxed(0, radius);
        b.setFillColor(&NSColor::clearColor());
        b.setBorderWidth(2.0);
        b.setBorderColor(&color(self.th.accent));
        put(parent, &b, x, y, w, h);
    }

    /// Rounded surface panel with a hairline border (`Panel` in Window.swift); frame set by caller.
    pub fn panel_bg(&self, parent: &NSView) -> Retained<NSBox> {
        let b = self.boxed(self.th.surface, 10.0);
        b.setBorderWidth(1.0);
        b.setBorderColor(&color(self.th.line));
        parent.addSubview(&b);
        b
    }

    pub fn hair(&self, parent: &NSView, x: f64, y: f64, w: f64) {
        put(parent, &self.boxed(self.th.line, 0.0), x, y, w, 1.0);
    }

    /// A push button; `prominent` = filled with the accent like borderedProminent.
    pub fn button(&mut self, title: &str, a: Act, prominent: bool) -> Retained<NSButton> {
        let t = ns(title);
        // SAFETY: no target or action yet; `wire` sets both.
        let b = unsafe { NSButton::buttonWithTitle_target_action(&t, None, None, self.mtm) };
        if prominent {
            b.setBezelColor(Some(&color(accent_fill(self.dark))));
        }
        self.wire(&b, a);
        b
    }

    /// Natural width of a push button.
    pub fn button_w(&self, b: &NSButton) -> f64 {
        b.sizeThatFits(NSSize::new(1000.0, 100.0)).width.ceil()
    }

    pub fn spinner(&self, parent: &NSView, x: f64, y: f64) {
        let p = NSProgressIndicator::new(self.mtm);
        p.setStyle(NSProgressIndicatorStyle::Spinning);
        p.setControlSize(NSControlSize::Small);
        put(parent, &p, x, y, 16.0, 16.0);
        // SAFETY: startAnimation: takes an optional sender.
        unsafe { p.startAnimation(None) };
    }

    /// SF Symbol tinted with a token, hidden from VoiceOver (the text next to it says it).
    pub fn symbol(&self, parent: &NSView, name: &str, size: f64, c: u32, x: f64, y: f64) {
        let Some(img) = symbol_image(name, size) else {
            return;
        };
        let v = NSImageView::imageViewWithImage(&img, self.mtm);
        v.setContentTintColor(Some(&color(c)));
        v.setAccessibilityElement(false);
        put(parent, &v, x, y, size + 4.0, size + 4.0);
    }

    /// Drawn switch plus a transparent checkbox over it: the click target (>= 28 pt) and what
    /// VoiceOver reads (a checkbox with the switch state, T6).
    #[allow(clippy::too_many_arguments)]
    pub fn switch(
        &mut self,
        parent: &NSView,
        x: f64,
        y: f64,
        on: bool,
        big: bool,
        label: &str,
        help: &str,
        a: Act,
    ) -> (f64, f64) {
        let (shapes, w, h) = canvas::switch(on, big, self.dark, self.th);
        put(parent, &Canvas::new(self.mtm, w, h, shapes), x, y, w, h);
        // SAFETY: no target or action yet; `wire` sets both.
        let b = unsafe { NSButton::buttonWithTitle_target_action(&ns(""), None, None, self.mtm) };
        b.setButtonType(NSButtonType::Switch);
        b.setTransparent(true);
        b.setState(if on {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        b.setAccessibilityLabel(Some(&ns(label)));
        b.setAccessibilityHelp(Some(&ns(help)));
        self.wire(&b, a);
        let (hw, hh) = (w.max(44.0), h.max(28.0));
        put(
            parent,
            &b,
            x + w / 2.0 - hw / 2.0,
            y + h / 2.0 - hh / 2.0,
            hw,
            hh,
        );
        (w, h)
    }

    /// Borderless button over a row or item: click target with its own VoiceOver label.
    #[allow(clippy::too_many_arguments)]
    pub fn hit(
        &mut self,
        parent: &NSView,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        label: &str,
        a: Act,
    ) -> Retained<NSButton> {
        // SAFETY: no target or action yet; `wire` sets both.
        let b = unsafe { NSButton::buttonWithTitle_target_action(&ns(""), None, None, self.mtm) };
        b.setTransparent(true);
        b.setAccessibilityLabel(Some(&ns(label)));
        self.wire(&b, a);
        put(parent, &b, x, y, w, h);
        b
    }

    pub fn segmented(
        &self,
        labels: &[String],
        selected: usize,
    ) -> Retained<objc2_app_kit::NSSegmentedControl> {
        let l: Vec<Retained<NSString>> = labels.iter().map(|s| ns(s)).collect();
        let arr = NSArray::from_retained_slice(&l);
        // SAFETY: the target lives in UI for the whole run; filter: takes the sender.
        let c = unsafe {
            objc2_app_kit::NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                &arr,
                objc2_app_kit::NSSegmentSwitchTracking::SelectOne,
                Some(self.target),
                Some(sel!(filter:)),
                self.mtm,
            )
        };
        c.setSelectedSegment(selected as isize);
        c
    }
}

/// SF Symbol image at `size`, shared by labels and the window Refresh button.
pub fn symbol_image(name: &str, size: f64) -> Option<Retained<NSImage>> {
    symbol_w(name, size, Wt::Semibold)
}

/// SF Symbol drawn in `c` itself (not a template), for views that draw their image by hand.
pub fn symbol_tinted(name: &str, size: f64, w: Wt, c: u32) -> Option<Retained<NSImage>> {
    let img = NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(name), None)?;
    let cfg = NSImageSymbolConfiguration::configurationWithPointSize_weight(size, weight(w))
        .configurationByApplyingConfiguration(
            &NSImageSymbolConfiguration::configurationWithPaletteColors(
                &NSArray::from_retained_slice(&[color(c)]),
            ),
        );
    img.imageWithSymbolConfiguration(&cfg)
}

fn symbol_w(name: &str, size: f64, w: Wt) -> Option<Retained<NSImage>> {
    let img = NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(name), None)?;
    let cfg = NSImageSymbolConfiguration::configurationWithPointSize_weight(size, weight(w));
    Some(img.imageWithSymbolConfiguration(&cfg).unwrap_or(img))
}

/// The system's Reduce motion setting: no fades, no sliding sidebar.
pub fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// One AppKit animation group, `secs` long, paced by the named CAMediaTimingFunction
/// ("easeInEaseOut", "easeOut" as SwiftUI's curves); `changes` sets values through `animator()`.
pub fn animate(secs: f64, pacing: &str, changes: impl Fn(), done: Option<Box<dyn Fn()>>) {
    // QuartzCore is loaded with AppKit; the class is looked up so no extra crate is needed
    let timing: Option<Retained<AnyObject>> =
        objc2::runtime::AnyClass::get(c"CAMediaTimingFunction")
            // SAFETY: +functionWithName: takes one of the kCAMediaTimingFunction NSString names.
            .map(|c| unsafe { msg_send![c, functionWithName: &*ns(pacing)] });
    let group = block2::RcBlock::new(move |ctx: std::ptr::NonNull<NSAnimationContext>| {
        // SAFETY: AppKit passes the current context, valid for the block's run.
        let ctx = unsafe { ctx.as_ref() };
        ctx.setDuration(secs);
        if let Some(t) = &timing {
            // SAFETY: setTimingFunction: takes a CAMediaTimingFunction, which `t` is.
            let _: () = unsafe { msg_send![ctx, setTimingFunction: &**t] };
        }
        changes();
    });
    let done = done.map(block2::RcBlock::new);
    NSAnimationContext::runAnimationGroup_completionHandler(&group, done.as_deref());
}

/// First half of a 200 ms crossfade (Swift `.animation(.easeInOut(duration: 0.2), value:)`): the
/// visible pixels of `v` before its views are rebuilt; `fade_out` lays them over the new ones.
pub fn capture(v: &NSView) -> Option<(Retained<NSImageView>, NSRect)> {
    let r = v.visibleRect();
    if reduce_motion() || r.size.width < 1.0 || r.size.height < 1.0 {
        return None;
    }
    let rep = v.bitmapImageRepForCachingDisplayInRect(r)?;
    v.cacheDisplayInRect_toBitmapImageRep(r, &rep);
    let img = NSImage::initWithSize(<NSImage as objc2::AllocAnyThread>::alloc(), r.size);
    img.addRepresentation(&rep);
    let iv = NSImageView::imageViewWithImage(&img, mtm());
    iv.setImageScaling(objc2_app_kit::NSImageScaling::ScaleAxesIndependently);
    iv.setAccessibilityElement(false);
    Some((iv, r))
}

pub fn fade_out(parent: &NSView, old: Option<(Retained<NSImageView>, NSRect)>) {
    let Some((iv, r)) = old else { return };
    iv.setFrame(r);
    fade_view(parent, Retained::into_super(Retained::into_super(iv)));
}

thread_local! {
    /// pictures of the state before a change, fading out over the new one
    static FADING: RefCell<Vec<Retained<NSView>>> = const { RefCell::new(Vec::new()) };
}

/// Lays `old` over `parent` and fades it out in 200 ms (easeInOut). A render in between (the busy
/// flag clearing 1 ms later) keeps it: `is_fading` spares it, `keep_fading` puts it back on top.
pub fn fade_view(parent: &NSView, old: Retained<NSView>) {
    old.setAlphaValue(1.0);
    parent.addSubview(&old);
    FADING.with_borrow_mut(|f| f.push(old.clone()));
    let gone = old.clone();
    animate(
        0.2,
        "easeInEaseOut",
        move || old.animator().setAlphaValue(0.0),
        Some(Box::new(move || {
            gone.removeFromSuperview();
            FADING.with_borrow_mut(|f| f.retain(|v| !std::ptr::eq(&**v, &*gone)));
        })),
    );
}

pub fn is_fading(v: &NSView) -> bool {
    FADING.with_borrow(|f| f.iter().any(|x| std::ptr::eq(&**x, v)))
}

/// After a render rebuilt `parent` (or replaced `from` with it): fading pictures go back on top.
pub fn keep_fading(parent: &NSView, from: Option<&NSView>) {
    FADING.with_borrow(|f| {
        for v in f {
            // SAFETY: superview of a view of this window, read on the main thread.
            let sup = unsafe { v.superview() };
            let mine = sup.as_deref().is_some_and(|s| {
                std::ptr::eq(s, parent) || from.is_some_and(|o| std::ptr::eq(s, o))
            });
            if mine {
                parent.addSubview(v);
            }
        }
    });
}

/// Command key of a menu row ("⌘O" → "o").
pub fn key_equivalent(b: &NSButton, key: &str) {
    if let Some(k) = key.strip_prefix('⌘') {
        b.setKeyEquivalent(&ns(&k.to_lowercase()));
        b.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Copies published while the main thread is busy cost one draw, of the newest.
    #[test]
    fn a_busy_main_thread_draws_only_the_newest_copy() {
        let next = Mutex::new(None);
        let queued = (1..=6).filter(|n| put_next(&next, *n)).count();
        assert_eq!((queued, next.lock().unwrap().take()), (1, Some(6)));
        assert!(put_next(&next, 7), "drawn: the next copy queues again");
    }

    /// A selector typo would leave the Dock tile dead without any error (U131).
    #[test]
    fn app_delegate_answers_launch_and_dock_reopen() {
        use objc2::{ClassType, ProtocolType};
        let c = AppDelegate::class();
        assert!(c.responds_to(sel!(applicationShouldHandleReopen:hasVisibleWindows:)));
        assert!(c.responds_to(sel!(applicationDidFinishLaunching:)));
        let p = <dyn NSApplicationDelegate>::protocol().expect("NSApplicationDelegate");
        assert!(c.conforms_to(p));
    }

    #[test]
    fn open_waits_for_first_refresh_and_fires_once() {
        let mut p = Some(Page::Board);
        // status not there yet: held
        assert_eq!(release_open(&mut p, true), None);
        assert_eq!(p, Some(Page::Board));
        // status or a CLI error arrived: released once
        assert_eq!(release_open(&mut p, false), Some(Page::Board));
        assert_eq!(release_open(&mut p, false), None);
        // nothing asked: nothing opens
        assert_eq!(release_open(&mut None, false), None);
    }

    #[test]
    fn poll_due_runs_refresh_and_stage_independently_while_installing() {
        // first loop: refresh due at once; no installer, no stage poll
        let d = poll_due(Duration::MAX, Duration::MAX, false, 30);
        assert!(d.refresh && !d.stage);
        assert_eq!(d.wait, Duration::ZERO);
        // install just started: stage due at once
        let d = poll_due(Duration::from_secs(1), Duration::MAX, true, 30);
        assert!(d.stage && !d.refresh);
        assert_eq!(d.wait, Duration::ZERO);
        // just after a stage poll the next one is 500 ms away, not the 20 s refresh
        let d = poll_due(Duration::from_secs(10), Duration::ZERO, true, 30);
        assert_eq!(
            (d.stage, d.refresh, d.wait),
            (false, false, Duration::from_millis(500))
        );
        let d = poll_due(
            Duration::from_secs(10),
            Duration::from_millis(200),
            true,
            30,
        );
        assert_eq!(
            (d.stage, d.refresh, d.wait),
            (false, false, Duration::from_millis(300))
        );
        let d = poll_due(Duration::from_secs(10), STAGE_POLL, true, 30);
        assert!(d.stage && !d.refresh);
        assert_eq!(d.wait, Duration::ZERO);
        // pollSeconds later the refresh is due while the installer still runs
        let d = poll_due(Duration::from_secs(30), Duration::ZERO, true, 30);
        assert!(d.refresh && !d.stage);
        assert_eq!(d.wait, Duration::ZERO);
        let d = poll_due(
            Duration::from_secs(30),
            Duration::from_millis(500),
            true,
            30,
        );
        assert!(d.refresh && d.stage);
        // without an installer only refresh follows pollSeconds
        let d = poll_due(Duration::from_secs(10), Duration::MAX, false, 30);
        assert_eq!(
            (d.refresh, d.stage, d.wait),
            (false, false, Duration::from_secs(20))
        );
        let d = poll_due(Duration::from_secs(12), Duration::ZERO, false, 12);
        assert!(d.refresh);
        assert_eq!(d.wait, Duration::ZERO);
    }
}
