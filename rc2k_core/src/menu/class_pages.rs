//! The class pages' passes: which classes are walked and which have a page.

use super::modes::{ClassMode, EventMode};
use crate::Invalid;
use std::ops::Range;

/// The most classes the passes take.
pub(crate) const MOST_CLASSES: u32 = 0x100;

/// The stage results' first class: 1 in the championship's class mode, else 0.
pub fn first_stage_class(mode: ClassMode) -> u32 {
    u32::from(mode == ClassMode::Championship)
}

/// The rally results' first class.
pub const FIRST_RALLY_CLASS: u32 = 0;

/// The championship's first class: 0 in the A8 championship when the class `mode` is not the
/// championship's, else 1; `event_mode` is asked only when the class mode is not the championship's.
pub fn first_championship_class(mode: ClassMode, event_mode: impl FnOnce() -> EventMode) -> u32 {
    if mode != ClassMode::Championship && event_mode() == EventMode::A8 {
        0
    } else {
        1
    }
}

/// The classes walked, `first` up to `count`. Refused: a count the loop would run past
/// (at or below the first, or past `MOST_CLASSES`).
pub fn classes(first: u32, count: u32) -> Result<Range<u32>, Invalid> {
    if count <= first || count > MOST_CLASSES {
        return Err(Invalid("a class count the loop would run past"));
    }
    Ok(first..count)
}

/// A class has a page when a player (an entry's +4 1 .. 4) is
/// in it; of the `entries`, `class_of` gives each one's class and `who` its +4 (asked only for
/// those in the class).
pub fn has_player(
    entries: usize,
    class_of: impl Fn(usize) -> u32,
    who: impl Fn(usize) -> u32,
    class: u32,
) -> bool {
    (0..entries).any(|n| class_of(n) == class && (1..=4).contains(&who(n)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_and_pages() {
        assert_eq!(first_stage_class(ClassMode::Championship), 1);
        assert_eq!(first_stage_class(ClassMode::A8), 0);
        assert_eq!(
            first_championship_class(ClassMode::Championship, || unreachable!()),
            1
        );
        assert_eq!(first_championship_class(ClassMode::A8, || EventMode::A8), 0);
        assert_eq!(
            first_championship_class(ClassMode::A8, || EventMode::Championship),
            1
        );
        assert_eq!(classes(1, 3), Ok(1..3));
        assert!(classes(1, 1).is_err() && classes(0, 0x101).is_err());
        let e = [(0, 0), (1, 5), (2, 3), (3, 4)];
        let has = |c| has_player(4, |n| e[n].0, |n| e[n].1, c);
        assert!(!has(0) && !has(1) && has(2) && has(3));
    }
}
