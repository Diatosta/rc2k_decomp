//! The keyboard pages' tables: the
//! keys the redefine page works on, the copy of a player's controls the controller pages keep, and
//! the reserved keys. Bytes only, at addresses one past a multiple of four. One static.

use crate::memory::session::with_runs;
use rc2k_core::input::scan_codes;

/// The keys' tables.
pub struct KeyTables {
    /// The copy of the player's twelve keys the page works on (`menu::redefine_keys`).
    pub redefined_keys: [u8; 14],
    /// The 0x2C bytes of a player's controls the controller pages copy out and back
    /// (`menu::keep_player_keys`).
    pub controls: [u8; 44],
    /// The keys that cannot be taken, ended by a NUL.
    pub reserved_keys: [u8; 31],
}

impl KeyTables {
    pub const fn new() -> Self {
        KeyTables {
            redefined_keys: [0; 14],
            controls: with_runs::<44>(&[(
                0x0,
                &[
                    0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
                    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00,
                    0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
                    0x00, 0x01,
                ],
            )]),
            // Escape, F1 .. F12, the Windows keys and the menu key, and four extended keys the
            // game does not name (0x70, 0x63, 0x54, 0x71); then a NUL and the table's tail.
            reserved_keys: with_runs::<31>(&[(
                0x0,
                &[
                    0x70,
                    scan_codes::ESCAPE,
                    scan_codes::F1,
                    scan_codes::F2,
                    scan_codes::F3,
                    scan_codes::F4,
                    scan_codes::F5,
                    scan_codes::F6,
                    scan_codes::F7,
                    scan_codes::F8,
                    scan_codes::F9,
                    scan_codes::F10,
                    scan_codes::F11,
                    scan_codes::F12,
                    0x63,
                    0x54,
                    0x71,
                    scan_codes::LEFT_WINDOWS,
                    scan_codes::RIGHT_WINDOWS,
                    scan_codes::MENU,
                    0x00,
                    0x01,
                    0x01,
                    0x01,
                    0x01,
                    0x01,
                    0x01,
                    0x01,
                ],
            )]),
        }
    }
}
