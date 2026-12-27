//! The menu bar / tray icon: left click toggles the list, right click opens
//! the menu. The same on macOS and Windows.

use std::time::Duration;

use tauri::{
    AppHandle, Manager, Runtime,
    image::Image,
    include_image,
    menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
};

use super::state::AppState;
use super::{app_name, settings, stack, window};
use crate::adapters::{IS_MACOS, WATCHES_PASTE};
use crate::domain::Settings;
use crate::services::capture::lock;

pub const TRAY_ID: &str = "main-tray";

/// A click this soon after the list hid itself is the click that hid it.
const SAME_CLICK: Duration = Duration::from_millis(300);

/// What a left click on the icon does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAction {
    Open,
    Close,
}

/// Clicking the icon takes focus from the list, which hides it before the
/// click arrives; without this rule the click would open it again.
fn click_action(list_visible: bool, since_blur: Option<Duration>) -> ClickAction {
    if list_visible || since_blur.is_some_and(|t| t < SAME_CLICK) {
        ClickAction::Close
    } else {
        ClickAction::Open
    }
}

pub fn create<R: Runtime>(app: &AppHandle<R>, settings: &Settings) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .tooltip(app_name(app))
        .icon(icon(settings.paused))
        .icon_as_template(IS_MACOS)
        .menu(&menu(app, settings)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => window::show_preview(app),
            "stack" => stack::toggle_soon(app),
            "pause" => settings::toggle_paused_soon(app),
            "settings" => window::show_list(app, window::View::Settings),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(on_tray_event)
        .build(app)?;
    Ok(())
}

/// Shows the current pause state and shortcut.
pub fn refresh<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let result = menu(app, settings)
        .and_then(|menu| tray.set_menu(Some(menu)))
        .and_then(|()| tray.set_icon_with_as_template(Some(icon(settings.paused)), IS_MACOS));
    if let Err(e) = result {
        eprintln!("could not update the tray: {e}");
    }
}

/// macOS tints a template image to suit the menu bar; other systems show the
/// coloured bird.
fn icon(paused: bool) -> Image<'static> {
    match (IS_MACOS, paused) {
        (true, false) => include_image!("icons/tray/template.png"),
        (true, true) => include_image!("icons/tray/template-paused.png"),
        (false, false) => include_image!("icons/tray/color.png"),
        (false, true) => include_image!("icons/tray/color-paused.png"),
    }
}

fn menu<R: Runtime>(app: &AppHandle<R>, settings: &Settings) -> tauri::Result<Menu<R>> {
    let name = app_name(app);
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let open_text = format!("Open {name}");
    // Not every global shortcut can be shown as a menu shortcut.
    let open = MenuItem::with_id(app, "open", &open_text, true, Some(&settings.shortcut))
        .or_else(|_| item("open", &open_text))?;
    let keys = Some(settings.stack_shortcut.as_str()).filter(|k| !k.is_empty());
    let stack = MenuItem::with_id(app, "stack", "Paste Stack", true, keys)
        .or_else(|_| item("stack", "Paste Stack"))?;
    let paused = MenuItem::with_id(app, "paused", "Capture is paused", false, None::<&str>)?;
    let pause = item(
        "pause",
        if settings.paused {
            "Resume capture"
        } else {
            "Pause capture"
        },
    )?;
    let settings_item = item("settings", "Settings…")?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = item("quit", &format!("Quit {name}"))?;

    let mut items: Vec<&dyn IsMenuItem<R>> = Vec::new();
    if settings.paused {
        items.push(&paused);
    }
    items.push(&open);
    if WATCHES_PASTE {
        items.push(&stack);
    }
    items.extend([
        &pause as &dyn IsMenuItem<R>,
        &settings_item,
        &separator,
        &quit,
    ]);
    Menu::with_items(app, &items)
}

fn on_tray_event<R: Runtime>(tray: &TrayIcon<R>, event: TrayIconEvent) {
    let app = tray.app_handle();
    let state = app.state::<AppState>();
    let button_state = match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state,
            ..
        } => button_state,
        // Windows sends Up, DoubleClick, Up: the second Up must not close
        // what the first one opened.
        TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => {
            *lock(&state.tray_press) = Some(ClickAction::Open);
            return;
        }
        _ => return,
    };
    let decide = || {
        let since_blur = lock(&state.last_blur)
            .as_ref()
            .filter(|b| b.was_list)
            .map(|b| b.at.elapsed());
        click_action(window::is_visible(app, window::LIST), since_blur)
    };
    match button_state {
        // Decided on the press, so holding the button down changes nothing.
        MouseButtonState::Down => {
            let action = decide();
            *lock(&state.tray_press) = Some(action);
        }
        MouseButtonState::Up => {
            let pressed = lock(&state.tray_press).take();
            match pressed.unwrap_or_else(decide) {
                ClickAction::Open => window::show_list(app, window::View::History),
                ClickAction::Close => window::hide(app),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_toggles_the_list() {
        assert_eq!(click_action(false, None), ClickAction::Open);
        assert_eq!(click_action(true, None), ClickAction::Close);
    }

    #[test]
    fn click_that_just_hid_the_list_does_not_reopen_it() {
        let ms = Duration::from_millis;
        assert_eq!(click_action(false, Some(ms(50))), ClickAction::Close);
        assert_eq!(click_action(false, Some(ms(300))), ClickAction::Open);
    }
}
