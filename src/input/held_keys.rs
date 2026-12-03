//! The keys the window says are held, kept apart from the game's key table: the stage editor
//! clears that table every frame so the car's controls do not follow its flying keys, which also
//! drops a key that is only held (the keyboard sends repeats of a letter after a delay, and none
//! at all of a modifier). This record is written by the window's events alone and read by the
//! editor.

use crate::input::store::KEYS;
use std::sync::atomic::{AtomicBool, Ordering};

static HELD: [AtomicBool; KEYS] = [const { AtomicBool::new(false) }; KEYS];

/// A key (the game's key code) went down or up.
pub fn set(key: u8, down: bool) {
    if let Some(held) = HELD.get(usize::from(key)) {
        held.store(down, Ordering::Relaxed);
    }
}

/// Whether the key (the game's key code) is held (only the stage editor, in the builds that have it,
/// asks).
#[cfg(any(debug_ui, test))]
pub fn is_down(key: usize) -> bool {
    HELD.get(key)
        .is_some_and(|held| held.load(Ordering::Relaxed))
}

/// Every key let go: the window lost the focus, so the releases may never arrive.
pub fn release_all() {
    for held in &HELD {
        held.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_stays_held_until_it_is_released() {
        set(0x11, true);
        assert!(is_down(0x11));
        assert!(!is_down(0x1F));
        set(0x11, false);
        assert!(!is_down(0x11));
        set(0x20, true);
        release_all();
        assert!(!is_down(0x20));
        assert!(!is_down(KEYS + 5));
    }
}
