//! The mouse wheel as steps. A notch of the wheel arrives as a value that may be spread over
//! several frames (smooth scrolling), so a step cannot be taken for each non-zero value: the values
//! are summed, a step is taken for each whole unit of the sum, and the rest is kept.

/// Adds `delta` (the wheel's value this frame) to `sum` and returns the whole steps it now holds,
/// positive or negative, leaving the remainder in `sum`.
pub fn steps(sum: &mut f32, delta: f32) -> i32 {
    *sum += delta;
    let whole = sum.trunc();
    *sum -= whole;
    whole as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notch_spread_over_frames_is_one_step() {
        let mut sum = 0.0;
        let total: i32 = [0.25, 0.25, 0.25, 0.25, 0.0]
            .iter()
            .map(|&d| steps(&mut sum, d))
            .sum();
        assert_eq!(total, 1);
        assert!(sum.abs() < 1e-6);
    }

    #[test]
    fn the_remainder_is_kept_and_the_direction_counts() {
        let mut sum = 0.0;
        assert_eq!(steps(&mut sum, 0.6), 0);
        assert_eq!(steps(&mut sum, 0.6), 1);
        assert!((sum - 0.2).abs() < 1e-6);
        assert_eq!(steps(&mut sum, -2.5), -2);
        assert!((sum + 0.3).abs() < 1e-6);
    }
}
