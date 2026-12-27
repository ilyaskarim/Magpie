//! Windows sounds, extra clipboard formats, frontmost application and
//! synthetic paste. The clipboard-owner
//! lookup, `SetForegroundWindow` and `SendInput` arrive in stage g; until
//! then the source app is unknown and paste-back copies only.

use crate::domain::error::CoreResult;
use crate::domain::html::cf_html;
use crate::domain::{CoreError, TargetApp};
use crate::ports::{Frontmost, Paster, SoundPlayer};
use windows::Win32::Foundation::{GlobalFree, HANDLE};
use windows::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
use windows::Win32::System::DataExchange::{
    CloseClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::core::{PCWSTR, w};

pub struct SystemPlayer;

impl SoundPlayer for SystemPlayer {
    fn play(&self, wav: Vec<u8>) -> CoreResult<()> {
        // Played synchronously on a thread of its own, which keeps the bytes
        // alive exactly as long as Windows reads them.
        std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || {
                let flags = SND_MEMORY | SND_SYNC | SND_NODEFAULT;
                // SAFETY: with SND_MEMORY the name is a pointer to a complete
                // WAV image, which outlives this synchronous call.
                if !unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, flags) }.as_bool() {
                    eprintln!("could not play a sound");
                }
            })
            .map(|_| ())
            .map_err(|e| CoreError::Sound(e.to_string()))
    }
}

/// `CF_UNICODETEXT`.
const UNICODE_TEXT: u32 = 13;

/// Adds text and HTML next to what is already on the clipboard.
pub fn add_to_clipboard(text: Option<&str>, html: Option<&str>) -> windows::core::Result<()> {
    if text.is_none() && html.is_none() {
        return Ok(());
    }
    open_clipboard()?;
    let result = (|| {
        if let Some(text) = text {
            let utf16: Vec<u8> = text
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            add_format(UNICODE_TEXT, &utf16)?;
        }
        if let Some(html) = html {
            // SAFETY: a constant, null-terminated name.
            let format = unsafe { RegisterClipboardFormatW(w!("HTML Format")) };
            add_format(format, cf_html(html).as_bytes())?;
        }
        Ok(())
    })();
    // SAFETY: opened above by this thread.
    let closed = unsafe { CloseClipboard() };
    result.and(closed)
}

/// Another app may hold the clipboard for a moment, so this tries again.
fn open_clipboard() -> windows::core::Result<()> {
    let mut attempts = 0;
    loop {
        // SAFETY: no window; the clipboard is tied to this thread.
        match unsafe { OpenClipboard(None) } {
            Err(_) if attempts < 10 => {
                attempts += 1;
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            result => return result,
        }
    }
}

fn add_format(format: u32, bytes: &[u8]) -> windows::core::Result<()> {
    // SAFETY: the block is allocated with the length copied into it and is
    // unlocked before the clipboard takes ownership; if the clipboard refuses
    // it, it is freed here.
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let target = GlobalLock(memory);
        if target.is_null() {
            let error = windows::core::Error::from_thread();
            let _ = GlobalFree(Some(memory));
            return Err(error);
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast(), bytes.len());
        // Reports an "error" when the lock count reaches zero, as it should.
        let _ = GlobalUnlock(memory);
        if let Err(error) = SetClipboardData(format, Some(HANDLE(memory.0))) {
            let _ = GlobalFree(Some(memory));
            return Err(error);
        }
    }
    Ok(())
}

pub struct SystemFrontmost;

impl Frontmost for SystemFrontmost {
    fn app_name(&self) -> Option<String> {
        None
    }

    fn app(&self) -> Option<TargetApp> {
        None
    }
}

/// Not implemented yet: every paste-back is `CopiedOnly`.
pub struct SystemPaster;

impl Paster for SystemPaster {
    fn trust_applies(&self) -> bool {
        false
    }

    fn is_trusted(&self) -> bool {
        false
    }

    fn request_trust(&self) -> bool {
        false
    }

    fn open_trust_settings(&self) -> CoreResult<()> {
        Err(CoreError::Paste(
            "automatic paste is not available on Windows yet".into(),
        ))
    }

    fn activate(&self, _target: &TargetApp) -> bool {
        false
    }

    fn send_paste(&self) -> CoreResult<()> {
        Err(CoreError::Paste(
            "automatic paste is not available on Windows yet".into(),
        ))
    }
}
