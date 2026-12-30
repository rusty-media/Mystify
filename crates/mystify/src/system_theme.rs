//! Whether the system is set to light or dark.

/// Whether this system can be asked.
pub const KNOWN: bool = cfg!(any(windows, target_os = "macos"));

/// `None` when the system gives no answer.
#[cfg(windows)]
pub fn light() -> Option<bool> {
    let key = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .ok()?;
    Some(key.get_u32("AppsUseLightTheme").ok()? != 0)
}

/// The setting of the system and not the theme of the window, which the app sets itself.
#[cfg(target_os = "macos")]
pub fn light() -> Option<bool> {
    use objc2_foundation::{ns_string, NSUserDefaults};
    let style = NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleInterfaceStyle"));
    Some(light_style(style.map(|s| s.to_string()).as_deref()))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn light() -> Option<bool> {
    None
}

/// macOS only names the dark style. In light mode there is no value.
#[cfg(any(target_os = "macos", test))]
fn light_style(style: Option<&str>) -> bool {
    !style.is_some_and(|s| s.eq_ignore_ascii_case("dark"))
}

/// Whether the system has switched since the last call. Only macOS tells; elsewhere the setting is
/// read from time to time.
#[cfg(target_os = "macos")]
pub fn changed() -> bool {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Once,
    };
    static CHANGED: AtomicBool = AtomicBool::new(false);
    static WATCH: Once = Once::new();
    WATCH.call_once(|| {
        let tell = block2::RcBlock::new(|_: *mut AnyObject| {
            CHANGED.store(true, Ordering::Relaxed);
            crate::tray::wake();
        });
        // SAFETY: the types are those of the method, and the block only touches statics. The
        // center keeps the block for as long as the program runs.
        unsafe {
            let center: Retained<AnyObject> = msg_send![class!(NSDistributedNotificationCenter), defaultCenter];
            let name = objc2_foundation::ns_string!("AppleInterfaceThemeChangedNotification");
            let none: *const AnyObject = std::ptr::null();
            let _: Retained<AnyObject> =
                msg_send![&*center, addObserverForName: name, object: none, queue: none, usingBlock: &*tell];
        }
    });
    CHANGED.swap(false, Ordering::Relaxed)
}

#[cfg(not(target_os = "macos"))]
pub fn changed() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_dark_is_named() {
        assert!(!light_style(Some("Dark")));
        assert!(!light_style(Some("dark")));
        assert!(light_style(None));
        assert!(light_style(Some("")));
    }

    #[test]
    fn systems_that_can_be_asked_answer() {
        assert_eq!(light().is_some(), KNOWN);
        assert!(!changed());
    }
}
