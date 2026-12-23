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
//! behind = false          # drawn behind the stage's faces, not over the scene
//! perspective = false     # also laid in the world in perspective views
//! depth = 0.0             # metres along the view's axis: where the plane is in the world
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
    /// Drawn behind the stage's faces (seen where no face is), not over the scene.
    pub behind: bool,
    /// Also shown in perspective views, laid on its plane in the world.
    pub perspective: bool,
    /// Where the plane is along the view's axis, in metres (the picture's place in the world in a
    /// perspective view; an orthographic view of its own side does not depend on it).
    pub depth: f64,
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
            behind: false,
            perspective: false,
            depth: 0.0,
        }
    }

    /// The direction the plane's depth is measured along: the way the view looks, or its opposite.
    pub fn normal(&self) -> [f64; 3] {
        let (right, up) = self.side.plane();
        [
            right[1] * up[2] - right[2] * up[1],
            right[2] * up[0] - right[0] * up[2],
            right[0] * up[1] - right[1] * up[0],
        ]
    }

    /// The place in the world (metres) of a place on the picture's plane.
    pub fn world_point(&self, [u, v]: [f64; 2]) -> [f64; 3] {
        let (right, up) = self.side.plane();
        let normal = self.normal();
        std::array::from_fn(|k| right[k] * u + up[k] * v + normal[k] * self.depth)
    }

    /// The place on the plane where the line of sight from `origin` along `direction` (metres)
    /// meets it, ahead of `origin`; none for a line along the plane.
    pub fn plane_hit(&self, origin: [f64; 3], direction: [f64; 3]) -> Option<[f64; 2]> {
        let normal = self.normal();
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let along = dot(direction, normal);
        if along.abs() < 1e-12 {
            return None;
        }
        let t = (self.depth - dot(origin, normal)) / along;
        if t < 0.0 {
            return None;
        }
        let hit: [f64; 3] = std::array::from_fn(|k| origin[k] + direction[k] * t);
        let (right, up) = self.side.plane();
        Some([dot(hit, right), dot(hit, up)])
    }

    /// The place on the plane of a place on the picture (shares of its width and height from the
    /// top left): the turn put back. The opposite of `picture_place`.
    pub fn plane_place(&self, [s, t]: [f64; 2], aspect: f64) -> [f64; 2] {
        let (sin, cos) = crate::math::portable::sin_cos(self.rotation.to_radians());
        let (a, b) = ((s - 0.5) * self.width, (0.5 - t) * self.width * aspect);
        [
            self.centre[0] + a * cos - b * sin,
            self.centre[1] + a * sin + b * cos,
        ]
    }

    /// Where a place on the plane is on the picture, as shares of its width and height from the
    /// top left (inside the picture: 0 to 1), undoing the turn (`aspect`: its height over its
    /// width).
    pub fn picture_place(&self, [u, v]: [f64; 2], aspect: f64) -> [f64; 2] {
        let (sin, cos) = crate::math::portable::sin_cos(self.rotation.to_radians());
        let (du, dv) = (u - self.centre[0], v - self.centre[1]);
        let (a, b) = (du * cos + dv * sin, -du * sin + dv * cos);
        [a / self.width + 0.5, 0.5 - b / (self.width * aspect)]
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
        self.depth = finite(self.depth, 0.0).clamp(-MOST_DISTANCE, MOST_DISTANCE);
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

    /// The corners of the picture on its plane in the world, from the top left, each with its place
    /// on the picture (shares of its width and height from the top left), the world's places
    /// multiplied by `per_metre` (the course's whole numbers in a metre).
    pub fn world_corners(&self, aspect: f64, per_metre: f64) -> [([f64; 3], [f64; 2]); 4] {
        let places = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let corners = self.plane_corners(aspect);
        std::array::from_fn(|n| {
            (
                self.world_point(corners[n]).map(|v| v * per_metre),
                places[n],
            )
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
        let file: FileText = toml::from_str(text).map_err(|e| {
            EditError::new(format!(
                "the reference pictures: {}",
                crate::mods::toml_error::located(&e, text)
            ))
        })?;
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
            // A mod's file may not point the editor out of the mod's folder by `..`.
            if raw.path.split(['/', '\\']).any(|part| part == "..") {
                return Err(EditError::new(
                    "the reference pictures: a path may not hold `..`",
                ));
            }
            let numbers = [
                raw.centre[0],
                raw.centre[1],
                raw.width,
                raw.rotation,
                raw.opacity,
                raw.depth,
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
                behind: raw.behind,
                perspective: raw.perspective,
                depth: raw.depth,
            };
            item.held();
            items.push(item);
        }
        Ok(Self { items })
    }

    /// The file's text. Refused when it cannot be written (the file is then left as it is).
    pub fn to_text(&self) -> Result<String, EditError> {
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
                    behind: r.behind,
                    perspective: r.perspective,
                    depth: r.depth,
                })
                .collect(),
        };
        toml::to_string(&file)
            .map_err(|e| EditError::new(format!("the reference pictures cannot be written: {e}")))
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
    #[serde(default, skip_serializing_if = "is_false")]
    behind: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    perspective: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    depth: f64,
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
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
    fn the_corners_in_the_world_lie_on_the_plane_with_their_picture_places() {
        let mut top = Reference::new(Side::Top, [10.0, 20.0]);
        top.width = 8.0;
        top.depth = 30.0;
        let corners = top.world_corners(0.5, 100.0);
        // Every corner is as far along the plane's normal as the plane is.
        let normal = top.normal();
        for (c, _) in corners {
            let along: f64 = (0..3).map(|k| c[k] * normal[k]).sum();
            assert!((along - 3000.0).abs() < 1e-6, "{c:?}");
        }
        let places: Vec<[f64; 2]> = corners.iter().map(|c| c.1).collect();
        assert_eq!(places, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        // Opposite corners are a width and a height apart, scaled.
        let d = |a: [f64; 3], b: [f64; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        assert!((d(corners[0].0, corners[1].0) - 800.0).abs() < 1e-6);
        assert!((d(corners[1].0, corners[2].0) - 400.0).abs() < 1e-6);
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
        let text = list.to_text().unwrap();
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
            one("side = \"top\"\npath = \"../../secret.png\"\ncentre = [0, 0]\nwidth = 1.0\n"),
            one("side = \"top\"\npath = \"a\\\\..\\\\b.png\"\ncentre = [0, 0]\nwidth = 1.0\n"),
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
    fn the_new_settings_are_kept_and_old_files_read_as_before() {
        let old = "format = 1\n[[reference]]\nside = \"top\"\npath = \"a.png\"\ncentre = [0.0, 0.0]\nwidth = 10.0\n";
        let read = References::parse(old).unwrap();
        let top = read.get(Side::Top).unwrap();
        assert!(!top.behind && !top.perspective && top.depth == 0.0);
        assert!(!read.to_text().unwrap().contains("behind"));
        let mut list = References::default();
        let r = list.entry(Side::Right, [3.0, 4.0]);
        r.path = "a.png".to_owned();
        (r.behind, r.perspective, r.depth) = (true, true, -12.5);
        assert_eq!(References::parse(&list.to_text().unwrap()), Ok(list));
    }

    #[test]
    fn a_ray_meets_the_plane_where_the_picture_is_and_back_again() {
        let mut r = Reference::new(Side::Top, [10.0, 20.0]);
        r.width = 8.0;
        r.depth = 5.0;
        // The top view's right is x and its up is z; the depth is along the normal (-y).
        let corner = r.world_point(r.plane_corners(0.5)[0]);
        assert!((corner[1] + 5.0).abs() < 1e-9, "{corner:?}");
        let hit = r
            .plane_hit([corner[0], 100.0, corner[2]], [0.0, -1.0, 0.0])
            .or_else(|| r.plane_hit([corner[0], -100.0, corner[2]], [0.0, 1.0, 0.0]))
            .expect("one of the two lines looks at the plane");
        assert!(near(hit, r.plane_corners(0.5)[0]), "{hit:?}");
        let at = r.picture_place(hit, 0.5);
        assert!(near(at, [0.0, 0.0]), "{at:?}");
        assert!(near(r.picture_place([14.0, 18.0], 0.5), [1.0, 1.0]));
        assert!(near(r.plane_place([0.0, 0.0], 0.5), [6.0, 22.0]));
        // Turned: the same corner is found again.
        r.rotation = 30.0;
        assert!(near(
            r.picture_place(r.plane_corners(0.5)[2], 0.5),
            [1.0, 1.0]
        ));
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
