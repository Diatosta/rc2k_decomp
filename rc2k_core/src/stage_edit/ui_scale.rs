//! How large the stage editors' windows and text are, and whether they are packed tighter: the
//! editor's own interface settings, kept in a file of their own (`var/rc2k_editor_ui.toml`) beside
//! the other files of the editor.
//!
//! ```toml
//! format = 1
//! scale = 1.5
//! follow_height = true
//! compact = false
//! tour_seen = false
//! inset = false
//! inset_corner = "top-right"
//! inset_share = 0.3
//! point_box_open = false
//! knife_exact_look = false
//! last_stage_mod = "my-mod"
//! windows_open = ["item", "shelf"]
//! shelf_open = ["Workspaces", "Edit", "View", "Camera", "Stage and mod"]
//! favourites = ["Grab", "Collapse", "mode:connected:joins/merge"]
//! ```
//!
//! `scale` multiplies the size the text would have anyway. With `follow_height` that size is
//! the window's height over a reference height (so a taller window has larger text, as the game's
//! own menus do); without it the size is the fixed one the windows were laid out for.
//!
//! `tour_seen` is set when the player has been through the first-run tour or asked not to see it
//! (`tour`). `inset` says whether the second view is shown, and `inset_corner` and `inset_share` (of
//! the free width, 0.15 to 0.6) where it sits and how large it is (`inset`). `point_box_open` says
//! whether the box at the chosen road point is open (it is a small tab until the player opens it).
//! `knife_exact_look` says whether the knife cuts each face as its two triangles, keeping its look
//! exactly, rather than into the simplest pieces (the knife's option "Keep the exact look").
//!
//! `favourites` are the commands starred in the command palette, shown first in the right-click
//! menu (`favourites`); without the key a first run's few are taken.
//!
//! `window_place` entries (`window`, `x`, `y`, `width`, `height`, in pixels, and `display_width` and
//! `display_height`, the display it was left on) say where the player left a movable window
//! (`window_places`); a window without one opens at the layout's first place.
//!
//! `last_stage_mod` is the mod the new-stage form last put a stage into (a mod id), which its list opens on.
//!
//! `windows_open` names the editor's windows that are open (`WINDOWS`) and `shelf_open` the shelf's
//! groups that are unfolded (`SHELF_GROUPS`), as the player left them: a file without them has the
//! windows and groups a first run has. `bands_open` does the same for the bands of looks of the
//! Item panel and the point box (`BANDS`). A name that is not one of those is refused.

use super::EditError;
use super::favourites::Favourites;
use super::inset::{Corner, Dock, FIRST_SHARE, LEAST_SHARE, MOST_SHARE};
use super::window_places::{LEAST_SIDE, MOST_FIGURE, NAMES, Place, WindowPlaces};
use serde::{Deserialize, Serialize};

/// The file's format.
pub const FORMAT: u32 = 1;
/// The scale's range and the step of the keys; the slider moves in `SNAP`s.
pub const LEAST_SCALE: f32 = 0.5;
pub const MOST_SCALE: f32 = 4.0;
pub const KEY_STEP: f32 = 0.1;
pub const SNAP: f32 = 0.05;
/// The window height at which the text has the size the windows were laid out for, and the least
/// the following size goes down to.
pub const REFERENCE_HEIGHT: f32 = 720.0;
pub const LEAST_FOLLOWED: f32 = 0.7;
/// The most bytes the file may take.
pub const MOST_BYTES: usize = 8192;

/// The share of the usual spacing the windows keep in compact mode.
pub const COMPACT_SPACING: f32 = 0.6;
pub const COMPACT_PADDING: f32 = 0.7;

/// The editor's windows by the name the file gives them, and whether each is open on a first run.
pub const WINDOWS: [(&str, bool); 15] = [
    ("item", true),
    // The textures open from their button or K: closed at first, they leave the view's lower part free.
    ("browser", false),
    ("shelf", true),
    ("help", false),
    ("outliner", false),
    ("sections", false),
    ("details", false),
    ("messages", false),
    ("paint", false),
    ("junctions", true),
    ("rallies", false),
    ("objects", true),
    ("pacenotes", false),
    // The next-step strip is shown and unfolded unless these are on.
    ("steps_hidden", false),
    ("steps_folded", false),
];
/// The shelf's folding groups by their title, and whether each is unfolded on a first run.
pub const SHELF_GROUPS: [(&str, bool); 9] = [
    ("Mod modes", true),
    ("Workspaces", true),
    ("Edit", true),
    ("View", true),
    ("Camera", true),
    ("Camera numbers", false),
    ("Reference pictures", false),
    ("Stage and mod", true),
    ("Interface", false),
];

/// The Item panel's and the point box's bands of looks by their context and title ("line Road",
/// "section Sidewalk", "box Picture turn", "section Road run"), and whether each is unfolded on a first run.
pub const BANDS: [(&str, bool); 10] = [
    ("line Road", true),
    ("line Verge", true),
    ("line Sidewalk", true),
    ("line Ground", true),
    ("section Road", true),
    ("section Verge", true),
    ("section Sidewalk", true),
    ("section Ground", true),
    ("box Picture turn", true),
    ("section Road run", true),
];

/// A set of the names of a table above that are on (a bit to a name, in the table's order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Named(u32);

impl Named {
    /// The set a first run has.
    pub fn first(table: &[(&str, bool)]) -> Self {
        Self(
            table
                .iter()
                .enumerate()
                .filter(|(_, (_, on))| *on)
                .fold(0, |bits, (n, _)| bits | 1 << n),
        )
    }

    /// Whether `name` is on. A name the table does not have is off.
    pub fn has(self, table: &[(&str, bool)], name: &str) -> bool {
        table
            .iter()
            .position(|(n, _)| *n == name)
            .is_some_and(|n| self.0 >> n & 1 == 1)
    }

    /// The set with `name` on or off. A name the table does not have changes nothing.
    pub fn with(self, table: &[(&str, bool)], name: &str, on: bool) -> Self {
        match table.iter().position(|(n, _)| *n == name) {
            Some(n) if on => Self(self.0 | 1 << n),
            Some(n) => Self(self.0 & !(1 << n)),
            None => self,
        }
    }

    fn names(self, table: &[(&str, bool)]) -> Vec<String> {
        table
            .iter()
            .filter(|(n, _)| self.has(table, n))
            .map(|(n, _)| (*n).to_owned())
            .collect()
    }

    fn read(
        table: &[(&str, bool)],
        names: Option<Vec<String>>,
        key: &str,
    ) -> Result<Self, EditError> {
        let Some(names) = names else {
            return Ok(Self::first(table));
        };
        let mut set = Self(0);
        for name in names {
            if !table.iter().any(|(n, _)| *n == name) {
                return Err(EditError::new(format!(
                    "the interface settings file's {key} has \"{name}\", which is not one of {}",
                    table.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
                )));
            }
            set = set.with(table, &name, true);
        }
        Ok(set)
    }
}

/// The interface settings.
#[derive(Clone, Debug, PartialEq)]
pub struct UiSettings {
    /// The multiplier on the text's size.
    pub scale: f32,
    /// The size the multiplier is taken of is the window's height over `REFERENCE_HEIGHT`.
    pub follow_height: bool,
    /// Tighter spacing, and the grey help notes shown as a mark that explains itself when hovered.
    pub compact: bool,
    /// The first-run tour was seen (or asked not to be shown again).
    pub tour_seen: bool,
    /// The second view is shown, and its corner and size.
    pub inset: bool,
    pub dock: Dock,
    /// The box at the chosen road point is open (else it is a small tab).
    pub point_box_open: bool,
    /// The knife keeps the exact look of the faces it cuts (each cut as its two triangles).
    pub knife_exact_look: bool,
    /// Which of the editor's windows are open and which of the shelf's groups unfolded.
    pub windows: Named,
    pub shelf: Named,
    /// Which of the bands of looks (`BANDS`) are unfolded.
    pub bands: Named,
    /// The mod the new-stage form last put a stage into (a valid mod id), to open on it again.
    pub last_stage_mod: Option<String>,
    /// Where the player left the movable windows.
    pub places: WindowPlaces,
    /// The commands starred in the palette.
    pub favourites: Favourites,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            scale: 1.0,
            follow_height: true,
            compact: false,
            tour_seen: false,
            inset: false,
            dock: Dock::default(),
            point_box_open: false,
            knife_exact_look: false,
            windows: Named::first(&WINDOWS),
            shelf: Named::first(&SHELF_GROUPS),
            bands: Named::first(&BANDS),
            last_stage_mod: None,
            places: WindowPlaces::default(),
            favourites: Favourites::default(),
        }
    }
}

/// One remembered window place as the file writes it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceText {
    window: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    display_width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    display_height: Option<f32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default = "one")]
    scale: f32,
    #[serde(default = "yes")]
    follow_height: bool,
    #[serde(default)]
    compact: bool,
    #[serde(default)]
    tour_seen: bool,
    #[serde(default)]
    inset: bool,
    #[serde(default = "first_corner")]
    inset_corner: String,
    #[serde(default = "first_share")]
    inset_share: f32,
    #[serde(default)]
    point_box_open: bool,
    #[serde(default)]
    knife_exact_look: bool,
    #[serde(default)]
    windows_open: Option<Vec<String>>,
    #[serde(default)]
    shelf_open: Option<Vec<String>>,
    #[serde(default)]
    bands_open: Option<Vec<String>>,
    #[serde(default)]
    last_stage_mod: Option<String>,
    #[serde(default)]
    favourites: Option<Vec<String>>,
    #[serde(default)]
    window_place: Vec<PlaceText>,
}

fn first_corner() -> String {
    Corner::default().name().to_owned()
}

fn first_share() -> f32 {
    FIRST_SHARE
}

fn one() -> f32 {
    1.0
}

fn yes() -> bool {
    true
}

impl UiSettings {
    /// The font scale for a window of height `height` pixels.
    pub fn font_scale(&self, height: f32) -> f32 {
        let base = if self.follow_height {
            (height / REFERENCE_HEIGHT).max(LEAST_FOLLOWED)
        } else {
            1.0
        };
        base * self.scale
    }

    /// The scale made one that is allowed: inside the range, at a multiple of `SNAP`.
    pub fn snapped(scale: f32) -> f32 {
        if !scale.is_finite() {
            return 1.0;
        }
        // Counted in whole snaps, so the result is the nearest float to the figure it names.
        let snaps = (scale / SNAP).round();
        (snaps / (1.0 / SNAP)).clamp(LEAST_SCALE, MOST_SCALE)
    }

    /// The settings with the scale moved by `steps` key steps (each `KEY_STEP`).
    pub fn stepped(self, steps: i32) -> Self {
        Self {
            scale: Self::snapped(self.scale + KEY_STEP * steps as f32),
            ..self
        }
    }

    /// The settings a file's text holds, or why it is not read.
    pub fn parse(text: &str) -> Result<Self, EditError> {
        if text.len() > MOST_BYTES {
            return Err(EditError::new("the interface settings file is too large"));
        }
        let file: FileText = toml::from_str(text).map_err(|e| {
            EditError::new(format!(
                "the interface settings file: {}",
                crate::mods::toml_error::located(&e, text)
            ))
        })?;
        if file.format != FORMAT {
            return Err(EditError::new(format!(
                "the interface settings file is of format {}, this program reads format {FORMAT}",
                file.format
            )));
        }
        if !(LEAST_SCALE..=MOST_SCALE).contains(&file.scale) {
            return Err(EditError::new(format!(
                "the interface settings file's scale {} is outside {LEAST_SCALE} to {MOST_SCALE}",
                file.scale
            )));
        }
        if !(LEAST_SHARE..=MOST_SHARE).contains(&file.inset_share) {
            return Err(EditError::new(format!(
                "the interface settings file's inset_share {} is outside {LEAST_SHARE} to {MOST_SHARE}",
                file.inset_share
            )));
        }
        let corner = Corner::from_name(&file.inset_corner).ok_or_else(|| {
            EditError::new(format!(
                "the interface settings file's inset_corner \"{}\" is not top-left, top-right, bottom-left or bottom-right",
                file.inset_corner
            ))
        })?;
        if let Some(id) = &file.last_stage_mod {
            crate::mods::id::ModId::new(id).map_err(|e| {
                EditError::new(format!(
                    "the interface settings file's last_stage_mod \"{id}\": {e}"
                ))
            })?;
        }
        let mut places = WindowPlaces::default();
        for entry in &file.window_place {
            if !NAMES.contains(&entry.window.as_str()) {
                return Err(EditError::new(format!(
                    "the interface settings file's window_place has \"{}\", which is not one of {}",
                    entry.window,
                    NAMES.join(", ")
                )));
            }
            if places.get(&entry.window).is_some() {
                return Err(EditError::new(format!(
                    "the interface settings file has two window_place entries for \"{}\"",
                    entry.window
                )));
            }
            let seen = match (entry.display_width, entry.display_height) {
                (Some(w), Some(h)) => Some([w, h]),
                (None, None) => None,
                _ => {
                    return Err(EditError::new(format!(
                        "the interface settings file's window_place \"{}\" has one of display_width and display_height without the other",
                        entry.window
                    )));
                }
            };
            let place = Place {
                at: [entry.x, entry.y],
                size: [entry.width, entry.height],
                seen,
            };
            if !place.valid() {
                return Err(EditError::new(format!(
                    "the interface settings file's window_place \"{}\" has a figure that is not a number, is beyond {MOST_FIGURE} or makes a side shorter than {LEAST_SIDE}",
                    entry.window
                )));
            }
            places = places.with(&entry.window, place);
        }
        Ok(Self {
            scale: file.scale,
            follow_height: file.follow_height,
            compact: file.compact,
            tour_seen: file.tour_seen,
            inset: file.inset,
            dock: Dock {
                corner,
                share: file.inset_share,
            },
            point_box_open: file.point_box_open,
            knife_exact_look: file.knife_exact_look,
            windows: Named::read(&WINDOWS, file.windows_open, "windows_open")?,
            shelf: Named::read(&SHELF_GROUPS, file.shelf_open, "shelf_open")?,
            bands: Named::read(&BANDS, file.bands_open, "bands_open")?,
            last_stage_mod: file.last_stage_mod,
            places,
            favourites: Favourites::read(file.favourites)?,
        })
    }

    /// The file's text.
    pub fn to_text(&self) -> Result<String, EditError> {
        let file = FileText {
            format: FORMAT,
            scale: self.scale,
            follow_height: self.follow_height,
            compact: self.compact,
            tour_seen: self.tour_seen,
            inset: self.inset,
            inset_corner: self.dock.corner.name().to_owned(),
            inset_share: self.dock.share,
            point_box_open: self.point_box_open,
            knife_exact_look: self.knife_exact_look,
            windows_open: Some(self.windows.names(&WINDOWS)),
            shelf_open: Some(self.shelf.names(&SHELF_GROUPS)),
            bands_open: Some(self.bands.names(&BANDS)),
            last_stage_mod: self.last_stage_mod.clone(),
            window_place: self
                .places
                .all()
                .map(|(window, p)| PlaceText {
                    window: window.to_owned(),
                    x: p.at[0],
                    y: p.at[1],
                    width: p.size[0],
                    height: p.size[1],
                    display_width: p.seen.map(|d| d[0]),
                    display_height: p.seen.map(|d| d[1]),
                })
                .collect(),
            favourites: Some(self.favourites.names()),
        };
        let body = toml::to_string(&file).map_err(|e| {
            EditError::new(format!("the interface settings cannot be written: {e}"))
        })?;
        Ok(format!(
            "# How large the stage editor's windows and text are (scale 0.5 to 4).\n{body}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_bands_are_kept_and_a_file_without_them_has_every_band_open() {
        let first = UiSettings::default();
        assert!(first.bands.has(&BANDS, "section Sidewalk"));
        let folded = UiSettings {
            bands: first.bands.with(&BANDS, "line Verge", false),
            ..first
        };
        let back = UiSettings::parse(&folded.to_text().unwrap()).unwrap();
        assert!(!back.bands.has(&BANDS, "line Verge"));
        assert!(back.bands.has(&BANDS, "line Road"));
        let old = UiSettings::parse("format = 1\n").unwrap();
        assert_eq!(old.bands, Named::first(&BANDS));
        assert!(UiSettings::parse("format = 1\nbands_open = [\"nope\"]\n").is_err());
    }

    #[test]
    fn the_knife_s_exact_look_is_off_by_default() {
        assert!(!UiSettings::parse("format = 1\n").unwrap().knife_exact_look);
    }

    #[test]
    fn the_font_scale_follows_the_height_or_stands() {
        let following = UiSettings::default();
        assert_eq!(following.font_scale(1440.0), 2.0);
        assert_eq!(following.font_scale(720.0), 1.0);
        // A short window does not shrink the text below the least.
        assert_eq!(following.font_scale(300.0), LEAST_FOLLOWED);
        let fixed = UiSettings {
            follow_height: false,
            scale: 1.5,
            ..following.clone()
        };
        assert_eq!(fixed.font_scale(1440.0), 1.5);
        assert_eq!(fixed.font_scale(100.0), 1.5);
        let both = UiSettings {
            scale: 1.5,
            ..following.clone()
        };
        assert_eq!(both.font_scale(1440.0), 3.0);
    }

    #[test]
    fn steps_and_snaps_stay_in_the_range() {
        let s = UiSettings::default();
        assert_eq!(s.clone().stepped(3).scale, 1.3);
        assert_eq!(s.clone().stepped(-5).scale, 0.5);
        assert_eq!(s.clone().stepped(-50).scale, LEAST_SCALE);
        assert_eq!(s.clone().stepped(500).scale, MOST_SCALE);
        assert_eq!(UiSettings::snapped(1.037), 1.05);
        assert_eq!(UiSettings::snapped(f32::NAN), 1.0);
        assert_eq!(UiSettings::snapped(99.0), MOST_SCALE);
    }

    #[test]
    fn the_windows_and_groups_left_open_are_read_back_and_a_file_without_them_has_the_first_ones() {
        let first = UiSettings::parse("format = 1").unwrap();
        assert!(!first.windows.has(&WINDOWS, "browser"));
        assert!(!first.windows.has(&WINDOWS, "outliner"));
        assert!(first.shelf.has(&SHELF_GROUPS, "Edit"));
        let left = UiSettings {
            windows: first
                .windows
                .with(&WINDOWS, "browser", true)
                .with(&WINDOWS, "rallies", true),
            shelf: first.shelf.with(&SHELF_GROUPS, "Edit", false),
            ..first
        };
        let back = UiSettings::parse(&left.to_text().unwrap()).unwrap();
        assert!(back.windows.has(&WINDOWS, "browser"));
        assert!(back.windows.has(&WINDOWS, "rallies"));
        assert!(!back.shelf.has(&SHELF_GROUPS, "Edit"));
        assert_eq!(back, left);
        assert!(
            UiSettings::parse("format = 1\nwindows_open = [\"nothing\"]")
                .unwrap_err()
                .0
                .contains("nothing")
        );
    }

    #[test]
    fn the_file_round_trips_and_bad_ones_say_why() {
        let s = UiSettings {
            scale: 1.5,
            follow_height: false,
            compact: true,
            tour_seen: true,
            inset: true,
            dock: Dock {
                corner: Corner::BottomLeft,
                share: 0.45,
            },
            point_box_open: true,
            knife_exact_look: true,
            windows: Named::first(&WINDOWS)
                .with(&WINDOWS, "outliner", true)
                .with(&WINDOWS, "browser", false),
            shelf: Named::first(&SHELF_GROUPS).with(&SHELF_GROUPS, "Interface", true),
            bands: Named::first(&BANDS).with(&BANDS, "line Ground", false),
            last_stage_mod: Some("my-mod".to_owned()),
            places: WindowPlaces::default().with(
                "map",
                Place {
                    at: [10.0, 20.0],
                    size: [300.0, 200.0],
                    seen: Some([1920.0, 1080.0]),
                },
            ),
            favourites: super::super::favourites::Favourites::read(Some(vec![
                "Collapse".to_owned(),
                "mode:connected:joins/merge".to_owned(),
            ]))
            .unwrap(),
        };
        assert_eq!(UiSettings::parse(&s.to_text().unwrap()).unwrap(), s);
        // Only the format is required.
        assert_eq!(
            UiSettings::parse("format = 1").unwrap(),
            UiSettings::default()
        );
        for (text, word) in [
            ("scale = 1.0", "format"),
            ("format = 2", "format 2"),
            ("format = 1\nscale = 9.0", "outside"),
            ("format = 1\nlast_stage_mod = \"Bad Id\"", "last_stage_mod"),
            ("format = 1\nfavourites = [\"Nothing\"]", "favourites"),
            ("format = 1\nscale = 0.1", "outside"),
            ("format = 1\nscale = nan", "outside"),
            ("format = 1\nzoom = 3", "zoom"),
            ("format = 1\ncompact = \"yes\"", "boolean"),
            ("format = 1\ninset_share = 0.9", "inset_share"),
            ("format = 1\ninset_corner = \"middle\"", "inset_corner"),
            ("format = 1\ntour_seen = 1", "boolean"),
            (
                "format = 1\n[[window_place]]\nwindow = \"item\"\nx = 1.0\ny = 1.0\nwidth = 300.0\nheight = 300.0\ndisplay_width = 1920.0",
                "without the other",
            ),
        ] {
            let why = UiSettings::parse(text).unwrap_err().0;
            assert!(why.contains(word), "{text}: {why}");
        }
        assert!(UiSettings::parse(&"#".repeat(MOST_BYTES + 1)).is_err());
    }

    #[test]
    fn window_places_are_kept_through_the_file_and_checked() {
        let kept = Place {
            at: [120.0, 64.0],
            size: [400.0, 300.0],
            seen: None,
        };
        let settings = UiSettings {
            places: WindowPlaces::default().with("sections", kept),
            ..UiSettings::default()
        };
        let text = settings.to_text().unwrap();
        assert!(text.contains("window = \"sections\""));
        assert_eq!(UiSettings::parse(&text).unwrap(), settings);
        // A file without places has none.
        assert_eq!(
            UiSettings::parse("format = 1\n").unwrap().places,
            WindowPlaces::default()
        );
        let entry = |extra: &str| {
            format!(
                "format = 1\n[[window_place]]\nwindow = \"details\"\nx = 1\ny = 2\nwidth = 100\nheight = 90\n{extra}"
            )
        };
        assert!(UiSettings::parse(&entry("")).is_ok());
        for (text, word) in [
            (entry("").replace("details", "nope"), "nope"),
            (entry("").replace("width = 100", "width = 5"), "shorter"),
            (entry("").replace("x = 1", "x = 1e9"), "beyond"),
            (entry("").replace("x = 1", "x = nan"), "number"),
            (format!("{}{}", entry(""), &entry("")[11..]), "two"),
        ] {
            let why = UiSettings::parse(&text).unwrap_err().0;
            assert!(why.contains(word), "{text}: {why}");
        }
    }
}
