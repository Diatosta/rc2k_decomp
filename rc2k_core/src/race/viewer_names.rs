//! The key and the controller's button that show and hide the names over the cars, in the replay
//! viewer: what each press does there.

use crate::input::frame::SCREENSHOT_KEY;
use crate::input::scan_codes;
use crate::menu::list_menu::MOVES;

/// Whether `key` is the player's names key `names_key`. Escape always leaves, whatever the player's
/// keys are.
pub fn is_names_key(names_key: u8, key: u8) -> bool {
    key == names_key && key != scan_codes::ESCAPE
}

/// Whether a press of the names key or button shows or hides the names on the still picture. The
/// same press may have given the viewer `key` (0 for none), and `used` tells whether that was one
/// of its shortcuts there: what the viewer does with a key goes first.
pub fn acts_on_still(key: u8, used: bool) -> bool {
    let always_the_viewers = MOVES.contains(&key)
        || [scan_codes::ENTER, scan_codes::ESCAPE, SCREENSHOT_KEY].contains(&key);
    !used && !always_the_viewers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_key_is_the_names_key_unless_it_is_escape() {
        assert!(is_names_key(scan_codes::N, scan_codes::N));
        assert!(!is_names_key(scan_codes::N, scan_codes::M));
        assert!(!is_names_key(scan_codes::ESCAPE, scan_codes::ESCAPE));
    }

    #[test]
    fn a_press_the_viewer_has_no_use_for_acts_on_the_still_picture() {
        // A controller's button that gives no key, and a key that is none of the shortcuts.
        assert!(acts_on_still(0, false));
        assert!(acts_on_still(scan_codes::N, false));
    }

    #[test]
    fn the_viewers_own_keys_go_first_on_the_still_picture() {
        assert!(!acts_on_still(scan_codes::Z, true));
        // The list's keys are its own even where they lead nowhere.
        for key in MOVES {
            assert!(!acts_on_still(key, false));
        }
        for key in [scan_codes::ENTER, scan_codes::ESCAPE, SCREENSHOT_KEY] {
            assert!(!acts_on_still(key, false));
        }
    }
}
