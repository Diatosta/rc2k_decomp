//! The numbers a command asks the game about, grouped into the fewest ranges: the game allows a
//! few questions to a call, and one question can ask for a run of numbers.

/// `numbers` (any order, repeats allowed) as ranges `(first, last)` in order, each holding numbers
/// within `span` of its first: a range of `span` numbers asks for no more than that many records.
/// The ranges are as few as that rule allows.
pub fn runs(numbers: &[u32], span: u32) -> Vec<(u32, u32)> {
    let mut sorted: Vec<u32> = numbers.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for n in sorted {
        match ranges.last_mut() {
            Some((first, last)) if n - *first < span => *last = n,
            _ => ranges.push((n, n)),
        }
    }
    ranges
}

/// Like `runs`, and a range also ends where the next number is more than `gap` past the last one:
/// the ranges hold few numbers nobody asked for.
pub fn runs_near(numbers: &[u32], span: u32, gap: u32) -> Vec<(u32, u32)> {
    let mut sorted: Vec<u32> = numbers.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for n in sorted {
        match ranges.last_mut() {
            Some((first, last)) if n - *first < span && n - *last <= gap => *last = n,
            _ => ranges.push((n, n)),
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_far_apart_are_ranges_of_their_own_when_a_gap_is_given() {
        assert_eq!(
            runs_near(&[9, 3, 4, 100], 2048, 8),
            vec![(3, 9), (100, 100)]
        );
        assert_eq!(runs_near(&[3, 9, 11], 2048, 8), vec![(3, 11)]);
        assert_eq!(runs_near(&[3, 9, 11], 8, 8), vec![(3, 9), (11, 11)]);
    }

    #[test]
    fn numbers_close_together_are_one_range() {
        assert_eq!(runs(&[9, 3, 3, 5], 16), vec![(3, 9)]);
    }

    #[test]
    fn a_range_holds_no_more_than_its_span() {
        assert_eq!(
            runs(&[0, 15, 16, 31, 32], 16),
            vec![(0, 15), (16, 31), (32, 32)]
        );
    }

    #[test]
    fn no_numbers_make_no_range() {
        assert!(runs(&[], 16).is_empty());
    }
}
