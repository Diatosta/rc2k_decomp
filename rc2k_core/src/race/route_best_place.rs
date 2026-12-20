//! The best place the arcade lets the player climb to on a course made of several stages.
//!
//! A level of the game's arcade is six stages, and each caps how high the player can climb in it
//! (the level tables' best place by stage: 15th, 10th, 7th, 5th, 3rd, 1st): once the cars behind
//! the player reach the count that place leaves, no new rival is put ahead. A course a program
//! joins from several stages is one race; its best place follows the joined stage the player is
//! in, the six steps spread over the course's stages, so that each stage of the course is a step
//! up the field as each stage of a level is and the first place is open in the last stage only.
//!
//! The spread: joined stage `k` of `n` reads the six-step table at `5k / (n - 1)` (rounded down).
//! Six stages read the table as a level does; the first stage always reads the first step and the
//! last stage the last (the first place); fewer stages skip steps, more repeat them. A course of
//! one stage reads the last step, as a level of one race does.

/// The steps of the level tables: one for each stage of a level.
pub const STEPS: usize = 6;

/// The checkpoint each joined stage of a course begins at, in order: `places` are the checkpoint
/// and stage of each timed place of the course, in order along it; a joined stage begins at the
/// first place of each run of places of one stage (a stage may come again later in the course,
/// which is another joined stage). Empty for a course with no places.
pub fn stage_starts(places: &[(u32, u32)]) -> Vec<u32> {
    let mut starts = Vec::new();
    let mut last = None;
    for &(checkpoint, stage) in places {
        if last != Some(stage) {
            starts.push(checkpoint);
            last = Some(stage);
        }
    }
    starts
}

/// The joined stage (from 0) a car at `checkpoint` is in: the last whose start (`stage_starts`) it
/// has reached; the first before any.
pub fn stage_at(starts: &[u32], checkpoint: u32) -> usize {
    starts
        .iter()
        .take_while(|&&start| start <= checkpoint)
        .count()
        .saturating_sub(1)
}

/// The step of the six-step table (from 0) joined stage `stage` of a course of `stages` reads.
pub fn table_step(stage: usize, stages: usize) -> usize {
    if stages <= 1 {
        return STEPS - 1;
    }
    (stage.min(stages - 1) * (STEPS - 1)) / (stages - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_joined_stages_read_the_table_as_a_level_does() {
        let steps: Vec<usize> = (0..6).map(|k| table_step(k, 6)).collect();
        assert_eq!(steps, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn other_counts_start_at_the_first_step_and_end_at_the_first_place() {
        assert_eq!(table_step(0, 1), 5);
        assert_eq!((0..2).map(|k| table_step(k, 2)).collect::<Vec<_>>(), [0, 5]);
        assert_eq!(
            (0..3).map(|k| table_step(k, 3)).collect::<Vec<_>>(),
            [0, 2, 5]
        );
        assert_eq!(
            (0..12).map(|k| table_step(k, 12)).collect::<Vec<_>>(),
            [0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5]
        );
        // Past the last stage reads the last step.
        assert_eq!(table_step(9, 3), 5);
    }

    #[test]
    fn a_joined_stage_begins_at_its_first_place_and_a_stage_may_come_again() {
        let places = [
            (10, 41),
            (50, 41),
            (90, 42),
            (120, 42),
            (150, 41),
            (180, 41),
        ];
        let starts = stage_starts(&places);
        assert_eq!(starts, vec![10, 90, 150]);
        assert_eq!(stage_at(&starts, 0), 0);
        assert_eq!(stage_at(&starts, 89), 0);
        assert_eq!(stage_at(&starts, 90), 1);
        assert_eq!(stage_at(&starts, 149), 1);
        assert_eq!(stage_at(&starts, 400), 2);
        assert_eq!(stage_at(&[], 400), 0);
    }
}
