//! The reference pictures of the editors' orthographic views: a picture file per side (front, back,
//! right, left, top, bottom) laid on the plane of that view, to trace a road or a building from. A
//! picture is fixed in the course's own space: where it lies is a place on the view's plane (metres
//! along the picture's right and up in that view), how wide it is in metres, how much it is turned
//! and how opaque it is, so it moves and zooms with the view. The list is kept as a TOML file beside
//! the edits it belongs to:
//!
//! ```toml
//! format = 1
//!
//! [[reference]]
//! side = "top"            # front, back, right, left, top or bottom
//! path = "maps/hill.png"  # relative to the mod's folder when it is inside it
//! centre = [1500.0, 1400.0]  # metres: along the view's right and up
//! width = 800.0           # metres across the picture
//! rotation = 12.5         # degrees, counter-clockwise in the view
//! opacity = 0.6
//! visible = true
//! ```

use super::EditError;
use super::ortho::Side;
use serde::{Deserialize, Serialize};

/// The file's format number.
pub const FORMAT: u32 = 1;

/// The most bytes a file of references may have, and the longest a path may be.
pub const MOST_BYTES: usize = 1 << 16;
pub const MOST_PATH: usize = 1024;

/// The narrowest and the widest a picture may be laid, in metres.
pub const LEAST_WIDTH: f64 = 0.01;
pub const MOST_WIDTH: f64 = 1.0e6;

/// The farthest from the origin a picture may be laid, in metres (the course's own space is far
/// smaller).
pub const MOST_DISTANCE: f64 = 1.0e7;

/// What a picture is laid as when it is first named.
pub const FIRST_WIDTH: f64 = 200.0;
pub const FIRST_OPACITY: f64 = 0.5;

/// One side's picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    pub side: Side,
    /// The picture file as the player named it.
    pub path: String,
    /// The place of the picture's middle on the view's plane: metres along the view's right and up.
    pub centre: [f64; 2],
    /// How wide the picture is, in metres.
    pub width: f64,
    /// How much it is turned, in degrees, counter-clockwise as the view shows it.
    pub rotation: f64,
    pub opacity: f64,
    pub visible: bool,
}

impl Reference {
    /// A picture on `side` with nothing named yet, its middle at `centre`.
    pub fn new(side: Side, centre: [f64; 2]) -> Self {
        Self {
            side,
            path: String::new(),
            centre,
            width: FIRST_WIDTH,
            rotation: 0.0,
            opacity: FIRST_OPACITY,
            visible: true,
        }
    }

    /// The figures held to what the file allows (the panel's fields may hold anything typed).
    pub fn held(&mut self) {
        let finite = |v: f64, fallback: f64| if v.is_finite() { v } else { fallback };
        self.centre = self
            .centre
            .map(|c| finite(c, 0.0).clamp(-MOST_DISTANCE, MOST_DISTANCE));
        self.width = finite(self.width, FIRST_WIDTH).clamp(LEAST_WIDTH, MOST_WIDTH);
        self.rotation = finite(self.rotation, 0.0).rem_euclid(360.0);
        self.opacity = finite(self.opacity, FIRST_OPACITY).clamp(0.0, 1.0);
    }

    /// The four corners of the picture on the view's plane, from the top left, as the view shows
    /// the picture upright (`aspect`: its height over its width).
    pub fn plane_corners(&self, aspect: f64) -> [[f64; 2]; 4] {
        let (half_w, half_h) = (self.width / 2.0, self.width * aspect / 2.0);
        let (sin, cos) = crate::math::portable::sin_cos(self.rotation.to_radians());
        [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].map(|(sx, sy)| {
            let (u, v) = (sx * half_w, sy * half_h);
            [
                self.centre[0] + u * cos - v * sin,
                self.centre[1] + u * sin + v * cos,
            ]
        })
    }

    /// The picture's corners on the screen of an orthographic view of the same side that looks at
    /// `target` (metres) with `scale` pixels a metre, the screen's middle at `middle`: from the top
    /// left, in the screen's pixels (y down).
    pub fn screen_corners(
        &self,
        target: [f64; 3],
        scale: f64,
        middle: [f64; 2],
        aspect: f64,
    ) -> [[f64; 2]; 4] {
        let (right, up) = self.side.plane();
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (tu, tv) = (dot(target, right), dot(target, up));
        self.plane_corners(aspect)
            .map(|[u, v]| [middle[0] + (u - tu) * scale, middle[1] - (v - tv) * scale])
    }
}

/// The pictures of a course's views: at most one a side.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct References {
    pub items: Vec<Reference>,
}

impl References {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, side: Side) -> Option<&Reference> {
        self.items.iter().find(|r| r.side == side)
    }

    pub fn get_mut(&mut self, side: Side) -> Option<&mut Reference> {
        self.items.iter_mut().find(|r| r.side == side)
    }

    /// The side's picture, made (with its middle at `centre`) when it has none yet.
    pub fn entry(&mut self, side: Side, centre: [f64; 2]) -> &mut Reference {
        if self.get(side).is_none() {
            self.items.push(Reference::new(side, centre));
        }
        self.items
            .iter_mut()
            .find(|r| r.side == side)
            .expect("the side's picture was just made")
    }

    /// The side's picture taken away.
    pub fn remove(&mut self, side: Side) {
        self.items.retain(|r| r.side != side);
    }

    /// The list read from a file's text.
    pub fn parse(text: &str) -> Result<Self, EditError> {
        if text.len() > MOST_BYTES {
            return Err(EditError::new("the reference pictures' file is too long"));
        }
        let file: FileText = toml::from_str(text)
            .map_err(|e| EditError::new(format!("the reference pictures: {e}")))?;
        if file.format != FORMAT {
            return Err(EditError::new(format!(
                "the reference pictures' file has format {}, not {FORMAT}",
                file.format
            )));
        }
        let mut items: Vec<Reference> = Vec::new();
        for raw in file.reference {
            let side = Side::from_key(&raw.side).ok_or_else(|| {
                EditError::new(format!(
                    "the reference pictures: no side called {}",
                    raw.side
                ))
            })?;
            if items.iter().any(|r| r.side == side) {
                return Err(EditError::new(format!(
                    "the reference pictures: {} is given twice",
                    raw.side
                )));
            }
            if raw.path.len() > MOST_PATH {
                return Err(EditError::new("the reference pictures: a path is too long"));
            }
            let numbers = [
                raw.centre[0],
                raw.centre[1],
                raw.width,
                raw.rotation,
                raw.opacity,
            ];
            if numbers.iter().any(|n| !n.is_finite()) {
                return Err(EditError::new(
                    "the reference pictures: a number is not finite",
                ));
            }
            let mut item = Reference {
                side,
                path: raw.path,
                centre: raw.centre,
                width: raw.width,
                rotation: raw.rotation,
                opacity: raw.opacity,
                visible: raw.visible,
            };
            item.held();
            items.push(item);
        }
        Ok(Self { items })
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let file = FileText {
            format: FORMAT,
            reference: self
                .items
                .iter()
                .map(|r| RawReference {
                    side: r.side.key().to_owned(),
                    path: r.path.clone(),
                    centre: r.centre,
                    width: r.width,
                    rotation: r.rotation,
                    opacity: r.opacity,
                    visible: r.visible,
                })
                .collect(),
        };
        toml::to_string(&file).unwrap_or_default()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default)]
    reference: Vec<RawReference>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReference {
    side: String,
    path: String,
    centre: [f64; 2],
    width: f64,
    #[serde(default)]
    rotation: f64,
    #[serde(default = "full")]
    opacity: f64,
    #[serde(default = "yes")]
    visible: bool,
}

fn full() -> f64 {
    1.0
}

fn yes() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
    }

    #[test]
    fn a_list_reads_back_what_was_written() {
        let mut list = References::default();
        let top = list.entry(Side::Top, [1500.0, 1400.0]);
        top.path = "maps/hill.png".to_owned();
        top.width = 800.0;
        top.rotation = 12.5;
        top.opacity = 0.6;
        let front = list.entry(Side::Front, [0.0, 50.0]);
        front.visible = false;
        let text = list.to_text();
        assert_eq!(References::parse(&text), Ok(list));
    }

    #[test]
    fn a_file_with_a_fault_is_refused_with_the_reason() {
        let one = |body: &str| format!("format = 1\n[[reference]]\n{body}");
        let ok = one("side = \"top\"\npath = \"a.png\"\ncentre = [0.0, 0.0]\nwidth = 10.0\n");
        assert!(References::parse(&ok).is_ok());
        for bad in [
            "format = 2\n".to_owned(),
            one("side = \"up\"\npath = \"a\"\ncentre = [0, 0]\nwidth = 1.0\n"),
            one("side = \"top\"\npath = \"a\"\ncentre = [0, 0]\nwidth = nan\n"),
            format!("{ok}{ok}"),
            one("side = \"top\"\npath = \"a\"\ncentre = [0, 0]\nwidth = 1.0\nbogus = 1\n"),
            "not toml [".to_owned(),
        ] {
            assert!(References::parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_figures_are_held_to_what_a_file_allows() {
        let mut r = Reference::new(Side::Top, [f64::NAN, 5.0e9]);
        r.width = 0.0;
        r.opacity = 3.0;
        r.rotation = -90.0;
        r.held();
        assert_eq!(r.centre, [0.0, MOST_DISTANCE]);
        assert_eq!(r.width, LEAST_WIDTH);
        assert_eq!(r.opacity, 1.0);
        assert_eq!(r.rotation, 270.0);
    }

    #[test]
    fn a_picture_lies_upright_and_turns_counter_clockwise() {
        let mut r = Reference::new(Side::Top, [10.0, 20.0]);
        r.width = 8.0;
        let c = r.plane_corners(0.5);
        assert!(near(c[0], [6.0, 22.0]) && near(c[2], [14.0, 18.0]));
        r.rotation = 90.0;
        // The top left corner went to the bottom left.
        assert!(near(r.plane_corners(0.5)[0], [8.0, 16.0]));
    }

    #[test]
    fn a_picture_is_on_the_screen_where_its_plane_is() {
        // The top view: x right, z up the picture.
        let mut r = Reference::new(Side::Top, [100.0, 200.0]);
        r.width = 20.0;
        let corners = r.screen_corners([100.0, 5.0, 200.0], 2.0, [400.0, 300.0], 1.0);
        // 20 metres at 2 pixels a metre: 40 pixels, centred on the middle.
        assert!(near(corners[0], [380.0, 280.0]), "{corners:?}");
        assert!(near(corners[2], [420.0, 320.0]));
        // The view moves right by 10 metres: the picture goes 20 pixels left.
        let moved = r.screen_corners([110.0, 5.0, 200.0], 2.0, [400.0, 300.0], 1.0);
        assert!(near(moved[0], [360.0, 280.0]));
        // The front view has the plane's up as y.
        let mut f = Reference::new(Side::Front, [0.0, 30.0]);
        f.width = 10.0;
        let c = f.screen_corners([0.0, 30.0, 500.0], 1.0, [100.0, 100.0], 1.0);
        assert!(near(c[0], [95.0, 95.0]));
    }

    #[test]
    fn a_side_has_one_picture_and_can_lose_it() {
        let mut list = References::default();
        list.entry(Side::Left, [0.0; 2]).path = "a.png".to_owned();
        list.entry(Side::Left, [9.0; 2]);
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.get(Side::Left).unwrap().centre, [0.0; 2]);
        list.remove(Side::Left);
        assert!(list.is_empty());
    }
}
