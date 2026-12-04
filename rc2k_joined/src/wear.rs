//! A connected rally's car wear: the six stages are one drive with no service between them, so
//! each step's wear and damage count at a sixth of a stage's, and the car lasts the rally as it
//! lasts one stage.

/// How many stages' wear the car takes over the whole rally: a step's rise in a gauge counts
/// as this part of it.
pub const STAGES_OF_WEAR: f32 = 6.0;

/// A gauge after this step's wear (`before` and `after` the step's own sums and holds): its rise
/// or fall counted at a sixth.
pub fn gauge_after(before: f32, after: f32) -> f32 {
    before + (after - before) / STAGES_OF_WEAR
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_counts_at_a_sixth() {
        assert_eq!(gauge_after(0.5, 0.5), 0.5);
        assert_eq!(gauge_after(0.0, 0.6), 0.1);
        assert_eq!(gauge_after(1.0, 0.4), 0.9);
        // Six steps of the rally wear as much as one of a stage.
        let mut gauge = 0.0f32;
        for _ in 0..6 {
            gauge = gauge_after(gauge, gauge + 0.12);
        }
        assert!((gauge - 0.12).abs() < 1e-6);
    }
}
