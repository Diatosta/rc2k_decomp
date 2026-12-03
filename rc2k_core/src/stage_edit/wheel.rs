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

/// How many seconds of flying at the speed one notch of the wheel moves the camera.
pub const SECONDS_PER_NOTCH: f64 = 0.25;

/// How far the camera moves for `notches` of the wheel (forward when positive) along the unit
/// vector `forward` of the view, at a flying speed in units a second.
pub fn dolly(forward: [f64; 3], speed: f64, notches: i32) -> [f64; 3] {
    let distance = speed * SECONDS_PER_NOTCH * f64::from(notches);
    forward.map(|v| v * distance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notch_moves_the_camera_along_the_view_by_the_speed() {
        assert_eq!(dolly([0.0, 0.0, 1.0], 40.0, 1), [0.0, 0.0, 10.0]);
        assert_eq!(dolly([0.0, 1.0, 0.0], 40.0, -2), [0.0, -20.0, 0.0]);
        assert_eq!(dolly([1.0, 0.0, 0.0], 100.0, 0), [0.0; 3]);
    }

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
