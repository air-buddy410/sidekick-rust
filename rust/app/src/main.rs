//! Sidekick.app in Rust: the menu bar item, the S2 panel and the main window (waves D1, D3). Same
//! CLI, same files.
mod canvas;
mod pages;
mod panel;
mod screens;
mod ui;
mod update;
mod window;

use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    NSRunningApplication,
};
use objc2_foundation::{NSBundle, NSLocale, NSUserDefaults, ns_string};
use sidekick_app::demo::Demo;
use sidekick_app::glyph::{self, GLink};
use sidekick_app::model::{Config, Paths, Status, resources_dir};
use sidekick_app::platform;
use sidekick_app::store::Store;
use sidekick_app::strings::{self, Catalog};

fn main() {
    let lang = strings::pick_lang(
        &NSLocale::preferredLanguages()
            .iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>(),
    );
    let catalog = resources_dir().join("Localizable.xcstrings");
    if std::env::args().any(|a| a == "--selftest") {
        selftest(&catalog);
        println!("ok");
        return;
    }
    strings::init(Catalog::load(&catalog, lang));
    let mtm = MainThreadMarker::new().expect("main thread");
    // NSApp first: before it exists the running-app list does not show this process (no guard at all)
    let app = NSApplication::sharedApplication(mtm);
    if another_copy_runs() {
        return;
    }
    let defaults = NSUserDefaults::standardUserDefaults();
    let flag = |k: &objc2_foundation::NSString| defaults.stringForKey(k).map(|s| s.to_string());
    // review/screenshots: `-appearance light|dark` forces the app's look without changing the system
    if let Some(a) = defaults.stringForKey(ns_string!("appearance")) {
        // SAFETY: AppKit's appearance name constants are immutable statics.
        let name = unsafe {
            if a.to_string() == "dark" {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        app.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
    }
    // review: `-demo <scene>` draws one of the Demo scenes and never runs the CLI
    let mut store = match flag(ns_string!("demo")) {
        Some(d) if Demo::scenes().contains(&d.as_str()) => Store::with_demo(Paths::from_env(), &d),
        Some(d) => {
            eprintln!(
                "sidekick: unknown demo scene {d}; scenes: {}",
                Demo::scenes().join(" ")
            );
            std::process::exit(2);
        }
        None => Store::new(Paths::from_env()),
    };
    // review: `-demoUpdate available|latest|failed|blocked|devcli|installing` picks the S20 demo state
    if let Some(k) = flag(ns_string!("demoUpdate")) {
        store.demo_update_kind = k;
    }
    if store.demo.is_none() {
        platform::request_notification_auth();
        store.read_install_result();
    }
    ui::start(
        mtm,
        store,
        flag(ns_string!("open")),
        flag(ns_string!("snapshot")),
    );
    app.run();
}

/// One instance per bundle copy: a second launch of the same executable quits at once. Another copy
/// (the Swift app in /Applications) has another path and is left alone. Needs NSApp first.
// shortcut: two launches in the same instant see each other and both quit (none left, never two);
// add a process start-time tie-break if that shows up. Check: app/tools/single-instance.sh.
fn another_copy_runs() -> bool {
    let Some(id) = NSBundle::mainBundle().bundleIdentifier() else {
        return false;
    };
    let me = NSRunningApplication::currentApplication();
    let exe = me.executableURL();
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&id)
        .iter()
        .any(|a| a.processIdentifier() != me.processIdentifier() && a.executableURL() == exe)
}

/// Bundle smoke check (build.sh): data shapes, the bundled strings, the glyph. Panics = exit 101.
fn selftest(catalog: &std::path::Path) {
    let s =
        Status::parse(include_bytes!("../tests/fixtures/status-host.json")).expect("host status");
    assert!(!s.is_worker() && s.workers.len() == 1);
    let w = Status::parse(include_bytes!("../tests/fixtures/status-worker.json"))
        .expect("worker status");
    assert!(w.is_worker() && w.host.is_some());
    let c = Config::parse(br#"{"role":"host","pollSeconds":5,"workers":[{"name":"mb"}]}"#)
        .expect("config");
    assert_eq!(
        (c.poll_seconds, c.workers.as_ref().map_or(0, Vec::len)),
        (10, 1)
    );
    assert_eq!(Catalog::load(catalog, "en").tf("Quit", &[]), "Quit");
    assert_eq!(
        Catalog::load(catalog, "id").tf("Quit", &[]),
        "Keluar",
        "{} has no Indonesian",
        catalog.display()
    );
    for (k, n) in [(GLink::Tb, 1), (GLink::Other, 2), (GLink::Down, 3)] {
        let g = glyph::image(k, n, false);
        let px: Vec<isize> = g.representations().iter().map(|r| r.pixelsWide()).collect();
        assert!(
            g.isTemplate() && g.size().width == 22.0 && g.size().height == 16.0 && px == [22, 44]
        );
    }
    let tmp = std::env::temp_dir().join(format!("sidekick-selftest-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).expect("temp home");
    let p = Paths::new(
        Some(tmp.clone().into()),
        None,
        std::path::Path::new("/nonexistent"),
        &resources_dir(),
    );
    assert_eq!(p.config(), tmp.join("config.json"));
    assert_eq!(p.jobs(), tmp.join("state/jobs.jsonl"));
    assert_eq!(
        p.cli,
        Some(resources_dir().join("sidekick")),
        "the bundled CLI is missing"
    );
    let v = p
        .run_cli(&["version"], None, &[], &[0])
        .expect("the bundled CLI answers");
    assert!(
        v.starts_with(b"sidekick "),
        "the bundled CLI is not the CLI"
    );
    let _ = std::fs::remove_dir(&tmp);
}
