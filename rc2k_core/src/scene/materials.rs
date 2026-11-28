//! What an object's drawing takes from its kind's record: the kind's way, and for a kind that
//! moves between two shapes (way 4) the bytes between them and the clock of four phases the
//! fraction of the way it has moved comes from.

/// The way of a kind with two shapes.
pub const MOVING: u32 = 4;

/// The phases' lengths: four bases, four random parts, and a 0.
pub const LENGTHS: [u32; 9] = [200, 400, 200, 400, 400, 400, 400, 400, 0];

/// The most time a step of the clock adds.
pub const MOST_STEP: u32 = 100;

/// The bytes between an object's two shapes: the next object's first point less this one's,
/// times 12.
pub fn move_by(first_points: [u32; 2]) -> u32 {
    first_points[1]
        .wrapping_sub(first_points[0])
        .wrapping_mul(12)
}

/// The phase of a moving object's clock (a word of the face's record), going round the four.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The shapes are apart: the fraction is 0 (and any word past the three).
    Apart,
    /// The fraction rises with the time into the phase.
    Rising,
    /// The fraction is 1.
    Together,
    /// The fraction falls with the time into the phase.
    Falling,
}

impl Phase {
    /// The phase a record's word holds.
    pub fn from_word(word: u32) -> Self {
        match word {
            1 => Self::Rising,
            2 => Self::Together,
            3 => Self::Falling,
            _ => Self::Apart,
        }
    }
}

/// The word of the phase after the one `word` holds, as the clock keeps it (one of four).
pub fn next_phase_word(word: u32) -> u32 {
    (word + 1) & 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_phases_go_round_the_four() {
        assert_eq!(move_by([0x100, 0x103]), 36);
        let words: Vec<u32> = (0..5)
            .scan(0, |w, _| {
                *w = next_phase_word(*w);
                Some(*w)
            })
            .collect();
        assert_eq!(words, [1, 2, 3, 0, 1]);
        assert_eq!(
            [0, 1, 2, 3, 4].map(Phase::from_word),
            [
                Phase::Apart,
                Phase::Rising,
                Phase::Together,
                Phase::Falling,
                Phase::Apart
            ]
        );
    }
}
