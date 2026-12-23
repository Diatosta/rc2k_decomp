//! Where the player left each movable window of the editor: remembered between openings and between
//! sessions (kept in the interface settings file). A window that was never moved has no remembered
//! place and opens where the layout first puts it; a remembered place is brought back inside the
//! display when the display is smaller than when it was kept.

use super::window_fit::fitted;

/// The windows whose place is remembered, by the name the settings file gives them.
pub const NAMES: [&str; 13] = [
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
    "repair",
];

/// The least a remembered window's side is, and the most any figure of a place may be (a file
/// beyond them is refused).
pub const LEAST_SIDE: f32 = 40.0;
pub const MOST_FIGURE: f32 = 20000.0;

/// A window's top-left corner and size, in pixels, and the size of the display it was left on (a
/// place kept by an older editor has none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub seen: Option<[f32; 2]>,
}

impl Place {
    /// Whether the figures are finite and within what a file may hold.
    pub fn valid(&self) -> bool {
        self.at.iter().all(|v| v.abs() <= MOST_FIGURE)
            && self
                .size
                .iter()
                .chain(self.seen.iter().flatten())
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
        seen: kept.seen,
    }
}

/// The most of the display's width a side panel (the tool shelf, the Item panel) takes.
pub const SIDE_SHARE: f32 = 1.0 / 3.0;

/// The widest a side panel is on a display `width` pixels wide.
pub fn side_widest(width: f32) -> f32 {
    (width * SIDE_SHARE).max(LEAST_SIDE)
}

/// Where a side panel opens and how large. Its width is the share of the display it had where it
/// was left (a place kept without its display keeps its width), and at most `SIDE_SHARE` of the
/// display; it keeps its distance from the side of the display it is nearer to as a share too, so
/// a panel left at the right edge of a wide display is at the right edge of a narrow one. Its
/// height and the rest are as `opening` puts them; the layout's own first place is held to the
/// share too.
pub fn side_opening(
    remembered: Option<Place>,
    first: Place,
    display: [f32; 2],
    bottom: f32,
) -> Place {
    let widest = side_widest(display[0]);
    let Some(kept) = remembered else {
        let width = first.size[0].min(widest);
        // A first place at the right keeps its right edge.
        let right = first.at[0] + first.size[0] / 2.0 > display[0] / 2.0;
        let x = if right {
            first.at[0] + first.size[0] - width
        } else {
            first.at[0]
        };
        return opening(
            None,
            Place {
                at: [x, first.at[1]],
                size: [width, first.size[1]],
                seen: None,
            },
            display,
            bottom,
        );
    };
    let shared = match kept.seen {
        Some(seen) => {
            let scale = display[0] / seen[0];
            let width = (kept.size[0] * scale).clamp(LEAST_SIDE, widest);
            let right = kept.at[0] + kept.size[0] / 2.0 > seen[0] / 2.0;
            let x = if right {
                let gap = (seen[0] - kept.at[0] - kept.size[0]) * scale;
                display[0] - gap - width
            } else {
                kept.at[0] * scale
            };
            Place {
                at: [x, kept.at[1]],
                size: [width, kept.size[1]],
                seen: Some(display),
            }
        }
        None => Place {
            size: [kept.size[0].min(widest), kept.size[1]],
            ..kept
        },
    };
    opening(Some(shared), first, display, bottom)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: [f32; 2] = [1000.0, 600.0];
    const FIRST: Place = Place {
        at: [100.0, 50.0],
        size: [300.0, 200.0],
        seen: None,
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
            seen: None,
        };
        assert_eq!(opening(Some(kept), FIRST, DISPLAY, 40.0), kept);
    }

    #[test]
    fn a_remembered_place_is_brought_inside_a_smaller_display() {
        let kept = Place {
            at: [900.0, 500.0],
            size: [250.0, 150.0],
            seen: None,
        };
        let back = opening(Some(kept), FIRST, [800.0, 400.0], 40.0);
        assert_eq!(back.size, [250.0, 150.0]);
        assert_eq!(back.at, [550.0, 210.0]);
        // Larger than the display: cut to it, at its corner.
        let huge = Place {
            at: [0.0, 0.0],
            size: [2000.0, 1500.0],
            seen: None,
        };
        let cut = opening(Some(huge), FIRST, DISPLAY, 40.0);
        assert_eq!((cut.at, cut.size), ([0.0, 0.0], [1000.0, 560.0]));
    }

    #[test]
    fn places_are_kept_by_name_and_only_when_valid() {
        let kept = Place {
            at: [5.0, 6.0],
            size: [100.0, 80.0],
            seen: None,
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

    #[test]
    fn a_side_panel_keeps_its_share_and_its_side_on_another_display() {
        // The Item panel left at the right edge of a 5120 px display, 822 px wide (16%).
        let wide = [5120.0, 1440.0];
        let kept = Place {
            at: [5120.0 - 822.0 - 5.0, 30.0],
            size: [822.0, 1300.0],
            seen: Some(wide),
        };
        let small = [1920.0, 1080.0];
        let back = side_opening(Some(kept), FIRST, small, 40.0);
        let width = 822.0 * 1920.0 / 5120.0;
        assert!((back.size[0] - width).abs() < 0.01);
        // At the right edge still, the gap scaled with the display.
        let gap = 5.0 * 1920.0 / 5120.0;
        assert!((back.at[0] + back.size[0] + gap - 1920.0).abs() < 0.01);
        assert_eq!(back.seen, Some(small));
        // A shelf at the left keeps its distance from the left edge as a share.
        let shelf = Place {
            at: [10.0, 30.0],
            size: [400.0, 1300.0],
            seen: Some(wide),
        };
        let back = side_opening(Some(shelf), FIRST, small, 40.0);
        assert!((back.at[0] - 10.0 * 1920.0 / 5120.0).abs() < 0.01);
        assert!((back.size[0] - 150.0).abs() < 0.01);
    }

    #[test]
    fn a_side_panel_is_never_wider_than_a_third_of_the_display() {
        let display = [1920.0, 1080.0];
        let wide = Place {
            at: [1000.0, 30.0],
            size: [900.0, 900.0],
            seen: Some(display),
        };
        let back = side_opening(Some(wide), FIRST, display, 40.0);
        assert_eq!(back.size[0], 640.0);
        // At the right: its right edge stays where it was.
        assert_eq!(back.at[0] + back.size[0], 1900.0);
        // A place kept without its display (an older file) keeps its width, held to the third.
        let old = Place { seen: None, ..wide };
        assert_eq!(side_opening(Some(old), FIRST, display, 40.0).size[0], 640.0);
        // The layout's own first place too, keeping its right edge.
        let first = Place {
            at: [1000.0, 30.0],
            size: [910.0, 900.0],
            seen: None,
        };
        let opened = side_opening(None, first, display, 40.0);
        assert_eq!((opened.at[0], opened.size[0]), (1270.0, 640.0));
        assert!((side_widest(800.0) - 800.0 / 3.0).abs() < 1e-3);
    }
}
