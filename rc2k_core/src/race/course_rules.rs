//! The rules of play on a course made of several stages (a course a program built from a
//! rally's stages): the stages are one drive with no service between them, so the car's wear is
//! shared out over them, the stand-still rule counts in a row, and the tyres may change by
//! themselves for each stage entered.

use crate::mods::rally::Damage;
use crate::race::cars::set_up_pick;
use crate::race::sections::Sections;

/// The tyre kinds the game has (0 ..= 5).
const KINDS: u32 = 6;

/// How many stages the course has, from the stage each of its timed places belongs to in order:
/// the runs of one stage.
pub fn stage_count(stages: impl IntoIterator<Item = u32>) -> usize {
    let mut count = 0;
    let mut last = None;
    for stage in stages {
        if last != Some(stage) {
            count += 1;
            last = Some(stage);
        }
    }
    count
}

/// The number a step's rise in a wear or damage gauge is divided by so that the car lasts the
/// course as it lasts one stage (the stages the course has), or a third or a half of the rally's
/// choosing. `None` where the gauges are not scaled: a course of one stage, or the rally's `full`
/// damage.
pub fn wear_divisor(stages: usize, damage: Damage) -> Option<f32> {
    if stages <= 1 {
        return None;
    }
    match damage {
        Damage::AsStage => Some(stages as f32),
        Damage::Third => Some(3.0),
        Damage::Half => Some(2.0),
        Damage::Full => None,
    }
}

/// A gauge after this step's wear (`before` and `after` the step's own sums and holds): its rise
/// or fall counted at `1 / divisor`.
pub fn gauge_after(before: f32, after: f32, divisor: f32) -> f32 {
    before + (after - before) / divisor
}

/// Whether the stand-still rule counts the steps a car stands still in a row (the original adds
/// them up over a whole stage, which a drive of several stages would end by): a course of more
/// than one stage.
pub fn stand_still_in_a_row(stages: usize) -> bool {
    stages > 1
}

/// The tyre kind that fits `stage`: the tyre figure of the stage's automatic set-up
/// (`auto_setups` are the game's 36 set-ups, four numbers each: ride height, stiffness, tyre,
/// gear ratio). `None` for a stage the game has no set-up for, or one whose figure is no tyre.
pub fn tyre_for_stage(auto_setups: &[u32], stage: u32) -> Option<u32> {
    let pick = set_up_pick(stage).ok()??;
    let tyre = *auto_setups.get(usize::try_from(pick.index).ok()?.checked_mul(4)? + 2)?;
    (tyre < KINDS).then_some(tyre)
}

/// The tyre kind the car has after entering a stage: the stage's fitting one when the tyres
/// change for each stage (`by_stage`) and the game has one, else the car's own.
pub fn tyre_after_switch(
    by_stage: bool,
    current: Option<u32>,
    fitting: Option<u32>,
) -> Option<u32> {
    if by_stage {
        fitting.or(current)
    } else {
        current
    }
}

/// The stage each section of the course is driven on: the stage of the first timed place at or
/// after the section's first checkpoint (`places` are the checkpoint and stage of each timed
/// place in order); the last stage for a section past them all. Nothing for a course with no
/// places.
pub fn section_stages(sections: &Sections, places: &[(u32, u32)]) -> Vec<u32> {
    let Some(&(_, last)) = places.last() else {
        return Vec::new();
    };
    sections
        .sections()
        .iter()
        .map(|section| {
            places
                .iter()
                .find(|&&(checkpoint, _)| checkpoint >= section.start)
                .map_or(last, |&(_, stage)| stage)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::sections::{Look, Section};

    #[test]
    fn stages_are_the_runs_of_the_places() {
        assert_eq!(stage_count([]), 0);
        assert_eq!(stage_count([41, 41, 41, 42, 42, 43]), 3);
        // A stage that comes again is another run (a route may cross itself).
        assert_eq!(stage_count([41, 42, 41]), 3);
    }

    #[test]
    fn wear_is_shared_over_the_stages_unless_it_is_full() {
        assert_eq!(wear_divisor(6, Damage::AsStage), Some(6.0));
        assert_eq!(wear_divisor(6, Damage::Third), Some(3.0));
        assert_eq!(wear_divisor(6, Damage::Half), Some(2.0));
        assert_eq!(wear_divisor(6, Damage::Full), None);
        assert_eq!(wear_divisor(1, Damage::AsStage), None);
        assert_eq!(wear_divisor(1, Damage::Half), None);
        assert!(stand_still_in_a_row(2) && !stand_still_in_a_row(1));
    }

    #[test]
    fn a_step_counts_at_its_share() {
        assert_eq!(gauge_after(0.5, 0.5, 6.0), 0.5);
        assert_eq!(gauge_after(0.0, 0.6, 6.0), 0.1);
        assert_eq!(gauge_after(1.0, 0.4, 6.0), 0.9);
        // Six steps of the rally wear as much as one of a stage.
        let mut gauge = 0.0f32;
        for _ in 0..6 {
            gauge = gauge_after(gauge, gauge + 0.12, 6.0);
        }
        assert!((gauge - 0.12).abs() < 1e-6);
    }

    /// The game's set-ups from Wales' first stage on (rally 2: stages 41 to 46 are set-ups 12 to
    /// 17), as the league table holds them: tyres 3, 3, 3, 5, 5, 5.
    fn setups() -> Vec<u32> {
        let mut table = vec![0u32; 144];
        for (n, tyre) in [3, 3, 3, 5, 5, 5].into_iter().enumerate() {
            table[(12 + n) * 4 + 2] = tyre;
        }
        table
    }

    #[test]
    fn a_stage_takes_the_tyre_of_its_set_up() {
        let table = setups();
        assert_eq!(tyre_for_stage(&table, 41), Some(3));
        assert_eq!(tyre_for_stage(&table, 43), Some(3));
        assert_eq!(tyre_for_stage(&table, 44), Some(5));
        assert_eq!(tyre_for_stage(&table, 46), Some(5));
    }

    #[test]
    fn a_stage_without_a_set_up_or_a_tyre_has_none() {
        let table = setups();
        // Before the first stage with a set-up, past the last, and the one the game refuses.
        assert_eq!(tyre_for_stage(&table, 0x13), None);
        assert_eq!(tyre_for_stage(&table, 0x14), None);
        assert_eq!(tyre_for_stage(&table, 0x50), None);
        // A set-up past the table (the pick of stage 0x4F is the 39th).
        assert_eq!(tyre_for_stage(&table, 0x4F), None);
        // A figure that is no tyre.
        let mut odd = setups();
        odd[12 * 4 + 2] = 9;
        assert_eq!(tyre_for_stage(&odd, 41), None);
        assert_eq!(tyre_for_stage(&[], 41), None);
    }

    #[test]
    fn the_option_decides_whether_the_tyres_change() {
        assert_eq!(tyre_after_switch(true, Some(3), Some(5)), Some(5));
        assert_eq!(tyre_after_switch(false, Some(3), Some(5)), Some(3));
        // No fitting tyre: the car's stay.
        assert_eq!(tyre_after_switch(true, Some(3), None), Some(3));
        assert_eq!(tyre_after_switch(true, None, Some(2)), Some(2));
    }

    fn section(start: u32) -> Section {
        Section {
            name: None,
            start,
            blend: None,
            look: Look {
                prefs: Vec::new(),
                sky_slot: 1,
            },
        }
    }

    #[test]
    fn a_section_is_driven_on_the_stage_of_the_first_place_in_it() {
        let sections = Sections::new(vec![section(0), section(100), section(300)], 500).unwrap();
        // The route's first place (the start line of the first stage) is at checkpoint 10; the
        // second stage's start line lies a little into its section.
        let places = [
            (10, 41),
            (60, 41),
            (130, 42),
            (200, 42),
            (330, 43),
            (480, 43),
        ];
        assert_eq!(section_stages(&sections, &places), [41, 42, 43]);
        // A section past every place takes the last stage; no places, no stages.
        let late = [(10, 41), (60, 41)];
        assert_eq!(section_stages(&sections, &late), [41, 41, 41]);
        assert!(section_stages(&sections, &[]).is_empty());
    }
}
