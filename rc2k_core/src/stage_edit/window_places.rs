//! Where the player left each movable window of the editor: remembered between openings and between
//! sessions (kept in the interface settings file). A window that was never moved has no remembered
//! place and opens where the layout first puts it; a remembered place is brought back inside the
//! display when the display is smaller than when it was kept.

use super::window_fit::fitted;

/// The windows whose place is remembered, by the name the settings file gives them.
pub const NAMES: [&str; 12] = [
    "shelf",
    "item",
    "browser",
    "objects",
    "help",
    "sections",
    "details",
    "outliner",
    "rallies",
    "map",
    "messages",
    "pacenotes",
];

/// The least a remembered window's side is, and the most any figure of a place may be (a file
/// beyond them is refused).
pub const LEAST_SIDE: f32 = 40.0;
pub const MOST_FIGURE: f32 = 20000.0;

/// A window's top-left corner and size, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: [f32; 2],
    pub size: [f32; 2],
}

impl Place {
    /// Whether the figures are finite and within what a file may hold.
    pub fn valid(&self) -> bool {
        self.at.iter().all(|v| v.abs() <= MOST_FIGURE)
            && self
                .size
                .iter()
                .all(|v| (LEAST_SIDE..=MOST_FIGURE).contains(v))
    }
}

/// The remembered places, one slot per name of `NAMES`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowPlaces([Option<Place>; NAMES.len()]);

impl WindowPlaces {
    /// The remembered place of the window `name`, if any (a name not in `NAMES` has none).
    pub fn get(&self, name: &str) -> Option<Place> {
        NAMES
            .iter()
            .position(|n| *n == name)
            .and_then(|n| self.0[n])
    }

    /// The places with the window `name` remembered at `place`. A name not in `NAMES`, or a place
    /// that is not valid, changes nothing.
    pub fn with(mut self, name: &str, place: Place) -> Self {
        if let Some(n) = NAMES.iter().position(|n| *n == name)
            && place.valid()
        {
            self.0[n] = Some(place);
        }
        self
    }

    /// Every remembered place, with its window's name.
    pub fn all(&self) -> impl Iterator<Item = (&'static str, Place)> + '_ {
        NAMES
            .iter()
            .zip(self.0.iter())
            .filter_map(|(name, place)| place.map(|p| (*name, p)))
    }
}

/// Where a window opens and how large: the remembered place brought inside the display (a window
/// larger than the display, less `bottom` kept clear, is cut to it), or, with none remembered, the
/// layout's own first `at` and `size`.
pub fn opening(remembered: Option<Place>, first: Place, display: [f32; 2], bottom: f32) -> Place {
    let Some(kept) = remembered else {
        return first;
    };
    let room = [display[0], (display[1] - bottom).max(1.0)];
    let size = [kept.size[0].min(room[0]), kept.size[1].min(room[1])];
    Place {
        at: fitted(kept.at, size, display, bottom),
        size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: [f32; 2] = [1000.0, 600.0];
    const FIRST: Place = Place {
        at: [100.0, 50.0],
        size: [300.0, 200.0],
    };

    #[test]
    fn a_window_never_moved_opens_at_the_layouts_place() {
        assert_eq!(opening(None, FIRST, DISPLAY, 40.0), FIRST);
    }

    #[test]
    fn a_remembered_place_wins_over_the_layouts() {
        let kept = Place {
            at: [500.0, 300.0],
            size: [250.0, 150.0],
        };
        assert_eq!(opening(Some(kept), FIRST, DISPLAY, 40.0), kept);
    }

    #[test]
    fn a_remembered_place_is_brought_inside_a_smaller_display() {
        let kept = Place {
            at: [900.0, 500.0],
            size: [250.0, 150.0],
        };
        let back = opening(Some(kept), FIRST, [800.0, 400.0], 40.0);
        assert_eq!(back.size, [250.0, 150.0]);
        assert_eq!(back.at, [550.0, 210.0]);
        // Larger than the display: cut to it, at its corner.
        let huge = Place {
            at: [0.0, 0.0],
            size: [2000.0, 1500.0],
        };
        let cut = opening(Some(huge), FIRST, DISPLAY, 40.0);
        assert_eq!((cut.at, cut.size), ([0.0, 0.0], [1000.0, 560.0]));
    }

    #[test]
    fn places_are_kept_by_name_and_only_when_valid() {
        let kept = Place {
            at: [5.0, 6.0],
            size: [100.0, 80.0],
        };
        let places = WindowPlaces::default().with("sections", kept);
        assert_eq!(places.get("sections"), Some(kept));
        assert_eq!(places.get("details"), None);
        assert_eq!(places.with("nope", kept), places);
        let small = Place {
            size: [3.0, 80.0],
            ..kept
        };
        assert_eq!(places.with("details", small), places);
        let nan = Place {
            at: [f32::NAN, 0.0],
            ..kept
        };
        assert_eq!(places.with("details", nan), places);
        assert_eq!(places.all().count(), 1);
    }
}
