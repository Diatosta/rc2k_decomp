//! The player's resizing of the window: in window mode the window can be dragged to any size,
//! and the race is then drawn at that size. A resize is taken up once the window has stayed
//! still for `SETTLE_MS` (the end of a drag). The new size becomes the race's size; in a running
//! race the frame is made again at once at that size (the stage's textures and the race's state
//! stay), so the picture fills the window as the menus' does. Between a race's loading and its
//! run the resize waits. In full screen and borderless the size is the display's own
//! (`fit_display`), or the one the player chose on that display.

use crate::platform::window_mode::{self, WindowMode};
use crate::program_log::log;
use rc2k_core::gfx::resolutions::Settled;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// How long the window must have kept its size before it is taken up.
const SETTLE_MS: u64 = 400;

/// No resize waits.
const NONE: u64 = u64::MAX;

/// When (in `os::ticks` ms) the last resize event came, or `NONE`.
static LAST_EVENT: AtomicU64 = AtomicU64::new(NONE);

/// SDL says the window changed size (its own doing or ours: told apart by `size_to_take`).
pub(super) fn note_resize(now: u64) {
    LAST_EVENT.store(now, Relaxed);
}

/// The size to take up: the window's `actual` size when it differs from the `shown` size and is
/// one the options can keep.
fn size_to_take(actual: (u32, u32), shown: (u32, u32)) -> Option<(u32, u32)> {
    let (w, h) = actual;
    (actual != shown && (320..=16384).contains(&w) && (240..=16384).contains(&h)).then_some(actual)
}

/// Whether the settling time has passed since an event at `last`.
fn settled(last: u64, now: u64) -> bool {
    last != NONE && now.saturating_sub(last) >= SETTLE_MS
}

/// Takes up the window's size, if a resize has settled and a menu or a running race is shown: the
/// size becomes the race's size (kept in the options), the graphics page's list is made again
/// with it, and a running race's frame is made again at it.
pub fn follow(o: crate::owners::Owners<'static>, now: u64) {
    if !crate::platform::ffi::sdl::RESIZABLE || !settled(LAST_EVENT.load(Relaxed), now) {
        return;
    }
    let racing = o.race.course.in_race();
    let size = {
        let Ok(mut guard) = crate::shell::screen::SCREEN.lock() else {
            return;
        };
        let Some(screen) = guard.as_mut() else {
            return;
        };
        let shown = crate::shell::screen::input_window(screen.window);
        if window_mode::get() != WindowMode::Window || shown.is_full_screen() {
            LAST_EVENT.store(NONE, Relaxed);
            drop(guard);
            // The display itself may be another one now.
            put_in_mode(o, false);
            return;
        }
        // Between a race's loading and its end the resize waits (its frame is made again once
        // the race runs).
        if !screen.menu && !racing {
            return;
        }
        LAST_EVENT.store(NONE, Relaxed);
        let Some(size) = shown.window_size().and_then(|actual| {
            size_to_take(
                actual,
                (screen.window_size.0 as u32, screen.window_size.1 as u32),
            )
        }) else {
            return;
        };
        size
    };
    log(&format!(
        "platform: the window was resized to {} x {}: the race's size from now on",
        size.0, size.1
    ));
    take_window_size(o, size);
}

/// The window's `size` made the race's: kept in the options, the graphics page's list made again
/// with it, and a running race's frame made again at it.
fn take_window_size(o: crate::owners::Owners<'static>, size: (u32, u32)) {
    let frame_is_race = {
        let Ok(mut guard) = crate::shell::screen::SCREEN.lock() else {
            return;
        };
        let Some(screen) = guard.as_mut() else {
            return;
        };
        screen.window_size = (size.0 as usize, size.1 as usize);
        !screen.menu
    };
    // The screen's lock is let go: making the list asks the display's modes through it.
    let (gfx, system) = (o.gfx, o.system);
    let display = &gfx.display;
    let race = display.mode.race_mode.get();
    let Some(mode) =
        crate::gfx::monitor_sizes::race_mode_for(&display.modes.borrow(), race, size.0, size.1)
    else {
        log("platform: the window's new size cannot be kept (no number left for it)");
        return;
    };
    crate::gfx::monitor_sizes::set_window(Some(size));
    crate::gfx::monitor_sizes::set_settled_for(Settled::Window);
    display.mode.race_mode.set(mode);
    display
        .mode
        .menu_mode
        .set(rc2k_core::gfx::screen_modes::menu_mode_for(mode));
    if let Err(why) =
        crate::gfx::screen_mode_choices::screen_mode_choices(gfx, &gfx.draw_calls, system, false)
    {
        log(&format!(
            "platform: the screen mode choices are not made again: {why:?}"
        ));
    }
    if frame_is_race {
        // The 3D drawing noted so far, before the screen is changed.
        crate::draw_calls::fans::noted::flush();
        crate::shell::screen::remake_race_frame_now(gfx, system);
    }
}

/// The window put into the kept window mode, the race's size first fitted to the display it is to
/// cover. When the system refuses the mode the window stays one, and has its size back.
pub fn change_window_mode(o: crate::owners::Owners<'static>) {
    put_in_mode(o, true);
}

/// As `change_window_mode`; without `anyway` the mode is set only when the size changed.
fn put_in_mode(o: crate::owners::Owners<'static>, anyway: bool) {
    let before = crate::shell::screen::SCREEN
        .lock()
        .ok()
        .and_then(|s| s.as_ref().map(|s| s.window_size));
    let fitted = fit_display(o);
    if !fitted && !anyway {
        return;
    }
    crate::shell::screen::apply_window_mode();
    if window_mode::get() != WindowMode::Window {
        return;
    }
    match before.filter(|_| fitted) {
        Some((w, h)) => take_window_size(o, (w as u32, h as u32)),
        // Out of full screen: the window's own size is looked at once it is still, whether or not
        // the system says it changed.
        None => note_resize(u64::from(crate::platform::os::ticks())),
    }
}

/// The race's size made the display's own when the window is to cover a display the size was not
/// settled for (`resolutions::size_from_display`); a running race's frame is made again at it.
/// Called before the window is put into its mode. Whether the window's size changed.
fn fit_display(o: crate::owners::Owners<'static>) -> bool {
    use crate::gfx::monitor_sizes;
    if window_mode::get() == WindowMode::Window {
        monitor_sizes::set_settled_for(Settled::Window);
        return false;
    }
    let racing = o.race.course.in_race();
    // While a race loads its frame stays; the size is taken the next time the list is made.
    let ready = crate::shell::screen::SCREEN
        .lock()
        .is_ok_and(|s| s.as_ref().is_some_and(|s| s.menu || racing));
    let desktop = crate::shell::screen::monitor_modes().1;
    let settled = desktop.is_none_or(|on| monitor_sizes::settled_for() == Settled::Display(on));
    if !ready || settled {
        return false;
    }
    let (gfx, system) = (o.gfx, o.system);
    if let Err(why) =
        crate::gfx::screen_mode_choices::screen_mode_choices(gfx, &gfx.draw_calls, system, false)
    {
        log(&format!(
            "platform: the screen mode choices are not made again: {why:?}"
        ));
        return false;
    }
    let Some((w, h)) = crate::shell::screen::mode_size(gfx, gfx.display.mode.race_mode.get())
    else {
        return false;
    };
    let size = (w as usize, h as usize);
    let frame_is_race = {
        let Ok(mut guard) = crate::shell::screen::SCREEN.lock() else {
            return false;
        };
        let Some(screen) = guard.as_mut() else {
            return false;
        };
        if screen.window_size == size {
            return false;
        }
        screen.window_size = size;
        !screen.menu
    };
    if frame_is_race {
        crate::draw_calls::fans::noted::flush();
        crate::shell::screen::remake_race_frame_now(gfx, system);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resize_is_taken_once_still() {
        assert!(!settled(NONE, 10_000));
        assert!(!settled(1_000, 1_399));
        assert!(settled(1_000, 1_400));
    }

    #[test]
    fn only_a_new_size_the_options_can_keep_is_taken() {
        assert_eq!(size_to_take((1234, 777), (800, 600)), Some((1234, 777)));
        assert_eq!(size_to_take((800, 600), (800, 600)), None);
        assert_eq!(size_to_take((200, 600), (800, 600)), None);
        assert_eq!(size_to_take((800, 20000), (800, 600)), None);
    }
}
