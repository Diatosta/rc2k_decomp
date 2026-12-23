//! A mod stage's own clocks (`[arcade]`, `[times]`, `[measured]`) against the stage's course: the
//! arcade line has one number for the start and one for each split, the rivals' rows one time for
//! each timed place, and every leg between two timed places has a length.
//!
//! The clocks made for the stage's timed places one by one (`PerPlace`) stop meaning anything when
//! the course's splits change: a stage whose splits were changed after it was timed is not a broken
//! stage. Such a part is left out (`fitted`, `fit_for_save`), and the stage has the times fitted
//! from its class times and its route instead; what was left out is told by name (`LeftOut`).
//! The class times stay: they are for the whole stage, as a reversed stage keeps them. A fault the
//! splits cannot explain (a leg of no length, rivals' finishes out of order) still refuses the
//! stage, with the reason.

use super::stage::StageDetails;
use super::stage_arcade::{fits, legs_of};
use super::stage_times::rival_table;
use crate::stage_edit::check::timing;
use crate::stage_edit::image::CourseImage;

/// How much one leg between two timed places may change, in per cent of its length, before the
/// times made for it mean nothing: the road edited somewhere along a leg changes it a little.
pub const LEG_CHANGE_PERCENT: f64 = 10.0;
/// The least change of a leg, in metres, that counts as the splits having moved (a short leg
/// changes by more than its share for a small edit).
pub const LEG_CHANGE_LEAST_M: f64 = 25.0;

/// A part of a stage's clocks made for its timed places one by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PerPlace {
    /// The fastest rival's time at each place (`fastest`) with the step between rivals (`gap`,
    /// which is for those rows) and the rivals' own rows (`[[times.rival]]`).
    Rivals,
    /// The arcade's clock (`[arcade]`): the start time and an extension for each split.
    Arcade,
    /// The computer driver's measured runs (`[measured]`), which the others were filled from.
    Measured,
}

impl PerPlace {
    pub const ALL: [PerPlace; 3] = [PerPlace::Rivals, PerPlace::Arcade, PerPlace::Measured];

    /// The part as its manifest names it.
    pub fn name(self) -> &'static str {
        match self {
            PerPlace::Rivals => "the rivals' times (`fastest`, `gap`, `[[times.rival]]`)",
            PerPlace::Arcade => "the arcade clock (`[arcade]`)",
            PerPlace::Measured => "the measured runs (`[measured]`)",
        }
    }

    /// The number of timed places (the splits and the finish) the part of `details` is for; none
    /// when the part is not set.
    pub fn places(self, details: &StageDetails) -> Option<usize> {
        match self {
            PerPlace::Rivals => details.times.places(),
            PerPlace::Arcade => details.arcade.as_ref().map(|a| a.numbers().len()),
            PerPlace::Measured => details
                .measured
                .as_ref()
                .map(super::stage_measure::Measured::places),
        }
    }

    /// `details` without the part.
    fn take_from(self, details: &mut StageDetails) {
        match self {
            PerPlace::Rivals => {
                details.times.fastest = None;
                details.times.gap = None;
                details.times.rivals.clear();
            }
            PerPlace::Arcade => details.arcade = None,
            PerPlace::Measured => details.measured = None,
        }
    }
}

/// The parts of `details` made for each timed place that are set.
pub fn per_place_set(details: &StageDetails) -> Vec<PerPlace> {
    PerPlace::ALL
        .into_iter()
        .filter(|p| p.places(details).is_some())
        .collect()
}

/// What was left out of a stage's clocks, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct LeftOut {
    /// Each part left out with the number of timed places it was for.
    pub parts: Vec<(PerPlace, usize)>,
    /// The number of timed places the course has.
    pub places: usize,
    /// How the timed places moved, when their number is the one the parts were for.
    pub moved: Option<String>,
}

impl LeftOut {
    /// The parts' names, joined.
    pub fn names(&self) -> String {
        self.parts
            .iter()
            .map(|(p, _)| p.name())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The whole reason, for the log, a notice and the editor's line.
    pub fn text(&self) -> String {
        let why = match &self.moved {
            Some(moved) => format!("the splits moved since they were made ({moved})"),
            None => {
                let counts: Vec<String> = self
                    .parts
                    .iter()
                    .map(|(_, n)| n.to_string())
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect();
                format!(
                    "they are for {} timed places and the stage has {} (the splits changed)",
                    counts.join(" or "),
                    self.places
                )
            }
        };
        format!(
            "{} left out: {why}; the stage has its fitted times instead: time the stage again (Stage details)",
            self.names()
        )
    }
}

/// Why the times made for the timed places at `then` mean nothing at the places `now` (each the
/// way along the route from the start, in metres, the finish last), if they do not: another number
/// of places, or a leg between two of them longer or shorter by more than `LEG_CHANGE_PERCENT` of
/// it (and at least `LEG_CHANGE_LEAST_M`).
pub fn places_changed(then: &[f64], now: &[f64]) -> Option<String> {
    if then.len() != now.len() {
        return Some(format!(
            "{} timed places then, {} now",
            then.len(),
            now.len()
        ));
    }
    let (before, after) = (legs_of(then), legs_of(now));
    let k = (0..before.len()).find(|&k| {
        let allowed = (before[k].abs() * LEG_CHANGE_PERCENT / 100.0).max(LEG_CHANGE_LEAST_M);
        (after[k] - before[k]).abs() > allowed
    })?;
    Some(format!(
        "leg {} was {:.0} m and is {:.0} m",
        k + 1,
        before[k],
        after[k]
    ))
}

/// `details` with every part made for another number of timed places than `places` left out.
pub fn fit_to_places(details: &StageDetails, places: usize) -> (StageDetails, Option<LeftOut>) {
    let parts: Vec<(PerPlace, usize)> = PerPlace::ALL
        .into_iter()
        .filter_map(|p| p.places(details).map(|n| (p, n)))
        .filter(|&(_, n)| n != places)
        .collect();
    leave_out(details, parts, places, None)
}

fn leave_out(
    details: &StageDetails,
    parts: Vec<(PerPlace, usize)>,
    places: usize,
    moved: Option<String>,
) -> (StageDetails, Option<LeftOut>) {
    if parts.is_empty() {
        return (details.clone(), None);
    }
    let mut kept = details.clone();
    for (part, _) in &parts {
        part.take_from(&mut kept);
    }
    (
        kept,
        Some(LeftOut {
            parts,
            places,
            moved,
        }),
    )
}

/// The details a save writes for a course whose timed places are at `now`, when their per-place
/// parts were made for the places at `then` (none: for these): every part is left out when the
/// places changed, else each part made for another number of places.
pub fn fit_for_save(
    details: &StageDetails,
    then: Option<&[f64]>,
    now: &[f64],
) -> (StageDetails, Option<LeftOut>) {
    if let Some(moved) = then.and_then(|then| places_changed(then, now)) {
        let parts = PerPlace::ALL
            .into_iter()
            .filter_map(|p| p.places(details).map(|n| (p, n)))
            .collect();
        // Another number of places is told as such; a move, with the leg that moved.
        let moved = (then.map(<[f64]>::len) == Some(now.len())).then_some(moved);
        return leave_out(details, parts, now.len(), moved);
    }
    fit_to_places(details, now.len())
}

/// The timed places of the course `course` (the way along the route of each, the finish last);
/// the reason when it is not a course, or has no timed route, or a leg of no length.
pub fn timed_places(course: &[u8]) -> Result<Vec<f64>, String> {
    let (image, _) =
        CourseImage::parse_file(course).map_err(|e| format!("not a course file: {e}"))?;
    let ways = timing(&image)
        .ok_or_else(|| "the forward route has no timed place after its start".to_owned())?;
    let legs = legs_of(&ways);
    if let Some(k) = leg_of_no_length(&ways) {
        return Err(format!(
            "the leg {} between the timed places has no length ({} m): two timed places are at one point or out of order",
            k + 1,
            legs[k]
        ));
    }
    Ok(ways)
}

/// The first leg between the timed places at `ways` that has no length, if one has not.
pub fn leg_of_no_length(ways: &[f64]) -> Option<usize> {
    legs_of(ways)
        .iter()
        .position(|&leg| leg.is_nan() || leg <= 0.0)
}

/// The stage's details as the game reads them with its course `course`: the per-place parts made
/// for another number of timed places left out (told in the `LeftOut`). The first reason the stage
/// cannot be run when the rest does not fit (`problem`).
pub fn fitted(
    details: &StageDetails,
    course: &[u8],
) -> Result<(StageDetails, Option<LeftOut>), String> {
    fitted_at(details, &timed_places(course)?)
}

/// The same for a course whose timed places are at `ways`.
pub fn fitted_at(
    details: &StageDetails,
    ways: &[f64],
) -> Result<(StageDetails, Option<LeftOut>), String> {
    let (kept, left_out) = fit_to_places(details, ways.len());
    match problem_at(&kept, ways) {
        Some(why) => Err(why),
        None => Ok((kept, left_out)),
    }
}

/// The first reason the stage's clocks do not fit its course `course`, if they do not.
pub fn problem(details: &StageDetails, course: &[u8]) -> Option<String> {
    match timed_places(course) {
        Ok(ways) => problem_at(details, &ways),
        Err(why) => Some(why),
    }
}

/// The first reason the stage's clocks do not fit a course whose timed places are at `ways`.
fn problem_at(details: &StageDetails, ways: &[f64]) -> Option<String> {
    if let Some(arcade) = &details.arcade
        && let Err(why) = fits(arcade.numbers().len(), ways.len() - 1)
    {
        return Some(format!("[arcade]: {why}"));
    }
    if let Err(why) = rival_table(&details.times, ways.len()) {
        return Some(format!("[times]: {why}"));
    }
    if let Some(measured) = &details.measured
        && let Err(why) = super::stage_measure::fits(measured, ways.len())
    {
        return Some(format!("[measured]: {why}"));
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

    /// Details with every per-place part set for `n` timed places, and class times.
    fn all_parts(n: usize) -> StageDetails {
        let times: Vec<u32> = (1..=n as u32).map(|k| k * 1000).collect();
        StageDetails {
            times: StageTimes {
                class: Some([9000, 9500, 10_000, 10_500]),
                fastest: Some(times.clone()),
                gap: Some(300),
                rivals: vec![crate::mods::stage_times::RivalTimes {
                    rival: 2,
                    at: times.iter().map(|t| t + 700).collect(),
                }],
            },
            arcade: Some(StageArcade {
                start: 30,
                extensions: vec![30; n - 1],
            }),
            measured: Some(crate::mods::stage_measure::Measured {
                class: Vec::new(),
                cars: Vec::new(),
                arcade: times,
            }),
            ..StageDetails::default()
        }
    }

    #[test]
    fn parts_made_for_other_splits_are_left_out_by_name_and_the_class_times_stay() {
        let (course, places) = course();
        let (kept, left) = fitted(&all_parts(places), &course).unwrap();
        assert_eq!(left, None);
        assert_eq!(kept, all_parts(places));
        // The owner's case: timed with more splits than the course has now.
        let (kept, left) = fitted(&all_parts(places + 8), &course).unwrap();
        let left = left.unwrap();
        assert_eq!(
            left.parts.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
            PerPlace::ALL
        );
        assert!(left.parts.iter().all(|&(_, n)| n == places + 8));
        assert_eq!(kept.times.class, all_parts(places).times.class);
        assert!(per_place_set(&kept).is_empty());
        let text = left.text();
        assert!(
            text.contains("`fastest`") && text.contains("`[measured]`"),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "for {} timed places and the stage has {places}",
                places + 8
            )),
            "{text}"
        );
        // Only the part that does not fit goes.
        let mut mixed = all_parts(places);
        mixed.arcade = all_parts(places + 1).arcade;
        let (kept, left) = fitted(&mixed, &course).unwrap();
        assert_eq!(left.unwrap().parts, vec![(PerPlace::Arcade, places + 1)]);
        assert_eq!(kept.arcade, None);
        assert_eq!(kept.times, all_parts(places).times);
    }

    #[test]
    fn a_fault_the_splits_do_not_explain_still_refuses() {
        let (course, places) = course();
        let mut slow_first = all_parts(places);
        slow_first.times.rivals[0].rival = 0;
        slow_first.times.rivals[0].at = vec![u32::MAX / 2; places];
        assert!(
            fitted(&slow_first, &course)
                .unwrap_err()
                .starts_with("[times]:")
        );
        assert!(fitted(&StageDetails::default(), b"nope").is_err());
    }

    #[test]
    fn moved_splits_are_told_from_a_small_change_of_the_road() {
        let then = [400.0, 900.0, 1500.0];
        assert_eq!(places_changed(&then, &then), None);
        // A leg a little longer (the road edited along it): the times still mean the same.
        assert_eq!(places_changed(&then, &[410.0, 915.0, 1530.0]), None);
        // A split moved 120 m along: its two legs changed by more than a tenth.
        let why = places_changed(&then, &[520.0, 900.0, 1500.0]).unwrap();
        assert!(why.starts_with("leg 1 was 400 m and is 520 m"), "{why}");
        // A short leg needs the least change in metres.
        assert_eq!(places_changed(&[50.0, 100.0], &[70.0, 100.0]), None);
        assert!(
            places_changed(&then, &then[..2])
                .unwrap()
                .contains("3 timed places then, 2 now")
        );
    }

    #[test]
    fn a_save_leaves_out_every_part_when_the_splits_moved() {
        let details = all_parts(3);
        let then = [400.0, 900.0, 1500.0];
        let (kept, left) = fit_for_save(&details, Some(&then), &then);
        assert_eq!((kept, left), (details.clone(), None));
        // Moved, the same number: all of them go, told with the leg.
        let (kept, left) = fit_for_save(&details, Some(&then), &[700.0, 900.0, 1500.0]);
        let left = left.unwrap();
        assert_eq!(left.parts.len(), 3);
        assert!(
            left.text()
                .contains("the splits moved since they were made (leg 1"),
            "{}",
            left.text()
        );
        assert!(per_place_set(&kept).is_empty());
        assert_eq!(kept.times.class, details.times.class);
        // Another number of places: told as such.
        let (_, left) = fit_for_save(&details, Some(&then), &[900.0, 1500.0]);
        assert!(
            left.unwrap()
                .text()
                .contains("for 3 timed places and the stage has 2")
        );
        // Not known what they were made for: each part by its number.
        let (kept, left) = fit_for_save(&details, None, &then);
        assert_eq!((kept, left), (details, None));
    }
}
