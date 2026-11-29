//! A number the game keeps as a word that may be none, all ones standing for none.

/// The word that stands for none.
pub const NONE_WORD: u32 = u32::MAX;

/// The number a word stands for, none for all ones.
pub const fn optional_from_word(word: u32) -> Option<u32> {
    if word == NONE_WORD { None } else { Some(word) }
}

/// The word a number that may be none is kept as.
pub const fn optional_to_word(number: Option<u32>) -> u32 {
    match number {
        Some(number) => number,
        None => NONE_WORD,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_but_all_ones_is_a_number() {
        for word in [0, 1, 5, u32::MAX - 1, u32::MAX] {
            assert_eq!(optional_to_word(optional_from_word(word)), word);
        }
        assert_eq!(optional_from_word(u32::MAX), None);
        assert_eq!(optional_from_word(u32::MAX - 1), Some(u32::MAX - 1));
        assert_eq!(optional_to_word(None), u32::MAX);
    }
}
