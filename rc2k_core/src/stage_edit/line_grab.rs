//! The Lines tool's G grab: how far the chosen points have moved for the mouse and the lock the
//! player put on it (an axis, the plane without an axis, or nothing: along the ground), the distance
//! typed instead of the mouse's, and the words that say it. Distances are in metres.

use super::handle::{self, Axis};
use super::pick::Ray;

/// The most characters a typed distance takes.
const MOST_TYPED: usize = 12;

/// What the grab is locked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lock {
    /// Along the ground (the level plane through the points): x and z.
    #[default]
    Free,
    /// Along one world axis only.
    Axis(Axis),
    /// In the plane that leaves out the axis (the two other axes move).
    Plane(Axis),
}

impl Lock {
    /// The lock after the key of `axis` is pressed (`shift`: with Shift held). Shift+key goes to the
    /// plane without the axis; the key goes to the axis, then to its plane when pressed again, then
    /// lets go.
    pub fn pressed(self, axis: Axis, shift: bool) -> Lock {
        match self {
            Lock::Plane(a) if a == axis => Lock::Free,
            _ if shift => Lock::Plane(axis),
            Lock::Axis(a) if a == axis => Lock::Plane(axis),
            _ => Lock::Axis(axis),
        }
    }
}

/// The colour of the axis's line, as the editors draw them: red x, green y, blue z.
pub fn axis_colour(axis: Axis) -> [f32; 4] {
    match axis {
        Axis::X => [1.0, 0.25, 0.25, 1.0],
        Axis::Y => [0.3, 0.9, 0.3, 1.0],
        Axis::Z => [0.35, 0.5, 1.0, 1.0],
    }
}

fn letter(axis: Axis) -> char {
    match axis {
        Axis::X => 'X',
        Axis::Y => 'Y',
        Axis::Z => 'Z',
    }
}

/// A distance being typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Typed(String);

impl Typed {
    /// A digit, a minus at the start or a point (one) taken; others are not.
    pub fn push(&mut self, c: char) -> bool {
        let fits = match c {
            '0'..='9' => true,
            '-' => self.0.is_empty(),
            '.' => !self.0.contains('.'),
            _ => false,
        };
        let fits = fits && self.0.len() < MOST_TYPED;
        if fits {
            self.0.push(c);
        }
        fits
    }

    /// The last character taken back.
    pub fn backspace(&mut self) {
        self.0.pop();
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The distance typed so far; `None` for nothing or a sign or a point alone.
    pub fn value(&self) -> Option<f64> {
        self.0.parse::<f64>().ok().filter(|v| v.is_finite())
    }
}

/// How far the mouse has taken the points, `start` and `now` being the lines of sight when the grab
/// began and now, `origin` a point of the grab. A typed distance sets the moved axis's length;
/// `snap` (a step in metres) rounds what the mouse gave. `None` where a line of sight misses what it
/// is projected on.
pub fn offset(
    lock: Lock,
    start: &Ray,
    now: &Ray,
    origin: [f64; 3],
    typed: Option<f64>,
    snap: Option<f64>,
) -> Option<[f64; 3]> {
    let mut delta = match lock {
        Lock::Axis(axis) => {
            let mut delta = [0.0; 3];
            delta[axis.index()] = match typed {
                Some(typed) => typed,
                None => {
                    let moved = handle::along_axis(now, origin, axis)?
                        - handle::along_axis(start, origin, axis)?;
                    snap.map_or(moved, |step| handle::snap(moved, step))
                }
            };
            return Some(delta);
        }
        Lock::Plane(axis) => plane_offset(start, now, origin, axis)?,
        Lock::Free => plane_offset(start, now, origin, Axis::Y)?,
    };
    if let Some(step) = snap {
        for v in &mut delta {
            *v = handle::snap(*v, step);
        }
    }
    Some(delta)
}

/// The mouse's move over the plane through `origin` that is level to `without` (the plane's normal).
fn plane_offset(start: &Ray, now: &Ray, origin: [f64; 3], without: Axis) -> Option<[f64; 3]> {
    let mut normal = [0.0; 3];
    normal[without.index()] = 1.0;
    let from = handle::on_plane(start, origin, normal)?;
    let to = handle::on_plane(now, origin, normal)?;
    let mut moved = handle::grab_offset(from, to, None);
    moved[without.index()] = 0.0;
    Some(moved)
}

/// A length with its sign, as "+1.25 m".
fn signed(metres: f64) -> String {
    let metres = if metres.abs() < 0.005 { 0.0 } else { metres };
    format!("{metres:+.2} m")
}

/// What the status line says while grabbing: the lock and the move ("G: Y +1.25 m"), and the typed
/// distance when there is one.
pub fn status(lock: Lock, delta: [f64; 3], typed: &Typed) -> String {
    let parts = |axes: &[Axis]| {
        axes.iter()
            .map(|&a| format!("{} {}", letter(a), signed(delta[a.index()])))
            .collect::<Vec<_>>()
            .join("  ")
    };
    let mut said = match lock {
        Lock::Free => format!("G: {}", parts(&[Axis::X, Axis::Z])),
        Lock::Axis(a) => format!("G: {}", parts(&[a])),
        Lock::Plane(without) => {
            let rest: Vec<Axis> = Axis::ALL.into_iter().filter(|&a| a != without).collect();
            format!("G: not {}: {}", letter(without), parts(&rest))
        }
    };
    if !typed.is_empty() {
        said.push_str(&format!(" (typed {})", typed.as_str()));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ray(origin: [f64; 3], direction: [f64; 3]) -> Ray {
        Ray { origin, direction }
    }

    /// Two lines of sight from above and behind, at a level point and 3 m to its right.
    fn down(x: f64, z: f64) -> Ray {
        ray([0.0, 10.0, -10.0], [x, -10.0, 10.0 + z])
    }

    #[test]
    fn keys_go_from_the_axis_to_its_plane_and_let_go() {
        let x = Lock::Free.pressed(Axis::X, false);
        assert_eq!(x, Lock::Axis(Axis::X));
        let plane = x.pressed(Axis::X, false);
        assert_eq!(plane, Lock::Plane(Axis::X));
        assert_eq!(plane.pressed(Axis::X, false), Lock::Free);
        assert_eq!(Lock::Free.pressed(Axis::Y, true), Lock::Plane(Axis::Y));
        assert_eq!(x.pressed(Axis::Z, false), Lock::Axis(Axis::Z));
        assert_eq!(x.pressed(Axis::Z, true), Lock::Plane(Axis::Z));
    }

    #[test]
    fn typing_takes_digits_one_point_and_a_leading_minus() {
        let mut t = Typed::default();
        assert_eq!(t.value(), None);
        for c in "-1.2".chars() {
            assert!(t.push(c));
        }
        assert!(!t.push('.'));
        assert!(!t.push('-'));
        assert!(!t.push('x'));
        assert_eq!(t.value(), Some(-1.2));
        t.backspace();
        t.backspace();
        assert_eq!(t.value(), Some(-1.0));
        t.backspace();
        t.backspace();
        assert_eq!(t.value(), None);
        assert!(t.is_empty());
        t.push('-');
        assert_eq!(t.value(), None, "a sign alone is nothing yet");
        t.push('.');
        assert_eq!(t.value(), None);
        t.push('5');
        assert_eq!(t.value(), Some(-0.5));
        for _ in 0..40 {
            t.push('1');
        }
        assert!(t.as_str().len() <= MOST_TYPED);
    }

    #[test]
    fn free_and_plane_locks_move_over_the_level_plane() {
        let (a, b) = (down(0.0, 0.0), down(2.0, 0.0));
        let d = offset(Lock::Free, &a, &b, [0.0; 3], None, None).unwrap();
        assert!((d[0] - 2.0).abs() < 1e-9 && d[1] == 0.0 && d[2].abs() < 1e-9);
        let same = offset(Lock::Plane(Axis::Y), &a, &b, [0.0; 3], None, None).unwrap();
        assert_eq!(d, same);
    }

    #[test]
    fn a_plane_without_x_moves_y_and_z() {
        let start = ray([20.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
        let now = ray([20.0, 3.0, 2.0], [-1.0, 0.0, 0.0]);
        let d = offset(Lock::Plane(Axis::X), &start, &now, [0.0; 3], None, None).unwrap();
        assert_eq!(d, [0.0, 3.0, 2.0]);
    }

    #[test]
    fn an_axis_lock_moves_along_it_and_a_typed_distance_wins() {
        // Looking from the side (along z): the mouse going up 1.26 m is a lift of 1.26 m.
        let start = ray([0.0, 0.0, -20.0], [0.0, 0.0, 1.0]);
        let now = ray([0.0, 1.26, -20.0], [0.0, 0.0, 1.0]);
        let o = [0.0; 3];
        let d = offset(Lock::Axis(Axis::Y), &start, &now, o, None, None).unwrap();
        assert!((d[1] - 1.26).abs() < 1e-9 && d[0] == 0.0 && d[2] == 0.0);
        let d = offset(Lock::Axis(Axis::Y), &start, &now, o, None, Some(0.5)).unwrap();
        assert!((d[1] - 1.5).abs() < 1e-9, "the step rounds the mouse's");
        let d = offset(Lock::Axis(Axis::Y), &start, &now, o, Some(2.0), Some(0.5)).unwrap();
        assert_eq!(d, [0.0, 2.0, 0.0], "typed is exact");
    }

    #[test]
    fn a_line_of_sight_along_the_axis_gives_nothing() {
        let up = ray([0.0, 20.0, 0.0], [0.0, -1.0, 0.0]);
        assert_eq!(
            offset(Lock::Axis(Axis::Y), &up, &up, [0.0; 3], None, None),
            None
        );
        let level = ray([0.0, 5.0, 0.0], [1.0, 0.0, 0.0]);
        assert_eq!(
            offset(Lock::Free, &level, &level, [0.0; 3], None, None),
            None
        );
    }

    #[test]
    fn the_status_names_the_lock_and_the_move() {
        let mut typed = Typed::default();
        assert_eq!(
            status(Lock::Axis(Axis::Y), [0.0, 1.25, 0.0], &typed),
            "G: Y +1.25 m"
        );
        assert_eq!(
            status(Lock::Free, [1.0, 0.0, -0.5], &typed),
            "G: X +1.00 m  Z -0.50 m"
        );
        assert_eq!(
            status(Lock::Plane(Axis::Y), [1.0, 0.0, 0.0], &typed),
            "G: not Y: X +1.00 m  Z +0.00 m"
        );
        typed.push('1');
        assert_eq!(
            status(Lock::Axis(Axis::Y), [0.0, 1.0, 0.0], &typed),
            "G: Y +1.00 m (typed 1)"
        );
    }
}
