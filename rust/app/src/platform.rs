//! macOS platform glue without Swift: real notifications (Model.swift 806-842), the login item
//! and its LaunchAgent fallback (Screens.swift 598-648). Tests never request permission, post a
//! notification or register a login item; only the `SMAppService` status read, the selector
//! introspection and a temporary LaunchAgent plist are exercised.
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::sel;
use objc2_foundation::{NSBundle, NSError, NSString};
use std::path::{Path, PathBuf};

/// UNUserNotificationCenter needs a bundle identifier; a bare binary or `cargo run` (no bundle)
/// would throw, so notification permission is requested only when this process is a bundle.
pub fn notification_auth_allowed(bundle_id: Option<&str>) -> bool {
    bundle_id.is_some()
}

fn bundle_identifier() -> Option<String> {
    NSBundle::mainBundle()
        .bundleIdentifier()
        .map(|id| id.to_string())
}

/// R9: asks for alert+sound permission once (Swift `Store.init`); the answer is ignored.
pub fn request_notification_auth() {
    use objc2_user_notifications::{UNAuthorizationOptions, UNUserNotificationCenter};
    let id = bundle_identifier();
    if !notification_auth_allowed(id.as_deref()) {
        return;
    }
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let options = UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound;
    let handler: block2::RcBlock<dyn Fn(Bool, *mut NSError)> =
        block2::RcBlock::new(|_granted: Bool, _error: *mut NSError| {});
    center.requestAuthorizationWithOptions_completionHandler(options, &handler);
}

/// One notification (Model.swift `post`): `id` is the dedupe key, no trigger = show now.
pub fn post_notification(id: &str, title: &str, body: &str) {
    use objc2_user_notifications::{
        UNMutableNotificationContent, UNNotificationRequest, UNUserNotificationCenter,
    };
    let bundle = bundle_identifier();
    if !notification_auth_allowed(bundle.as_deref()) {
        return;
    }
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(id),
        &content,
        None,
    );
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request, None);
}

/// `SMAppService.status` (SMAppService.h): 0 not registered, 1 enabled, 2 requires approval, 3 not found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginStatus {
    NotRegistered,
    Enabled,
    RequiresApproval,
    NotFound,
}

impl LoginStatus {
    pub fn enabled(self) -> bool {
        self == LoginStatus::Enabled
    }
    pub fn requires_approval(self) -> bool {
        self == LoginStatus::RequiresApproval
    }
}

#[link(name = "ServiceManagement", kind = "framework")]
// SAFETY: an empty extern block only links ServiceManagement.framework so the SMAppService class
// is registered with the Objective-C runtime; it declares no Rust-callable symbols.
unsafe extern "C" {}

fn main_app() -> Option<Retained<AnyObject>> {
    let cls = AnyClass::get(c"SMAppService")?;
    // SAFETY: +mainAppService returns a shared SMAppService instance (class property).
    Some(unsafe { msg_send![cls, mainAppService] })
}

/// Reads `SMAppService.mainApp.status` (Swift `SMAppService.mainApp.status`); no side effects.
pub fn login_status() -> LoginStatus {
    let Some(svc) = main_app() else {
        return LoginStatus::NotFound;
    };
    // SAFETY: `status` is a readonly NSInteger property on SMAppService.
    let raw: isize = unsafe { msg_send![&*svc, status] };
    match raw {
        1 => LoginStatus::Enabled,
        2 => LoginStatus::RequiresApproval,
        3 => LoginStatus::NotFound,
        _ => LoginStatus::NotRegistered,
    }
}

/// Swift `SMAppService.mainApp.status == .enabled`.
pub fn login_enabled() -> bool {
    login_status().enabled()
}

/// U130: an ad-hoc signed build cannot register `SMAppService.mainApp` ("Invalid argument"), so
/// Swift writes this LaunchAgent that opens the app at login instead.
pub const LOGIN_AGENT_LABEL: &str = "io.github.sidekick.login";

pub fn login_agent_path(home: &Path) -> PathBuf {
    home.join(format!("Library/LaunchAgents/{}.plist", LOGIN_AGENT_LABEL))
}

pub fn login_agent_on(home: &Path) -> bool {
    login_agent_path(home).is_file()
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// Swift `writeLoginAgent` plist: `/usr/bin/open -a <bundle>` runs at load.
pub fn login_agent_plist(bundle_path: &str) -> String {
    let label = LOGIN_AGENT_LABEL;
    let bundle = xml_escape(bundle_path);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\"><dict>\n\
         <key>Label</key><string>{label}</string>\n\
         <key>ProgramArguments</key><array><string>/usr/bin/open</string><string>-a</string><string>{bundle}</string></array>\n\
         <key>RunAtLoad</key><true/>\n\
         </dict></plist>"
    )
}

/// Writes the U130 LaunchAgent under `home`; true when the plist was saved.
pub fn write_login_agent(home: &Path, bundle_path: &str) -> bool {
    let path = login_agent_path(home);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(path, login_agent_plist(bundle_path)).is_ok()
}

/// Swift `login = SMAppService.mainApp.status == .enabled || loginAgentOn`.
pub fn login_on(home: &Path) -> bool {
    login_enabled() || login_agent_on(home)
}

/// What `set_login` changed: the SMAppService item, the LaunchAgent fallback, or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginChange {
    Service,
    Agent,
    Off,
}

fn register_service(on: bool) -> Result<(), String> {
    let Some(svc) = main_app() else {
        return Err("SMAppService is not available.".into());
    };
    // SAFETY: registerAndReturnError:/unregisterAndReturnError: return BOOL and write an NSError
    // out-parameter; objc2's `_` handling passes and retains it.
    let res: Result<(), Retained<NSError>> = unsafe {
        if on {
            msg_send![&*svc, registerAndReturnError: _]
        } else {
            msg_send![&*svc, unregisterAndReturnError: _]
        }
    };
    res.map_err(|e| e.localizedDescription().to_string())
}

/// S6 toggle: register or unregister `SMAppService.mainApp`; when macOS refuses (ad-hoc build) or
/// SMAppService is not available, a LaunchAgent opens the bundle at login instead (Swift U130).
/// Off removes the LaunchAgent and unregisters only when the service holds a registration.
pub fn set_login(on: bool) -> Result<LoginChange, String> {
    let home = crate::model::Paths::from_env().user_home().to_path_buf();
    let bundle = NSBundle::mainBundle().bundlePath().to_string();
    set_login_at(on, &home, &bundle, login_status(), register_service)
}

fn set_login_at(
    on: bool,
    home: &Path,
    bundle_path: &str,
    status: LoginStatus,
    register: impl Fn(bool) -> Result<(), String>,
) -> Result<LoginChange, String> {
    if on {
        return match register(true) {
            Ok(()) => Ok(LoginChange::Service),
            Err(e) => {
                if write_login_agent(home, bundle_path) {
                    Ok(LoginChange::Agent)
                } else {
                    Err(e)
                }
            }
        };
    }
    let _ = std::fs::remove_file(login_agent_path(home));
    if status.enabled() || status.requires_approval() {
        register(false)?;
    }
    Ok(LoginChange::Off)
}

/// Settings > General > Login Items (Screens.swift `SMAppService.openSystemSettingsLoginItems`).
pub const LOGIN_ITEMS_URL: &str =
    "x-apple.systempreferences:com.apple.LoginItems-Settings.extension";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginItemsOpener {
    Selector,
    Url,
}

fn smappservice_has_open_selector() -> bool {
    AnyClass::get(c"SMAppService").is_some_and(|cls| {
        cls.class_method(sel!(openSystemSettingsLoginItems))
            .is_some()
    })
}

fn opener(has_selector: bool) -> LoginItemsOpener {
    if has_selector {
        LoginItemsOpener::Selector
    } else {
        LoginItemsOpener::Url
    }
}

/// `+openSystemSettingsLoginItems` when the runtime has it, else the URL fallback.
pub fn login_items_opener() -> LoginItemsOpener {
    opener(smappservice_has_open_selector())
}

/// Opens System Settings on Login Items: `+openSystemSettingsLoginItems` when available (Swift
/// `SMAppService.openSystemSettingsLoginItems()`), else the URL through NSWorkspace.
pub fn open_login_items() {
    match login_items_opener() {
        LoginItemsOpener::Selector => {
            let Some(cls) = AnyClass::get(c"SMAppService") else {
                return;
            };
            // SAFETY: `login_items_opener` checked +openSystemSettingsLoginItems exists; returns void.
            let _: () = unsafe { msg_send![cls, openSystemSettingsLoginItems] };
        }
        LoginItemsOpener::Url => {
            let Some(url) =
                objc2_foundation::NSURL::URLWithString(&NSString::from_str(LOGIN_ITEMS_URL))
            else {
                return;
            };
            objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&url);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("sk-platform-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn login_status_reads_smappservice_without_registering() {
        assert!(
            AnyClass::get(c"SMAppService").is_some(),
            "ServiceManagement framework is linked"
        );
        // Read-only status: the test binary is not an app bundle, so macOS answers not found.
        let st = login_status();
        assert_eq!(login_enabled(), st == LoginStatus::Enabled);
        assert_eq!(st.requires_approval(), st == LoginStatus::RequiresApproval);
        assert_eq!(
            LOGIN_ITEMS_URL,
            "x-apple.systempreferences:com.apple.LoginItems-Settings.extension"
        );
    }

    #[test]
    fn login_items_prefers_the_smappservice_selector_when_present() {
        assert_eq!(opener(false), LoginItemsOpener::Url);
        assert_eq!(opener(true), LoginItemsOpener::Selector);
        assert!(
            smappservice_has_open_selector(),
            "+openSystemSettingsLoginItems is in the runtime"
        );
        assert_eq!(login_items_opener(), LoginItemsOpener::Selector);
    }

    #[test]
    fn notification_auth_skips_a_process_without_a_bundle_identifier() {
        assert!(notification_auth_allowed(Some("io.github.sidekick")));
        assert!(!notification_auth_allowed(None));
    }

    #[test]
    fn notifications_are_no_ops_without_a_bundle_identifier() {
        let bundle = NSBundle::mainBundle()
            .bundleIdentifier()
            .map(|id| id.to_string());
        assert!(bundle.is_none(), "cargo test runs outside an app bundle");
        assert!(!notification_auth_allowed(bundle.as_deref()));
        post_notification("sk-test", "Sidekick", "body");
    }

    #[test]
    fn login_agent_plist_matches_swift_and_set_login_falls_back_to_it() {
        let bundle = "/Applications/Sidekick.app";
        let plist = login_agent_plist(bundle);
        assert_eq!(
            plist,
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
                "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
                "<plist version=\"1.0\"><dict>\n",
                "<key>Label</key><string>io.github.sidekick.login</string>\n",
                "<key>ProgramArguments</key><array><string>/usr/bin/open</string><string>-a</string><string>/Applications/Sidekick.app</string></array>\n",
                "<key>RunAtLoad</key><true/>\n",
                "</dict></plist>"
            )
        );
        let special = "/Applications/A & B <Sidekick> \"x\" 'y'.app";
        let escaped = login_agent_plist(special);
        assert!(escaped.contains(
            "<string>/Applications/A &amp; B &lt;Sidekick&gt; &quot;x&quot; &apos;y&apos;.app</string>"
        ));
        assert!(!escaped.contains("<Sidekick>"));
        let home = tmp("agent");
        let calls = RefCell::new(Vec::new());
        // SMAppService refuses an ad-hoc app: the LaunchAgent opens the bundle instead
        let r = set_login_at(true, &home, bundle, LoginStatus::NotRegistered, |on| {
            calls.borrow_mut().push(on);
            Err("Invalid argument".into())
        });
        assert_eq!(r, Ok(LoginChange::Agent));
        assert_eq!(calls.into_inner(), vec![true]);
        assert!(login_agent_on(&home));
        assert_eq!(
            std::fs::read_to_string(login_agent_path(&home)).unwrap(),
            plist
        );
        assert!(login_on(&home));
        // a service registration wins and leaves no agent
        let home2 = tmp("service");
        let r = set_login_at(true, &home2, bundle, LoginStatus::NotRegistered, |_| Ok(()));
        assert_eq!(r, Ok(LoginChange::Service));
        assert!(!login_agent_on(&home2));
        // off removes the agent and skips unregister without a service registration
        let calls = RefCell::new(Vec::new());
        let r = set_login_at(false, &home, bundle, LoginStatus::NotRegistered, |on| {
            calls.borrow_mut().push(on);
            Ok(())
        });
        assert_eq!(r, Ok(LoginChange::Off));
        assert!(calls.borrow().is_empty());
        assert!(!login_agent_on(&home) && !login_on(&home));
        // off unregisters when SMAppService holds the registration
        let calls = RefCell::new(Vec::new());
        let r = set_login_at(false, &home2, bundle, LoginStatus::Enabled, |on| {
            calls.borrow_mut().push(on);
            Ok(())
        });
        assert_eq!(r, Ok(LoginChange::Off));
        assert_eq!(calls.into_inner(), vec![false]);
        // both fail: macOS's error comes back
        let not_a_dir = home.join("file");
        std::fs::write(&not_a_dir, "x").unwrap();
        let r = set_login_at(true, &not_a_dir, bundle, LoginStatus::NotFound, |_| {
            Err("Invalid argument".into())
        });
        assert_eq!(r, Err("Invalid argument".into()));
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&home2);
    }
}
