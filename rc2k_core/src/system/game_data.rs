//! What the game keeps between runs, loaded, and the names that are empty given defaults.

use crate::strings::format::{Pad, decimal};

/// What the setting `allsecretcars` asks for the secret cars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretCars {
    /// Setting 0: the secret cars are removed from the lists.
    Removed,
    /// Setting 1: the cheats that give them all are turned on (read again after the removal).
    All,
    /// Any other word, the unset one among them: the lists stay as they are.
    Untouched,
}

impl SecretCars {
    /// The setting `word` as the request it stands for.
    pub fn of_setting(word: u32) -> Self {
        match word {
            0 => Self::Removed,
            1 => Self::All,
            _ => Self::Untouched,
        }
    }
}

/// The setting `allsecretcars` before the settings file names it.
pub const SECRET_CARS_UNSET: u32 = u32::MAX;

/// The cheats' bits that give every car.
pub const ALL_CARS_CHEATS: u32 = 0x1FBC;

/// The players' default names (strings); the first is used when the user's name is empty.
pub const PLAYER_NAME_IDS: [u32; 4] = [0x18C, 0x18D, 0x18E, 0x18F];
/// The machine's default name.
pub const MACHINE_NAME_ID: u32 = 0x14D;
/// The room for the user's name.
pub const USER_NAME_ROOM: u32 = 0x1F;
/// The driver's name drawn from these strings: the first, and how many.
pub const DRIVER_NAME_IDS: (u32, u32) = (0x5A5, 0xB4);
/// A drawn driver's name may not start so (a developer's name: drawn again).
pub(crate) const TAKEN_PREFIX: [u8; 4] = *b"andr";
/// The tyre change's best time given with a new driver's name, in hundredths (210.00 s).
pub const TYRE_CHANGE_RECORD: u32 = 0x5208;
/// The slots of saved games, replays and car setups, and their default names' strings.
pub const SLOTS: u32 = 100;
pub const SAVEGAME_NAME_ID: u32 = 0x4E0;
pub const REPLAY_NAME_ID: u32 = 0x4E2;
pub const SETUP_NAME_ID: u32 = 0x4E1;

/// A default name: the string, `after`, a NUL; None when it does not fit `room`.
pub fn default_name(string: &[u8], after: &[u8], room: usize) -> Option<Vec<u8>> {
    let mut name = string.to_vec();
    name.extend_from_slice(after);
    name.push(0);
    (name.len() <= room).then_some(name)
}

/// A slot's default name: the string and the slot's number in two digits.
pub fn slot_name(string: &[u8], slot: u32, room: usize) -> Option<Vec<u8>> {
    default_name(string, &decimal(slot, Pad::Zeros(2)), room)
}

/// Whether a drawn driver's name (its first four bytes) must be drawn again.
pub fn drawn_again(first: [u8; 4]) -> bool {
    first == TAKEN_PREFIX
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(SecretCars::of_setting(0), SecretCars::Removed);
        assert_eq!(SecretCars::of_setting(1), SecretCars::All);
        assert_eq!(SecretCars::of_setting(2), SecretCars::Untouched);
        assert_eq!(
            SecretCars::of_setting(SECRET_CARS_UNSET),
            SecretCars::Untouched
        );
        assert_eq!(
            default_name(b"Player", b"", 0x20),
            Some(b"Player\0".to_vec())
        );
        assert_eq!(default_name(b"Player", b"", 6), None);
        assert_eq!(slot_name(b"Save ", 7, 0x20), Some(b"Save 07\0".to_vec()));
        assert!(drawn_again(*b"andr") && !drawn_again(*b"Andr"));
    }
}
