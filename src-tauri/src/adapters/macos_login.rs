//! Whether macOS keeps Magpie from opening at login.

use objc2::rc::autoreleasepool;
use objc2::runtime::AnyClass;
use objc2_foundation::{NSString, NSURL};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

/// Magpie's launch agent is installed, but the user has switched it off in
/// System Settings > General > Login Items. The file alone does not tell.
pub fn login_item_blocked(app_name: &str) -> bool {
    // New in macOS 13, like that switch.
    if AnyClass::get(c"SMAppService").is_none() {
        return false;
    }
    let Some(home) = std::env::home_dir() else {
        return false;
    };
    // Where `tauri-plugin-autostart` puts it.
    let agent = home.join(format!("Library/LaunchAgents/{app_name}.plist"));
    let Some(path) = agent.to_str() else {
        return false;
    };
    autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        // SAFETY: a file URL; the class exists.
        let status = unsafe { SMAppService::statusForLegacyURL(&url) };
        status == SMAppServiceStatus::RequiresApproval
    })
}
