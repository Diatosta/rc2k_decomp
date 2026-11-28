//! How a car stands in a race, and what the race left for it: no result, the race left, or a
//! result. The race keeps it as one word (all ones for none, all ones but the lowest bit for
//! left); the rules meet it only through this type. A car's own state while the race runs is the
//! same word: 0 while it still races, 2 once it crossed the line.

/// The word a race leaves when the car has no result.
const NO_RESULT_WORD: u32 = u32::MAX;
/// The word a race leaves when the player left it.
const LEFT_WORD: u32 = u32::MAX - 1;

/// A car's outcome of a race (while it runs: its standing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaceOutcome {
    /// The car has no result (no time).
    NoResult,
    /// The player left the race.
    Left,
    /// The car has a result: the race's own word for it.
    Finished(u32),
}

impl Default for RaceOutcome {
    /// The outcome of the zero word: still racing.
    fn default() -> Self {
        Self::RACING
    }
}

impl RaceOutcome {
    /// A car still in the race: the word 0.
    pub const RACING: Self = Self::Finished(0);
    /// A car that crossed the finishing line: the word 2.
    pub const CROSSED_THE_LINE: Self = Self::Finished(2);

    /// The outcome a race's word stands for.
    pub const fn from_word(word: u32) -> Self {
        match word {
            NO_RESULT_WORD => Self::NoResult,
            LEFT_WORD => Self::Left,
            result => Self::Finished(result),
        }
    }

    /// Whether the car has a result: anything but "no result" (a race left counts).
    pub const fn has_result(self) -> bool {
        !matches!(self, Self::NoResult)
    }

    /// The word the race keeps for the outcome.
    pub const fn word(self) -> u32 {
        match self {
            Self::NoResult => NO_RESULT_WORD,
            Self::Left => LEFT_WORD,
            Self::Finished(result) => result,
        }
    }
}

/// Whether any of the cars has an outcome that is not "no result": the cars' outcomes are taken
/// as the words and-ed together, which is "no result" only when every car has none.
pub fn any_has_result(outcomes: impl IntoIterator<Item = RaceOutcome>) -> bool {
    outcomes.into_iter().any(RaceOutcome::has_result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_round_trip() {
        for word in [0, 1, 7, u32::MAX - 2, u32::MAX - 1, u32::MAX] {
            assert_eq!(RaceOutcome::from_word(word).word(), word);
        }
        assert_eq!(RaceOutcome::from_word(u32::MAX), RaceOutcome::NoResult);
        assert_eq!(RaceOutcome::from_word(u32::MAX - 1), RaceOutcome::Left);
        assert_eq!(RaceOutcome::from_word(5), RaceOutcome::Finished(5));
    }

    #[test]
    fn a_car_in_the_race_is_racing_until_it_crosses_the_line() {
        assert_eq!(RaceOutcome::from_word(0), RaceOutcome::RACING);
        assert_eq!(RaceOutcome::from_word(2), RaceOutcome::CROSSED_THE_LINE);
        assert_eq!(RaceOutcome::RACING.word(), 0);
        assert_eq!(RaceOutcome::CROSSED_THE_LINE.word(), 2);
    }

    #[test]
    fn the_and_of_the_words_is_none_only_when_all_are() {
        let words = [0, 3, u32::MAX - 1, u32::MAX];
        for a in words {
            for b in words {
                let anded = RaceOutcome::from_word(a & b) != RaceOutcome::NoResult;
                let any = any_has_result([RaceOutcome::from_word(a), RaceOutcome::from_word(b)]);
                assert_eq!(any, anded, "{a:#x} {b:#x}");
            }
        }
    }
}
