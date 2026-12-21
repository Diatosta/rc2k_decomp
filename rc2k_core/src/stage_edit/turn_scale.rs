//! Turning and scaling a selection of the course's points about their middle (the Move tool's R,
//! then an axis key, and R then S): what the mouse, the wheel and a typed number make of the change,
//! and where each point goes.
//!
//! A turn about an axis goes the way the same angle turns (Y) or tips (X, Z) an object
//! (`object_pose`), so a selection of faces and objects turn alike. A turn by a whole number of
//! quarter turns is exact: the points keep whole places.

use super::handle::Axis;
use super::image::Point;
use super::line_grab::Typed;
use crate::math::portable;

/// Degrees of turn a pixel of the mouse to the right gives (as an object's R).
pub const DEGREES_PER_PIXEL: f64 = 0.5;
/// Degrees of turn a notch of Shift and the wheel gives (as an object's).
pub const DEGREES_PER_NOTCH: f64 = 15.0;
/// Pixels of the mouse to the right that double the size (as many to the left halve it).
pub const PIXELS_PER_DOUBLING: f64 = 200.0;
/// How much a notch of Shift and the wheel adds to the factor of a scale.
pub const FACTOR_PER_NOTCH: f64 = 0.1;
/// A whole turn, and a quarter of it, in degrees.
const FULL: f64 = 360.0;
const QUARTER: f64 = 90.0;

/// What the change does: a turn about an axis of the course, or a scale along one (or along all,
/// `None`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Turn(Axis),
    Scale(Option<Axis>),
}

impl Change {
    /// What it does, in a few words ("turning about x").
    pub fn words(self) -> String {
        match self {
            Change::Turn(axis) => format!("turning about {}", axis.name()),
            Change::Scale(None) => "scaling".to_owned(),
            Change::Scale(Some(axis)) => format!("scaling along {}", axis.name()),
        }
    }
}

/// A turn or a scale being made: what it does, and what the mouse, Shift and the wheel, or a typed
/// number have made of it since it was chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnScale {
    pub change: Change,
    /// Pixels the mouse moved to the right since the change was chosen.
    pixels: f64,
    /// Notches of Shift and the wheel since then.
    notches: i32,
    /// A typed number: the degrees, or the factor; while it is there the mouse does nothing.
    pub typed: Typed,
}

impl Default for TurnScale {
    /// R alone: a turn about the upright axis, as an object's R.
    fn default() -> Self {
        Self::new(Change::Turn(Axis::Y))
    }
}

impl TurnScale {
    pub fn new(change: Change) -> Self {
        Self {
            change,
            pixels: 0.0,
            notches: 0,
            typed: Typed::default(),
        }
    }

    /// X, Y or Z: a turn about that axis, or a scale along it; the same axis again while scaling
    /// scales along all of them. Each starts again from where the points were.
    pub fn axis_key(&mut self, axis: Axis) {
        let change = match self.change {
            Change::Turn(_) => Change::Turn(axis),
            Change::Scale(Some(along)) if along == axis => Change::Scale(None),
            Change::Scale(_) => Change::Scale(Some(axis)),
        };
        *self = Self::new(change);
    }

    /// S: a scale along all the axes, from where the points were.
    pub fn scale_key(&mut self) {
        *self = Self::new(Change::Scale(None));
    }

    /// R: a turn about the upright axis, from where the points were.
    pub fn turn_key(&mut self) {
        *self = Self::default();
    }

    /// The mouse moved `dx` pixels to the right (nothing while a number is typed).
    pub fn mouse(&mut self, dx: f64) {
        if self.typed.is_empty() {
            self.pixels += dx;
        }
    }

    /// Shift and the wheel, `notches` of it (nothing while a number is typed).
    pub fn wheel(&mut self, notches: i32) {
        if self.typed.is_empty() {
            self.notches = self.notches.saturating_add(notches);
        }
    }

    /// A character typed: a digit, a minus at the start, a point. Whether it was taken.
    pub fn type_char(&mut self, c: char) -> bool {
        self.typed.push(c)
    }

    /// The last character typed taken back (with none left, the mouse's change counts again).
    pub fn backspace(&mut self) {
        self.typed.backspace();
    }

    /// The degrees of the turn, or the factor of the scale: the number typed, or what the mouse
    /// and the wheel made.
    pub fn amount(&self) -> f64 {
        if let Some(typed) = self.typed.value() {
            return typed;
        }
        let notches = f64::from(self.notches);
        match self.change {
            Change::Turn(_) => self.pixels * DEGREES_PER_PIXEL + notches * DEGREES_PER_NOTCH,
            Change::Scale(_) => {
                portable::exp2(self.pixels / PIXELS_PER_DOUBLING) + notches * FACTOR_PER_NOTCH
            }
        }
    }

    /// The status line's words: what it does and how much ("turning about x: 30.0 degrees from
    /// where they are"). Faces and corners have no angle of their own to set: a typed number is
    /// always the degrees more than they have, which the words say.
    pub fn status(&self) -> String {
        let typed = if self.typed.is_empty() {
            String::new()
        } else {
            format!(" (typed {})", self.typed.as_str())
        };
        match self.change {
            Change::Turn(_) => format!(
                "{}: {:.1} degrees from where they are{typed}",
                self.change.words(),
                self.amount()
            ),
            Change::Scale(_) => {
                format!("{}: {:.3} times{typed}", self.change.words(), self.amount())
            }
        }
    }

    /// Where each of `points` (a point and its place before the change) goes about `pivot`.
    /// Refused, with the reason, for a scale that would turn the faces inside out or bring them all
    /// to one place, or a place past the numbers the course holds.
    pub fn targets(
        &self,
        points: &[(u32, Point)],
        pivot: Point,
    ) -> Result<Vec<(u32, Point)>, String> {
        let amount = self.amount();
        if let Change::Scale(along) = self.change
            && let Some(why) = refused_factor(amount, along)
        {
            return Err(why.to_owned());
        }
        points
            .iter()
            .map(|&(p, at)| {
                let to = match self.change {
                    Change::Turn(axis) => turned(at, pivot, axis, amount),
                    Change::Scale(along) => scaled(at, pivot, along, amount),
                };
                to.map(|to| (p, to))
                    .ok_or_else(|| format!("point {p} would pass the numbers the course can hold"))
            })
            .collect()
    }
}

/// Why a scale by `factor` (along `along`, or all the axes) is not made: a negative one turns the
/// faces inside out (a face is seen from one side), and none along all the axes brings every point
/// to one place. None along one axis flattens the selection onto a plane, which is made.
pub fn refused_factor(factor: f64, along: Option<Axis>) -> Option<&'static str> {
    if !factor.is_finite() {
        Some("the factor is not a number")
    } else if factor < 0.0 {
        Some("a negative factor would turn the faces inside out")
    } else if factor == 0.0 && along.is_none() {
        Some("a factor of 0 would bring every point to one place")
    } else {
        None
    }
}

/// The sine and the cosine of `degrees`, exact at whole quarter turns.
fn sin_cos(degrees: f64) -> (f64, f64) {
    let within = degrees.rem_euclid(FULL);
    let quarters = within / QUARTER;
    if quarters.fract() == 0.0 {
        return match quarters as u8 {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
    }
    portable::sin_cos(within.to_radians())
}

/// `at` turned `degrees` about the line through `pivot` along `axis`, as the same degrees turn (Y)
/// or tip (X, Z) an object: Y takes x towards z, X takes the upright towards -z, Z the upright
/// towards -x. `None` past the numbers the course holds.
pub fn turned(at: Point, pivot: Point, axis: Axis, degrees: f64) -> Option<Point> {
    let (s, c) = sin_cos(degrees);
    let d: [f64; 3] = std::array::from_fn(|k| (i64::from(at[k]) - i64::from(pivot[k])) as f64);
    let [x, y, z] = d;
    let out = match axis {
        Axis::Y => [x * c - z * s, y, x * s + z * c],
        Axis::X => [x, y * c + z * s, z * c - y * s],
        Axis::Z => [x * c - y * s, x * s + y * c, z],
    };
    placed(pivot, out)
}

/// `at` scaled by `factor` away from `pivot`, along `along` only, or along all the axes. `None`
/// past the numbers the course holds.
pub fn scaled(at: Point, pivot: Point, along: Option<Axis>, factor: f64) -> Option<Point> {
    let out: [f64; 3] = std::array::from_fn(|k| {
        let d = (i64::from(at[k]) - i64::from(pivot[k])) as f64;
        if along.is_none_or(|a| a.index() == k) {
            d * factor
        } else {
            d
        }
    });
    placed(pivot, out)
}

/// `pivot` plus `offset`, rounded to the file's whole numbers; `None` past what they hold.
fn placed(pivot: Point, offset: [f64; 3]) -> Option<Point> {
    let mut out = [0; 3];
    for k in 0..3 {
        let v = f64::from(pivot[k]) + offset[k].round();
        if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&v) {
            return None;
        }
        out[k] = v as i32;
    }
    Some(out)
}

/// The moves a mode that builds the course can carry out, and how many it cannot: a point `carried`
/// by no drawn face and no object (a marker that is neither) has no corner to move in the course,
/// so it is left out, and the rest turn or scale as they would have.
pub fn carried_moves(
    moves: &[(u32, Point)],
    carried: impl Fn(u32) -> bool,
) -> (Vec<(u32, Point)>, usize) {
    let kept: Vec<(u32, Point)> = moves.iter().copied().filter(|&(p, _)| carried(p)).collect();
    let left_out = moves.len() - kept.len();
    (kept, left_out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::object_pose::{LevelAxis, Pose, tipped};
    use crate::stage_edit::objects::{NATURAL_SIZE, Stance};

    #[test]
    fn a_quarter_turn_is_exact_and_four_come_back() {
        let pivot = [1000, 2000, 3000];
        let at = [1000 + 65_536, 2000 + 7, 3000 - 3];
        assert_eq!(
            turned(at, pivot, Axis::Y, 90.0),
            Some([1003, 2007, 3000 + 65_536])
        );
        assert_eq!(
            turned(at, pivot, Axis::Y, -270.0),
            turned(at, pivot, Axis::Y, 90.0)
        );
        let mut p = at;
        for _ in 0..4 {
            p = turned(p, pivot, Axis::X, 90.0).unwrap();
        }
        assert_eq!(p, at);
        assert_eq!(
            turned(at, pivot, Axis::Z, 180.0),
            Some([1000 - 65_536, 2000 - 7, 2997])
        );
        assert_eq!(turned(at, pivot, Axis::Z, 0.0), Some(at));
    }

    #[test]
    fn a_turn_goes_the_way_the_same_degrees_turn_or_tip_an_object() {
        let unit = 65_536;
        let upright = Pose {
            yaw: 0,
            lean: 0,
            lean_heading: 0,
            size: NATURAL_SIZE,
        };
        // An object's model point (a row) times its stance's turn is where the race draws it.
        let drawn = |pose: Pose, p: [f64; 3]| -> [f64; 3] {
            let stance = Stance {
                yaw: pose.yaw,
                lean: pose.lean,
                lean_heading: pose.lean_heading,
                size: pose.size,
                shift: [0; 3],
            };
            stance.turn().apply(p.map(|v| v as f32)).map(f64::from)
        };
        for (axis, pose) in [
            (Axis::Y, Pose { yaw: 32, ..upright }),
            (Axis::X, tipped(upright, LevelAxis::X, 45.0)),
            (Axis::Z, tipped(upright, LevelAxis::Z, 45.0)),
        ] {
            for p in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
                let object = drawn(pose, p);
                let point = p.map(|v| (v * f64::from(unit)) as i32);
                let faces = turned(point, [0; 3], axis, 45.0).unwrap();
                for k in 0..3 {
                    let apart = f64::from(faces[k]) / f64::from(unit) - object[k];
                    assert!(apart.abs() < 0.02, "{axis:?} {p:?}: {faces:?} {object:?}");
                }
            }
        }
    }

    #[test]
    fn a_scale_moves_along_its_axis_only_and_refuses_inside_out() {
        let pivot = [0, 100, 0];
        assert_eq!(
            scaled([10, 110, -10], pivot, None, 2.0),
            Some([20, 120, -20])
        );
        assert_eq!(
            scaled([10, 110, -10], pivot, Some(Axis::X), 2.0),
            Some([20, 110, -10])
        );
        assert_eq!(
            scaled([10, 110, -10], pivot, Some(Axis::Y), 0.0),
            Some([10, 100, -10])
        );
        assert_eq!(scaled([i32::MAX, 0, 0], [0; 3], None, 2.0), None);
        assert!(refused_factor(-1.0, Some(Axis::X)).is_some());
        assert!(refused_factor(0.0, None).is_some());
        assert!(refused_factor(0.0, Some(Axis::Y)).is_none());
        assert!(refused_factor(f64::NAN, None).is_some());
        let mut change = TurnScale::new(Change::Scale(None));
        change.type_char('-');
        change.type_char('2');
        assert!(change.targets(&[(0, [1, 1, 1])], [0; 3]).is_err());
    }

    #[test]
    fn keys_choose_the_change_and_a_typed_number_takes_over_the_mouse() {
        let mut change = TurnScale::default();
        assert_eq!(change.change, Change::Turn(Axis::Y));
        change.mouse(20.0);
        change.wheel(1);
        assert_eq!(change.amount(), 25.0);
        // An axis key starts again from where the points were.
        change.axis_key(Axis::X);
        assert_eq!(
            (change.change, change.amount()),
            (Change::Turn(Axis::X), 0.0)
        );
        for c in "90x".chars() {
            change.type_char(c);
        }
        change.mouse(100.0);
        assert_eq!(change.amount(), 90.0);
        assert_eq!(
            change.status(),
            "turning about x: 90.0 degrees from where they are (typed 90)"
        );
        change.backspace();
        change.backspace();
        assert_eq!(
            change.amount(),
            0.0,
            "the mouse moved while a number was typed"
        );
        // S scales along all the axes, an axis key along it, the same again along all.
        change.scale_key();
        assert_eq!((change.change, change.amount()), (Change::Scale(None), 1.0));
        change.mouse(PIXELS_PER_DOUBLING);
        assert_eq!(change.amount(), 2.0);
        change.axis_key(Axis::Z);
        assert_eq!(change.change, Change::Scale(Some(Axis::Z)));
        change.wheel(-2);
        assert!((change.amount() - 0.8).abs() < 1e-12);
        change.axis_key(Axis::Z);
        assert_eq!(change.change, Change::Scale(None));
        change.type_char('1');
        change.type_char('.');
        change.type_char('5');
        assert_eq!(change.status(), "scaling: 1.500 times (typed 1.5)");
        assert_eq!(
            change.targets(&[(7, [10, 20, -30])], [0, 10, 0]),
            Ok(vec![(7, [15, 25, -45])])
        );
        // R turns about the upright again.
        change.turn_key();
        assert_eq!(change, TurnScale::default());
    }

    #[test]
    fn markers_with_no_face_or_object_are_left_out_of_a_modes_moves() {
        let moves = [(1, [10, 0, 0]), (2, [20, 0, 0]), (3, [30, 0, 0])];
        // Point 2 is a marker's alone.
        let (kept, left) = carried_moves(&moves, |p| p != 2);
        assert_eq!(kept, vec![(1, [10, 0, 0]), (3, [30, 0, 0])]);
        assert_eq!(left, 1);
        let (kept, left) = carried_moves(&moves, |_| true);
        assert_eq!((kept.len(), left), (3, 0));
        let (kept, left) = carried_moves(&moves, |_| false);
        assert_eq!((kept.len(), left), (0, 3));
    }
}
