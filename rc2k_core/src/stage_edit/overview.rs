//! The overview of a whole stage: an orthographic view from above (or high and slanted) that fits
//! the stage's bounding box on the screen, with panning and zooming. The editor draws every face of
//! the stage through it, whatever the game's draw distance would show.

use super::image::{Point, UNIT};
use crate::math::portable;

/// The pixels a stage's longest side is shrunk to leave round it, as a share of the view.
const MARGIN: f64 = 0.06;

/// The least a view may be zoomed in to, in pixels for a unit, and the most.
const LEAST_ZOOM: f64 = 0.01;
const MOST_ZOOM: f64 = 400.0;

/// The tilt of a view straight down, and the least tilt (a slant that still shows the ground).
pub const STRAIGHT_DOWN: f64 = std::f64::consts::FRAC_PI_2;
pub const LEAST_TILT: f64 = 0.35;

/// How far above the ground, in units, a jump from the overview puts the camera.
pub const JUMP_HEIGHT: f64 = 8.0;

/// How far above the highest face at a place a ray from above starts, in units.
pub const JUMP_RAY_START: f64 = 200.0;

/// How far, in units, a jump looks for the stage's ground when no face lies under the click.
pub const JUMP_REACH: f64 = 60.0;

/// The height (units) of the point nearest to the ground place `at` (x, z), if one is within `reach`.
pub fn height_near(
    points: impl IntoIterator<Item = Point>,
    at: [f64; 2],
    reach: f64,
) -> Option<f64> {
    let unit = f64::from(UNIT);
    points
        .into_iter()
        .map(|p| {
            let (dx, dz) = (
                f64::from(p[0]) / unit - at[0],
                f64::from(p[2]) / unit - at[1],
            );
            (dx * dx + dz * dz, f64::from(p[1]) / unit)
        })
        .filter(|(square, _)| *square <= reach * reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, height)| height)
}

/// The box round a stage, in units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub least: [f64; 3],
    pub most: [f64; 3],
}

impl Bounds {
    /// The box round the points, or `None` without any.
    pub fn of(points: impl IntoIterator<Item = Point>) -> Option<Self> {
        let mut found: Option<Self> = None;
        for p in points {
            let u = p.map(|v| f64::from(v) / f64::from(UNIT));
            match &mut found {
                None => found = Some(Self { least: u, most: u }),
                Some(b) => {
                    for k in 0..3 {
                        b.least[k] = b.least[k].min(u[k]);
                        b.most[k] = b.most[k].max(u[k]);
                    }
                }
            }
        }
        found
    }

    fn middle(&self) -> [f64; 3] {
        std::array::from_fn(|k| (self.least[k] + self.most[k]) / 2.0)
    }
}

/// Where a point is on the screen, and how near the eye (larger is nearer: what hides what).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub at: [f64; 2],
    pub depth: f64,
}

/// A view of the whole stage. The ground's x runs right and z up the screen at a yaw of 0; the yaw
/// turns the stage about the vertical, the tilt is the angle the eye looks down at the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overview {
    /// The ground place at the middle of the screen, in units (x, z).
    pub centre: [f64; 2],
    /// Pixels for a unit.
    pub zoom: f64,
    pub yaw: f64,
    pub tilt: f64,
    /// The height at the middle of the screen, in units.
    pub height: f64,
}

impl Overview {
    /// The view that fits `bounds` in a screen of `size` pixels, from straight above.
    pub fn fitting(bounds: &Bounds, size: [f64; 2]) -> Self {
        let middle = bounds.middle();
        let mut view = Self {
            centre: [middle[0], middle[2]],
            zoom: 1.0,
            yaw: 0.0,
            tilt: STRAIGHT_DOWN,
            height: middle[1],
        };
        view.fit(bounds, size);
        view
    }

    /// The zoom and the middle that fit `bounds` again, the yaw and the tilt kept.
    pub fn fit(&mut self, bounds: &Bounds, size: [f64; 2]) {
        let middle = bounds.middle();
        self.centre = [middle[0], middle[2]];
        self.height = middle[1];
        // The box's eight corners, seen at a zoom of 1 from the middle, give the share of the
        // screen it needs.
        let mut reach = [0.0f64; 2];
        for corner in 0..8 {
            let p: [f64; 3] = std::array::from_fn(|k| {
                if corner >> k & 1 == 0 {
                    bounds.least[k]
                } else {
                    bounds.most[k]
                }
            });
            let at = self.place_units(p).at;
            reach[0] = reach[0].max(at[0].abs());
            reach[1] = reach[1].max(at[1].abs());
        }
        let room = 1.0 - 2.0 * MARGIN;
        let wanted = [
            size[0] * 0.5 * room / reach[0].max(1e-9),
            size[1] * 0.5 * room / reach[1].max(1e-9),
        ];
        self.zoom = wanted[0].min(wanted[1]).clamp(LEAST_ZOOM, MOST_ZOOM);
    }

    /// A point of the course (whole 16.16 numbers) in the view, from the middle of the screen
    /// (pixels, y down).
    pub fn place(&self, p: Point) -> Placed {
        self.place_units(p.map(|v| f64::from(v) / f64::from(UNIT)))
    }

    fn place_units(&self, p: [f64; 3]) -> Placed {
        self.projector().place_units(p)
    }

    /// The view's turn and tilt worked out once, for placing the many points of a frame.
    pub fn projector(&self) -> Projector {
        let (sin_yaw, cos_yaw) = portable::sin_cos(self.yaw);
        let (sin_tilt, cos_tilt) = portable::sin_cos(self.tilt);
        Projector {
            view: *self,
            sin_yaw,
            cos_yaw,
            sin_tilt,
            cos_tilt,
        }
    }

    /// The ground place (x, z) at a place of the screen (pixels from its middle), on the plane at
    /// the height of the middle.
    pub fn ground_at(&self, at: [f64; 2]) -> [f64; 2] {
        let (sy, cy) = portable::sin_cos(self.yaw);
        let st = portable::sin_cos(self.tilt).0.max(1e-6);
        let across = at[0] / self.zoom;
        let along = -at[1] / self.zoom / st;
        [
            self.centre[0] + across * cy + along * sy,
            self.centre[1] - across * sy + along * cy,
        ]
    }

    /// Where the fly camera goes for a click at `at` (pixels from the middle of the screen): over
    /// the ground place there (x, z), `JUMP_HEIGHT` above the ground's height `ground`.
    pub fn jump_place(&self, at: [f64; 2], ground: f64) -> [f64; 3] {
        let [x, z] = self.ground_at(at);
        [x, ground + JUMP_HEIGHT, z]
    }

    /// The view moved so that what is on the screen follows the mouse by `pixels`.
    pub fn pan(&mut self, pixels: [f64; 2]) {
        let before = self.ground_at([0.0, 0.0]);
        let after = self.ground_at([-pixels[0], -pixels[1]]);
        for k in 0..2 {
            self.centre[k] += after[k] - before[k];
        }
    }

    /// The view zoomed by `factor` about a place of the screen (pixels from its middle): the ground
    /// under it stays under it.
    pub fn zoom_about(&mut self, factor: f64, at: [f64; 2]) {
        let under = self.ground_at(at);
        self.zoom = (self.zoom * factor).clamp(LEAST_ZOOM, MOST_ZOOM);
        let now = self.ground_at(at);
        for k in 0..2 {
            self.centre[k] += under[k] - now[k];
        }
    }

    /// The tilt changed by `by` radians, held between the least and straight down.
    pub fn tilt_by(&mut self, by: f64) {
        self.tilt = (self.tilt + by).clamp(LEAST_TILT, STRAIGHT_DOWN);
    }
}

/// Which of `ranks` (each face's, in the order they come) stay when only `most` may: the faces of
/// the lowest ranks, the first of the rank that is only part kept.
pub fn keep_lowest_ranks(ranks: &[u8], most: usize) -> Vec<bool> {
    let mut counts = [0usize; 256];
    for &rank in ranks {
        counts[usize::from(rank)] += 1;
    }
    let (mut room, mut cut) = (most, 0usize);
    while cut < counts.len() && counts[cut] <= room {
        room -= counts[cut];
        cut += 1;
    }
    ranks
        .iter()
        .map(|&rank| {
            let rank = usize::from(rank);
            if rank < cut {
                true
            } else if rank == cut && room > 0 {
                room -= 1;
                true
            } else {
                false
            }
        })
        .collect()
}

/// A view with its sines and cosines worked out: placing a point is a few multiplications.
#[derive(Clone, Copy, Debug)]
pub struct Projector {
    view: Overview,
    sin_yaw: f64,
    cos_yaw: f64,
    sin_tilt: f64,
    cos_tilt: f64,
}

impl Projector {
    /// A point of the course (whole 16.16 numbers) in the view, from the middle of the screen
    /// (pixels, y down).
    pub fn place(&self, p: Point) -> Placed {
        self.place_units(p.map(|v| f64::from(v) / f64::from(UNIT)))
    }

    fn place_units(&self, p: [f64; 3]) -> Placed {
        let view = &self.view;
        let (dx, dz) = (p[0] - view.centre[0], p[2] - view.centre[1]);
        let (across, along) = (
            dx * self.cos_yaw - dz * self.sin_yaw,
            dx * self.sin_yaw + dz * self.cos_yaw,
        );
        let up = p[1] - view.height;
        Placed {
            at: [
                across * view.zoom,
                -(along * self.sin_tilt + up * self.cos_tilt) * view.zoom,
            ],
            depth: up * self.sin_tilt - along * self.cos_tilt,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f64, y: f64, z: f64) -> Point {
        [x, y, z].map(|v| (v * f64::from(UNIT)) as i32)
    }

    fn bounds() -> Bounds {
        Bounds::of([point(-100.0, 0.0, -50.0), point(300.0, 20.0, 450.0)]).unwrap()
    }

    #[test]
    fn bounds_round_the_points() {
        let b = bounds();
        assert_eq!(b.least, [-100.0, 0.0, -50.0]);
        assert_eq!(b.most, [300.0, 20.0, 450.0]);
        assert_eq!(Bounds::of([]), None);
    }

    #[test]
    fn fitting_keeps_the_whole_box_on_the_screen() {
        let size = [800.0, 600.0];
        let v = Overview::fitting(&bounds(), size);
        for x in [-100.0, 300.0] {
            for z in [-50.0, 450.0] {
                let at = v.place(point(x, 0.0, z)).at;
                assert!(at[0].abs() < size[0] / 2.0, "{at:?}");
                assert!(at[1].abs() < size[1] / 2.0, "{at:?}");
            }
        }
        // The long side (z, 500 units) fills the height with its margin.
        let top = v.place(point(100.0, 0.0, 450.0)).at[1];
        assert!((top + 300.0 * (1.0 - 2.0 * MARGIN)).abs() < 1.0, "{top}");
    }

    #[test]
    fn north_is_up_and_east_right() {
        let v = Overview::fitting(&bounds(), [800.0, 600.0]);
        let middle = v.place(point(100.0, 10.0, 200.0)).at;
        assert!(middle[0].abs() < 1e-6 && middle[1].abs() < 1e-6);
        assert!(v.place(point(200.0, 10.0, 200.0)).at[0] > 0.0);
        assert!(v.place(point(100.0, 10.0, 300.0)).at[1] < 0.0);
    }

    #[test]
    fn higher_is_nearer_from_above_and_farther_ahead_is_farther_when_slanted() {
        let mut v = Overview::fitting(&bounds(), [800.0, 600.0]);
        assert!(v.place(point(0.0, 9.0, 0.0)).depth > v.place(point(0.0, 1.0, 0.0)).depth);
        v.tilt = 0.6;
        assert!(v.place(point(0.0, 0.0, 400.0)).depth < v.place(point(0.0, 0.0, 0.0)).depth);
    }

    #[test]
    fn panning_moves_what_is_shown_with_the_mouse() {
        let mut v = Overview::fitting(&bounds(), [800.0, 600.0]);
        v.yaw = 0.7;
        v.tilt = 1.0;
        let p = point(10.0, 5.0, 20.0);
        let before = v.place(p).at;
        v.pan([30.0, -12.0]);
        let after = v.place(p).at;
        // The view is orthographic: every point follows by exactly the mouse's pixels.
        assert!(
            (after[0] - before[0] - 30.0).abs() < 1e-6,
            "{before:?} {after:?}"
        );
        assert!(
            (after[1] - before[1] + 12.0).abs() < 1e-6,
            "{before:?} {after:?}"
        );
    }

    #[test]
    fn zooming_keeps_the_ground_under_the_mouse() {
        let mut v = Overview::fitting(&bounds(), [800.0, 600.0]);
        v.yaw = -0.4;
        v.tilt = 0.9;
        let at = [120.0, -80.0];
        let ground = v.ground_at(at);
        v.zoom_about(2.5, at);
        let now = v.ground_at(at);
        assert!((ground[0] - now[0]).abs() < 1e-9 && (ground[1] - now[1]).abs() < 1e-9);
        // The ground point maps back to the place on the screen.
        let back = v.place(point(ground[0], v.height, ground[1])).at;
        assert!((back[0] - at[0]).abs() < 1e-3 && (back[1] - at[1]).abs() < 1e-3);
    }

    #[test]
    fn a_click_puts_the_camera_over_the_ground_there() {
        let mut v = Overview::fitting(&bounds(), [800.0, 600.0]);
        // The middle of the screen is the middle of the box.
        let middle = v.jump_place([0.0, 0.0], 12.0);
        assert!((middle[0] - 100.0).abs() < 1e-9 && (middle[2] - 200.0).abs() < 1e-9);
        assert!((middle[1] - 12.0 - JUMP_HEIGHT).abs() < 1e-9);
        // A place the map shows is where the camera goes, turned or not.
        v.yaw = 0.8;
        let at = v.place(point(150.0, v.height, 310.0)).at;
        let there = v.jump_place(at, 0.0);
        assert!((there[0] - 150.0).abs() < 1e-6 && (there[2] - 310.0).abs() < 1e-6);
    }

    #[test]
    fn the_nearest_point_gives_the_height() {
        let points = [
            point(0.0, 5.0, 0.0),
            point(10.0, 7.0, 0.0),
            point(100.0, 1.0, 0.0),
        ];
        assert_eq!(height_near(points, [8.0, 1.0], 20.0), Some(7.0));
        assert_eq!(height_near(points, [50.0, 0.0], 20.0), None);
    }

    #[test]
    fn the_zoom_and_tilt_are_held() {
        let mut v = Overview::fitting(&bounds(), [800.0, 600.0]);
        v.zoom_about(1e9, [0.0, 0.0]);
        assert_eq!(v.zoom, MOST_ZOOM);
        v.zoom_about(1e-12, [0.0, 0.0]);
        assert_eq!(v.zoom, LEAST_ZOOM);
        v.tilt_by(-9.0);
        assert_eq!(v.tilt, LEAST_TILT);
        v.tilt_by(9.0);
        assert_eq!(v.tilt, STRAIGHT_DOWN);
    }

    #[test]
    fn the_projector_places_points_as_the_view_does() {
        let mut view = Overview::fitting(&bounds(), [800.0, 600.0]);
        view.yaw = 0.7;
        view.tilt = 0.9;
        let projector = view.projector();
        for p in [point(10.0, 3.0, 20.0), point(-90.0, 15.0, 400.0)] {
            assert_eq!(projector.place(p), view.place(p));
        }
    }

    #[test]
    fn too_many_faces_keep_the_lowest_ranks_and_the_first_of_the_cut_rank() {
        let ranks = [2, 0, 1, 1, 0, 2, 1];
        assert_eq!(keep_lowest_ranks(&ranks, 10), vec![true; 7]);
        assert_eq!(
            keep_lowest_ranks(&ranks, 4),
            [false, true, true, true, true, false, false]
        );
        assert_eq!(keep_lowest_ranks(&ranks, 0), vec![false; 7]);
    }
}
