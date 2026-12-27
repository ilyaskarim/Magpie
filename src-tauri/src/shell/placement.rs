//! Where the two windows go. Pure arithmetic in "desktop units": points on
//! macOS and physical pixels elsewhere, the only units in which positions on
//! screens with different scale factors are consistent.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    pub fn scaled(self, by: f64) -> Self {
        Self {
            x: self.x * by,
            y: self.y * by,
            width: self.width * by,
            height: self.height * by,
        }
    }

    pub fn contains(&self, (x, y): (f64, f64)) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    pub fn center(&self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }
}

/// One monitor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub bounds: Area,
    /// Without the menu bar, Dock or taskbar.
    pub work: Area,
    /// Desktop units per logical pixel: 1 on macOS, the scale elsewhere.
    pub unit: f64,
}

/// The preview panel, in logical pixels.
const PREVIEW: (f64, f64) = (1240.0, 196.0);
/// Added on top of the panel for the large preview.
const LARGE_PREVIEW: f64 = 440.0;
/// Between the panel and the bottom of the work area.
const PREVIEW_BOTTOM_GAP: f64 = 24.0;
/// Both side gaps together, on monitors too narrow for the whole panel.
const PREVIEW_SIDE_GAPS: f64 = 32.0;
/// The list window, in logical pixels.
const LIST: (f64, f64) = (380.0, 600.0);

/// The Paste Stack, in logical pixels.
const STACK: (f64, f64) = (300.0, 340.0);
const STACK_GAP: f64 = 24.0;

/// The Paste Stack opens at the top right, out of the way.
pub fn stack_area(screen: &Screen) -> Area {
    let unit = screen.unit;
    let (width, height) = (STACK.0 * unit, STACK.1 * unit);
    Area {
        x: screen.work.x + screen.work.width - width - STACK_GAP * unit,
        y: screen.work.y + STACK_GAP * unit,
        width,
        height,
    }
}

/// The screen containing `point`, or the first one.
pub fn screen_at(screens: &[Screen], point: (f64, f64)) -> Option<Screen> {
    screens
        .iter()
        .find(|s| s.bounds.contains(point))
        .or(screens.first())
        .copied()
}

/// Bottom centre of the work area. `expanded` adds the large preview on top,
/// as far as the screen has room; the bottom edge stays.
pub fn preview_area(screen: &Screen, expanded: bool) -> Area {
    let (work, unit) = (screen.work, screen.unit);
    let width = (PREVIEW.0 * unit).min(work.width - PREVIEW_SIDE_GAPS * unit);
    let height = if expanded {
        ((PREVIEW.1 + LARGE_PREVIEW) * unit).min(work.height - 2.0 * PREVIEW_BOTTOM_GAP * unit)
    } else {
        PREVIEW.1 * unit
    };
    Area {
        x: work.x + (work.width - width) / 2.0,
        y: work.y + work.height - PREVIEW_BOTTOM_GAP * unit - height,
        width,
        height,
    }
}

/// Centred under the tray icon, or above it if the bar is at the bottom, and
/// always inside the work area. Without an icon position: the top right
/// corner if `bar_on_top`, else the bottom right.
pub fn list_area(screen: &Screen, icon: Option<Area>, bar_on_top: bool) -> Area {
    let (work, unit) = (screen.work, screen.unit);
    let width = LIST.0 * unit;
    let height = (LIST.1 * unit).min(work.height);
    let (x, y) = match icon {
        Some(icon) => {
            let (center_x, center_y) = icon.center();
            let on_top = center_y < screen.bounds.center().1;
            let y = if on_top {
                icon.y + icon.height
            } else {
                icon.y - height
            };
            (center_x - width / 2.0, y)
        }
        None if bar_on_top => (f64::MAX, work.y),
        None => (f64::MAX, f64::MAX),
    };
    Area {
        x: x.min(work.x + work.width - width).max(work.x),
        y: y.min(work.y + work.height - height).max(work.y),
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn area(x: f64, y: f64, width: f64, height: f64) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    /// A 1440×900 Mac screen with a 25 pt menu bar.
    const MAC: Screen = Screen {
        bounds: area(0.0, 0.0, 1440.0, 900.0),
        work: area(0.0, 25.0, 1440.0, 875.0),
        unit: 1.0,
    };

    /// A 2560×1440 Windows screen at 150 % with a 72 px taskbar, to the
    /// right of another one.
    const WINDOWS: Screen = Screen {
        bounds: area(1920.0, 0.0, 2560.0, 1440.0),
        work: area(1920.0, 0.0, 2560.0, 1368.0),
        unit: 1.5,
    };

    #[test]
    fn preview_sits_bottom_centre() {
        assert_eq!(preview_area(&MAC, false), area(100.0, 680.0, 1240.0, 196.0));
        let large = preview_area(&MAC, true);
        assert_eq!(large.y + large.height, 680.0 + 196.0, "same bottom edge");
        assert!(large.height > 196.0 && large.y >= MAC.work.y);
        let p = preview_area(&WINDOWS, false);
        assert_eq!((p.width, p.height), (1860.0, 294.0));
        assert_eq!(p.x, 1920.0 + 350.0);
        assert_eq!(p.y + p.height, 1368.0 - 36.0);
    }

    #[test]
    fn preview_shrinks_on_narrow_monitors() {
        let narrow = Screen {
            bounds: area(0.0, 0.0, 1024.0, 768.0),
            work: area(0.0, 0.0, 1024.0, 768.0),
            unit: 1.0,
        };
        let p = preview_area(&narrow, false);
        assert_eq!((p.x, p.width), (16.0, 992.0));
    }

    #[test]
    fn list_hangs_under_a_menu_bar_icon() {
        let icon = area(1000.0, 0.0, 30.0, 25.0);
        assert_eq!(
            list_area(&MAC, Some(icon), true),
            area(825.0, 25.0, 380.0, 600.0)
        );
    }

    #[test]
    fn list_stays_inside_the_work_area() {
        let right = area(1410.0, 0.0, 30.0, 25.0);
        assert_eq!(list_area(&MAC, Some(right), true).x, 1060.0);
        let left = area(0.0, 0.0, 30.0, 25.0);
        assert_eq!(list_area(&MAC, Some(left), true).x, 0.0);
        let low = Screen {
            work: area(0.0, 25.0, 1440.0, 500.0),
            ..MAC
        };
        let l = list_area(&low, Some(left), true);
        assert_eq!((l.y, l.height), (25.0, 500.0));
    }

    #[test]
    fn list_opens_above_a_bottom_taskbar() {
        let icon = area(4200.0, 1380.0, 36.0, 48.0);
        let l = list_area(&WINDOWS, Some(icon), false);
        assert_eq!((l.width, l.height), (570.0, 900.0));
        assert_eq!(l.y + l.height, 1368.0);
    }

    #[test]
    fn without_an_icon_the_list_goes_to_the_corner() {
        let l = list_area(&MAC, None, true);
        assert_eq!((l.x, l.y), (1060.0, 25.0));
        let l = list_area(&WINDOWS, None, false);
        assert_eq!((l.x + l.width, l.y + l.height), (4480.0, 1368.0));
    }

    #[test]
    fn screen_is_found_by_point_or_falls_back_to_the_first() {
        let screens = [MAC, WINDOWS];
        assert_eq!(screen_at(&screens, (2000.0, 10.0)), Some(WINDOWS));
        assert_eq!(screen_at(&screens, (-50.0, 10.0)), Some(MAC));
        assert_eq!(screen_at(&[], (0.0, 0.0)), None);
    }
}
