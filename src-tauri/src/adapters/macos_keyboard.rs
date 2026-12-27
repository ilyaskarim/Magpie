//! Which key types a letter together with Cmd in the current keyboard layout.
//! The `Carbon` framework has the only functions for it; no crate in use
//! binds them.

use std::ffi::c_void;
use std::ptr;

type InputSource = *mut c_void;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: *const c_void;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> InputSource;
    fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> InputSource;
    fn TISGetInputSourceProperty(source: InputSource, key: *const c_void) -> *const c_void;
    fn LMGetKbdType() -> u8;
    #[allow(clippy::too_many_arguments)]
    fn UCKeyTranslate(
        layout: *const c_void,
        key_code: u16,
        action: u16,
        modifiers: u32,
        keyboard_type: u32,
        options: u32,
        dead_keys: *mut u32,
        max_length: usize,
        length: *mut usize,
        characters: *mut u16,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
    fn CFRelease(object: *const c_void);
}

/// `kUCKeyActionDown`.
const ACTION_DOWN: u16 = 0;
/// `cmdKey >> 8`, as `UCKeyTranslate` expects it. Some layouts, such as
/// "Dvorak - QWERTY ⌘", change with Cmd.
const COMMAND: u32 = 1;
/// `kUCKeyTranslateNoDeadKeysMask`.
const NO_DEAD_KEYS: u32 = 1;
/// The keys that type characters.
const KEY_CODES: std::ops::Range<u16> = 0..51;

/// The key code that types `letter` with Cmd held down. A layout without
/// Latin letters is looked up in the Latin one macOS uses next to it. `None`
/// if no key does. Main thread only: the Text Input Sources require it.
pub fn key_for(letter: char) -> Option<u16> {
    // SAFETY: both return a new reference or null, released in `search`.
    let sources = unsafe {
        [
            TISCopyCurrentKeyboardLayoutInputSource(),
            TISCopyCurrentASCIICapableKeyboardLayoutInputSource(),
        ]
    };
    // Every source must be released, so no early exit.
    let found = sources.map(|source| search(source, letter));
    found.into_iter().flatten().next()
}

/// Looks for the key in `source`, and releases it.
fn search(source: InputSource, letter: char) -> Option<u16> {
    if source.is_null() {
        return None;
    }
    // SAFETY: the data belongs to `source`, which lives until the end.
    unsafe {
        let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
        let key = if data.is_null() {
            None
        } else {
            let layout = CFDataGetBytePtr(data).cast();
            KEY_CODES
                .into_iter()
                .find(|&key| types(layout, key) == Some(letter))
        };
        CFRelease(source);
        key
    }
}

/// The one character a key types with Cmd.
///
/// # Safety
/// `layout` must point to the data of a `UCKeyboardLayout`.
unsafe fn types(layout: *const c_void, key: u16) -> Option<char> {
    let mut dead_keys = 0;
    let mut length = 0;
    let mut characters = [0u16; 4];
    // SAFETY: the buffers outlive the call and their size is passed on.
    let status = unsafe {
        UCKeyTranslate(
            layout,
            key,
            ACTION_DOWN,
            COMMAND,
            u32::from(LMGetKbdType()),
            NO_DEAD_KEYS,
            ptr::from_mut(&mut dead_keys),
            characters.len(),
            ptr::from_mut(&mut length),
            characters.as_mut_ptr(),
        )
    };
    (status == 0 && length == 1)
        .then(|| char::from_u32(u32::from(characters[0])))
        .flatten()
}
