//! The progress bar of a course made of several stages: one part between two of the places the
//! course times (each stage's start, splits and finish) where the bar has room, else between the
//! places that are kept.
//!
//! The bar holds `rc2k_core::race::panel::MOST_OVERLAY_PARTS` parts. A course that times more places
//! than that keeps the places that bound a stage (its start and finish lines), so that the bar still
//! shows where each stage ends, and spreads the rest of the parts over the splits evenly.

use rc2k_program::built::{TIMED_FINISH, TIMED_START};

/// The places (their numbers from 0, in order) that bound the parts of the bar for a course whose
/// timed places have the roles `roles`: all of them when `most_parts` parts fit between them,
/// else the course's first and last, its stage lines and as many splits as there is room for.
/// Always at least two for a course of two places or more.
pub fn boundaries(roles: &[u8], most_parts: usize) -> Vec<usize> {
    let count = roles.len();
    if count <= most_parts + 1 {
        return (0..count).collect();
    }
    let lines: Vec<usize> = (0..count)
        .filter(|&n| n == 0 || n == count - 1 || matches!(roles[n], TIMED_START | TIMED_FINISH))
        .collect();
    if lines.len() > most_parts + 1 {
        // More stages than parts: only the lines can be shown, spread evenly.
        return evenly(&lines, most_parts + 1);
    }
    let splits: Vec<usize> = (0..count).filter(|n| !lines.contains(n)).collect();
    let mut kept = lines.clone();
    kept.extend(evenly(&splits, most_parts + 1 - lines.len()));
    kept.sort_unstable();
    kept
}

/// `wanted` of `from`, evenly spaced and in order (all of them when there are no more than that).
fn evenly(from: &[usize], wanted: usize) -> Vec<usize> {
    if from.len() <= wanted {
        return from.to_vec();
    }
    // The first and last stay; the others are taken at equal steps along the list.
    let last = from.len() - 1;
    (0..wanted)
        .map(|k| from[(k * last + (wanted - 1) / 2) / (wanted - 1).max(1)])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::built::TIMED_SPLIT;

    /// Two stages of a start, `splits` splits and a finish each.
    fn roles(splits: usize, stages: usize) -> Vec<u8> {
        let mut roles = Vec::new();
        for _ in 0..stages {
            roles.push(TIMED_START);
            roles.extend(std::iter::repeat_n(TIMED_SPLIT, splits));
            roles.push(TIMED_FINISH);
        }
        roles
    }

    #[test]
    fn a_course_that_fits_has_a_part_between_every_two_places() {
        let r = roles(4, 6);
        assert_eq!(r.len(), 36);
        assert_eq!(boundaries(&r, 64), (0..36).collect::<Vec<_>>());
        assert_eq!(boundaries(&r, 35), (0..36).collect::<Vec<_>>());
    }

    #[test]
    fn a_course_that_does_not_fit_keeps_its_stage_lines_and_spreads_the_splits() {
        let r = roles(10, 6);
        assert_eq!(r.len(), 72);
        let kept = boundaries(&r, 64);
        assert_eq!(kept.len(), 65);
        assert!(kept.windows(2).all(|w| w[0] < w[1]));
        assert_eq!((kept[0], *kept.last().unwrap()), (0, 71));
        // Every start and finish line is still a bound.
        for (n, role) in r.iter().enumerate() {
            if matches!(*role, TIMED_START | TIMED_FINISH) {
                assert!(kept.contains(&n), "place {n}");
            }
        }
    }

    #[test]
    fn more_stages_than_parts_spread_the_lines() {
        let r = roles(0, 40);
        let kept = boundaries(&r, 10);
        assert_eq!(kept.len(), 11);
        assert_eq!((kept[0], kept[10]), (0, 79));
    }

    #[test]
    fn a_short_course_is_all_there_is() {
        assert_eq!(boundaries(&[], 64), Vec::<usize>::new());
        assert_eq!(boundaries(&[TIMED_START, TIMED_FINISH], 64), [0, 1]);
    }
}
