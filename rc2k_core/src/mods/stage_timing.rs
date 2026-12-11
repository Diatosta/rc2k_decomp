//! A mod stage's own clocks (`[arcade]`, `[times]`) against the stage's course: the arcade line
//! has one number for the start and one for each split, the rivals' rows one time for each timed
//! place, and every leg between two timed places has a length. Checked when the mod is read, so
//! a stage that does not fit its clocks is refused with the reason, not when it is raced.

use super::stage::StageDetails;
use super::stage_arcade::{fits, legs_of};
use super::stage_times::rival_table;
use crate::stage_edit::check::timing;
use crate::stage_edit::image::CourseImage;

/// The first reason the stage's clocks do not fit its course `course`, if they do not.
pub fn problem(details: &StageDetails, course: &[u8]) -> Option<String> {
    let (image, _) = match CourseImage::parse_file(course) {
        Ok(parsed) => parsed,
        Err(e) => return Some(format!("not a course file: {e}")),
    };
    let Some(ways) = timing(&image) else {
        return Some("the forward route has no timed place after its start".to_owned());
    };
    let legs = legs_of(&ways);
    if let Some(k) = legs.iter().position(|&leg| leg.is_nan() || leg <= 0.0) {
        return Some(format!(
            "the leg {} between the timed places has no length ({} m): two timed places are at one point or out of order",
            k + 1,
            legs[k]
        ));
    }
    if let Some(arcade) = &details.arcade
        && let Err(why) = fits(arcade.numbers().len(), ways.len() - 1)
    {
        return Some(format!("[arcade]: {why}"));
    }
    if let Err(why) = rival_table(&details.times, ways.len()) {
        return Some(format!("[times]: {why}"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::stage_arcade::StageArcade;
    use crate::mods::stage_times::StageTimes;
    use crate::stage_edit::look::Look;
    use crate::stage_edit::new_stage::{FlatSpec, flat};

    fn course() -> (Vec<u8>, usize) {
        let look = Look {
            kind: 4,
            texture: 0x44,
            ..Look::default()
        };
        let image = flat(FlatSpec {
            road: look,
            ground: look,
            span: 40,
        })
        .unwrap();
        let places = timing(&image).unwrap().len();
        (image.pack(), places)
    }

    #[test]
    fn clocks_that_fit_the_places_pass_and_others_are_refused_with_their_table() {
        let (course, places) = course();
        assert_eq!(problem(&StageDetails::default(), &course), None);
        let arcade = |splits: usize| StageDetails {
            arcade: Some(StageArcade {
                start: 30,
                extensions: vec![30; splits],
            }),
            ..StageDetails::default()
        };
        assert_eq!(problem(&arcade(places - 1), &course), None);
        let why = problem(&arcade(places), &course).unwrap();
        assert!(why.starts_with("[arcade]:"), "{why}");
        let times = |n: usize| StageDetails {
            times: StageTimes {
                fastest: Some((1..=n as u32).map(|k| k * 1000).collect()),
                ..StageTimes::default()
            },
            ..StageDetails::default()
        };
        assert_eq!(problem(&times(places), &course), None);
        let why = problem(&times(places + 1), &course).unwrap();
        assert!(why.starts_with("[times]:"), "{why}");
    }

    #[test]
    fn a_course_that_is_not_one_is_refused() {
        assert!(
            problem(&StageDetails::default(), b"nope")
                .unwrap()
                .contains("not a course")
        );
    }
}
