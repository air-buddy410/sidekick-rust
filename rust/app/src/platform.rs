//! macOS platform glue without Swift: real notifications (Model.swift 806-842) and the login item
//! (Screens.swift 598-633). Tests never request permission, post a notification or register a
//! login item; only the SMAppService status read is safe in a test binary.
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_foundation::{NSError, NSString};

/// R9: asks for alert+sound permission once (Swift `Store.init`); the answer is ignored.
pub fn request_notification_auth() {
    use objc2_user_notifications::{UNAuthorizationOptions, UNUserNotificationCenter};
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

/// S6 toggle: register or unregister `SMAppService.mainApp`; Err = macOS's message.
pub fn set_login(on: bool) -> Result<(), String> {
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

/// Settings > General > Login Items (Screens.swift `SMAppService.openSystemSettingsLoginItems`).
pub const LOGIN_ITEMS_URL: &str =
    "x-apple.systempreferences:com.apple.LoginItems-Settings.extension";

/// Opens System Settings on Login Items through NSWorkspace.
pub fn open_login_items() {
    let Some(url) = objc2_foundation::NSURL::URLWithString(&NSString::from_str(LOGIN_ITEMS_URL))
    else {
        return;
    };
    objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&url);
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
