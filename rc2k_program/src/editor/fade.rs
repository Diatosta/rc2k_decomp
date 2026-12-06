//! A fade along picked corners: the one rule the host's own editor and a mod's mode share, so that
//! a fade made by hand is the same wherever it is made.

use alloc::vec::Vec;

/// The opacity (0 clear .. 255 full) at each of `places` for a fade that is clear at the first place
/// and full at the last: a place takes the share of the way from the first to the last that its
/// foot is at (the way is a straight line in space; a place beyond an end takes that end's).
/// `None` where there are fewer than two places or the first and the last are at one place.
pub fn along(places: &[[i32; 3]]) -> Option<Vec<u8>> {
    let (first, last) = (*places.first()?, *places.last()?);
    if places.len() < 2 {
        return None;
    }
    let way = [0, 1, 2].map(|k| i64::from(last[k]) - i64::from(first[k]));
    let length: i64 = way.iter().map(|w| w * w / 16).sum();
    if length == 0 {
        return None;
    }
    Some(
        places
            .iter()
            .map(|p| {
                let on: i64 = (0..3)
                    .map(|k| (i64::from(p[k]) - i64::from(first[k])) * way[k] / 16)
                    .sum();
                // Rounded to the nearest of the 255 steps.
                let share =
                    (i128::from(on) * 255 * 2 + i128::from(length)) / (i128::from(length) * 2);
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
    fn one_place_or_two_at_one_spot_make_no_fade() {
        assert_eq!(along(&[[1, 2, 3]]), None);
        assert_eq!(along(&[[1, 2, 3], [4, 5, 6], [1, 2, 3]]), None);
        assert_eq!(along(&[]), None);
    }
}
