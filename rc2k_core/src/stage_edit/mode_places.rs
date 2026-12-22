//! The rules of a mod mode's places in the editor (the spots its program lists: the joins of a
//! connected course, markers): the camera's view of a place, the next and previous place, which
//! mark of the map a click is on, and the file that keeps the place gone to last on each course.

use crate::math::portable;
use std::collections::BTreeMap;

/// How far behind a place the camera stands, in metres along the place's direction.
pub const VIEW_BACK: f64 = 24.0;
/// How far above the place the camera stands, in metres.
pub const VIEW_UP: f64 = 10.0;
/// A direction shorter than this (metres on the plan) is none: the camera keeps its heading.
const LEAST_DIRECTION: f64 = 1e-3;

/// Where the camera goes to look at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The camera's place, in metres.
    pub place: [f64; 3],
    /// Its heading (0 looks along +z) and its pitch (negative looks down), in radians.
    pub yaw: f64,
    pub pitch: f64,
}

/// The view of the place `at` that looks toward `toward` (both in metres): the camera behind the
/// place on the line from `toward` through it and above it, looking down at it, so that the way on
/// lies ahead in the picture. With no direction on the plan the camera keeps the heading `yaw`.
pub fn view_of(at: [f64; 3], toward: [f64; 3], yaw: f64) -> View {
    let (dx, dz) = (toward[0] - at[0], toward[2] - at[2]);
    let yaw = if (dx * dx + dz * dz).sqrt() < LEAST_DIRECTION {
        yaw
    } else {
        portable::atan2(dx, dz)
    };
    let (sin, cos) = portable::sin_cos(yaw);
    View {
        place: [
            at[0] - sin * VIEW_BACK,
            at[1] + VIEW_UP,
            at[2] - cos * VIEW_BACK,
        ],
        yaw,
        pitch: -portable::atan2(VIEW_UP, VIEW_BACK),
    }
}

/// The place after `current` in a list of `count` (`forward`) or before it, round from the last to
/// the first and back; with none current, the first (or the last). `None`: the list is empty.
pub fn step(count: usize, current: Option<usize>, forward: bool) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (current.filter(|&c| c <= last), forward) {
        (None, true) => 0,
        (None, false) => last,
        (Some(c), true) => (c + 1) % count,
        (Some(c), false) => c.checked_sub(1).unwrap_or(last),
    })
}

/// The mark nearest to `click` within `radius` (all in the window's pixels), if any.
pub fn mark_at(marks: &[[f32; 2]], click: [f32; 2], radius: f32) -> Option<usize> {
    marks
        .iter()
        .map(|m| ((m[0] - click[0]).powi(2) + (m[1] - click[1]).powi(2)).sqrt())
        .enumerate()
        .filter(|(_, d)| *d <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(n, _)| n)
}

/// The place gone to last on each course: its name, under the mode's id and the course's target.
/// Kept in a file of the player's (`var`) as TOML, one line a course.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LastPlaces {
    by_course: BTreeMap<String, String>,
}

impl LastPlaces {
    /// The places a file's text keeps, or why the text is not such a file.
    pub fn parse(text: &str) -> Result<LastPlaces, String> {
        toml::from_str(text)
            .map(|by_course| LastPlaces { by_course })
            .map_err(|e| e.message().to_owned())
    }

    /// The file's text. (A table of names under plain keys always turns into TOML.)
    pub fn text(&self) -> String {
        toml::to_string(&self.by_course).unwrap_or_default()
    }

    fn key(mode: &str, target: &str) -> String {
        format!("{mode} {target}")
    }

    /// The name of the place gone to last on the course `target` of the mode `mode`.
    pub fn get(&self, mode: &str, target: &str) -> Option<&str> {
        self.by_course
            .get(&Self::key(mode, target))
            .map(String::as_str)
    }

    /// Keeps `name` as the place gone to last on the course; whether that changed anything.
    pub fn set(&mut self, mode: &str, target: &str, name: &str) -> bool {
        let key = Self::key(mode, target);
        if self.by_course.get(&key).is_some_and(|n| n == name) {
            return false;
        }
        self.by_course.insert(key, name.to_owned());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn the_view_stands_behind_and_above_the_place_looking_its_way() {
        // Looking along +x from (10, 2, 5).
        let v = view_of([10.0, 2.0, 5.0], [40.0, 3.0, 5.0], 0.0);
        assert!(close(v.place[0], 10.0 - VIEW_BACK));
        assert!(close(v.place[1], 2.0 + VIEW_UP));
        assert!(close(v.place[2], 5.0));
        assert!(close(v.yaw, std::f64::consts::FRAC_PI_2));
        assert!(v.pitch < 0.0);
        // Its line of sight meets the place: back VIEW_BACK, down VIEW_UP.
        assert!(close(portable::tan(-v.pitch) * VIEW_BACK, v.place[1] - 2.0));
        // Along -z.
        let v = view_of([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], 0.0);
        assert!(close(v.place[2], VIEW_BACK));
    }

    #[test]
    fn a_place_with_no_direction_keeps_the_heading() {
        let v = view_of([1.0, 0.0, 1.0], [1.0, 50.0, 1.0], 0.7);
        assert!(close(v.yaw, 0.7));
    }

    #[test]
    fn next_and_previous_go_round_the_list() {
        assert_eq!(step(0, None, true), None);
        assert_eq!(step(0, Some(3), false), None);
        assert_eq!(step(3, None, true), Some(0));
        assert_eq!(step(3, None, false), Some(2));
        assert_eq!(step(3, Some(0), true), Some(1));
        assert_eq!(step(3, Some(2), true), Some(0));
        assert_eq!(step(3, Some(0), false), Some(2));
        assert_eq!(step(3, Some(2), false), Some(1));
        // A place past a list that grew shorter is none.
        assert_eq!(step(2, Some(5), true), Some(0));
    }

    #[test]
    fn a_click_is_on_the_nearest_mark_within_reach() {
        let marks = [[10.0, 10.0], [20.0, 10.0], [100.0, 100.0]];
        assert_eq!(mark_at(&marks, [17.0, 11.0], 6.0), Some(1));
        assert_eq!(mark_at(&marks, [14.0, 10.0], 6.0), Some(0));
        assert_eq!(mark_at(&marks, [60.0, 60.0], 6.0), None);
        assert_eq!(mark_at(&[], [0.0, 0.0], 6.0), None);
    }

    #[test]
    fn the_last_places_are_kept_per_mode_and_course_and_read_back() {
        let mut last = LastPlaces::default();
        assert!(last.set("connected:joins", "wales_fwd", "Join 41-42"));
        assert!(!last.set("connected:joins", "wales_fwd", "Join 41-42"));
        assert!(last.set("connected:joins", "wales_back", "Join 44-43"));
        assert!(last.set("connected:joins", "wales_fwd", "Join 43-44"));
        let read = LastPlaces::parse(&last.text()).unwrap();
        assert_eq!(read, last);
        assert_eq!(read.get("connected:joins", "wales_fwd"), Some("Join 43-44"));
        assert_eq!(
            read.get("connected:joins", "wales_back"),
            Some("Join 44-43")
        );
        assert_eq!(read.get("markers:course", "wales_fwd"), None);
        assert!(LastPlaces::parse("not = [toml").is_err());
    }
}
