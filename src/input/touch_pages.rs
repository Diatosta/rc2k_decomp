//! What the pages that take their own taps share with the touch screen's gestures
//! (`shell::touch_menu`): the gesture recogniser, how many such pages run (the installer's, the
//! port's own dialog-style pages, a notice over a page), and the last tap on them not yet taken.
//! The pages are in the front end and the window's events in the root, so the state lives here,
//! below both.

use rc2k_core::input::menu_touch::Gestures;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, PoisonError};

static GESTURES: Mutex<Gestures> = Mutex::new(Gestures::new());

/// How many pages that take their own taps are running (they keep their own pieces and highlight,
/// not the menus' items), so a tap is left for the innermost page to take (`take_installer_tap`).
/// A page opened by another (the save code page's scan, a notice over it) counts one more; each
/// leaving counts one less.
static PAGES: AtomicUsize = AtomicUsize::new(0);

/// The last tap on such a page not yet taken, in the frame's pixels.
static TAP: Mutex<Option<(f32, f32)>> = Mutex::new(None);

/// The gesture recogniser.
pub fn gestures() -> MutexGuard<'static, Gestures> {
    GESTURES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether a page that takes its own taps is running.
pub fn pages_running() -> bool {
    PAGES.load(Relaxed) != 0
}

/// A tap on the running page, where it was in the frame's pixels.
pub fn give_installer_tap(point: (f32, f32)) {
    *TAP.lock().unwrap_or_else(PoisonError::into_inner) = Some(point);
}

fn clear_tap() {
    *TAP.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// While it lives, the page (the installer's, or a dialog-style page of the port's own) is the
/// one taps are for. Pages may nest.
pub struct InstallerPage;

impl InstallerPage {
    pub fn begin() -> Self {
        PAGES.fetch_add(1, Relaxed);
        set_immediate(true);
        clear_tap();
        InstallerPage
    }
}

impl Drop for InstallerPage {
    fn drop(&mut self) {
        if PAGES.fetch_sub(1, Relaxed) == 1 {
            set_immediate(false);
        }
        clear_tap();
    }
}

/// Pages that take their own taps get them when the finger lifts, not after the double-tap
/// window; the game's menus keep the window.
fn set_immediate(on: bool) {
    gestures().set_immediate(on);
}

/// The page acted on the tap it took (it was on a button): the tap is not the first of a double
/// tap (a double tap off a button is Back).
pub fn tap_used() {
    gestures().tap_used();
}

/// Whether sideways drags give the key on the finger's side (a page that is not a carousel).
pub fn set_direct_sideways(on: bool) {
    gestures().set_direct_sideways(on);
}

/// The tap on the installer's page since the last call, if any: where, in the frame's pixels.
pub fn take_installer_tap() -> Option<(f32, f32)> {
    TAP.lock().unwrap_or_else(PoisonError::into_inner).take()
}
