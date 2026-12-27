//! macOS sounds (`NSSound`) and rounded window corners.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker, msg_send};
use objc2_app_kit::{NSColor, NSSound, NSWindow};
use objc2_foundation::NSData;

use crate::domain::CoreError;
use crate::domain::error::CoreResult;
use crate::ports::SoundPlayer;

thread_local! {
    /// Sounds still playing: AppKit stops a sound that is released early.
    /// Only touched on the main thread.
    static PLAYING: RefCell<Vec<Retained<NSSound>>> = const { RefCell::new(Vec::new()) };
}

pub struct SystemPlayer;

impl SoundPlayer for SystemPlayer {
    fn play(&self, wav: Vec<u8>) -> CoreResult<()> {
        // `NSSound` belongs on the main thread; do not wait for it.
        dispatch2::DispatchQueue::main().exec_async(move || {
            if let Err(e) = start(wav) {
                eprintln!("{e}");
            }
        });
        Ok(())
    }
}

fn start(wav: Vec<u8>) -> CoreResult<()> {
    let sound = NSSound::initWithData(NSSound::alloc(), &NSData::from_vec(wav))
        .ok_or_else(|| CoreError::Sound("the sound could not be read".into()))?;
    if !sound.play() {
        return Err(CoreError::Sound("the sound could not be played".into()));
    }
    PLAYING.with_borrow_mut(|playing| {
        playing.retain(|s| s.isPlaying());
        playing.push(sound);
    });
    Ok(())
}

/// Clips a borderless window to rounded corners through its content view's
/// layer. Must run on the main thread; elsewhere it does nothing.
pub fn round_corners<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>, radius: f64) {
    let (Some(_mtm), Ok(pointer)) = (MainThreadMarker::new(), window.ns_window()) else {
        return;
    };
    // SAFETY: Tauri returns its live NSWindow, used here on the main thread.
    let Some(ns_window) = (unsafe { pointer.cast::<NSWindow>().as_ref() }) else {
        return;
    };
    let Some(view) = ns_window.contentView() else {
        return;
    };
    // The window itself is transparent, so only the clipped view shows.
    ns_window.setOpaque(false);
    ns_window.setBackgroundColor(Some(&NSColor::clearColor()));
    view.setWantsLayer(true);
    // SAFETY: `layer` returns the view's CALayer (it wants one) or nil, and
    // both setters exist on every CALayer.
    unsafe {
        let layer: Option<Retained<AnyObject>> = msg_send![&view, layer];
        if let Some(layer) = layer {
            let _: () = msg_send![&layer, setCornerRadius: radius];
            let _: () = msg_send![&layer, setMasksToBounds: true];
        }
    }
    ns_window.invalidateShadow();
}
