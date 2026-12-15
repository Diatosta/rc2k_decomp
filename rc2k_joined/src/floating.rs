//! Walls that stand over nothing. A stage's walls and fences end at the joined end of its route
//! (a face the cut could not shorten there stays whole and reaches beyond it), where the road's
//! own walls meet them, and its land beyond is taken away for the road's land to lie over. Where
//! the road turns away from the end's line, its land does not reach a wall of the stage that
//! stays beyond it: it hangs in the air over a hole. Those walls are taken away.

use super::course::{CourseImage, Origin, UNIT, is_geometry};
use super::land::Land;
use super::maths;
use std::collections::HashSet;

/// How far to each side of a wall's foot, in metres, land is looked for.
const LOOK_SIDE: f64 = 2.0;
/// How far above a wall's foot land may lie to hold the wall, in metres.
const ABOVE: f64 = 1.0;
/// How far below a wall's foot land may lie to hold the wall, in metres: lower than that is a
/// drop the wall hangs over.
const BELOW: f64 = 4.0;
/// How many places along the foot are looked at (the ends and between).
const ALONG: usize = 5;
/// How near, in metres, a wall's foot lies to the top of the wall under it to stand on it.
const STACKED: f64 = 0.3;

fn metres(p: [i32; 3]) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

/// Takes away the faces of `candidates` (a stage's number and the face's number in its file) that
/// have no land at their foot: no level face of the course within `LOOK_SIDE` metres of the foot
/// on either side, from `BELOW` metres under it to `ABOVE` over it, and no wall that stays under
/// them (a wall's upper faces stand on its lower ones: a tree wall's crowns on its trunks).
/// Returns how many were taken.
pub fn drop_unsupported(image: &mut CourseImage, candidates: &HashSet<(u32, u32)>) -> usize {
    let mut land = Land::default();
    for face in image.faces.iter().filter(|f| is_geometry(f)) {
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        land.add_face(&corners);
    }
    let mut gone = vec![false; image.faces.len()];
    // The feet of the faces not held by land, and every face's corners with its lowest height.
    let mut feet: Vec<(usize, [[f64; 3]; 2])> = Vec::new();
    for (n, face) in image.faces.iter().enumerate() {
        let wanted = image
            .origin
            .get(n)
            .copied()
            .flatten()
            .is_some_and(|Origin { stage, face, .. }| candidates.contains(&(stage, face)));
        if !wanted {
            continue;
        }
        // The foot: the two lowest corners.
        let p: Vec<[f64; 3]> = (0..4).map(|k| metres(image.corner(face, k))).collect();
        let mut order = [0, 1, 2, 3];
        order.sort_by(|&a, &b| p[a][1].total_cmp(&p[b][1]));
        let (a, b) = (p[order[0]], p[order[1]]);
        let (ex, ez) = (b[0] - a[0], b[2] - a[2]);
        let length = maths::hypot(ex, ez);
        let (nx, nz) = if length > 1e-6 {
            (-ez / length, ex / length)
        } else {
            (0.0, 0.0)
        };
        let held = (0..ALONG).any(|k| {
            let t = k as f64 / (ALONG - 1) as f64;
            let (x, y, z) = (a[0] + ex * t, a[1] + (b[1] - a[1]) * t, a[2] + ez * t);
            [-LOOK_SIDE, 0.0, LOOK_SIDE].into_iter().any(|side| {
                land.top(x + nx * side, z + nz * side)
                    .is_some_and(|top| top <= y + ABOVE && top >= y - BELOW)
            })
        });
        gone[n] = !held;
        if !held {
            feet.push((n, [a, b]));
        }
    }
    // A face whose foot lies on a face that stays, which reaches down under it, stands on that
    // one: looked at again while any was found, as a wall may be three faces tall.
    let near = |p: [f64; 3], q: [f64; 3]| (0..3).all(|k| (p[k] - q[k]).abs() <= STACKED);
    let mut grid: rc2k_roadkit::cheap::Map<[i64; 2], Vec<usize>> = Default::default();
    let cell = |p: [f64; 3]| [(p[0] / 8.0).floor() as i64, (p[2] / 8.0).floor() as i64];
    if !feet.is_empty() {
        for (n, face) in image
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| is_geometry(f))
        {
            for k in 0..4 {
                let at = cell(metres(image.corner(face, k)));
                let list = grid.entry(at).or_default();
                if list.last() != Some(&n) {
                    list.push(n);
                }
            }
        }
    }
    loop {
        let mut found = false;
        for &(n, foot) in &feet {
            if !gone[n] {
                continue;
            }
            let stands = foot.iter().all(|&end| {
                let [cx, cz] = cell(end);
                (-1..=1)
                    .flat_map(|dx| (-1..=1).map(move |dz| [cx + dx, cz + dz]))
                    .any(|at| {
                        grid.get(&at).into_iter().flatten().any(|&under| {
                            let face = &image.faces[under];
                            let corners: Vec<[f64; 3]> =
                                (0..4).map(|k| metres(image.corner(face, k))).collect();
                            under != n
                                && !gone[under]
                                && corners.iter().any(|&c| near(c, end))
                                && corners.iter().any(|c| c[1] < end[1] - STACKED)
                        })
                    })
            });
            if stands {
                gone[n] = false;
                found = true;
            }
        }
        if !found {
            break;
        }
    }
    let count = gone.iter().filter(|&&g| g).count();
    if count > 0 {
        image.retain_faces(|n, _| !gone[n]);
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{self, FACE, set_dword};

    /// A face over the corners (metres), a wall when it rises, tagged as stage 1's face `number`.
    fn put(image: &mut CourseImage, corners: [[f64; 3]; 4], number: u32) {
        let base = image.points.len() as u32;
        let unit = f64::from(UNIT);
        for c in corners {
            image.points.push(c.map(|v| (v * unit) as i32));
        }
        let mut face = [0u8; FACE];
        face[1] = 3;
        if corners.iter().any(|c| c[1] != corners[0][1]) {
            face[2..4].copy_from_slice(&0x80u16.to_le_bytes());
        }
        for k in 0..4 {
            set_dword(&mut face, 4 + 4 * k, base + k as u32);
        }
        image.faces.push(face);
        image.origin.resize(image.faces.len() - 1, None);
        image.origin.push(Some(Origin {
            stage: 1,
            face: number,
            kind: 3,
        }));
    }

    fn ground(image: &mut CourseImage, x: f64, number: u32) {
        put(
            image,
            [
                [x, 0.0, 0.0],
                [x + 8.0, 0.0, 0.0],
                [x, 0.0, 8.0],
                [x + 8.0, 0.0, 8.0],
            ],
            number,
        );
    }

    fn wall(image: &mut CourseImage, x: f64, z: f64, number: u32) {
        put(
            image,
            [
                [x, 3.0, z],
                [x + 6.0, 3.0, z],
                [x, 0.0, z],
                [x + 6.0, 0.0, z],
            ],
            number,
        );
    }

    #[test]
    fn a_wall_over_no_land_is_taken_and_one_standing_on_land_stays() {
        let mut image = course::tests::straight(300, 0, 0);
        image.faces.clear();
        image.origin.clear();
        ground(&mut image, 0.0, 0);
        // On the ground's edge, and 40 m out over nothing.
        wall(&mut image, 0.0, 8.0, 1);
        wall(&mut image, 0.0, 48.0, 2);
        let all: HashSet<(u32, u32)> = [(1, 0), (1, 1), (1, 2)].into();
        assert_eq!(drop_unsupported(&mut image, &all), 1);
        let left: Vec<u32> = image.origin.iter().flatten().map(|o| o.face).collect();
        assert_eq!(left, vec![0, 1]);
    }

    #[test]
    fn a_walls_upper_faces_stay_with_the_lower_ones_they_stand_on() {
        let mut image = course::tests::straight(300, 0, 0);
        image.faces.clear();
        image.origin.clear();
        ground(&mut image, 0.0, 0);
        // Three faces one over another on land, and three over none.
        for (x, first) in [(0.0, 10), (40.0, 20)] {
            for tier in 0..3u32 {
                let (low, high) = (f64::from(tier) * 5.0, f64::from(tier + 1) * 5.0);
                put(
                    &mut image,
                    [
                        [x, low, 1.0],
                        [x + 8.0, low, 1.0],
                        [x, high, 1.0],
                        [x + 8.0, high, 1.0],
                    ],
                    first + tier,
                );
            }
        }
        let candidates: HashSet<(u32, u32)> = [10, 11, 12, 20, 21, 22]
            .into_iter()
            .map(|n| (1, n))
            .collect();
        assert_eq!(drop_unsupported(&mut image, &candidates), 3);
        let left: Vec<u32> = image.origin.iter().flatten().map(|o| o.face).collect();
        assert_eq!(left, [0, 10, 11, 12]);
    }

    #[test]
    fn a_wall_that_is_no_candidate_stays_over_nothing() {
        let mut image = course::tests::straight(300, 0, 0);
        image.faces.clear();
        image.origin.clear();
        wall(&mut image, 0.0, 48.0, 2);
        assert_eq!(drop_unsupported(&mut image, &HashSet::new()), 0);
        assert_eq!(image.faces.len(), 1);
    }

    #[test]
    fn a_wall_over_a_drop_is_taken() {
        let mut image = course::tests::straight(300, 0, 0);
        image.faces.clear();
        image.origin.clear();
        // Land 30 m under the wall's foot.
        put(
            &mut image,
            [
                [0.0, -30.0, 0.0],
                [8.0, -30.0, 0.0],
                [0.0, -30.0, 8.0],
                [8.0, -30.0, 8.0],
            ],
            0,
        );
        wall(&mut image, 0.0, 4.0, 1);
        let all: HashSet<(u32, u32)> = [(1, 1)].into();
        assert_eq!(drop_unsupported(&mut image, &all), 1);
    }
}
