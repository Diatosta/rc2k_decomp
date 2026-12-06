//! Shade that has lost its wall. A stage's land is darkened at its corners beside its tree wall (the
//! wall's shadow). Where the road is joined the stage's walls are cut off and the road's stand
//! elsewhere, so a stage's land near the join may keep dark corners with no wall beside them: a
//! band of shadow across open land. Those corners are given the light of the brightest corner of
//! their face; shade within `WALL_NEAR` metres of a wall's foot stays. Only the stages' land that
//! lies within `NEAR_ROAD` metres of the road's walls is looked at.

use super::course::{CourseImage, UNIT, dword, is_geometry};
use super::inspect::{self, UPRIGHT_BELOW};
use super::maths;
use std::collections::HashMap;

/// The light below which a corner is shaded.
const SHADED_BELOW: u8 = 0x80;
/// How near, on the plan and in metres, a wall's foot is for a shaded corner to be its shadow.
pub const WALL_NEAR: f64 = 3.5;
/// How near the road's walls, in metres on the plan, the land is looked at.
pub const NEAR_ROAD: f64 = 25.0;
/// The least height, in metres, of an upright face of a wall of trees.
const LEAST_HEIGHT: f64 = 4.0;
/// The side of a cell of the plan feet are kept in, in metres.
const CELL: f64 = 8.0;

type Plan = (f64, f64);

/// A wall's foot on the plan.
#[derive(Clone, Copy)]
struct Foot {
    ends: [Plan; 2],
    mine: bool,
}

fn plan(p: [i32; 3]) -> Plan {
    (
        f64::from(p[0]) / f64::from(UNIT),
        f64::from(p[2]) / f64::from(UNIT),
    )
}

fn cell(v: f64) -> i32 {
    (v / CELL).floor() as i32
}

/// How far, on the plan, `p` is from the segment `foot`.
fn distance(foot: &Foot, p: Plan) -> f64 {
    let [a, b] = foot.ends;
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let long = dx * dx + dz * dz;
    let t = if long < 1e-12 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / long).clamp(0.0, 1.0)
    };
    maths::hypot(p.0 - (a.0 + t * dx), p.1 - (a.1 + t * dz))
}

/// The feet of the tall upright faces of the image, with whether the builder made each.
fn feet(image: &CourseImage, mine: &impl Fn(usize) -> bool) -> Vec<Foot> {
    let mut feet = Vec::new();
    for n in 0..image.faces.len() {
        if !is_geometry(&image.faces[n]) {
            continue;
        }
        let Some(info) = inspect::describe(image, &[], n) else {
            continue;
        };
        if info.corners.len() != 4 || info.flatness.is_none_or(|f| f >= UPRIGHT_BELOW) {
            continue;
        }
        let (low, high) = info
            .corners
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), c| {
                (lo.min(c[1]), hi.max(c[1]))
            });
        if high - low < LEAST_HEIGHT {
            continue;
        }
        let mut order = [0usize, 1, 2, 3];
        order.sort_by(|&a, &b| info.corners[a][1].total_cmp(&info.corners[b][1]));
        let [p, q] = [info.corners[order[0]], info.corners[order[1]]];
        feet.push(Foot {
            ends: [(p[0], p[2]), (q[0], q[2])],
            mine: mine(n),
        });
    }
    feet
}

/// The feet in cells of the plan, each in every cell within `reach` of it.
fn cells_of(feet: &[Foot], reach: f64) -> HashMap<(i32, i32), Vec<usize>> {
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (n, foot) in feet.iter().enumerate() {
        let [a, b] = foot.ends;
        for x in cell(a.0.min(b.0) - reach)..=cell(a.0.max(b.0) + reach) {
            for z in cell(a.1.min(b.1) - reach)..=cell(a.1.max(b.1) + reach) {
                cells.entry((x, z)).or_default().push(n);
            }
        }
    }
    cells
}

/// Gives the shaded corners of the stages' land that lie near the road's walls and have no wall's
/// foot beside them the light of the brightest corner of their face. `mine` says which faces the
/// builder made. Returns how many corners were lightened.
pub fn lighten_orphans(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> usize {
    let feet = feet(image, &mine);
    let cells = cells_of(&feet, NEAR_ROAD.max(WALL_NEAR));
    let near = |p: Plan, builder_only: bool, within: f64| -> bool {
        cells.get(&(cell(p.0), cell(p.1))).is_some_and(|list| {
            list.iter()
                .any(|&n| (!builder_only || feet[n].mine) && distance(&feet[n], p) <= within)
        })
    };
    let mut lightened = 0;
    for n in 0..image.faces.len() {
        if mine(n) || !is_geometry(&image.faces[n]) {
            continue;
        }
        let face = image.faces[n];
        let shaded: Vec<usize> = (0..4).filter(|&k| face[0x14 + k] < SHADED_BELOW).collect();
        if shaded.is_empty() {
            continue;
        }
        let Some(info) = inspect::describe(image, &[], n) else {
            continue;
        };
        if info.flatness.is_none_or(|f| f < UPRIGHT_BELOW) {
            continue;
        }
        let brightest = (0..4).map(|k| face[0x14 + k]).max().unwrap_or(0xFF);
        for k in shaded {
            let id = dword(&face, 4 + 4 * k) as usize;
            if id >= image.points.len() {
                continue;
            }
            let p = plan(image.points[id]);
            if near(p, true, NEAR_ROAD) && !near(p, false, WALL_NEAR) {
                let two_sided = face[0x28..0x2C].iter().any(|&b| b != 0);
                image.faces[n][0x14 + k] = brightest;
                if two_sided {
                    image.faces[n][0x28 + k] = brightest;
                }
                lightened += 1;
            }
        }
    }
    lightened
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, HEADER, set_dword};

    fn empty() -> CourseImage {
        CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
        }
    }

    fn quad(image: &mut CourseImage, corners: [[f64; 3]; 4], light: [u8; 4]) {
        let unit = f64::from(UNIT);
        let mut face = [0u8; FACE];
        face[2] = 0x80;
        for (k, c) in corners.iter().enumerate() {
            image.points.push([
                (c[0] * unit) as i32,
                (c[1] * unit) as i32,
                (c[2] * unit) as i32,
            ]);
            set_dword(&mut face, 4 + 4 * k, (image.points.len() - 1) as u32);
            face[0x14 + k] = light[k];
        }
        image.faces.push(face);
    }

    /// The stage's land over x 0 to 8 and z 0 to 8, dark at the corners at z 8; the builder's
    /// wall (12 m tall) along z 20 from x 0 to 8.
    fn scene(wall_z: f64, wall_mine: bool) -> (CourseImage, impl Fn(usize) -> bool) {
        let mut image = empty();
        quad(
            &mut image,
            [
                [0.0, 1.0, 0.0],
                [8.0, 1.0, 0.0],
                [0.0, 1.0, 8.0],
                [8.0, 1.0, 8.0],
            ],
            [0xFF, 0xFF, 0x37, 0x37],
        );
        quad(
            &mut image,
            [
                [0.0, 13.0, wall_z],
                [8.0, 13.0, wall_z],
                [0.0, 1.0, wall_z],
                [8.0, 1.0, wall_z],
            ],
            [0xFF; 4],
        );
        (image, move |n: usize| n == 1 && wall_mine)
    }

    #[test]
    fn shade_with_no_wall_beside_it_is_given_the_light_of_the_faces_brightest_corner() {
        let (mut image, mine) = scene(20.0, true);
        assert_eq!(lighten_orphans(&mut image, mine), 2);
        assert_eq!(&image.faces[0][0x14..0x18], &[0xFF; 4]);
    }

    #[test]
    fn shade_beside_a_wall_stays() {
        let (mut image, mine) = scene(10.0, true);
        assert_eq!(lighten_orphans(&mut image, mine), 0);
        assert_eq!(&image.faces[0][0x14..0x18], &[0xFF, 0xFF, 0x37, 0x37]);
    }

    #[test]
    fn land_far_from_the_roads_walls_is_left() {
        let (mut image, _) = scene(80.0, true);
        assert_eq!(lighten_orphans(&mut image, |n| n == 1), 0);
        // Nor does a wall of the stage's make the land near the road's.
        let (mut image, mine) = scene(20.0, false);
        assert_eq!(lighten_orphans(&mut image, mine), 0);
    }
}
