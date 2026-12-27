//! Notices Cmd+V in other apps, without taking the key from them. macOS
//! tells only apps with the Accessibility permission, and never about keys
//! typed into password fields.

use std::cell::RefCell;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags};

use super::macos_keyboard::key_for;

thread_local! {
    /// The running watch; only ever used on the main thread.
    static WATCH: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

/// Whether these keys mean "paste". Cmd+Shift+V is Magpie's own; with Option
/// too it pastes without formatting in most apps.
fn is_paste(flags: NSEventModifierFlags) -> bool {
    let has = |flag| flags.contains(flag);
    has(NSEventModifierFlags::Command)
        && !has(NSEventModifierFlags::Control)
        && has(NSEventModifierFlags::Shift) == has(NSEventModifierFlags::Option)
}

/// Calls `pasted` on the main thread each time, until [`stop_paste_watch`].
pub fn start_paste_watch(pasted: impl Fn() + Send + 'static) {
    dispatch2::run_on_main(move |_| {
        stop();
        let handler = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: AppKit passes a valid event.
            let event = unsafe { event.as_ref() };
            if is_paste(event.modifierFlags())
                && !event.isARepeat()
                && event.keyCode() == key_for('v').unwrap_or(super::macos::USUAL_KEY_V)
            {
                pasted();
            }
        });
        let watch =
            NSEvent::addGlobalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &handler);
        WATCH.with_borrow_mut(|w| *w = watch);
    });
}

pub fn stop_paste_watch() {
    dispatch2::run_on_main(|_| stop());
}

fn stop() {
    if let Some(watch) = WATCH.with_borrow_mut(Option::take) {
        // SAFETY: it came from `addGlobalMonitor…` and is removed once.
        unsafe { NSEvent::removeMonitor(&watch) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_keys_paste() {
        use NSEventModifierFlags as Flags;
        assert!(is_paste(Flags::Command));
        assert!(is_paste(Flags::Command | Flags::CapsLock));
        assert!(is_paste(Flags::Command | Flags::Shift | Flags::Option));
        assert!(!is_paste(Flags::Command | Flags::Shift));
        assert!(!is_paste(Flags::Command | Flags::Control));
        assert!(!is_paste(Flags::empty()));
    }
}
