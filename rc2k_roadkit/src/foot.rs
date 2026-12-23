//! Land laid on the feet of walls. Where a wall, a tree wall or a fence stands on the edge of the
//! land, the land's edge is meant to be the wall's foot: a land corner that lies at the foot's
//! place but a little off its height leaves a thin strip between the two where what lies behind
//! (the sky) shows through. The land takes the wall's foot (a corner is moved onto the foot's line);
//! the wall is never moved.

use super::course::{CourseImage, UNIT, dword, is_geometry};
use super::inspect::{self, Metres, UPRIGHT_BELOW};
use super::maths;
use crate::cheap::{Map as HashMap, Set as HashSet};

/// How far from a foot's line, on the plan, a land corner is taken to stand on it, in metres.
pub const PLAN_REACH: f64 = 0.3;
/// A land corner within this many metres of a foot's line (all three directions) already meets it.
pub const AT_FOOT: f64 = 0.03;
/// The most a corner is moved in height, in metres: a land corner further off its wall's foot is a
/// different level of land (a bank under a wall), not a seam.
pub const MOST_STEP: f64 = 1.0;
/// The shortest foot, in metres on the plan: the upright faces with less along their lowest edge
/// are slivers.
const SHORTEST_FOOT: f64 = 0.5;
/// The side of a cell of the plan feet are kept in, in metres.
const CELL: f64 = 4.0;
/// How close, in metres, two places are to be taken as one place (the key of a place is its rounding to it).
const SAME_PLACE: f64 = 0.02;

/// What laying the land on the walls' feet did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Laid {
    /// The feet some land corner was moved onto.
    pub feet: usize,
    /// The land corners moved.
    pub corners: usize,
}

/// A wall's foot: a face's lowest edge, in metres.
struct Foot {
    ends: [Metres; 2],
}

/// The place's key at the tolerance `SAME_PLACE`.
fn key(p: Metres) -> [i64; 3] {
    p.map(|v| (v / SAME_PLACE).round() as i64)
}

fn cell_of(v: f64) -> i32 {
    (v / CELL).floor() as i32
}

/// The foot's point nearest the place on the plan: its place, and how far (on the plan) it is.
fn nearest_on_plan(foot: &Foot, p: Metres) -> (Metres, f64) {
    let [a, b] = foot.ends;
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let long = dx * dx + dz * dz;
    let t = if long < 1e-12 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / long).clamp(0.0, 1.0)
    };
    let at = [a[0] + t * dx, a[1] + t * (b[1] - a[1]), a[2] + t * dz];
    (at, maths::hypot(p[0] - at[0], p[2] - at[2]))
}

fn distance(a: Metres, b: Metres) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The feet of the upright faces in the image, and the land corners that may move: the points of
/// the flat faces `mine` names that no upright face uses (so that no wall moves).
fn feet_and_land(image: &CourseImage, mine: &impl Fn(usize) -> bool) -> (Vec<Foot>, Vec<usize>) {
    let mut feet = Vec::new();
    let mut tops: HashSet<([i64; 3], [i64; 3])> = HashSet::default();
    let mut walled: HashSet<usize> = HashSet::default();
    let mut flat_points: Vec<usize> = Vec::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !is_geometry(face) {
            continue;
        }
        let Some(info) = inspect::describe(image, &[], n) else {
            continue;
        };
        let ids: Vec<usize> = (0..4)
            .map(|k| dword(face, 4 + 4 * k) as usize)
            .filter(|&id| id < image.points.len())
            .collect();
        if info.flatness.is_some_and(|f| f < UPRIGHT_BELOW) {
            walled.extend(&ids);
            if info.corners.len() == 4 {
                let mut order = [0usize, 1, 2, 3];
                order.sort_by(|&a, &b| info.corners[a][1].total_cmp(&info.corners[b][1]));
                let [p, q, r, s] = order.map(|k| info.corners[k]);
                if maths::hypot(p[0] - q[0], p[2] - q[2]) >= SHORTEST_FOOT {
                    feet.push(([p, q], [r, s]));
                }
            }
        } else if info.flatness.is_some() && mine(n) {
            flat_points.extend(&ids);
        }
    }
    // A foot that is the top of another face is where two rows of a stack meet, not a foot.
    for (_, [r, s]) in &feet {
        tops.insert((key(*r), key(*s)));
        tops.insert((key(*s), key(*r)));
    }
    let feet = feet
        .into_iter()
        .filter(|([p, q], _)| !tops.contains(&(key(*p), key(*q))))
        .map(|(ends, _)| Foot { ends })
        .collect();
    flat_points.sort_unstable();
    flat_points.dedup();
    flat_points.retain(|id| !walled.contains(id));
    (feet, flat_points)
}

/// Lays the land on the walls' feet: each land corner (a point that only flat faces use) that
/// lies within `PLAN_REACH` metres of a wall's foot on the plan, `MOST_STEP` metres or less off the
/// foot's height and not at it already, is moved onto the foot's line. `mine` says which faces'
/// land may move (the builder's own: the stages' own land is left as the original has it; a point
/// the builder's land shares with a stage's moves with it).
pub fn lay_on_feet(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> Laid {
    let (feet, land) = feet_and_land(image, &mine);
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::default();
    for (n, foot) in feet.iter().enumerate() {
        let [a, b] = foot.ends;
        let (x0, x1) = (a[0].min(b[0]) - PLAN_REACH, a[0].max(b[0]) + PLAN_REACH);
        let (z0, z1) = (a[2].min(b[2]) - PLAN_REACH, a[2].max(b[2]) + PLAN_REACH);
        for x in cell_of(x0)..=cell_of(x1) {
            for z in cell_of(z0)..=cell_of(z1) {
                cells.entry((x, z)).or_default().push(n);
            }
        }
    }
    let unit = f64::from(UNIT);
    let mut laid = Laid::default();
    let mut met: HashSet<usize> = HashSet::default();
    for id in land {
        let p = image.points[id].map(|v| f64::from(v) / unit);
        let Some(near) = cells.get(&(cell_of(p[0]), cell_of(p[2]))) else {
            continue;
        };
        // The foot nearest in all three directions among those the corner stands on.
        let best = near
            .iter()
            .filter_map(|&n| {
                let (at, plan) = nearest_on_plan(&feet[n], p);
                (plan <= PLAN_REACH && (at[1] - p[1]).abs() <= MOST_STEP)
                    .then(|| (n, at, distance(at, p)))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
        let Some((n, at, far)) = best else {
            continue;
        };
        if far <= AT_FOOT {
            continue;
        }
        image.points[id] = at.map(|v| (v * unit).round() as i32);
        met.insert(n);
        laid.corners += 1;
    }
    laid.feet = met.len();
    laid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, set_dword};

    fn point(image: &mut CourseImage, x: f64, y: f64, z: f64) -> u32 {
        let unit = f64::from(UNIT);
        image
            .points
            .push([(x * unit) as i32, (y * unit) as i32, (z * unit) as i32]);
        (image.points.len() - 1) as u32
    }

    fn quad(image: &mut CourseImage, corners: [[f64; 3]; 4]) {
        let mut face = [0u8; FACE];
        for (k, c) in corners.iter().enumerate() {
            let id = point(image, c[0], c[1], c[2]);
            set_dword(&mut face, 4 + 4 * k, id);
        }
        image.faces.push(face);
    }

    /// A wall of the plan line z = 10 from x = 0 to 8, standing from `foot` up 4 m; land south of
    /// it (z from 2 to 10) whose far edge is at `land_edge`, a hand's width off in `dz`.
    fn scene(foot: f64, land_edge: f64, dz: f64) -> CourseImage {
        let mut image = CourseImage {
            header: [0; super::super::course::HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        };
        quad(
            &mut image,
            [
                [0.0, foot, 10.0],
                [8.0, foot, 10.0],
                [0.0, foot + 4.0, 10.0],
                [8.0, foot + 4.0, 10.0],
            ],
        );
        quad(
            &mut image,
            [
                [0.0, 0.0, 2.0],
                [8.0, 0.0, 2.0],
                [0.0, land_edge, 10.0 + dz],
                [8.0, land_edge, 10.0 + dz],
            ],
        );
        image
    }

    fn land_corners(image: &CourseImage) -> Vec<Metres> {
        let face = image.faces[1];
        (2..4)
            .map(|k| {
                image.points[dword(&face, 4 + 4 * k) as usize]
                    .map(|v| f64::from(v) / f64::from(UNIT))
            })
            .collect()
    }

    #[test]
    fn land_a_little_below_a_walls_foot_is_laid_on_it() {
        let mut image = scene(1.0, 0.4, 0.0);
        let laid = lay_on_feet(&mut image, |_| true);
        assert_eq!(
            laid,
            Laid {
                feet: 1,
                corners: 2
            }
        );
        for c in land_corners(&image) {
            assert!((c[1] - 1.0).abs() < 1e-3, "{c:?}");
            assert!((c[2] - 10.0).abs() < 1e-3, "{c:?}");
        }
        // The wall stays where it stood.
        let wall = image.faces[0];
        let p = image.points[dword(&wall, 4) as usize];
        assert_eq!(p[1], UNIT);
    }

    #[test]
    fn a_corner_a_hand_off_the_line_goes_to_the_line_and_land_that_already_meets_stays() {
        let mut image = scene(1.0, 1.0, 0.2);
        assert_eq!(lay_on_feet(&mut image, |_| true).corners, 2);
        assert!((land_corners(&image)[0][2] - 10.0).abs() < 1e-3);
        let mut met = scene(1.0, 1.0, 0.0);
        assert_eq!(lay_on_feet(&mut met, |_| true), Laid::default());
    }

    #[test]
    fn land_far_below_the_wall_a_wall_corner_and_the_stages_own_land_are_left() {
        let mut far = scene(3.0, 0.4, 0.0);
        assert_eq!(lay_on_feet(&mut far, |_| true), Laid::default());
        // The land's far edge points are the wall's own corners: nothing moves.
        let mut image = scene(1.0, 0.4, 0.0);
        let wall = image.faces[0];
        let mut land = image.faces[1];
        set_dword(&mut land, 12, dword(&wall, 4));
        set_dword(&mut land, 16, dword(&wall, 8));
        image.faces[1] = land;
        assert_eq!(lay_on_feet(&mut image, |_| true), Laid::default());
        // Points the builder has no part in stay.
        let mut theirs = scene(1.0, 0.4, 0.0);
        assert_eq!(lay_on_feet(&mut theirs, |_| false), Laid::default());
    }

    #[test]
    fn the_upper_row_of_a_stack_is_no_foot() {
        // A kerb 0.5 m tall with a wall over it: land by the kerb's top goes to the kerb's foot,
        // not to the foot of the row over it (which is the kerb's top).
        let mut image = scene(1.0, 1.45, 0.0);
        let first = image.faces[0];
        for k in 2..4 {
            let id = dword(&first, 4 + 4 * k) as usize;
            image.points[id][1] = (1.5 * f64::from(UNIT)) as i32;
        }
        quad(
            &mut image,
            [
                [0.0, 1.5, 10.0],
                [8.0, 1.5, 10.0],
                [0.0, 5.5, 10.0],
                [8.0, 5.5, 10.0],
            ],
        );
        let laid = lay_on_feet(&mut image, |_| true);
        assert_eq!(
            laid,
            Laid {
                feet: 1,
                corners: 2
            }
        );
        assert!((land_corners(&image)[0][1] - 1.0).abs() < 1e-3);
    }
}
