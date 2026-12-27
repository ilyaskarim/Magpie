//! Reading monitors, the cursor and the tray icon from Tauri, and moving
//! windows, in the desktop units of [`super::placement`].

use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Monitor, PhysicalPosition, PhysicalSize, Position,
    Runtime, Size, WebviewWindow,
};

use super::placement::{Area, Screen, screen_at};
use super::tray::TRAY_ID;
use crate::adapters::IS_MACOS;

/// Tauri reports macOS positions multiplied by a scale factor; dividing by
/// the same one gives points, which are consistent across screens. Elsewhere
/// physical pixels already are.
fn to_units(area: Area, scale: f64) -> Area {
    if IS_MACOS {
        area.scaled(1.0 / scale)
    } else {
        area
    }
}

fn screen(m: &Monitor) -> Screen {
    let area = |p: &PhysicalPosition<i32>, s: &PhysicalSize<u32>| Area {
        x: f64::from(p.x),
        y: f64::from(p.y),
        width: f64::from(s.width),
        height: f64::from(s.height),
    };
    let work = m.work_area();
    Screen {
        bounds: to_units(area(m.position(), m.size()), m.scale_factor()),
        work: to_units(area(&work.position, &work.size), m.scale_factor()),
        unit: if IS_MACOS { 1.0 } else { m.scale_factor() },
    }
}

/// The monitor a window is on.
pub fn of_window<R: Runtime>(window: &WebviewWindow<R>) -> Option<Screen> {
    window.current_monitor().ok()?.as_ref().map(screen)
}

/// The monitor with the cursor.
pub fn with_cursor<R: Runtime>(app: &AppHandle<R>) -> Option<Screen> {
    let screens: Vec<Screen> = app.available_monitors().ok()?.iter().map(screen).collect();
    let primary = app.primary_monitor().ok().flatten();
    let scale = primary.as_ref().map_or(1.0, Monitor::scale_factor);
    let Ok(cursor) = app.cursor_position() else {
        return primary.as_ref().map(screen);
    };
    let point = to_units(
        Area {
            x: cursor.x,
            y: cursor.y,
            width: 0.0,
            height: 0.0,
        },
        scale,
    );
    screen_at(&screens, (point.x, point.y))
}

/// The tray icon and the monitor it is on, if the OS says where it is.
pub fn with_tray_icon<R: Runtime>(app: &AppHandle<R>) -> Option<(Screen, Area)> {
    let rect = app.tray_by_id(TRAY_ID)?.rect().ok().flatten()?;
    let position: PhysicalPosition<f64> = rect.position.to_physical(1.0);
    let size: PhysicalSize<f64> = rect.size.to_physical(1.0);
    let icon = Area {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    };
    // Each scale gives another position, and more than one can seem to fit;
    // the icon was most likely just clicked, so the cursor's monitor is first.
    let cursor = with_cursor(app);
    let mut monitors = app.available_monitors().ok()?;
    monitors.sort_by_key(|m| cursor != Some(screen(m)));
    monitors.iter().find_map(|m| {
        let (screen, icon) = (screen(m), to_units(icon, m.scale_factor()));
        screen
            .bounds
            .contains(icon.center())
            .then_some((screen, icon))
    })
}

pub fn place<R: Runtime>(window: &WebviewWindow<R>, area: Area) {
    let (size, position): (Size, Position) = if IS_MACOS {
        (
            LogicalSize::new(area.width, area.height).into(),
            LogicalPosition::new(area.x, area.y).into(),
        )
    } else {
        (
            PhysicalSize::new(area.width.round() as u32, area.height.round() as u32).into(),
            PhysicalPosition::new(area.x.round() as i32, area.y.round() as i32).into(),
        )
    };
    // Twice: on Windows, moving to a monitor with another scale resizes the
    // window.
    for _ in 0..2 {
        if let Err(e) = window
            .set_size(size)
            .and_then(|()| window.set_position(position))
        {
            eprintln!("could not place a window: {e}");
        }
    }
}
