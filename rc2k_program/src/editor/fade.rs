//! A fade of the picture over faces along picked corners: the rule the editor's own Fade uses, so
//! a mode that takes [`HostEditIn::OverFade`](super::calls::HostEditIn::OverFade) over makes the
//! same fade the editor makes.
//!
//! ```
//! use rc2k_program::editor::fade;
//!
//! // Three corners in a row, 10 m apart (65 536 course units to a metre).
//! let metre = 65_536;
//! let corners = [[0, 0, 0], [10 * metre, 0, 0], [20 * metre, 0, 0]];
//! assert_eq!(fade::along(&corners), Some(vec![0, 128, 255]));
//! ```

use alloc::vec::Vec;

/// The opacity, 0 (clear) to 255 (full), at each of `places` (in course units, in the order
/// picked) for a fade that is clear at the first place and full at the last.
///
/// A place takes the share of the straight way from the first place to the last that it lies
/// along (measured square to the way); a place beyond an end takes that end's opacity. `None`
/// for fewer than two places, or a first and last place that are one place.
pub fn along(places: &[[i32; 3]]) -> Option<Vec<u8>> {
    let (first, last) = (*places.first()?, *places.last()?);
    if places.len() < 2 {
        return None;
    }
    // The squares of a way across the whole course are past an `i64`.
    let way = [0, 1, 2].map(|k| i128::from(last[k]) - i128::from(first[k]));
    let length: i128 = way.iter().map(|w| w * w).sum();
    if length == 0 {
        return None;
    }
    Some(
        places
            .iter()
            .map(|p| {
                let on: i128 = (0..3)
                    .map(|k| (i128::from(p[k]) - i128::from(first[k])) * way[k])
                    .sum();
                // Rounded to the nearest of the 255 steps.
                let share = (on * 255 * 2 + length) / (length * 2);
                share.clamp(0, 255) as u8
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn a_fade_goes_from_clear_at_the_first_place_to_full_at_the_last() {
        let places = [[0, 0, 0], [0, 0, 1000], [0, 0, 2000], [0, 0, 4000]];
        assert_eq!(along(&places), Some(vec![0, 64, 128, 255]));
    }

    #[test]
    fn a_place_off_the_line_takes_its_foot_and_one_beyond_an_end_that_end() {
        let places = [
            [0, 0, 0],
            [500, 300, 2000],
            [0, 0, -50],
            [900, 0, 9999],
            [0, 0, 4000],
        ];
        assert_eq!(along(&places), Some(vec![0, 128, 0, 255, 255]));
    }

    #[test]
    fn a_fade_may_go_from_one_end_of_the_course_numbers_to_the_other() {
        let end = i32::MAX;
        assert_eq!(
            along(&[[-end; 3], [0; 3], [end; 3]]),
            Some(vec![0, 128, 255])
        );
    }

    #[test]
    fn one_place_or_two_at_one_spot_make_no_fade() {
        assert_eq!(along(&[[1, 2, 3]]), None);
        assert_eq!(along(&[[1, 2, 3], [4, 5, 6], [1, 2, 3]]), None);
        assert_eq!(along(&[]), None);
    }
}
