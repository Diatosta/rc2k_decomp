//! The two modes the menus keep as words: the championship view's event mode and the class
//! pages' mode. Each is a number only where it is stored in a saved game or written by a flow's
//! variable; everywhere else it is one of these.

use crate::Invalid;

/// The kind of event the championship view shows (`ChampView.event_mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventMode {
    /// The rally championship.
    Championship = 2,
    /// A time trial: the players' set-ups are kept when it begins.
    TimeTrial = 3,
    /// The A8 rally championship.
    A8 = 0x13,
}

impl EventMode {
    /// The mode a stored word stands for. Refused: a word that is none of the modes.
    pub fn from_word(word: u32) -> Result<Self, Invalid> {
        match word {
            2 => Ok(Self::Championship),
            3 => Ok(Self::TimeTrial),
            0x13 => Ok(Self::A8),
            _ => Err(Invalid("an event mode that is none of the known ones")),
        }
    }

    /// The word stored for the mode.
    pub const fn word(self) -> u32 {
        self as u32
    }
}

/// Which classes the class pages walk (`MenuState.menus.class_mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassMode {
    /// The A8 championship: the entries without a group, its results from class 0.
    A8 = 1,
    /// The rally championship: the entries with a group, its pages from class 1.
    Championship = 2,
}

impl ClassMode {
    /// The mode a stored word stands for. Refused: a word that is none of the modes.
    pub fn from_word(word: u32) -> Result<Self, Invalid> {
        match word {
            1 => Ok(Self::A8),
            2 => Ok(Self::Championship),
            _ => Err(Invalid("a class mode that is none of the known ones")),
        }
    }

    /// The word stored for the mode.
    pub const fn word(self) -> u32 {
        self as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_modes_round_trip_and_unknown_words_are_refused() {
        for mode in [EventMode::Championship, EventMode::TimeTrial, EventMode::A8] {
            assert_eq!(EventMode::from_word(mode.word()), Ok(mode));
        }
        assert_eq!(EventMode::A8.word(), 0x13);
        assert!(EventMode::from_word(0).is_err());
        assert!(EventMode::from_word(0x14).is_err());
    }

    #[test]
    fn class_modes_round_trip_and_unknown_words_are_refused() {
        for mode in [ClassMode::A8, ClassMode::Championship] {
            assert_eq!(ClassMode::from_word(mode.word()), Ok(mode));
        }
        assert!(ClassMode::from_word(0).is_err());
        assert!(ClassMode::from_word(3).is_err());
    }
}
