//! The "Stage details" window (an extra of the shelf): what a stage of a mod sets itself over its
//! base stage's, as its manifest (`stage.toml`) has it: the stage page's description, length, road
//! surfaces and temperature, and the time of day it starts at. A detail left blank is the base
//! stage's. The sky, light, fog and weather along the stage are the Sections window's.
//!
//! The fields hold what the stage shows: its own values, and where it sets none the base stage's
//! (from the game's stage tables), so the window is never a page of empty boxes. A value that
//! differs from the base's is marked; a value equal to the base's is not a setting and is not
//! saved.

use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::{InputTextMultilineFlags, StyleColor, Ui};
use rc2k_core::files::ansi::ansi_text;
use rc2k_core::mods::drive_figures::DESCRIPTION_LINES;
use rc2k_core::mods::rally::MOST_DESCRIPTION_LEN;
use rc2k_core::mods::stage::{
    DURATION, LENGTH_M, SURFACES, StageDetails, TEMPERATURE, duration_minutes, duration_text,
    parse_duration, parse_start, start_text,
};
use rc2k_core::mods::stage_arcade::{self, StageArcade};
use rc2k_core::mods::stage_measure::{self, Measured};
use rc2k_core::mods::stage_times::{self, StageTimes};
use rc2k_core::mods::stage_timing::{self, LeftOut};
use std::collections::BTreeMap;

/// The colour of what differs from the base stage's.
const EDITED: [f32; 4] = [1.0, 0.8, 0.35, 1.0];
/// The colour of what a save will not write as it is.
const WARNING: [f32; 4] = [1.0, 0.5, 0.4, 1.0];

/// The base stage's details as the fields show them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Base {
    pub description: String,
    pub length: String,
    pub surfaces: [String; 4],
    pub temperature: String,
    pub start: String,
    /// The base stage's four class times and its length (hundredths of a mile), which the stage's
    /// times are fitted from.
    pub class: [u32; 4],
    pub hundredths: u32,
    /// The base stage's line of arcade numbers (the start time, then each split's extension).
    pub numbers: Vec<u32>,
}

/// The window's state: what the player has typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub open: bool,
    /// The description is the stage's own even when it is empty: the stage page shows no text,
    /// where a blank description otherwise is the base stage's (a new stage starts so).
    pub own_description: bool,
    pub description: String,
    pub length: String,
    /// The four surfaces' shares, in the order of `SURFACES`.
    pub surfaces: [String; 4],
    pub temperature: String,
    pub start: String,
    /// The total time as typed (blank: made from the class times).
    pub duration: String,
    /// The shares of the stage's route on the four surfaces, as its faces work them out (none:
    /// the course has no route on a road surface); they are what the surfaces are while the stage
    /// sets none.
    pub road: Option<[u32; 4]>,
    /// The length of the stage's route in metres (none: no timed route yet): what the length is
    /// while the stage sets none.
    pub route: Option<u32>,
    /// Whether the surfaces are the stage's own setting even when they equal the road's (the
    /// stage's file sets them, or the player filled them from the road).
    pub surfaces_set: bool,
    /// The four class times as typed (blank: the base's, fitted to the length).
    pub class: [String; 4],
    /// The fastest rival's time at each timed place as typed (all blank: none set).
    pub fastest: Vec<String>,
    /// The step between two rivals as typed (blank: the default).
    pub gap: String,
    /// The rivals whose times are set by hand, by rival.
    pub hand: BTreeMap<u32, Vec<u32>>,
    /// The arcade clock as typed: the start time, then each split's extension (none typed: the
    /// base's pace over each leg).
    pub arcade: Vec<String>,
    /// What the game's computer driver took on the stage when it was last measured
    /// (`measure_ui`).
    pub measured: Option<Measured>,
    /// Where the timed places were (the way along the route of each, in whole metres) that the
    /// per-place times (the fastest, the rivals' rows, the arcade clock, the measured runs) are
    /// made for: the course's they were read with, timed on or first typed for; none while none
    /// is set. A save leaves them out of the stage while the course's places are not these
    /// (`stage_timing::fit_for_save`), and an undo that brings the places back has them saved.
    pub times_places: Option<Vec<u32>>,
    /// Why the stage's times made for each timed place were left out when the mod was read (made
    /// for other splits): they are not among the fields, so the next save writes the stage
    /// without them; told above the times and by that save, then forgotten.
    pub times_left_out: Option<String>,
    /// Whether the table of all the rivals' times is shown, and the row being typed in it.
    pub table: bool,
    pub editing: Option<(u32, Vec<String>)>,
    /// The base stage's values the fields were filled from, and the stage they are those of.
    pub base: Option<(u32, Base)>,
    /// What the route tells of the times (`RoutePace`), and the course revision and base stage it
    /// was worked out for.
    pub pace: Option<(u32, u32, Option<RoutePace>)>,
    /// The details the fields gave when the stage was opened or last saved: what is typed counts
    /// as unsaved while it gives other ones (none: a window made for no stage, never judged).
    pub saved: Option<StageDetails>,
}

/// What the course's route tells of the computer drivers' times: how much slower a metre of it is
/// than a metre of the base stage (ten-thousandths; none for a base with no pace),
/// and the fastest class's pace time at each timed place in hundredths of a second (what the
/// fastest times are laid out by).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutePace {
    pub against_base: Option<u32>,
    pub shares: Vec<u32>,
}

/// What the route of the course the editor holds tells of the times, worked out again only when
/// the course or the base stage changed.
pub(super) fn route_pace(editor: &mut Editor) -> Option<RoutePace> {
    let key = (editor.course_revision, editor.stage);
    if let Some((revision, stage, pace)) = &editor.details.pace
        && (*revision, *stage) == key
    {
        return pace.clone();
    }
    let pace =
        rc2k_core::mods::stage_pace::Route::of_course(&editor.image).map(|route| RoutePace {
            against_base: rc2k_core::mods::stage_pace::against_base(&route, editor.stage),
            shares: rc2k_core::mods::stage_pace::shares(&route)
                .iter()
                .map(|t| (t * 100.0).round() as u32)
                .collect(),
        });
    editor.details.pace = Some((key.0, key.1, pace.clone()));
    pace
}

/// The class times the route's pace gives (the base's fitted to the length in the window and to
/// the route's pace against the base's: what the stage has while it sets none), when the base
/// stage is read.
pub(super) fn route_estimate(editor: &mut Editor) -> Option<[u32; 4]> {
    let pace = route_pace(editor).and_then(|p| p.against_base);
    let (_, base) = editor.details.base.as_ref()?;
    Some(stage_times::class_times(
        &StageTimes::default(),
        base.class,
        base.hundredths,
        editor.details.length.trim().parse().ok(),
        pace,
    ))
}

/// The surfaces a stage has while it sets none: its route's shares when there are any, else the
/// base stage's.
fn basis_surfaces(base: &Base, road: Option<[u32; 4]>) -> [String; 4] {
    match road {
        Some(road) => road.map(|c| c.to_string()),
        None => base.surfaces.clone(),
    }
}

/// `field` is `base`'s value, or blank.
fn is_base(field: &str, base: &str) -> bool {
    let field = field.trim();
    field.is_empty() || field == base
}

/// A whole number typed in `range`, none when it is blank; the reason when it is not one.
fn number<T>(
    text: &str,
    what: &str,
    range: &std::ops::RangeInclusive<T>,
) -> Result<Option<T>, String>
where
    T: std::str::FromStr + PartialOrd + std::fmt::Display,
{
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let value: T = text
        .parse()
        .map_err(|_| format!("{what}: \"{text}\" is not a whole number"))?;
    if range.contains(&value) {
        Ok(Some(value))
    } else {
        Err(format!(
            "{what}: {value} is outside {} to {}",
            range.start(),
            range.end()
        ))
    }
}

impl State {
    /// The window for a stage whose own details are `details`.
    pub fn of(details: &StageDetails) -> Self {
        let mut state = Self::fields_of(details);
        // What the fields give, not `details` itself: a file may spell a detail another way.
        state.saved = state.details().ok();
        state
    }

    /// The window for the stage of a refused mod: `details` with what is wrong in them as it is
    /// written, `start` and `duration` the text of those two.
    pub fn to_mend(details: &StageDetails, start: Option<&str>, duration: Option<&str>) -> Self {
        let mut state = Self::fields_of(details);
        for (field, written) in [(&mut state.start, start), (&mut state.duration, duration)] {
            if let Some(written) = written.filter(|_| field.is_empty()) {
                written.clone_into(field);
            }
        }
        state.saved = state.details().ok();
        state
    }

    /// The fields showing `details`.
    fn fields_of(details: &StageDetails) -> Self {
        Self {
            open: false,
            own_description: details.description.as_deref() == Some(""),
            description: details.description.clone().unwrap_or_default(),
            length: details.length_m.map_or_else(String::new, |m| m.to_string()),
            surfaces: std::array::from_fn(|k| {
                details
                    .surfaces
                    .map_or_else(String::new, |shares| shares[k].to_string())
            }),
            temperature: details
                .temperature
                .map_or_else(String::new, |t| t.to_string()),
            start: details.start.map_or_else(String::new, start_text),
            duration: details.duration.map_or_else(String::new, duration_text),
            road: None,
            route: None,
            surfaces_set: details.surfaces.is_some(),
            class: std::array::from_fn(|k| {
                details
                    .times
                    .class
                    .map_or_else(String::new, |c| c[k].to_string())
            }),
            fastest: details
                .times
                .fastest
                .as_ref()
                .map_or_else(Vec::new, |f| f.iter().map(u32::to_string).collect()),
            gap: details
                .times
                .gap
                .map_or_else(String::new, |g| g.to_string()),
            hand: details
                .times
                .rivals
                .iter()
                .map(|r| (r.rival, r.at.clone()))
                .collect(),
            arcade: details.arcade.as_ref().map_or_else(Vec::new, |a| {
                a.numbers().iter().map(u32::to_string).collect()
            }),
            measured: details.measured.clone(),
            times_places: None,
            times_left_out: None,
            table: false,
            editing: None,
            base: None,
            pace: None,
            saved: None,
        }
    }

    /// Whether what is typed is not what the stage was opened or last saved with. Details that
    /// are not a stage's (a save would refuse them) are unsaved too, unless the stage was opened
    /// with such: they are unsaved once they are right.
    pub fn unsaved(&self) -> bool {
        let now = self.details().ok();
        match &self.saved {
            Some(saved) => now.as_ref() != Some(saved),
            None => now.is_some(),
        }
    }

    /// A save wrote the stage with `details`, as the fields gave them when it took them.
    pub fn mark_saved(&mut self, details: StageDetails) {
        self.saved = Some(details);
    }

    /// `change`, which only makes the fields follow the base stage or the course, done without
    /// making saved details unsaved: a typed value that has become the base's or the route's is
    /// then a blank, which the player did not change.
    fn following(&mut self, change: impl FnOnce(&mut Self)) {
        let was_saved = !self.unsaved();
        change(self);
        if was_saved
            && self.saved.is_some()
            && let Ok(now) = self.details()
        {
            self.saved = Some(now);
        }
    }

    /// The window with its per-place times made for the timed places at `ways` (those of the
    /// course they were read with).
    pub fn made_for(mut self, ways: Option<&[f64]>) -> Self {
        self.follow_places(ways);
        self
    }

    /// The same, with why the stage's per-place times were left out when the mod was read.
    pub fn left_out_at_read(mut self, why: Option<String>) -> Self {
        self.times_left_out = why;
        self
    }

    /// Whether a time made for each timed place is set (typed or measured).
    pub fn per_place_set(&self) -> bool {
        let typed = |v: &[String]| v.iter().any(|t| !t.trim().is_empty());
        typed(&self.fastest)
            || !self.hand.is_empty()
            || typed(&self.arcade)
            || self.measured.is_some()
    }

    /// The places the per-place times are made for kept: forgotten when none is set, and the
    /// course's timed places at `ways` when times are set and were made for none yet (typed now).
    pub fn follow_places(&mut self, ways: Option<&[f64]>) {
        if !self.per_place_set() {
            self.times_places = None;
        } else if self.times_places.is_none() {
            self.times_places = ways.map(whole_metres);
        }
    }

    /// The places the per-place times are made for, in metres.
    pub fn places_then(&self) -> Option<Vec<f64>> {
        self.times_places
            .as_ref()
            .map(|w| w.iter().map(|&m| f64::from(m)).collect())
    }

    /// The times filled from `measured`, the driver's run of the stage (`stage_measure::fill`):
    /// the class times, the fastest rival's times at each place with the gap, and the arcade's
    /// clock, replacing what was typed. Refused (nothing changed, the reason) when the base
    /// stage's values are not read yet, the base stage `course` has no driver times to fit the
    /// class times by, or the timing has no run in each class's car.
    pub fn fill_from_measure(&mut self, measured: &Measured, course: u32) -> Result<(), String> {
        let Some((_, base)) = &self.base else {
            return Err("the Stage details window has not read the base stage yet".into());
        };
        let Some(base_driver) = stage_measure::base_drivers(course) else {
            return Err("the base stage has no driver times to fill from".into());
        };
        let filled = stage_measure::fill(measured, base.class, base_driver)?;
        self.class = filled.class.map(|t| t.to_string());
        self.fastest = filled.fastest.iter().map(u32::to_string).collect();
        self.gap = filled.gap.to_string();
        self.hand.clear();
        self.editing = None;
        self.arcade = filled.arcade.iter().map(u32::to_string).collect();
        self.measured = Some(measured.clone());
        Ok(())
    }

    /// The fields filled from the base stage `stage`'s values `base`: a blank field, and a field
    /// that still has the previous base's value, take the new one; what was typed stays.
    pub fn follow_base(&mut self, stage: u32, base: Base) {
        self.following(|state| state.take_base(stage, base));
    }

    fn take_base(&mut self, stage: u32, base: Base) {
        let old = self.base.take().map(|(_, b)| b).unwrap_or_default();
        let fill = |field: &mut String, was: &str, now: &str| {
            if is_base(field, was) {
                *field = now.to_owned();
            }
        };
        if !self.own_description {
            fill(&mut self.description, &old.description, &base.description);
        }
        let (length_was, length_now) = (self.basis_length(&old), self.basis_length(&base));
        fill(&mut self.length, &length_was, &length_now);
        fill(&mut self.temperature, &old.temperature, &base.temperature);
        fill(&mut self.start, &old.start, &base.start);
        let (was, now) = (
            basis_surfaces(&old, self.road),
            basis_surfaces(&base, self.road),
        );
        if !self.surfaces_set {
            for k in 0..4 {
                fill(&mut self.surfaces[k], &was[k], &now[k]);
            }
        }
        self.base = Some((stage, base));
    }

    /// The shares of the route `road` (the course changed): the surfaces that were the road's (or
    /// the base's, while there was no road) are the new ones.
    pub fn follow_road(&mut self, road: Option<[u32; 4]>) {
        if road != self.road {
            self.following(|state| state.take_road(road));
        }
    }

    fn take_road(&mut self, road: Option<[u32; 4]>) {
        let base = self
            .base
            .as_ref()
            .map(|(_, b)| b.clone())
            .unwrap_or_default();
        let (was, now) = (
            basis_surfaces(&base, self.road),
            basis_surfaces(&base, road),
        );
        self.road = road;
        if self.base.is_some() && !self.surfaces_set {
            for k in 0..4 {
                if is_base(&self.surfaces[k], &was[k]) {
                    self.surfaces[k] = now[k].clone();
                }
            }
        }
    }

    /// The length the stage has when it sets none: its route's, else `base`'s.
    fn basis_length(&self, base: &Base) -> String {
        self.route
            .map_or_else(|| base.length.clone(), |m| m.to_string())
    }

    /// The route's length `route` (the course changed): a length that was the route's (or the
    /// base's, while there was no route) is the new one.
    pub fn follow_route(&mut self, route: Option<u32>) {
        if route != self.route {
            self.following(|state| state.take_route(route));
        }
    }

    fn take_route(&mut self, route: Option<u32>) {
        let Some((_, base)) = self.base.clone() else {
            self.route = route;
            return;
        };
        let was = self.basis_length(&base);
        self.route = route;
        let now = self.basis_length(&base);
        if is_base(&self.length, &was) {
            self.length = now;
        }
    }

    /// The surfaces the stage has when it sets none, as the fields show them.
    fn basis(&self) -> [String; 4] {
        let base = self.base.as_ref().map(|(_, b)| b.clone());
        basis_surfaces(&base.unwrap_or_default(), self.road)
    }

    /// Makes the surfaces the stage's own: the road's shares (the "Fill from the road" button).
    pub fn fill_from_road(&mut self) {
        if let Some(road) = self.road {
            self.surfaces = road.map(|c| c.to_string());
            self.surfaces_set = true;
        }
    }

    /// Gives the surfaces back to the road's (or the base's when the course has no road).
    pub fn surfaces_from_road(&mut self) {
        self.surfaces_set = false;
        self.surfaces = self.basis();
    }

    /// The field's text as a setting: blank when it is the base's.
    fn setting<'a>(&self, field: &'a str, base: impl Fn(&Base) -> &str) -> &'a str {
        match &self.base {
            Some((_, b)) if field.trim() == base(b) => "",
            _ => field,
        }
    }

    /// Why the stage's race direction cannot be reversed with the times typed, if it cannot.
    pub fn why_not_reversed(&self) -> Option<String> {
        StageTimes::why_not_reversed(
            self.fastest.iter().any(|t| !t.trim().is_empty()),
            !self.hand.is_empty(),
        )
    }

    /// The computer drivers' times typed; the reason when they are not a stage's.
    fn times(&self) -> Result<StageTimes, String> {
        let whole = |what: String, text: &str| -> Result<u32, String> {
            stage_times::parse_time(text).ok_or_else(|| {
                format!(
                    "{what}: \"{}\" is not a time (hundredths, or minutes:seconds like 1:23.45)",
                    text.trim()
                )
            })
        };
        let typed = self.class.iter().filter(|t| !t.trim().is_empty()).count();
        let class = match typed {
            0 => None,
            4 => {
                let mut times = [0u32; 4];
                for (k, text) in self.class.iter().enumerate() {
                    times[k] = whole(format!("Class {}", k + 1), text)?;
                }
                Some(times)
            }
            n => {
                return Err(format!(
                    "{n} of the four class times are typed: type all four, or none to have the base's fitted to the length"
                ));
            }
        };
        let typed = self.fastest.iter().filter(|t| !t.trim().is_empty()).count();
        let fastest = if typed == 0 {
            None
        } else if typed == self.fastest.len() {
            let mut times = Vec::new();
            for (k, text) in self.fastest.iter().enumerate() {
                times.push(whole(format!("Fastest, place {}", k + 1), text)?);
            }
            Some(times)
        } else {
            return Err("The fastest times: type one for each timed place, or none".into());
        };
        let gap = match self.gap.trim() {
            "" => None,
            text => Some(whole("Gap".to_owned(), text)?),
        };
        let rivals = self
            .hand
            .iter()
            .map(|(&rival, at)| stage_times::RivalTimes {
                rival,
                at: at.clone(),
            })
            .collect();
        StageTimes {
            class,
            fastest,
            gap,
            rivals,
        }
        .checked()
    }

    /// The arcade clock typed (none when none is); the reason when it is not a clock.
    fn arcade(&self) -> Result<Option<StageArcade>, String> {
        let typed = self.arcade.iter().filter(|t| !t.trim().is_empty()).count();
        if typed == 0 {
            return Ok(None);
        }
        if typed != self.arcade.len() {
            return Err(
                "The arcade clock: type the start time and one extension for each split, or none"
                    .into(),
            );
        }
        let mut numbers = Vec::new();
        for (k, text) in self.arcade.iter().enumerate() {
            let what = if k == 0 {
                "Arcade start".to_owned()
            } else {
                format!("Arcade split {k}")
            };
            numbers.push(
                text.trim()
                    .parse::<u32>()
                    .map_err(|_| format!("{what}: \"{}\" is not a whole number", text.trim()))?,
            );
        }
        let (&start, extensions) = numbers.split_first().expect("typed numbers");
        StageArcade {
            start,
            extensions: extensions.to_vec(),
        }
        .checked()
        .map(Some)
        .map_err(|e| format!("Arcade clock: {e}"))
    }

    /// The details typed; the reason when they are not a stage's.
    pub fn details(&self) -> Result<StageDetails, String> {
        let description = if self.own_description {
            self.description.trim()
        } else {
            self.setting(&self.description, |b| &b.description).trim()
        };
        let description =
            (!description.is_empty() || self.own_description).then(|| description.to_owned());
        let basis_length = self.base.as_ref().map(|(_, b)| self.basis_length(b));
        let length_m = number(
            match &basis_length {
                Some(basis) if self.length.trim() == basis => "",
                _ => &self.length,
            },
            "Length",
            &LENGTH_M,
        )?;
        // The four surfaces are one setting: all equal to the base's is none.
        let basis = self.basis();
        let own_surfaces = self.surfaces_set
            || !(self.base.is_some()
                && self
                    .surfaces
                    .iter()
                    .zip(&basis)
                    .all(|(field, base)| field.trim() == base));
        let surfaces_typed: [&str; 4] = std::array::from_fn(|k| {
            if own_surfaces {
                self.surfaces[k].as_str()
            } else {
                ""
            }
        });
        let typed = surfaces_typed
            .iter()
            .filter(|t| !t.trim().is_empty())
            .count();
        let surfaces = match typed {
            0 => None,
            4 => {
                let mut shares = [0u32; 4];
                for (k, text) in surfaces_typed.iter().enumerate() {
                    shares[k] = number(text, SURFACES[k], &(0..=100))?.unwrap_or(0);
                }
                let total: u32 = shares.iter().sum();
                if total != 100 {
                    return Err(format!("The surfaces add up to {total}, not 100"));
                }
                Some(shares)
            }
            n => {
                return Err(format!(
                    "{n} of the four surfaces are typed: type all four (adding up to 100), or none to have the base stage's"
                ));
            }
        };
        let temperature = number(
            self.setting(&self.temperature, |b| &b.temperature),
            "Temperature",
            &TEMPERATURE,
        )?;
        let start = match self.setting(&self.start, |b| &b.start).trim() {
            "" => None,
            text => Some(parse_start(text).map_err(|e| format!("Start: {e}"))?),
        };
        let duration = match self.duration.trim() {
            "" => None,
            text => Some(parse_duration(text).map_err(|e| format!("Total: {e}"))?),
        };
        Ok(StageDetails {
            description,
            length_m,
            surfaces,
            temperature,
            start,
            duration,
            times: self.times()?,
            arcade: self.arcade()?,
            measured: self
                .measured
                .clone()
                .map(|m| m.checked().map_err(|e| format!("The measured runs: {e}")))
                .transpose()?,
        })
    }
}

/// Ways along a route in whole metres.
fn whole_metres(ways: &[f64]) -> Vec<u32> {
    ways.iter().map(|w| w.round().max(0.0) as u32).collect()
}

/// The line a save of the stage says (`done`) with what it left out of the details: the per-place
/// times that were for other splits (`left_out`), and those left out already when the mod was
/// read (`at_read`).
pub(super) fn said_with_left_out(
    done: String,
    left_out: Option<&LeftOut>,
    at_read: bool,
) -> String {
    let mut done = done;
    if let Some(left) = left_out {
        done = format!("{done}; the splits changed: {}", left.text());
    }
    if at_read {
        done = format!(
            "{done}; saved without the per-place times left out when the mod was read (made for other splits): time the stage again"
        );
    }
    done
}

/// The details typed, as a save takes them when it is asked for: the course they are fitted to
/// may be packed later, elsewhere (`Typed::for_course`).
pub(super) struct Typed {
    /// The details as the fields give them, before they are fitted to a course.
    pub(super) details: StageDetails,
    /// The timed places the per-place times were made for.
    places_then: Option<Vec<f64>>,
}

/// The details typed now; the reason when they are not a stage's.
pub(super) fn typed(editor: &Editor) -> Result<Typed, String> {
    Ok(Typed {
        details: editor.details.details()?,
        places_then: editor.details.places_then(),
    })
}

impl Typed {
    /// The details as a save writes them with the course `course`: the per-place times left out
    /// when the course's timed places are not those they were made for (told in the `LeftOut`).
    /// A course with no timed route keeps them, for the save's own check to tell.
    pub(super) fn for_course(&self, course: &[u8]) -> (StageDetails, Option<LeftOut>) {
        let Ok(now) = stage_timing::timed_places(course) else {
            return (self.details.clone(), None);
        };
        stage_timing::fit_for_save(&self.details, self.places_then.as_deref(), &now)
    }
}

/// The remote probe's `details`: what is typed and whether it is saved; `set FIELD TEXT` types
/// a field as the window does (the arcade clock as its numbers with commas between); `save`
/// presses the window's "Save the details".
#[cfg(feature = "remote")]
pub(super) fn remote(editor: &mut Editor, words: &[&str]) -> String {
    match words {
        [] => {}
        ["save"] => editor.details_save = true,
        ["set", field, text @ ..] => {
            let text = text.join(" ");
            let d = &mut editor.details;
            match *field {
                "description" => d.description = text,
                "length" => d.length = text,
                "temperature" => d.temperature = text,
                "name" => {
                    if let Target::Stage(stage) = &mut editor.target {
                        stage.display = text;
                    }
                }
                "start" => d.start = text,
                "total" => d.duration = text,
                // The arcade clock's numbers, with commas between them.
                "arcade" => {
                    d.arcade = text
                        .split(',')
                        .map(|number| number.trim().to_owned())
                        .filter(|number| !number.is_empty())
                        .collect();
                }
                other => {
                    return format!(
                        "details: {other} is not a field (description, length, temperature, start, total, arcade)"
                    );
                }
            }
        }
        _ => return "details: nothing, `set FIELD TEXT` or `save` expected".to_owned(),
    }
    let d = &editor.details;
    format!(
        "details: {}; description {:?} length {:?} temperature {:?} start {:?} total {:?}; {}",
        if editor.details_unsaved() {
            "unsaved"
        } else {
            "saved"
        },
        d.description,
        d.length,
        d.temperature,
        d.start,
        d.duration,
        match d.details() {
            Ok(_) => "a stage's".to_owned(),
            Err(why) => format!("refused: {why}"),
        }
    )
}

/// The base stage `course`'s details from the game's stage tables, as the fields show them; none
/// for a course the stage table does not have.
fn base_of(o: &crate::owners::Owners<'static>, course: u32) -> Option<Base> {
    use crate::records::stages_store::TrackField;
    let track = rc2k_core::mods::rally::track_of_course(course)? as usize;
    let tables = &o.system.records().stage_tables();
    let entry = tables.trak_pak.tracks.get(track)?;
    let per_set = rc2k_core::mods::rally::STAGES;
    // The forward set's record: its start time is the stage's.
    let record = &tables.events.get(track / per_set + 6)?.records[1 + track % per_set];
    let text = crate::screens::draw_stage_heading::string_bytes(
        o.string_owners(),
        entry.get(TrackField::Description),
    )
    .map(|bytes| rc2k_core::mods::stage::editable_description(&ansi_text(&bytes)))
    .unwrap_or_default();
    Some(Base {
        description: text,
        length: rc2k_core::mods::stage::metres_of_hundredths_of_a_mile(
            entry.get(TrackField::Length),
        )
        .to_string(),
        surfaces: TrackField::SURFACES.map(|f| entry.get(f).to_string()),
        temperature: (entry.get(TrackField::Temperature) as i32).to_string(),
        start: start_text(record.hhmm()),
        class: record.class_times(),
        hundredths: entry.get(TrackField::Length),
        numbers: crate::race::tables_store::base_car_numbers(course),
    })
}

/// The fields filled with the base stage's values when the window is open and the base is not the
/// one they were filled from (the stage looked from can change while the window is open).
pub(super) fn refresh_base(o: &crate::owners::Owners<'static>, editor: &mut Editor) {
    if !editor.details.open || editor.details.base.as_ref().map(|(c, _)| *c) == Some(editor.stage) {
        return;
    }
    if let Some(base) = base_of(o, editor.stage) {
        editor.details.follow_base(editor.stage, base);
    }
}

/// An input line that marks itself, with the base's value in its label, when its value is not the
/// base's.
fn field(ui: &Ui, label: &str, text: &mut String, base: Option<&str>) {
    let edited = base.filter(|b| {
        let t = text.trim();
        !t.is_empty() && t != *b
    });
    let colour = edited.map(|_| ui.push_style_color(StyleColor::Text, EDITED));
    let shown = match edited {
        Some(b) => format!("{label} (base {b})###{label}"),
        None => format!("{label}###{label}"),
    };
    ui.input_text(shown, text).hint("base's").build();
    drop(colour);
}

/// The stage's name, which may be changed here while the stage is being put right: a name the menus
/// cannot draw refuses the mod.
fn name_field(ui: &Ui, editor: &mut Editor) {
    let Target::Stage(stage) = &mut editor.target else {
        return;
    };
    ui.input_text("Name##details_name", &mut stage.display)
        .build();
    if let Some(why) = rc2k_core::mods::stage::name_problem(stage.display.trim()) {
        ui.text_colored(super::layout::REFUSED, why);
    }
    ui.separator();
}

/// The window's body.
pub(super) fn body(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    let own = matches!(editor.target, Target::Stage(_));
    if editor.repair.is_some() {
        name_field(ui, editor);
    }
    super::hint::note(
        ui,
        "A stage of a mod is driven as its base stage.",
        format!(
            "This stage is driven as its base stage (stage {}): its name, map, weather and pictures are the base's unless you set them. A value you set shows in colour; one left as the base's is not saved (blank is the base's too).",
            super::words::stage(editor.stage)
        ),
    );
    ui.separator();
    let base = editor.details.base.clone().map(|(_, b)| b);
    let basis = base.as_ref();
    let differs = basis.is_some_and(|b| {
        let t = editor.details.description.trim();
        !t.is_empty() && t != b.description
    });
    ui.text_colored(
        if differs { EDITED } else { [1.0; 4] },
        if differs {
            "Description (not the base's)"
        } else {
            "Description"
        },
    );
    ui.input_text_multiline(
        "##details_description",
        &mut editor.details.description,
        // The stage page shows this many lines; the box holds as many, with a line's room for its
        // own padding.
        [
            -1.0,
            ui.text_line_height_with_spacing() * (DESCRIPTION_LINES as f32 + 0.5),
        ],
    )
    .flags(InputTextMultilineFlags::WORD_WRAP)
    .build();
    let length = editor.details.description.chars().count();
    ui.text_disabled(format!("{length} of {MOST_DESCRIPTION_LEN} characters"));
    if editor.details.own_description {
        ui.text_disabled("The stage page shows no text until one is typed.");
        if let Some(base) = &basis
            && ui.small_button("Use the base stage's text")
        {
            editor.details.description.clone_from(&base.description);
            editor.details.own_description = false;
        }
    } else if ui.small_button("Show no description") {
        editor.details.description.clear();
        editor.details.own_description = true;
    }
    ui.separator();
    let route = rc2k_core::stage_edit::check::timing(&editor.image)
        .and_then(|ways| ways.last().copied())
        .map(rc2k_core::mods::stage::route_length_m)
        .filter(|_| own);
    editor.details.follow_route(route);
    let basis_length = basis.map(|b| editor.details.basis_length(b));
    field(
        ui,
        "Length (metres)",
        &mut editor.details.length,
        basis_length.as_deref(),
    );
    if route.is_some() {
        ui.text_disabled(
            "Left as it is, the length is the stage's route, from the start line to the finish.",
        );
    }
    field(
        ui,
        "Temperature (C)",
        &mut editor.details.temperature,
        basis.map(|b| b.temperature.as_str()),
    );
    field(
        ui,
        "Start (16:20)",
        &mut editor.details.start,
        basis.map(|b| b.start.as_str()),
    );
    surfaces_section(ui, editor);
    total_section(ui, editor);
    ui.separator();
    times_section(ui, editor);
    ui.separator();
    arcade_section(ui, editor);
    ui.separator();
    ui.text_disabled(
        "Sky, light, fog and weather along the stage: the Sections window. The map picture is the \
         base stage's unless the stage has a map of its own.",
    );
    if own {
        pictures_section(ui, editor);
    }
    match editor.details.details() {
        Err(why) => {
            ui.text_colored([1.0, 0.5, 0.4, 1.0], why);
        }
        Ok(_) if own => {
            if ui.button("Save the details") {
                editor.details_save = true;
            }
        }
        Ok(_) => {
            ui.text_disabled("They are saved with the stage when it is created (the Item panel).");
        }
    }
}

/// The map the editor draws of the stage from above: the race's minimap and the stage page's picture,
/// one map made two ways. Shown first, and written into the mod only when the player says so.
fn pictures_section(ui: &Ui, editor: &mut Editor) {
    ui.separator();
    ui.text("The stage's map");
    if ui.button("Make the map") {
        editor.pictures.ask = true;
    }
    ui.text_disabled(
        "Draws the stage from above as the game's maps are drawn and shows it. Saved in the mod as the race's minimap and the stage page's picture; the stage must be saved first. Needs the places a road line's route carries.",
    );
}

/// The route's shares on the four surfaces from the course being edited: none when the game's
/// texture records do not read or the route has no road surface.
fn road_shares(editor: &Editor) -> Option<[u32; 4]> {
    static INFO: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    let info = INFO
        .get_or_init(crate::mods::road_surfaces::texture_info)
        .as_deref()?;
    rc2k_core::stage_edit::road_surfaces::route_per_cents(
        &editor.image,
        &editor.texture_table(),
        info,
    )
}

/// The road surface boxes, with the shares the stage's route works out to (the page shows them
/// while the stage sets none) and the button that makes them the stage's own.
fn surfaces_section(ui: &Ui, editor: &mut Editor) {
    let road = road_shares(editor);
    editor.details.follow_road(road);
    ui.text("Road surface (per cent, adding up to 100)");
    let basis = editor.details.basis();
    for (k, name) in SURFACES.iter().enumerate() {
        field(
            ui,
            name,
            &mut editor.details.surfaces[k],
            Some(basis[k].as_str()),
        );
    }
    match road {
        Some(road) => {
            ui.text_disabled(format!(
                "The stage's road: {}. While the surfaces are not set here, the page shows these.",
                SURFACES
                    .iter()
                    .zip(road)
                    .map(|(name, share)| format!("{name} {share}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            if ui.button("Fill from the road") {
                editor.details.fill_from_road();
            }
            if editor.details.surfaces_set {
                ui.same_line();
                if ui.button("Back to the road's##details_surfaces_road") {
                    editor.details.surfaces_from_road();
                }
            }
        }
        None => ui.text_disabled(
            "The route has no road surface to count yet, so the page shows the base stage's.",
        ),
    }
}

/// The class times the stage has as the window has them: the four typed, else the base's fitted
/// to the length typed and the route's pace.
fn class_now(editor: &mut Editor) -> Option<[u32; 4]> {
    editor.details.base.as_ref()?;
    let typed: Vec<u32> = editor
        .details
        .class
        .iter()
        .filter_map(|t| t.trim().parse().ok())
        .collect();
    if let Ok(own) = <[u32; 4]>::try_from(typed) {
        return Some(own);
    }
    route_estimate(editor)
}

/// The total time box: blank is made from the class times, as the game's stages' totals follow
/// theirs.
fn total_section(ui: &Ui, editor: &mut Editor) {
    let made = class_now(editor).map(|class| duration_minutes(None, class));
    let hint = made.map_or_else(String::new, duration_text);
    let set = !editor.details.duration.trim().is_empty();
    let colour = set.then(|| ui.push_style_color(StyleColor::Text, EDITED));
    ui.input_text(
        "Total time (H:MM)###details_total",
        &mut editor.details.duration,
    )
    .hint(hint)
    .build();
    drop(colour);
    editor.details.duration.truncate(8);
    ui.text_disabled(format!(
        "The stage page's total, and the finish is the start plus it. Blank is made from the class times below ({} to {} minutes allowed).",
        DURATION.start(),
        DURATION.end()
    ));
}

/// The seconds a time of hundredths is, as the section writes it beside the number.
fn seconds(hundredths: u32) -> String {
    format!("{}.{:02} s", hundredths / 100, hundredths % 100)
}

/// A whole number field of `text` (a time in hundredths of a second), with `hint` in it while blank.
fn time_field(ui: &Ui, label: &str, text: &mut String, hint: &str, width: f32) {
    ui.set_next_item_width(ui.current_font_size() * width);
    ui.input_text(label, text).hint(hint).build();
    text.truncate(8);
}

/// One labelled time: `name`, the box (`hundredths` or `m:ss.cc` typed; `hint` is what it holds while blank)
/// and the time it makes written as `m:ss.cc`.
fn time_row(ui: &Ui, name: &str, id: &str, text: &mut String, hint: &str) {
    let em = ui.current_font_size();
    ui.text(name);
    ui.same_line_with_pos(em * LABEL_WIDTH);
    time_field(ui, id, text, hint, 7.0);
    let shown = stage_times::parse_time(text).or_else(|| stage_times::parse_time(hint));
    if let Some(time) = shown {
        ui.same_line();
        ui.text_disabled(stage_times::clock(time));
    }
}

/// How far from the left a time's box stands, in text heights.
const LABEL_WIDTH: f32 = 9.0;

/// The computer drivers' times: the class times, the fastest rival's time at each timed place with
/// the step between rivals (the quick mode), and the table of all the rivals' times at each place
/// with the rows set by hand marked (the full mode). Blank is what the base stage's pace over the
/// stage's length makes (`rc2k_core::mods::stage_times`).
fn times_section(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text("Computer drivers' times");
    super::measure_ui::section(ui, editor);
    let Some((_, base)) = editor.details.base.clone() else {
        return;
    };
    let timing = rc2k_core::stage_edit::check::timing(&editor.image);
    if timing.is_none() {
        ui.text_disabled(
            "The course has no route yet: the times at its timed places wait for one.",
        );
    }
    editor.details.follow_places(timing.as_deref());
    splits_changed_note(ui, editor, timing.as_deref());
    let ways = timing.unwrap_or_default();
    let route = ways.last().copied();
    let length_text = editor.details.length.trim().to_owned();
    let length_m = length_text.parse::<u32>().ok();
    let pace = route_pace(editor);
    let fitted = stage_times::class_times(
        &StageTimes::default(),
        base.class,
        base.hundredths,
        length_m,
        pace.as_ref().and_then(|p| p.against_base),
    );
    match route {
        Some(m) => {
            ui.text_disabled(format!(
                "The route is {m:.0} m with {} timed places (the splits and the finish). The times are fitted from the length above ({}) and the route's bends and straights.",
                ways.len(),
                length_m.map_or_else(|| "none".to_owned(), |l| format!("{l} m"))
            ));
            if ui.small_button("Use the route's length##details_route_length") {
                editor.details.length = format!("{}", m.round().max(100.0));
            }
        }
        None => ui.text_disabled("The course has no route yet."),
    }
    ui.text("Class times (hundredths of a second, or m:ss.cc)");
    for k in 0..4 {
        let _id = ui.push_id(k as i32);
        time_row(
            ui,
            &format!("Class {}", k + 1),
            "##details_class",
            &mut editor.details.class[k],
            &fitted[k].to_string(),
        );
    }
    ui.text_disabled(format!(
        "Fitted: {}. Blank is the fitted time; type all four to set them.",
        fitted.map(seconds).join(", ")
    ));
    ui.separator();
    ui.text("Quick mode: the fastest rival at each timed place");
    if editor.details.fastest.len() != ways.len() && !ways.is_empty() {
        let typed = editor.details.fastest.iter().any(|t| !t.trim().is_empty());
        if !typed {
            editor.details.fastest = vec![String::new(); ways.len()];
        }
    }
    let class0 = stage_times::parse_time(&editor.details.class[0]).unwrap_or(fitted[0]);
    // Laid out by the route's pace at each place (a standing start, the bends), else by its length.
    let hints = match pace.as_ref().filter(|p| p.shares.len() == ways.len()) {
        Some(p) => {
            let shares: Vec<f64> = p.shares.iter().map(|&t| f64::from(t)).collect();
            stage_times::default_fastest(class0, &shares)
        }
        None => stage_times::default_fastest(class0, &ways),
    };
    let places = editor.details.fastest.len();
    for (k, text) in editor.details.fastest.iter_mut().enumerate() {
        let _id = ui.push_id(1000 + k as i32);
        let hint = hints.get(k).map_or_else(String::new, u32::to_string);
        let name = if k + 1 == places {
            "Finish".to_owned()
        } else {
            format!("Split {}", k + 1)
        };
        time_row(ui, &name, "##details_fastest", text, &hint);
    }
    let finish = editor
        .details
        .fastest
        .last()
        .and_then(|t| stage_times::parse_time(t))
        .or_else(|| hints.last().copied())
        .unwrap_or(class0);
    time_field(
        ui,
        "Gap between rivals##details_gap",
        &mut editor.details.gap,
        &stage_times::default_gap(finish).to_string(),
        6.0,
    );
    if ui.button("Fill the fastest times from the class time##details_fill") && !ways.is_empty() {
        editor.details.fastest = hints.iter().map(u32::to_string).collect();
    }
    ui.same_line();
    if ui.button("Clear the fastest times##details_clear") {
        editor.details.fastest = vec![String::new(); ways.len()];
        editor.details.gap.clear();
        editor.details.hand.clear();
        editor.details.editing = None;
    }
    ui.text_disabled(
        "With the fastest times set, every rival has them at each timed place plus a gap for each place down the field (the game's rivals have a twelfth of the finish time). The times must rise along the stage.",
    );
    ui.separator();
    if ui.checkbox(
        "Full mode: every rival at every place##details_table",
        &mut editor.details.table,
    ) && !editor.details.table
    {
        editor.details.editing = None;
    }
    if editor.details.table {
        table(ui, editor, ways.len());
    }
}

/// What a save does with the per-place times while the course's timed places (at `now`) are not
/// those they were made for: told above the times, with a way to keep them for the places as they
/// are (when there are as many).
fn splits_changed_note(ui: &Ui, editor: &mut Editor, now: Option<&[f64]>) {
    if let Some(why) = &editor.details.times_left_out {
        ui.text_colored(
            WARNING,
            format!(
                "When the mod was read: {why}. Those times are not in the fields, and a save writes the stage without them."
            ),
        );
    }
    let (Some(then), Some(now)) = (editor.details.places_then(), now) else {
        return;
    };
    let Some(how) = stage_timing::places_changed(&then, now) else {
        return;
    };
    ui.text_colored(
        WARNING,
        format!(
            "The splits changed: time the stage again. The times at each timed place (the fastest, the rivals' rows, the arcade clock, the measured runs) were made for other splits ({how}); a save leaves them out of the stage, which then has its fitted times. The class times stay. Undo the change to the splits to have them saved again."
        ),
    );
    if then.len() == now.len()
        && ui.small_button("Keep these times for the splits as they are now##details_keep_places")
    {
        editor.details.times_places = Some(whole_metres(now));
    }
}

/// The arcade's clock: the start time and the time each split gives, in seconds. Blank is the base
/// stage's pace over the length of each leg of the stage's route
/// (`rc2k_core::mods::stage_arcade`).
fn arcade_section(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text("Arcade clock (seconds)");
    let Some((_, base)) = editor.details.base.clone() else {
        return;
    };
    let Some(ways) = rc2k_core::stage_edit::check::timing(&editor.image) else {
        ui.text_disabled("The course has no route yet.");
        return;
    };
    if let Some(Err(why)) = editor.details.measured.clone().map(Measured::checked) {
        ui.text_colored(
            super::layout::REFUSED,
            format!("The measured runs are not right: {why}"),
        );
        if ui.button("Forget the measured runs") {
            editor.details.measured = None;
        }
    }
    if editor.details.measured.is_none() {
        ui.text_colored(
            [1.0, 0.8, 0.4, 1.0],
            "The clock below is an estimate from each leg's length; a driver may run out of time on it. \"Time the stage\" (above) fits it to this road.",
        );
    }
    let legs = stage_arcade::legs_of(&ways);
    let fitted = stage_arcade::derived(
        &base.numbers,
        f64::from(rc2k_core::mods::stage::metres_of_hundredths_of_a_mile(
            base.hundredths,
        )),
        &legs,
    );
    let fitted = match fitted {
        Ok(fitted) => fitted,
        Err(why) => {
            // The fields stay (the clock can be typed) with no pace to show as their hint.
            ui.text_disabled(format!("No pace to show as hints: {why}"));
            Vec::new()
        }
    };
    ui.text_disabled(format!(
        "The route has {} split(s): the clock is the start time and one extension for each split, the time given for the way to the next place ({}). Blank is the base's pace over each leg; the difficulty adds its share to the start time.",
        legs.len() - 1,
        legs.iter()
            .map(|m| format!("{m:.0} m"))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    let typed = editor.details.arcade.iter().any(|t| !t.trim().is_empty());
    if !typed && editor.details.arcade.len() != legs.len() {
        editor.details.arcade = vec![String::new(); legs.len()];
    }
    for k in 0..editor.details.arcade.len() {
        let _id = ui.push_id(2000 + k as i32);
        if k > 0 && k % 5 != 0 {
            ui.same_line();
        }
        let hint = fitted.get(k).map_or_else(String::new, u32::to_string);
        time_field(
            ui,
            "##details_arcade",
            &mut editor.details.arcade[k],
            &hint,
            4.0,
        );
    }
    if ui.button("Fill from the base's pace##details_arcade_fill") && !fitted.is_empty() {
        editor.details.arcade = fitted.iter().map(u32::to_string).collect();
    }
    ui.same_line();
    if ui.button("Clear the clock##details_arcade_clear") {
        editor.details.arcade = vec![String::new(); legs.len()];
    }
    if typed && editor.details.arcade.len() != legs.len() {
        ui.text_colored(
            [1.0, 0.5, 0.4, 1.0],
            format!(
                "The clock has {} numbers, the stage needs {}: the start time and one for each of its {} split(s).",
                editor.details.arcade.len(),
                legs.len(),
                legs.len() - 1
            ),
        );
    }
}

/// The rivals by timed place: the quick mode's times, a row typed in by hand marked and given a
/// reset.
fn table(ui: &Ui, editor: &mut Editor, places: usize) {
    let quick = StageTimes {
        fastest: editor
            .details
            .fastest
            .iter()
            .map(|t| stage_times::parse_time(t))
            .collect::<Option<Vec<u32>>>()
            .filter(|f| f.len() == places && places > 0),
        gap: editor.details.gap.trim().parse().ok(),
        ..StageTimes::default()
    };
    let Ok(Some(rows)) = stage_times::rival_table(&quick, places) else {
        ui.text_disabled(
            "Set the fastest times first (all of them, rising): the table is made from them.",
        );
        return;
    };
    let line = ui.text_line_height_with_spacing();
    ui.child_window("##details_times_table")
        .size([0.0, line * 12.0])
        .border(true)
        .build(ui, || {
            for (r, quick_row) in rows.iter().enumerate() {
                let rival = r as u32;
                let _id = ui.push_id(2000 + r as i32);
                let by_hand = editor.details.hand.contains_key(&rival);
                let colour = by_hand.then(|| ui.push_style_color(StyleColor::Text, EDITED));
                ui.text(format!("{:>2}", r + 1));
                drop(colour);
                ui.same_line();
                if let Some((n, texts)) = editor.details.editing.as_mut()
                    && *n == rival
                {
                    for (k, text) in texts.iter_mut().enumerate() {
                        let _cell = ui.push_id(k as i32);
                        time_field(ui, "##cell", text, "", 5.0);
                        ui.same_line();
                    }
                    let parsed: Option<Vec<u32>> =
                        texts.iter().map(|t| t.trim().parse().ok()).collect();
                    if ui.small_button("Set") {
                        if let Some(values) = parsed {
                            editor.details.hand.insert(rival, values);
                            editor.details.editing = None;
                        }
                    } else {
                        ui.same_line();
                        if ui.small_button("Cancel") {
                            editor.details.editing = None;
                        }
                    }
                    continue;
                }
                let shown = editor.details.hand.get(&rival).unwrap_or(quick_row);
                let text: Vec<String> = shown.iter().map(u32::to_string).collect();
                ui.text(text.join("  "));
                ui.same_line();
                if ui.small_button("Edit") {
                    editor.details.editing =
                        Some((rival, shown.iter().map(u32::to_string).collect()));
                }
                if by_hand {
                    ui.same_line();
                    if ui.small_button("Back to the quick mode") {
                        editor.details.hand.remove(&rival);
                    }
                }
            }
        });
    ui.text_disabled("A row in colour is set by hand: the quick mode keeps it when the fastest times or the gap change.");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(length: &str) -> Base {
        Base {
            description: "A road.".to_owned(),
            length: length.to_owned(),
            surfaces: ["70", "30", "0", "0"].map(str::to_owned),
            temperature: "12".to_owned(),
            start: "9:30".to_owned(),
            ..Base::default()
        }
    }

    #[test]
    fn a_measure_fills_every_time_and_is_kept_with_the_details() {
        let measured = Measured {
            class: vec![
                vec![1500, 3100, 5400],
                vec![1600, 3300, 5700],
                vec![1700, 3500, 6000],
                vec![1800, 3700, 6300],
            ],
            cars: vec![0; 4],
            arcade: vec![1480, 3050, 5300],
        };
        let mut state = State::of(&StageDetails::default());
        // Course 21 has a driver time measured; the class times come from the base's.
        let with_classes = Base {
            class: [25031, 26128, 27189, 28661],
            hundredths: 632,
            ..base("5000")
        };
        // Without the base's values the window cannot fit anything: nothing changes.
        assert!(state.fill_from_measure(&measured, 21).is_err());
        assert_eq!(state.measured, None);
        state.follow_base(21, with_classes);
        // A course with no driver time (not one of the game's) fills nothing.
        assert!(state.fill_from_measure(&measured, 5).is_err());
        state.fill_from_measure(&measured, 21).unwrap();
        let made = state.details().unwrap();
        // The driver took 5400 where it took longer on the base: the classes keep the proportion.
        let class = made.times.class.unwrap();
        let base_driver = u64::from(stage_measure::base_driver(21, 0, 0).unwrap());
        let margin = 100 + u64::from(stage_measure::CLASS_MARGIN_PERCENT);
        assert_eq!(
            class[0],
            ((25031u64 * 5400 + base_driver / 2) / base_driver * margin / 100) as u32
        );
        assert!(class.windows(2).all(|w| w[0] < w[1]));
        let fastest = made.times.fastest.clone().unwrap();
        assert_eq!(fastest.len(), 3);
        assert_eq!(*fastest.last().unwrap(), class[0]);
        assert_eq!(made.arcade.as_ref().unwrap().numbers(), vec![20, 21, 30]);
        assert_eq!(made.measured, Some(measured.clone()));
        // The measure comes back with the stage's manifest.
        let back = State::of(&made);
        assert_eq!(back.measured, Some(measured));
    }

    #[test]
    fn typed_times_become_the_stages_times_or_are_refused_with_the_reason() {
        let own = StageDetails {
            times: StageTimes {
                class: Some([4727, 5100, 5300, 5500]),
                fastest: Some(vec![1500, 3100, 4727]),
                gap: Some(20),
                rivals: vec![stage_times::RivalTimes {
                    rival: 12,
                    at: vec![1700, 3500, 5200],
                }],
            },
            ..StageDetails::default()
        };
        let mut state = State::of(&own);
        assert_eq!(state.details().unwrap(), own);
        // Three class times of four typed.
        state.class[3].clear();
        assert!(state.details().unwrap_err().contains("3 of the four"));
        state.class[3] = "5500".to_owned();
        // A time out of its order along the stage.
        state.fastest[1] = "1400".to_owned();
        assert!(
            state
                .details()
                .unwrap_err()
                .contains("rise along the stage")
        );
        state.fastest[1] = "3100".to_owned();
        // A row of another length.
        state.hand.insert(3, vec![1000, 2000]);
        assert!(state.details().unwrap_err().contains("every row"));
        state.hand.remove(&3);
        // No fastest times: no gap, no times at all.
        state.fastest = vec![String::new(); 3];
        assert!(state.details().unwrap_err().contains("after `fastest`"));
        state.gap.clear();
        state.hand.clear();
        assert_eq!(state.details().unwrap().times.fastest, None);
    }

    #[test]
    fn blank_details_show_the_base_and_save_as_none() {
        let mut state = State::of(&StageDetails::default());
        state.follow_base(7, base("5000"));
        assert_eq!(state.length, "5000");
        assert_eq!(state.surfaces[1], "30");
        assert_eq!(state.details(), Ok(StageDetails::default()));
    }

    #[test]
    fn a_new_stages_description_starts_empty_and_does_not_take_the_bases() {
        let new = StageDetails {
            description: Some(String::new()),
            ..StageDetails::default()
        };
        let mut state = State::of(&new);
        state.follow_base(7, base("5000"));
        assert_eq!(state.description, "");
        assert_eq!(state.details().unwrap().description, Some(String::new()));
        state.description = "Mud.".to_owned();
        assert_eq!(
            state.details().unwrap().description.as_deref(),
            Some("Mud.")
        );
        // A stage that sets none shows the base's, and saves as none.
        let mut plain = State::of(&StageDetails::default());
        plain.follow_base(7, base("5000"));
        assert_eq!(plain.description, "A road.");
        assert_eq!(plain.details().unwrap().description, None);
    }

    #[test]
    fn an_own_value_stays_and_is_saved_while_the_rest_follow_the_base() {
        let own = StageDetails {
            length_m: Some(1234),
            surfaces: Some([10, 20, 30, 40]),
            ..StageDetails::default()
        };
        let mut state = State::of(&own);
        state.follow_base(7, base("5000"));
        assert_eq!(state.length, "1234");
        assert_eq!(state.temperature, "12");
        let made = state.details().unwrap();
        assert_eq!(made.length_m, Some(1234));
        assert_eq!(made.surfaces, Some([10, 20, 30, 40]));
        assert_eq!(made.temperature, None);
        assert_eq!(made.start, None);
    }

    #[test]
    fn a_changed_base_replaces_the_values_that_were_the_old_base() {
        let mut state = State::of(&StageDetails::default());
        state.follow_base(7, base("5000"));
        state.length = "99999".to_owned();
        state.follow_base(8, base("6000"));
        assert_eq!(state.length, "99999");
        assert_eq!(state.temperature, "12");
        state.surfaces[0] = "50".to_owned();
        state.surfaces[1] = "50".to_owned();
        assert_eq!(state.details().unwrap().surfaces, Some([50, 50, 0, 0]));
    }

    #[test]
    fn the_surfaces_follow_the_road_until_they_are_set() {
        let mut state = State::of(&StageDetails::default());
        state.follow_base(7, base("5000"));
        assert_eq!(state.surfaces[0], "70");
        // The route's shares are what the page shows while none are set.
        state.follow_road(Some([100, 0, 0, 0]));
        assert_eq!(state.surfaces[0], "100");
        assert_eq!(state.details().unwrap().surfaces, None);
        state.follow_road(Some([60, 40, 0, 0]));
        assert_eq!(state.surfaces[1], "40");
        assert_eq!(state.details().unwrap().surfaces, None);
        // Filled from the road: set though equal to it, and kept when the road changes.
        state.fill_from_road();
        assert_eq!(state.details().unwrap().surfaces, Some([60, 40, 0, 0]));
        state.follow_road(Some([10, 90, 0, 0]));
        assert_eq!(state.details().unwrap().surfaces, Some([60, 40, 0, 0]));
        // Given back: the road's again, none set.
        state.surfaces_from_road();
        assert_eq!(state.surfaces[1], "90");
        assert_eq!(state.details().unwrap().surfaces, None);
        // A route with no road surface goes back to the base's.
        state.follow_road(None);
        assert_eq!(state.surfaces[0], "70");
    }

    #[test]
    fn a_stages_own_surfaces_are_set_when_it_is_opened() {
        let own = StageDetails {
            surfaces: Some([100, 0, 0, 0]),
            ..StageDetails::default()
        };
        let mut state = State::of(&own);
        state.follow_base(7, base("5000"));
        state.follow_road(Some([100, 0, 0, 0]));
        assert_eq!(state.details().unwrap().surfaces, Some([100, 0, 0, 0]));
    }

    #[test]
    fn a_typed_total_is_the_stages_and_a_wrong_one_is_refused() {
        let mut state = State::of(&StageDetails::default());
        assert_eq!(state.details().unwrap().duration, None);
        state.duration = "0:25".to_owned();
        assert_eq!(state.details().unwrap().duration, Some(25));
        state.duration = "0:00".to_owned();
        assert!(state.details().unwrap_err().starts_with("Total: "));
    }

    #[test]
    fn the_length_follows_the_route_until_it_is_typed() {
        let mut state = State::of(&StageDetails::default());
        state.follow_base(7, base("5000"));
        assert_eq!(state.length, "5000");
        state.follow_route(Some(1969));
        assert_eq!(state.length, "1969");
        assert_eq!(state.details().unwrap().length_m, None);
        state.follow_route(Some(2100));
        assert_eq!(state.length, "2100");
        // Typed: kept when the route changes, and saved.
        state.length = "3000".to_owned();
        state.follow_route(Some(2200));
        assert_eq!(state.length, "3000");
        assert_eq!(state.details().unwrap().length_m, Some(3000));
        // No route: the base's again.
        let mut state = State::of(&StageDetails::default());
        state.follow_base(7, base("5000"));
        state.follow_route(Some(1969));
        state.follow_route(None);
        assert_eq!(state.length, "5000");
    }

    #[test]
    fn per_place_times_remember_the_splits_they_were_made_for() {
        let opened = [400.0, 900.4, 1500.0];
        // A stage with no per-place times remembers no places.
        let plain = State::of(&StageDetails::default()).made_for(Some(&opened));
        assert_eq!(plain.times_places, None);
        let own = StageDetails {
            times: StageTimes {
                fastest: Some(vec![1000, 2000, 3000]),
                ..StageTimes::default()
            },
            ..StageDetails::default()
        };
        let mut state = State::of(&own).made_for(Some(&opened));
        assert_eq!(state.times_places, Some(vec![400, 900, 1500]));
        // The course changes: the places stay those the times were made for.
        state.follow_places(Some(&[700.0, 900.0, 1500.0]));
        assert_eq!(state.places_then(), Some(vec![400.0, 900.0, 1500.0]));
        // Cleared, then typed again: made for the course as it is then.
        state.fastest = vec![String::new(); 3];
        state.follow_places(Some(&[700.0, 900.0, 1500.0]));
        assert_eq!(state.times_places, None);
        state.fastest[2] = "3000".to_owned();
        state.follow_places(Some(&[700.0, 900.0, 1500.0]));
        assert_eq!(state.times_places, Some(vec![700, 900, 1500]));
    }

    #[test]
    fn times_left_out_when_the_mod_was_read_are_remembered_and_not_among_the_fields() {
        let why = "the fastest times left out: they are for 14 timed places".to_owned();
        let state = State::of(&StageDetails::default())
            .made_for(Some(&[400.0, 900.0]))
            .left_out_at_read(Some(why.clone()));
        assert_eq!(state.times_left_out, Some(why));
        assert!(!state.per_place_set());
        assert_eq!(state.times_places, None);
    }

    #[test]
    fn typed_details_are_unsaved_until_a_save_wrote_them() {
        let own = StageDetails {
            length_m: Some(1234),
            ..StageDetails::default()
        };
        let mut state = State::of(&own);
        assert!(!state.unsaved(), "as opened");
        state.follow_base(7, base("5000"));
        state.follow_road(Some([25, 25, 25, 25]));
        state.follow_route(Some(4321));
        assert!(
            !state.unsaved(),
            "the base and the course read: nothing typed"
        );
        state.temperature = "30".to_owned();
        assert!(state.unsaved());
        // A save takes the details as they are, and more is typed while it is written.
        let taken = state.details().unwrap();
        state.start = "11:00".to_owned();
        state.mark_saved(taken);
        assert!(state.unsaved(), "typed after the save took its copy");
        state.start = "9:30".to_owned();
        assert!(!state.unsaved(), "back at what was saved");
        // What a save would refuse is not saved either.
        state.temperature = "warm".to_owned();
        assert!(state.details().is_err());
        assert!(state.unsaved());
    }

    #[test]
    fn a_saved_value_that_is_the_bases_is_not_unsaved_when_the_base_is_read() {
        // The file sets what the base stage has anyway: once the base is read the field is the
        // base's, which is not a change of the player's.
        let own = StageDetails {
            temperature: Some(12),
            ..StageDetails::default()
        };
        let mut state = State::of(&own);
        state.follow_base(7, base("5000"));
        assert_eq!(state.details().unwrap().temperature, None);
        assert!(!state.unsaved());
        // What was typed before the base was read stays unsaved through it.
        let mut typed = State::of(&StageDetails::default());
        typed.start = "11:00".to_owned();
        typed.follow_base(7, base("5000"));
        assert!(typed.unsaved());
    }
}
