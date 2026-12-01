//! Desktop: the main window reopens where it was last closed (position, size, maximized).
//!
//! `tauri-plugin-window-state` saves the main window's state when the app exits and keeps it up to date while the window
//! moves. The restore is ours ([`restore_main`], called from setup while the main window is still hidden), so it can
//! check the result: a window whose title bar would be off every screen, or that is larger than its screen, is fitted
//! and centred on the primary screen. The first launch centres too (`center` in tauri.conf.json), and so does a launch
//! where the saved screen is gone: the plugin then leaves the position alone, and [`placement`] sees it unchanged.
//! The splash is never tracked. Phones have one full-screen window and no plugin.

use tauri::{Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow};
use tauri_plugin_window_state::{StateFlags, WindowExt};

/// What is saved and restored. Visibility is not: the main window stays hidden until startup reveals it.
const FLAGS: StateFlags = StateFlags::POSITION
    .union(StateFlags::SIZE)
    .union(StateFlags::MAXIMIZED);
/// Label of the main window (tauri.conf.json).
const MAIN_LABEL: &str = "main";
/// Height of the band at the top of the window that has to be on a screen: the custom title bar.
const TITLE_BAND: i64 = 32;
/// How much of that band has to be on one screen to grab the window and move it back.
const MIN_GRAB: i64 = 96;

/// A screen-space rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Where the main window goes after the saved state was applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// It is reachable where it is.
    Keep,
    /// Move (and maybe shrink) it to this outer rectangle.
    Move(Rect),
}

/// The plugin, desktop only: tracks the main window, saves on exit, never touches the splash.
#[must_use]
pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_window_state::Builder::new()
        .with_state_flags(FLAGS)
        .with_denylist(&[crate::startup_boot::SPLASH_LABEL])
        .skip_initial_state(MAIN_LABEL)
        .build()
}

/// Apply the saved state to the hidden main window, then make sure it is on a screen. Never fails startup.
pub fn restore_main<R: Runtime>(app: &tauri::AppHandle<R>) {
    let Some(main) = app.get_webview_window(MAIN_LABEL) else {
        return;
    };
    if let Err(e) = restore(&main) {
        tracing::warn!("window position not restored: {e}");
    }
}

fn restore<R: Runtime>(main: &WebviewWindow<R>) -> tauri::Result<()> {
    let before = main.outer_position()?;
    main.restore_state(FLAGS)?;
    if main.is_maximized()? {
        return Ok(());
    }
    let pos = main.outer_position()?;
    let outer = main.outer_size()?;
    let window = Rect {
        x: pos.x,
        y: pos.y,
        width: outer.width,
        height: outer.height,
    };
    let screens: Vec<Rect> = main.available_monitors()?.iter().map(work_area).collect();
    let primary = main.primary_monitor()?.map(|m| work_area(&m));
    let Placement::Move(to) = placement(window, pos != before, &screens, primary) else {
        return Ok(());
    };
    if (to.width, to.height) != (outer.width, outer.height) {
        // set_size takes the inner size: keep the frame the window has.
        let inner = main.inner_size()?;
        let frame = (
            outer.width.saturating_sub(inner.width),
            outer.height.saturating_sub(inner.height),
        );
        main.set_size(PhysicalSize::new(
            to.width.saturating_sub(frame.0),
            to.height.saturating_sub(frame.1),
        ))?;
    }
    main.set_position(PhysicalPosition::new(to.x, to.y))
}

fn work_area(m: &tauri::Monitor) -> Rect {
    let a = m.work_area();
    Rect {
        x: a.position.x,
        y: a.position.y,
        width: a.size.width,
        height: a.size.height,
    }
}

/// Where the window goes. `restored` says the saved position was applied (the window moved from where it was
/// created); otherwise this is a first launch or the saved screen is gone, and the window is centred. A restored window
/// stays unless its title bar is off every screen or it is larger than its screen. With no screen reported (headless),
/// nothing moves.
#[must_use]
pub fn placement(
    window: Rect,
    restored: bool,
    screens: &[Rect],
    primary: Option<Rect>,
) -> Placement {
    let Some(target) = primary.or_else(|| screens.first().copied()) else {
        return Placement::Keep;
    };
    let home = screens
        .iter()
        .copied()
        .find(|s| grab_width(window, *s) >= MIN_GRAB);
    if restored {
        if let Some(screen) = home {
            if window.width <= screen.width && window.height <= screen.height {
                return Placement::Keep;
            }
            return Placement::Move(centred(window, screen));
        }
    }
    let moved = centred(window, target);
    if moved == window {
        Placement::Keep
    } else {
        Placement::Move(moved)
    }
}

/// How much of the window's title band lies on `screen`, horizontally (0 when the band is off it vertically).
fn grab_width(window: Rect, screen: Rect) -> i64 {
    let (top, s_top) = (i64::from(window.y), i64::from(screen.y));
    let s_bottom = s_top + i64::from(screen.height);
    if top + TITLE_BAND <= s_top || top >= s_bottom {
        return 0;
    }
    let left = i64::from(window.x).max(i64::from(screen.x));
    let right = (i64::from(window.x) + i64::from(window.width))
        .min(i64::from(screen.x) + i64::from(screen.width));
    (right - left).max(0)
}

/// The window, no larger than the screen, centred on it.
fn centred(window: Rect, screen: Rect) -> Rect {
    let width = window.width.min(screen.width);
    let height = window.height.min(screen.height);
    let offset = |space: u32, size: u32| i32::try_from((space - size) / 2).unwrap_or(0);
    Rect {
        x: screen.x.saturating_add(offset(screen.width, width)),
        y: screen.y.saturating_add(offset(screen.height, height)),
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    /// A 1920 x 1040 work area (taskbar below), and a second screen to its right.
    const LEFT: Rect = rect(0, 0, 1920, 1040);
    const RIGHT: Rect = rect(1920, 0, 2560, 1400);

    #[test]
    fn a_restored_window_on_a_screen_stays() {
        let w = rect(200, 100, 1200, 800);
        assert_eq!(
            placement(w, true, &[LEFT, RIGHT], Some(LEFT)),
            Placement::Keep
        );
        let on_second = rect(2500, 300, 1400, 900);
        assert_eq!(
            placement(on_second, true, &[LEFT, RIGHT], Some(LEFT)),
            Placement::Keep
        );
    }

    #[test]
    fn first_launch_or_a_missing_screen_centres_on_the_primary_screen() {
        // Arrange: the saved screen is gone, so the window kept the position it was created with.
        let w = rect(0, 0, 1200, 800);
        // Act
        let to = placement(w, false, &[LEFT], Some(LEFT));
        // Assert
        assert_eq!(to, Placement::Move(rect(360, 120, 1200, 800)));
    }

    #[test]
    fn an_already_centred_first_launch_does_not_move() {
        let w = rect(360, 120, 1200, 800);
        assert_eq!(placement(w, false, &[LEFT], Some(LEFT)), Placement::Keep);
    }

    #[test]
    fn a_window_whose_title_bar_is_off_every_screen_comes_back() {
        // Only the bottom-left corner is on the screen: the title bar cannot be grabbed.
        let above = rect(-1100, -780, 1200, 800);
        assert_eq!(
            placement(above, true, &[LEFT], Some(LEFT)),
            Placement::Move(rect(360, 120, 1200, 800))
        );
        // Only 40 px of the title bar on the screen.
        let sliver = rect(1880, 300, 1200, 800);
        assert_eq!(
            placement(sliver, true, &[LEFT], Some(LEFT)),
            Placement::Move(rect(360, 120, 1200, 800))
        );
    }

    #[test]
    fn a_window_larger_than_its_screen_is_fitted() {
        // Saved on a big screen, reopened on a laptop of the same position.
        let big = rect(10, 10, 2400, 1300);
        assert_eq!(
            placement(big, true, &[LEFT], Some(LEFT)),
            Placement::Move(rect(0, 0, 1920, 1040))
        );
        let tall = rect(0, 0, 1200, 1300);
        assert_eq!(
            placement(tall, false, &[LEFT], Some(LEFT)),
            Placement::Move(rect(360, 0, 1200, 1040))
        );
    }

    #[test]
    fn screens_left_of_and_above_the_primary_count() {
        let above_left = rect(-2560, -1440, 2560, 1400);
        let w = rect(-2000, -1200, 1200, 800);
        assert_eq!(
            placement(w, true, &[LEFT, above_left], Some(LEFT)),
            Placement::Keep
        );
    }

    #[test]
    fn with_no_screen_reported_nothing_moves() {
        assert_eq!(
            placement(rect(-5000, -5000, 10, 10), true, &[], None),
            Placement::Keep
        );
    }

    #[test]
    fn without_a_primary_screen_the_first_one_is_used() {
        let w = rect(0, 0, 1200, 800);
        assert_eq!(
            placement(w, false, &[RIGHT], None),
            Placement::Move(rect(2600, 300, 1200, 800))
        );
    }
}
