//! Walls of the builder's that stand on a stage's own land. The road's walls stand on the road's
//! own land; where the stage's land begins (the road's ground runs under it, and the faces the
//! stage keeps lie over it) a wall of the builder's left standing there would be a hedge or a tree
//! wall in the middle of the stage's ground. Such walls are taken away.

use super::course::{CourseImage, FACE, UNIT, is_geometry, is_ground};
use super::land::Land;
use super::maths;

/// How many places along a wall's foot are looked at (the ends and between).
const ALONG: usize = 5;
/// How many of them must stand on the stage's land for the wall to go.
const MOST_ON_STAGE: usize = 3;
/// How far from a wall's foot height, in metres, land still holds the wall.
const HOLDS: f64 = 2.0;

/// How far apart in the plan, in metres, a wall's foot and a foot that stays are the same.
const SAME_FOOT: f64 = 0.25;

fn metres(p: [i32; 3]) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

/// Takes away the walls of the builder's (`made`, by face) whose foot stands on the stage's land:
/// at least `MOST_ON_STAGE` of the `ALONG` places along the foot have a stage's level face within
/// `HOLDS` metres of the foot's height (the builder's own land running under the stage's there
/// does not hold a wall: the stage's land is the stage's, with its own walls). Returns how many
/// were taken. The walls whose feet are `staying` (two places in the plan, metres) stay: the
/// road's faces that carry on a stage's own wall, along the land that stage has beside it.
pub fn drop_on_stage_land(
    image: &mut CourseImage,
    made: &[bool],
    staying: &[[[f64; 2]; 2]],
) -> usize {
    let stays = |a: [f64; 3], b: [f64; 3]| {
        let near = |p: [f64; 3], q: [f64; 2]| maths::hypot(p[0] - q[0], p[2] - q[1]) <= SAME_FOOT;
        staying
            .iter()
            .any(|s| (near(a, s[0]) && near(b, s[1])) || (near(a, s[1]) && near(b, s[0])))
    };
    let mut stage = Land::default();
    for (_, face) in image
        .faces
        .iter()
        .enumerate()
        .filter(|(n, f)| !made[*n] && is_geometry(f))
    {
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        stage.add_face(&corners);
    }
    let mut gone = vec![false; image.faces.len()];
    for (n, face) in image.faces.iter().enumerate() {
        if !made[n] || !is_geometry(face) {
            continue;
        }
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        if Land::is_level(&corners) {
            continue;
        }
        let p: Vec<[f64; 3]> = corners.iter().map(|&c| metres(c)).collect();
        let mut order = [0, 1, 2, 3];
        order.sort_by(|&a, &b| p[a][1].total_cmp(&p[b][1]));
        let (a, b) = (p[order[0]], p[order[1]]);
        let (ex, ez) = (b[0] - a[0], b[2] - a[2]);
        if maths::hypot(ex, ez) < 1e-3 || stays(a, b) {
            continue;
        }
        let mut on_stage = 0;
        for k in 0..ALONG {
            let t = k as f64 / (ALONG - 1) as f64;
            let (x, y, z) = (a[0] + ex * t, a[1] + (b[1] - a[1]) * t, a[2] + ez * t);
            on_stage += usize::from(stage.top(x, z).is_some_and(|top| (top - y).abs() <= HOLDS));
        }
        gone[n] = on_stage >= MOST_ON_STAGE;
    }
    drop_stacked_on_gone(image, made, &mut gone);
    let count = gone.iter().filter(|&&g| g).count();
    if count > 0 {
        image.retain_faces(|n, _| !gone[n]);
    }
    count
}

/// Two corners of an upright face: an edge, its places sorted.
type Edge = [[i32; 3]; 2];

/// The two lowest and the two highest corners of an upright face (by place), as its foot and its
/// top: the foot's pair is of the lower corners, the top's of the higher.
fn foot_and_top(image: &CourseImage, face: &[u8; FACE]) -> (Edge, Edge) {
    let mut corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
    corners.sort_by_key(|c| (c[1], c[0], c[2]));
    let sorted = |a: [i32; 3], b: [i32; 3]| if a <= b { [a, b] } else { [b, a] };
    (
        sorted(corners[0], corners[1]),
        sorted(corners[2], corners[3]),
    )
}

/// Takes away the faces of the builder's wall stacked on a face that goes (a tree wall's crown
/// over its first row): a crown face has its foot at the first row's top, off the stage's land,
/// and would stand in the air over a row that is gone. A face goes when its foot is the top of
/// one that goes, and so on up the stack.
fn drop_stacked_on_gone(image: &CourseImage, made: &[bool], gone: &mut [bool]) {
    let mut tops: std::collections::HashSet<Edge> = std::collections::HashSet::new();
    let mut upright: Vec<(usize, Edge, Edge)> = Vec::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !made[n] || !is_geometry(face) {
            continue;
        }
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        if Land::is_level(&corners) {
            continue;
        }
        let (foot, top) = foot_and_top(image, face);
        if gone[n] {
            tops.insert(top);
        }
        upright.push((n, foot, top));
    }
    loop {
        let mut more = false;
        for &(n, foot, top) in &upright {
            if !gone[n] && tops.contains(&foot) {
                gone[n] = true;
                tops.insert(top);
                more = true;
            }
        }
        if !more {
            break;
        }
    }
}

/// How far above the builder's land a stage's face must lie, in metres, to be a slab over it.
const SLAB_ABOVE: f64 = 0.4;
/// How many of the five places over a face must have builder land under them.
const SLAB_PLACES: usize = 3;
/// How far above, at the most: a face higher than that is a bank or a hill, not a slab.
const SLAB_MOST: f64 = 3.0;

/// Takes away the stage's level faces that lie over the builder's land as a slab: at least
/// `SLAB_PLACES` of the places over a face (the middle and the points between it and each corner)
/// have builder land under them, from `SLAB_ABOVE` to `SLAB_MOST` metres below. A face whose middle
/// `own` says is the stage's own ground (the ground right behind a stage's joined end, which the
/// builder's land runs a row under) stays: taken, it left a hole beside the stage's road at its
/// line. Returns how many were taken.
pub fn drop_slabs(image: &mut CourseImage, made: &[bool], own: impl Fn([f64; 2]) -> bool) -> usize {
    let mut builder = Land::default();
    for (n, face) in image
        .faces
        .iter()
        .enumerate()
        .filter(|(_, f)| is_geometry(f))
    {
        if made[n] {
            let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
            builder.add_face(&corners);
        }
    }
    let mut gone = vec![false; image.faces.len()];
    for (n, face) in image.faces.iter().enumerate() {
        if made[n] || !is_ground(face) {
            continue;
        }
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        if !Land::is_level(&corners) {
            continue;
        }
        let p: Vec<[f64; 3]> = corners.iter().map(|&c| metres(c)).collect();
        let middle = [0, 1, 2].map(|i| p.iter().map(|q| q[i]).sum::<f64>() / 4.0);
        let mut over = 0;
        let mut places = vec![middle];
        places.extend(
            p.iter()
                .map(|q| [0, 1, 2].map(|i| (q[i] + middle[i]) / 2.0)),
        );
        for q in &places {
            if builder
                .top(q[0], q[2])
                .is_some_and(|top| (SLAB_ABOVE..=SLAB_MOST).contains(&(q[1] - top)))
            {
                over += 1;
            }
        }
        gone[n] = over >= SLAB_PLACES && !own([middle[0], middle[2]]);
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

    /// A face over the corners (metres) of the course, with the corner points added.
    fn add(image: &mut CourseImage, corners: [[f64; 3]; 4]) {
        let mut face = [0u8; FACE];
        face[1] = 3;
        if corners.iter().any(|c| c[1] != corners[0][1]) {
            face[2..4].copy_from_slice(&0x80u16.to_le_bytes());
        }
        for (k, c) in corners.iter().enumerate() {
            image.points.push([
                (c[0] * f64::from(UNIT)) as i32,
                (c[1] * f64::from(UNIT)) as i32,
                (c[2] * f64::from(UNIT)) as i32,
            ]);
            set_dword(&mut face, 4 + 4 * k, (image.points.len() - 1) as u32);
        }
        image.faces.push(face);
    }

    fn ground(y: f64, x0: f64, x1: f64) -> [[f64; 3]; 4] {
        [[x0, y, 0.0], [x1, y, 0.0], [x0, y, 16.0], [x1, y, 16.0]]
    }

    fn wall(x: f64) -> [[f64; 3]; 4] {
        [[x, 0.0, 2.0], [x, 6.0, 2.0], [x, 0.0, 12.0], [x, 6.0, 12.0]]
    }

    fn crown(x: f64) -> [[f64; 3]; 4] {
        [
            [x, 6.0, 2.0],
            [x, 10.0, 2.0],
            [x, 6.0, 12.0],
            [x, 10.0, 12.0],
        ]
    }

    #[test]
    fn a_wall_of_the_builders_on_the_stages_land_goes_and_one_on_its_own_land_stays() {
        let mut image = course::tests::straight(300, 0, 0);
        image.faces.clear();
        image.points.clear();
        // 0: the stage's land (x 0..8), 1: the builder's (x 8..16), 2 and 3: walls of the builder's
        // on each, 4: a wall of the stage's on its own land.
        add(&mut image, ground(0.0, 0.0, 8.0));
        add(&mut image, ground(0.0, 8.0, 16.0));
        add(&mut image, wall(4.0));
        add(&mut image, wall(12.0));
        add(&mut image, wall(5.0));
        let made = [false, true, true, true, false];
        assert_eq!(drop_on_stage_land(&mut image, &made, &[]), 1);
        assert_eq!(image.faces.len(), 4);
    }

    #[test]
    fn a_wall_that_carries_on_the_stages_own_stays_on_its_land_with_its_crown() {
        let mut image = course::tests::straight(300, 0, 0);
        image.faces.clear();
        image.points.clear();
        // The stage's land (x 0..8) with two walls of the builder's on it, each with a crown: the
        // foot of the first is one that stays.
        add(&mut image, ground(0.0, 0.0, 8.0));
        add(&mut image, wall(4.0));
        add(&mut image, crown(4.0));
        add(&mut image, wall(6.0));
        add(&mut image, crown(6.0));
        let made = [false, true, true, true, true];
        let staying = [[[4.0, 12.0], [4.0, 2.0]]];
        assert_eq!(drop_on_stage_land(&mut image, &made, &staying), 2);
        assert_eq!(image.faces.len(), 3);
    }

    #[test]
    fn a_crown_stacked_on_a_wall_that_goes_goes_with_it() {
        let mut image = course::tests::straight(300, 0, 0);
        image.faces.clear();
        image.points.clear();
        // The stage's land (x 0..8), a wall of the builder's on it with a crown over it, and a wall
        // with a crown on the builder's own land.
        add(&mut image, ground(0.0, 0.0, 8.0));
        add(&mut image, ground(0.0, 8.0, 16.0));
        add(&mut image, wall(4.0));
        add(&mut image, crown(4.0));
        add(&mut image, wall(12.0));
        add(&mut image, crown(12.0));
        let made = [false, true, true, true, true, true];
        assert_eq!(drop_on_stage_land(&mut image, &made, &[]), 2);
        assert_eq!(image.faces.len(), 4);
    }

    #[test]
    fn a_wall_on_the_stages_land_goes_though_the_builders_land_runs_under_it_too() {
        let mut image = course::tests::straight(300, 0, 0);
        image.faces.clear();
        image.points.clear();
        // The stage's land and the builder's over the same ground (x 0..8), a wall of the builder's.
        add(&mut image, ground(0.0, 0.0, 8.0));
        add(&mut image, ground(0.0, 0.0, 8.0));
        add(&mut image, wall(4.0));
        let made = [false, true, true];
        assert_eq!(drop_on_stage_land(&mut image, &made, &[]), 1);
        assert_eq!(image.faces.len(), 2);
    }

    #[test]
    fn a_stage_face_lying_a_metre_over_the_builders_land_goes_and_one_beside_it_stays() {
        let mut image = course::tests::straight(300, 0, 0);
        image.faces.clear();
        image.points.clear();
        // The builder's land (x 0..8), a stage's face a metre over it, one beside it and one 6 m up.
        add(&mut image, ground(0.0, 0.0, 8.0));
        add(&mut image, ground(1.0, 0.0, 8.0));
        add(&mut image, ground(1.0, 8.0, 16.0));
        add(&mut image, ground(6.0, 0.0, 8.0));
        let made = [true, false, false, false];
        // (The stage's own ground behind its line stays, whatever lies under it.)
        assert_eq!(drop_slabs(&mut image.clone(), &made, |_| true), 0);
        assert_eq!(drop_slabs(&mut image, &made, |_| false), 1);
        assert_eq!(image.faces.len(), 3);
    }
}
