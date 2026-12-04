//! The stage screens' choices: the speeches, the welcome picture and the items that pick a page.

use super::event::EventType;
use super::modes::EventMode;
use crate::Invalid;

/// The stage speeches' table has this many entries.
pub(crate) const STAGE_SPEECHES: u32 = 0x40;

/// The highest section the rally speeches' and welcome pictures' tables are read at; a higher
/// one is refused.
pub(crate) const LAST_SECTION: u32 = 0x20;

/// The speeches play in the championship only.
pub fn championship(mode: EventMode) -> bool {
    mode == EventMode::Championship
}

/// `menu::play_stage_speech`: the speech entry for the record's speech number (`entry`
/// reads the table). Refused: a number past the table, a null entry.
pub fn stage_speech(speech: u32, entry: impl FnOnce(u32) -> u32) -> Result<u32, Invalid> {
    if speech >= STAGE_SPEECHES {
        return Err(Invalid("a stage speech past 0x40"));
    }
    match entry(speech) {
        0 => Err(Invalid("a null stage speech")),
        at => Ok(at),
    }
}

/// The section a table by section is read at. Refused: past `LAST_SECTION`.
pub fn small_section(section: u32) -> Result<u32, Invalid> {
    if section > LAST_SECTION {
        return Err(Invalid("a section past 0x20 (a table read unchecked)"));
    }
    Ok(section)
}

/// `menu::play_rally_speech`: in the championship the section whose speech plays (held
/// to the table), elsewhere none (and the section not looked at).
pub fn rally_speech(
    mode: EventMode,
    section: impl FnOnce() -> u32,
) -> Result<Option<u32>, Invalid> {
    if championship(mode) {
        small_section(section()).map(Some)
    } else {
        Ok(None)
    }
}

/// The welcome pictures' two tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Welcome {
    /// `MenuLists.welcome_championship[0]`, the championship's.
    Championship,
    /// `MenuLists.welcome_other[0]`, the others' (the A8 championship's).
    Other,
}

/// `menu::load_welcome_picture`: the table by the event mode.
pub fn welcome(mode: EventMode) -> Welcome {
    if championship(mode) {
        Welcome::Championship
    } else {
        Welcome::Other
    }
}

/// `menu::view_stage_details`: the time trial's stage details page (true) or the stage view, by
/// event type.
pub fn time_trial_details(event_type: EventType) -> bool {
    event_type == EventType::TimeTrial
}

/// Whether the new simulation is unlocked (the A8 game's switch). The word 1 unlocks it, 0 locks
/// it; any other word an options file may hold locks it too and is kept as it was read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SimulationSwitch {
    /// The word 0.
    #[default]
    Locked,
    /// The word 1.
    Unlocked,
    /// Any other word: the simulation stays locked.
    Other(u32),
}

impl SimulationSwitch {
    /// The switch a word stands for.
    pub const fn from_word(word: u32) -> Self {
        match word {
            0 => Self::Locked,
            1 => Self::Unlocked,
            other => Self::Other(other),
        }
    }

    /// The word the game keeps for the switch.
    pub const fn word(self) -> u32 {
        match self {
            Self::Locked => 0,
            Self::Unlocked => 1,
            Self::Other(word) => word,
        }
    }

    /// Whether the new simulation may start: only the word 1 allows it.
    pub const fn is_unlocked(self) -> bool {
        matches!(self, Self::Unlocked)
    }
}

/// Refused a new simulation: the menu's sound 8, then this long a sleep (ms).
pub const REFUSED_SOUND: u32 = 8;
pub const REFUSED_SLEEP: u32 = 0xFA;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices() {
        assert_eq!(stage_speech(3, |n| 0x100 + n), Ok(0x103));
        assert!(stage_speech(0x40, |_| unreachable!()).is_err());
        assert!(stage_speech(1, |_| 0).is_err());
        assert_eq!(
            rally_speech(EventMode::Championship, || 0x20),
            Ok(Some(0x20))
        );
        assert!(rally_speech(EventMode::Championship, || 0x21).is_err());
        assert_eq!(rally_speech(EventMode::A8, || unreachable!()), Ok(None));
        assert_eq!(welcome(EventMode::Championship), Welcome::Championship);
        assert_eq!(welcome(EventMode::A8), Welcome::Other);
        for word in [0, 1, 2, u32::MAX] {
            assert_eq!(SimulationSwitch::from_word(word).word(), word);
        }
        assert!(SimulationSwitch::from_word(1).is_unlocked());
        assert!(!SimulationSwitch::from_word(0).is_unlocked());
        assert!(!SimulationSwitch::from_word(2).is_unlocked());
        assert!(
            time_trial_details(EventType::TimeTrial)
                && !time_trial_details(EventType::Championship)
        );
    }
}
