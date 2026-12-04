//! A place in a plain record that a table of fields hands out: one word of a record, whatever
//! its type (`u32`, `i32`, `f32`, a flag or a state), read and written as its bits.

use rc2k_core::race::outcome::RaceOutcome;
use rc2k_core::words::{optional_from_word, optional_to_word};

/// One word of a plain record, to write.
pub enum WordMut<'a> {
    U32(&'a mut u32),
    Int(&'a mut i32),
    Float(&'a mut f32),
    /// A flag held as a word: 1 or 0 as bits, any other word set as true.
    Flag(&'a mut bool),
    /// A number that may be none, held as all ones for none.
    Optional(&'a mut Option<u32>),
    /// A car's outcome of the race, held as its word.
    Outcome(&'a mut RaceOutcome),
}

impl WordMut<'_> {
    /// The word's bits.
    pub fn bits(&self) -> u32 {
        match self {
            Self::U32(v) => **v,
            Self::Int(v) => **v as u32,
            Self::Float(v) => v.to_bits(),
            Self::Flag(v) => u32::from(**v),
            Self::Optional(v) => optional_to_word(**v),
            Self::Outcome(v) => v.word(),
        }
    }

    /// The word put in, as bits.
    pub fn set_bits(&mut self, bits: u32) {
        match self {
            Self::U32(v) => **v = bits,
            Self::Int(v) => **v = bits as i32,
            Self::Float(v) => **v = f32::from_bits(bits),
            Self::Flag(v) => **v = bits != 0,
            Self::Optional(v) => **v = optional_from_word(bits),
            Self::Outcome(v) => **v = RaceOutcome::from_word(bits),
        }
    }
}

impl<'a> From<&'a mut u32> for WordMut<'a> {
    fn from(v: &'a mut u32) -> Self {
        Self::U32(v)
    }
}

impl<'a> From<&'a mut i32> for WordMut<'a> {
    fn from(v: &'a mut i32) -> Self {
        Self::Int(v)
    }
}

impl<'a> From<&'a mut f32> for WordMut<'a> {
    fn from(v: &'a mut f32) -> Self {
        Self::Float(v)
    }
}

impl<'a> From<&'a mut bool> for WordMut<'a> {
    fn from(v: &'a mut bool) -> Self {
        Self::Flag(v)
    }
}

impl<'a> From<&'a mut Option<u32>> for WordMut<'a> {
    fn from(v: &'a mut Option<u32>) -> Self {
        Self::Optional(v)
    }
}

impl<'a> From<&'a mut RaceOutcome> for WordMut<'a> {
    fn from(v: &'a mut RaceOutcome) -> Self {
        Self::Outcome(v)
    }
}
