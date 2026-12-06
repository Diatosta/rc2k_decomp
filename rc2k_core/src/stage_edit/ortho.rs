//! The orthographic views of the stage editors, as Blender has them: the six views along the axes
//! (front, right, top and their opposites), the switch between perspective and orthographic, and
//! the figures of an orthographic view: what it looks at, how many pixels a metre is, where the
//! eye is put, and how a drag, the wheel and a zoom about the cursor move it.
//!
//! The course's axes are x right, y up and z ahead (a camera of yaw 0 and pitch 0 looks along +z);
//! the views are named as Blender names them with the course's z for Blender's depth axis: the
//! front view looks along +z (x to the right, the way a car drives into the picture), the right
//! view looks along -x from the right of the course (z to the right), the top view looks down (x to
//! the right, z up the picture). The back, left and bottom views are the opposites.

use crate::math::portable;
use std::f64::consts::FRAC_PI_2;

/// One of the six views along an axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Front,
    Back,
    Right,
    Left,
    Top,
    Bottom,
}

/// How near (radians) a camera's turns are to a side's for the view to be named by it.
const NAMED_WITHIN: f64 = 0.002;

/// The pitch of the top and bottom views: a little short of straight down so that the yaw still
/// says which way is up the picture.
pub const STRAIGHT_PITCH: f64 = FRAC_PI_2 - 0.000_5;

impl Side {
    pub const ALL: [Side; 6] = [
        Side::Front,
        Side::Back,
        Side::Right,
        Side::Left,
        Side::Top,
        Side::Bottom,
    ];

    /// The view looking the other way.
    pub fn opposite(self) -> Side {
        match self {
            Side::Front => Side::Back,
            Side::Back => Side::Front,
            Side::Right => Side::Left,
            Side::Left => Side::Right,
            Side::Top => Side::Bottom,
            Side::Bottom => Side::Top,
        }
    }

    /// The camera's yaw and pitch (radians) in this view.
    pub fn turns(self) -> (f64, f64) {
        match self {
            Side::Front => (0.0, 0.0),
            Side::Back => (std::f64::consts::PI, 0.0),
            Side::Right => (-FRAC_PI_2, 0.0),
            Side::Left => (FRAC_PI_2, 0.0),
            Side::Top => (0.0, -STRAIGHT_PITCH),
            Side::Bottom => (0.0, STRAIGHT_PITCH),
        }
    }

    /// The name shown to the player.
    pub fn name(self) -> &'static str {
        match self {
            Side::Front => "Front",
            Side::Back => "Back",
            Side::Right => "Right",
            Side::Left => "Left",
            Side::Top => "Top",
            Side::Bottom => "Bottom",
        }
    }

    /// The name a file keeps it by.
    pub fn key(self) -> &'static str {
        match self {
            Side::Front => "front",
            Side::Back => "back",
            Side::Right => "right",
            Side::Left => "left",
            Side::Top => "top",
            Side::Bottom => "bottom",
        }
    }

    pub fn from_key(key: &str) -> Option<Side> {
        Side::ALL.into_iter().find(|s| s.key() == key)
    }

    /// The side a camera of these turns looks along, if it is one (within a fraction of a degree).
    pub fn of_turns(yaw: f64, pitch: f64) -> Option<Side> {
        Side::ALL.into_iter().find(|side| {
            let (y, p) = side.turns();
            // The top and bottom views are named with the yaw that has z up the picture too.
            (pitch - p).abs() < NAMED_WITHIN && angle_between(yaw, y) < NAMED_WITHIN
        })
    }

    /// The way the picture's right and up point in this view (course axes), for placing a
    /// reference picture on the plane the view looks at.
    pub fn plane(self) -> ([f64; 3], [f64; 3]) {
        let (yaw, pitch) = self.turns();
        let (right, up, _) = basis(yaw, pitch);
        (round_axis(right), round_axis(up))
    }
}

/// The unit axis a vector is nearest to, with its small parts taken away (the views are along the
/// axes, the turns are not exact).
fn round_axis(v: [f64; 3]) -> [f64; 3] {
    v.map(|c| if c.abs() < 0.01 { 0.0 } else { c.signum() })
}

/// The smallest angle between two turns, in radians.
fn angle_between(a: f64, b: f64) -> f64 {
    let mut d = (a - b) % std::f64::consts::TAU;
    if d > std::f64::consts::PI {
        d -= std::f64::consts::TAU;
    } else if d < -std::f64::consts::PI {
        d += std::f64::consts::TAU;
    }
    d.abs()
}

/// What the camera's picture is: right, up and the way it looks (unit vectors of the course's axes).
pub fn basis(yaw: f64, pitch: f64) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let (sy, cy) = portable::sin_cos(yaw);
    let (sp, cp) = portable::sin_cos(pitch);
    (
        [cy, 0.0, -sy],
        [-sy * sp, cp, -cy * sp],
        [sy * cp, sp, cy * cp],
    )
}

/// The least and the most pixels a metre may be in an orthographic view (the game's screen pixels
/// at its own size).
pub const LEAST_SCALE: f64 = 0.02;
pub const MOST_SCALE: f64 = 400.0;

/// The pixels a metre is when a view is first made orthographic with no view to match.
pub const FIRST_SCALE: f64 = 2.0;

/// How much a notch of the wheel zooms an orthographic view (a factor each notch).
pub const NOTCH_ZOOM: f64 = 1.25;

/// An orthographic view: the place it looks at and its scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ortho {
    /// What is in the middle of the picture (metres).
    pub target: [f64; 3],
    /// Game-screen pixels for a metre.
    pub scale: f64,
}

impl Ortho {
    pub fn new(target: [f64; 3], scale: f64) -> Self {
        Self {
            target,
            scale: scale.clamp(LEAST_SCALE, MOST_SCALE),
        }
    }

    /// The eye's place: `back` metres behind the target along the way the camera looks.
    pub fn eye(&self, yaw: f64, pitch: f64, back: f64) -> [f64; 3] {
        let (_, _, ahead) = basis(yaw, pitch);
        std::array::from_fn(|k| self.target[k] - ahead[k] * back)
    }

    /// The view moved so that what was under the pixel offset `from` (game pixels, right and down,
    /// from the middle of the picture) is under `to`: a drag.
    pub fn dragged(&mut self, yaw: f64, pitch: f64, from: [f64; 2], to: [f64; 2]) {
        let (right, up, _) = basis(yaw, pitch);
        let (dx, dy) = (
            (to[0] - from[0]) / self.scale,
            (to[1] - from[1]) / self.scale,
        );
        for k in 0..3 {
            self.target[k] -= right[k] * dx - up[k] * dy;
        }
    }

    /// The view moved by `right` and `up` metres of the picture.
    pub fn moved(&mut self, yaw: f64, pitch: f64, right: f64, up: f64) {
        let (r, u, _) = basis(yaw, pitch);
        for k in 0..3 {
            self.target[k] += r[k] * right + u[k] * up;
        }
    }

    /// The scale changed by `notches` of the wheel, about the pixel offset `about` (game pixels,
    /// right and down from the middle): what is under it stays under it.
    pub fn zoomed(&mut self, yaw: f64, pitch: f64, notches: i32, about: [f64; 2]) {
        let before = self.scale;
        self.scale = (before * portable::exp2(f64::from(notches) * portable::log2(NOTCH_ZOOM)))
            .clamp(LEAST_SCALE, MOST_SCALE);
        let (right, up, _) = basis(yaw, pitch);
        // The metres of the picture under the cursor, before and after.
        let shift = |scale: f64| [about[0] / scale, -about[1] / scale];
        let (a, b) = (shift(before), shift(self.scale));
        for k in 0..3 {
            self.target[k] += right[k] * (a[0] - b[0]) + up[k] * (a[1] - b[1]);
        }
    }

    /// The number the scene's projection divides by (the course's 16.16 units) for a view whose
    /// scale (the game's, for the whole screen) is `view_scale`.
    pub fn divisor(&self, view_scale: f64, unit: f64) -> f64 {
        view_scale * unit / self.scale
    }
}

/// The name of a view for the player: "Top ortho", "User persp".
pub fn view_name(orthographic: bool, yaw: f64, pitch: f64) -> String {
    let side = Side::of_turns(yaw, pitch).map_or("User", Side::name);
    format!("{side} {}", if orthographic { "ortho" } else { "persp" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
    }

    #[test]
    fn the_front_view_looks_along_z_with_x_to_the_right() {
        let (right, up, ahead) = basis(0.0, 0.0);
        assert!(near(right, [1.0, 0.0, 0.0]));
        assert!(near(up, [0.0, 1.0, 0.0]));
        assert!(near(ahead, [0.0, 0.0, 1.0]));
    }

    #[test]
    fn the_right_view_looks_along_minus_x_with_z_to_the_right() {
        let (yaw, pitch) = Side::Right.turns();
        let (right, _, ahead) = basis(yaw, pitch);
        assert!(near(right, [0.0, 0.0, 1.0]));
        assert!(near(ahead, [-1.0, 0.0, 0.0]));
    }

    #[test]
    fn the_top_view_looks_down_with_z_up_the_picture() {
        let (yaw, pitch) = Side::Top.turns();
        let (right, up, ahead) = basis(yaw, pitch);
        assert!((right[0] - 1.0).abs() < 1e-6);
        assert!((up[2] - 1.0).abs() < 1e-3);
        assert!((ahead[1] + 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_bottom_view_has_x_right_and_z_down_the_picture() {
        let (yaw, pitch) = Side::Bottom.turns();
        let (right, up, ahead) = basis(yaw, pitch);
        assert!((right[0] - 1.0).abs() < 1e-6);
        assert!((up[2] + 1.0).abs() < 1e-3);
        assert!((ahead[1] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn every_side_is_named_by_its_turns_and_its_opposite_is_the_other_way() {
        for side in Side::ALL {
            let (yaw, pitch) = side.turns();
            assert_eq!(Side::of_turns(yaw, pitch), Some(side));
            assert_eq!(
                Side::of_turns(yaw + std::f64::consts::TAU, pitch),
                Some(side)
            );
            assert_eq!(side.opposite().opposite(), side);
            let (_, _, a) = basis(yaw, pitch);
            let (oy, op) = side.opposite().turns();
            let (_, _, b) = basis(oy, op);
            assert!(a.iter().zip(b).all(|(x, y)| (x + y).abs() < 1e-2));
            assert_eq!(Side::from_key(side.key()), Some(side));
        }
        assert_eq!(Side::of_turns(0.3, 0.0), None);
    }

    #[test]
    fn a_view_is_named_by_its_side_and_its_projection() {
        assert_eq!(view_name(true, 0.0, -STRAIGHT_PITCH), "Top ortho");
        assert_eq!(view_name(false, 0.7, 0.1), "User persp");
        assert_eq!(view_name(true, std::f64::consts::PI, 0.0), "Back ortho");
    }

    #[test]
    fn the_planes_of_the_views_are_along_the_axes() {
        assert_eq!(Side::Front.plane(), ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
        assert_eq!(Side::Right.plane(), ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]));
        assert_eq!(Side::Top.plane(), ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]));
        assert_eq!(Side::Bottom.plane(), ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0]));
    }

    #[test]
    fn the_eye_is_behind_the_target_along_the_view() {
        let view = Ortho::new([10.0, 20.0, 30.0], 2.0);
        let (yaw, pitch) = Side::Top.turns();
        let eye = view.eye(yaw, pitch, 100.0);
        assert!((eye[1] - 120.0).abs() < 1e-3);
        assert!((eye[0] - 10.0).abs() < 1e-6);
    }

    #[test]
    fn a_drag_takes_the_ground_with_the_cursor() {
        let mut view = Ortho::new([0.0, 0.0, 0.0], 2.0);
        // Front view: the cursor moves 20 pixels right and 10 down: the target goes left and up.
        view.dragged(0.0, 0.0, [0.0, 0.0], [20.0, 10.0]);
        assert!(near(view.target, [-10.0, 5.0, 0.0]));
    }

    #[test]
    fn a_zoom_keeps_what_is_under_the_cursor() {
        let mut view = Ortho::new([100.0, 5.0, 200.0], 2.0);
        let (yaw, pitch) = Side::Top.turns();
        let about = [80.0, -40.0];
        let under = |v: &Ortho| {
            let (right, up, _) = basis(yaw, pitch);
            std::array::from_fn::<f64, 3, _>(|k| {
                v.target[k] + right[k] * about[0] / v.scale - up[k] * about[1] / v.scale
            })
        };
        let before = under(&view);
        view.zoomed(yaw, pitch, 3, about);
        assert!(view.scale > 2.0);
        assert!(near(under(&view), before));
    }

    #[test]
    fn the_scale_is_kept_within_its_limits() {
        let mut view = Ortho::new([0.0; 3], 1.0);
        view.zoomed(0.0, 0.0, 1000, [0.0, 0.0]);
        assert_eq!(view.scale, MOST_SCALE);
        view.zoomed(0.0, 0.0, -1000, [0.0, 0.0]);
        assert_eq!(view.scale, LEAST_SCALE);
    }

    #[test]
    fn the_divisor_makes_the_scale_in_pixels_a_metre() {
        let view = Ortho::new([0.0; 3], 4.0);
        // A point a metre across the picture is `scale / divisor * unit` pixels away.
        let d = view.divisor(500.0, 65536.0);
        assert!((500.0 / d * 65536.0 - 4.0).abs() < 1e-9);
    }
}
