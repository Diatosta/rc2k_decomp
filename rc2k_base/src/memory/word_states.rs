//! The core's states that the game's records keep as one 32-bit word.
//!
//! A record field of such a state (`#[plain(word)]`) is walked, hashed, filled from a file and
//! held in a run of words as the word it stands for; the core says which word that is
//! (a function of the state's own type) and this file lines the state up with the record
//! traits, which are this crate's (the orphan rule leaves the impls here: the core does not
//! depend on this crate, and the game's crate owns neither side).

use crate::memory::cells::ZeroCells;
use crate::memory::plain_record::WordValue;
use crate::memory::plain_run::PlainRun;
use rc2k_core::menu::stage_screens::SimulationSwitch;
use rc2k_core::physics::gearbox::{GearChange, GearboxKind};
use rc2k_core::physics::parts::PartsLeft;
use rc2k_core::race::cars::DriverKind;
use rc2k_core::race::outcome::RaceOutcome;

/// Lines `$t` up with the record traits, from the pair of functions that turn it into its word
/// and back; `$zero` is the state of an all-zero word.
macro_rules! word_state {
    ($t:ty, $zero:expr, $to_word:expr, $from_word:expr) => {
        impl WordValue for $t {
            fn to_word(self) -> u32 {
                $to_word(self)
            }

            fn from_word(word: u32) -> Self {
                $from_word(word)
            }
        }

        impl PlainRun for $t {
            fn count(&self) -> usize {
                1
            }

            fn bits(&self, _: usize) -> u32 {
                WordValue::to_word(*self)
            }

            fn set_bits(&mut self, _: usize, v: u32) {
                *self = WordValue::from_word(v);
            }
        }

        impl ZeroCells for $t {
            const ZERO: Self = $zero;
        }
    };
}

word_state!(
    Option<GearChange>,
    None,
    GearChange::word,
    GearChange::from_word
);

word_state!(
    DriverKind,
    DriverKind::Empty,
    DriverKind::word,
    DriverKind::from_word
);

word_state!(
    GearboxKind,
    GearboxKind::Manual,
    GearboxKind::word,
    GearboxKind::from_word
);

word_state!(
    PartsLeft,
    PartsLeft::All,
    PartsLeft::word,
    PartsLeft::from_word
);

word_state!(
    RaceOutcome,
    RaceOutcome::RACING,
    RaceOutcome::word,
    RaceOutcome::from_word
);

word_state!(
    SimulationSwitch,
    SimulationSwitch::Locked,
    SimulationSwitch::word,
    SimulationSwitch::from_word
);

#[cfg(test)]
mod tests {
    use super::*;

    /// A state's word and the state of a word go back and forth, and the all-zero word is the
    /// state `ZeroCells` gives.
    #[test]
    fn states_are_their_words() {
        for change in [None, Some(GearChange::Up), Some(GearChange::Down)] {
            assert_eq!(<Option<GearChange>>::from_word(change.to_word()), change);
        }
        assert_eq!(
            <Option<GearChange> as WordValue>::from_word(0),
            ZeroCells::ZERO
        );
        for driver in [DriverKind::Empty, DriverKind::Player, DriverKind::Computer] {
            assert_eq!(DriverKind::from_word(driver.to_word()), driver);
        }
        assert_eq!(<DriverKind as WordValue>::from_word(0), ZeroCells::ZERO);
        for gearbox in [
            GearboxKind::Manual,
            GearboxKind::SemiAutomatic,
            GearboxKind::Automatic,
        ] {
            assert_eq!(GearboxKind::from_word(gearbox.to_word()), gearbox);
        }
        for parts in [
            PartsLeft::All,
            PartsLeft::FirstSetShort,
            PartsLeft::SecondSetShort,
        ] {
            assert_eq!(PartsLeft::from_word(parts.to_word()), parts);
        }
        assert_eq!(<PartsLeft as WordValue>::from_word(0), ZeroCells::ZERO);
        assert_eq!(<GearboxKind as WordValue>::from_word(0), ZeroCells::ZERO);
        for word in [0, 2, 7, u32::MAX - 1, u32::MAX] {
            assert_eq!(RaceOutcome::from_word(word).to_word(), word);
        }
        assert_eq!(<RaceOutcome as WordValue>::from_word(0), ZeroCells::ZERO);
        for word in [0, 1, 2, u32::MAX] {
            assert_eq!(SimulationSwitch::from_word(word).to_word(), word);
        }
        assert_eq!(
            <SimulationSwitch as WordValue>::from_word(0),
            ZeroCells::ZERO
        );
        let mut run = DriverKind::Empty;
        run.set_bits(0, 2);
        assert_eq!(
            (run, run.bits(0), run.count()),
            (DriverKind::Computer, 2, 1)
        );
    }
}
