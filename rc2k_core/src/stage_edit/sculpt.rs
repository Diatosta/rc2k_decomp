//! Sculpting the ground: raising and lowering the points of a stage's ground within a circle on a
//! falloff curve, as proportional editing does. The rules are whole-number maths (16.16 places, 0..=1
//! weights in 16 bits), so that the same stroke gives the same points on every machine.
//!
//! Which points may move (`eligible`): those of the ground, and of the objects standing on it, but
//! not the ones a wall, a fence or (unless asked) the road shares. Which of them lie in the circle is
//! found through an `Index` of the eligible points by place; their weights come from the falloff
//! curve; `raised` and `flattened` give the new height.

use super::describe::Class;
use super::image::{CourseImage, Point, PointUsers, UNIT, is_drawn};
use super::lines::Ground;
use super::look::Look;
use std::collections::HashMap;

/// A weight of 1 (a point at the circle's centre), in 16 bits of fraction.
pub const FULL: u32 = 1 << 16;

/// The side of a cell of the index, in 16.16 units (8 m).
const CELL_SHIFT: u32 = 16 + 3;

/// The falloff curves: how much of a stroke a point takes by how near the centre it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Falloff {
    /// Eases at both ends: a rounded hill with a gentle foot.
    #[default]
    Smooth,
    /// A dome: steep at the foot, flat on top.
    Sphere,
    /// A peak: the weight falls away fast from the centre.
    Sharp,
    /// A cone: the weight falls evenly.
    Linear,
}

impl Falloff {
    pub const ALL: [Falloff; 4] = [
        Falloff::Smooth,
        Falloff::Sphere,
        Falloff::Sharp,
        Falloff::Linear,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Falloff::Smooth => "Smooth",
            Falloff::Sphere => "Sphere",
            Falloff::Sharp => "Sharp",
            Falloff::Linear => "Linear",
        }
    }

    /// The weight (0 ..= `FULL`) of a point `distance_squared` away (16.16 units, squared) from the
    /// centre of a circle of `radius` (16.16 units). 0 at the circle's edge and beyond; `FULL` at
    /// the centre.
    pub fn weight(self, distance_squared: u128, radius: i64) -> u32 {
        let radius_squared = (radius.max(0) as u128) * (radius.max(0) as u128);
        if radius_squared == 0 || distance_squared >= radius_squared {
            return 0;
        }
        // How far out, as a share of the radius (16 bits).
        let out = (((distance_squared << 32) / radius_squared).isqrt()) as u64;
        let full = u64::from(FULL);
        // How far in: 1 at the centre.
        let inside = full - out.min(full);
        let weight = match self {
            Falloff::Linear => inside,
            Falloff::Sharp => (inside * inside) >> 16,
            Falloff::Smooth => {
                let squared = (inside * inside) >> 16;
                (squared * (3 * full - 2 * inside)) >> 16
            }
            Falloff::Sphere => (full * full - out * out).isqrt(),
        };
        weight.min(full) as u32
    }
}

/// What may move besides the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    /// The faces of the road move too.
    pub road: bool,
    /// The points of walls and fences move too.
    pub walls: bool,
}

/// Which of the course's points a stroke may move: a point is eligible when a face that moves uses
/// it (ground, an object standing on it, and with `reach` the road or the walls) and none that must
/// stay (the road and the walls, unless `reach` lets them move) does. `classes` has the class of each
/// face; `gone` says which faces are taken away (they count for nothing).
pub fn eligible(
    image: &CourseImage,
    classes: &[Class],
    users: &PointUsers,
    gone: impl Fn(u32) -> bool,
    reach: Reach,
) -> Vec<bool> {
    (0..image.points.len() as u32)
        .map(|point| {
            let mut moves = false;
            for &face in users.of(point) {
                if gone(face) {
                    continue;
                }
                match classes.get(face as usize) {
                    Some(Class::Ground | Class::Object(_)) => moves = true,
                    Some(Class::Road) if reach.road => moves = true,
                    Some(Class::Road) => return false,
                    Some(Class::Wall | Class::Fence) if reach.walls => moves = true,
                    Some(Class::Wall | Class::Fence) => return false,
                    _ => {}
                }
            }
            moves
        })
        .collect()
}

/// A point found in a circle: its number and its distance from the centre, squared (16.16 units).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Near {
    pub point: u32,
    pub distance_squared: u128,
}

/// The eligible points by place, to find the ones in a circle without looking at them all.
#[derive(Clone, Debug, Default)]
pub struct Index {
    cells: HashMap<(i32, i32), Vec<u32>>,
}

impl Index {
    /// The index of the points `eligible` says yes to.
    pub fn new(points: &[Point], eligible: &[bool]) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (n, p) in points.iter().enumerate() {
            if eligible.get(n).copied().unwrap_or(false) {
                cells
                    .entry((p[0] >> CELL_SHIFT, p[2] >> CELL_SHIFT))
                    .or_default()
                    .push(n as u32);
            }
        }
        Self { cells }
    }

    /// The points within `radius` (16.16 units) of `centre` (x and z, 16.16), in the order of their
    /// numbers.
    pub fn within(&self, points: &[Point], centre: [i32; 2], radius: i32) -> Vec<Near> {
        let radius = i64::from(radius.max(0));
        let r2 = (radius as u128) * (radius as u128);
        let reach = |c: i32, k: i64| ((i64::from(c) + k) >> CELL_SHIFT) as i32;
        let mut found = Vec::new();
        for cx in reach(centre[0], -radius)..=reach(centre[0], radius) {
            for cz in reach(centre[1], -radius)..=reach(centre[1], radius) {
                for &point in self.cells.get(&(cx, cz)).into_iter().flatten() {
                    let at = points[point as usize];
                    let dx = i128::from(at[0]) - i128::from(centre[0]);
                    let dz = i128::from(at[2]) - i128::from(centre[1]);
                    let d2 = (dx * dx + dz * dz) as u128;
                    if d2 < r2 {
                        found.push(Near {
                            point,
                            distance_squared: d2,
                        });
                    }
                }
            }
        }
        found.sort_unstable_by_key(|n| n.point);
        found
    }
}

/// The points of a circle with their weights, the ones the curve gives nothing dropped.
pub fn weighted(found: &[Near], falloff: Falloff, radius: i32) -> Vec<(u32, u32)> {
    found
        .iter()
        .filter_map(|n| {
            let w = falloff.weight(n.distance_squared, i64::from(radius));
            (w > 0).then_some((n.point, w))
        })
        .collect()
}

/// A height `amount` (16.16 units, up positive) higher at weight `weight`.
pub fn raised(height: i32, weight: u32, amount: i64) -> i32 {
    let by = (i128::from(amount) * i128::from(weight)) >> 16;
    clamp(i128::from(height) + by)
}

/// A height moved towards `target` by `share` (of `FULL`) of the way, at weight `weight`.
pub fn flattened(height: i32, target: i32, weight: u32, share: u32) -> i32 {
    let part = (i128::from(weight) * i128::from(share.min(FULL))) >> 16;
    let by = ((i128::from(target) - i128::from(height)) * part) >> 16;
    clamp(i128::from(height) + by)
}

fn clamp(v: i128) -> i32 {
    v.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32
}

/// Metres as 16.16 units.
pub fn fixed(metres: f64) -> i32 {
    (metres * f64::from(UNIT))
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

/// The ground of a stage that a road line made, sculpted since, laid over `new`, the stage the road
/// line has made again: each point that only faces of the look `ground` use rises by the height the
/// old ground had over what the road line made there, at the same place. What it made is the
/// `reference` (the stage as the road line last made it) where there is one and the ground reaches
/// the place, else flat ground at height `flat` (16.16). A place the old ground did not reach is
/// left as `new` has it. Returns how many points were raised or lowered.
pub fn carry_heights(
    old: &CourseImage,
    reference: Option<&CourseImage>,
    new: &mut CourseImage,
    ground: &Look,
    flat: i32,
) -> usize {
    let is_ground = |image: &CourseImage, face: u32| {
        image
            .faces
            .get(face as usize)
            .is_some_and(|f| is_drawn(f) && Look::of(f) == *ground)
    };
    let before = Ground::new(old, |f| is_ground(old, f));
    let made = reference.map(|r| Ground::new(r, |f| is_ground(r, f)));
    let users = new.point_users();
    let unit = f64::from(UNIT);
    let mut changed = 0;
    for point in 0..new.points.len() {
        let faces = users.of(point as u32);
        if faces.is_empty() || !faces.iter().all(|&f| is_ground(new, f)) {
            continue;
        }
        let at = new.points[point];
        let Some((height, _)) = before.at(f64::from(at[0]) / unit, f64::from(at[2]) / unit) else {
            continue;
        };
        let was = made
            .as_ref()
            .and_then(|g| g.at(f64::from(at[0]) / unit, f64::from(at[2]) / unit))
            .map_or(flat, |(h, _)| fixed(h));
        let by = fixed(height) - was;
        if by != 0 {
            new.points[point][1] = clamp(i128::from(at[1]) + i128::from(by));
            changed += 1;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i32 = UNIT;

    fn weight(falloff: Falloff, from_centre: f64, radius: f64) -> u32 {
        let d = fixed(from_centre);
        falloff.weight(
            (i128::from(d) * i128::from(d)) as u128,
            i64::from(fixed(radius)),
        )
    }

    #[test]
    fn every_curve_is_full_at_the_centre_and_nothing_at_the_edge() {
        for falloff in Falloff::ALL {
            assert_eq!(weight(falloff, 0.0, 10.0), FULL, "{falloff:?}");
            assert_eq!(weight(falloff, 10.0, 10.0), 0, "{falloff:?}");
            assert_eq!(weight(falloff, 25.0, 10.0), 0, "{falloff:?}");
        }
    }

    #[test]
    fn the_curves_fall_as_they_are_named() {
        // Half way out: linear half, smooth half, sharp a quarter, the sphere's dome still high.
        let half = |f| weight(f, 5.0, 10.0);
        assert_eq!(half(Falloff::Linear), FULL / 2);
        assert_eq!(half(Falloff::Smooth), FULL / 2);
        assert_eq!(half(Falloff::Sharp), FULL / 4);
        let dome = half(Falloff::Sphere);
        assert!(dome > FULL * 85 / 100 && dome < FULL * 87 / 100, "{dome}");
        // Near the centre the smooth curve is flatter than the linear one; near the edge too.
        assert!(weight(Falloff::Smooth, 1.0, 10.0) > weight(Falloff::Linear, 1.0, 10.0));
        assert!(weight(Falloff::Smooth, 9.0, 10.0) < weight(Falloff::Linear, 9.0, 10.0));
    }

    #[test]
    fn a_curve_never_rises_going_outwards() {
        for falloff in Falloff::ALL {
            let mut last = FULL;
            for step in 0..=200 {
                let w = weight(falloff, f64::from(step) * 0.05, 10.0);
                assert!(w <= last, "{falloff:?} at {step}");
                last = w;
            }
        }
    }

    #[test]
    fn heights_are_raised_and_flattened_by_the_weight() {
        assert_eq!(raised(10 * M, FULL, i64::from(2 * M)), 12 * M);
        assert_eq!(raised(10 * M, FULL / 2, i64::from(2 * M)), 11 * M);
        assert_eq!(raised(10 * M, FULL, -i64::from(3 * M)), 7 * M);
        assert_eq!(raised(10 * M, 0, i64::from(2 * M)), 10 * M);
        assert_eq!(raised(i32::MAX, FULL, i64::from(M)), i32::MAX);
        assert_eq!(flattened(10 * M, 20 * M, FULL, FULL), 20 * M);
        assert_eq!(flattened(10 * M, 20 * M, FULL, FULL / 2), 15 * M);
        assert_eq!(
            flattened(10 * M, 20 * M, FULL / 2, FULL / 2),
            12 * M + M / 2
        );
        assert_eq!(flattened(10 * M, 0, FULL, FULL), 0);
        assert_eq!(flattened(10 * M, 20 * M, 0, FULL), 10 * M);
    }

    #[test]
    fn the_index_finds_the_eligible_points_in_the_circle_by_number() {
        let points: Vec<Point> = vec![
            [0, 0, 0],
            [3 * M, 5, 4 * M],
            [30 * M, 0, 0],
            [-6 * M, 9, -7 * M],
            [4 * M, 0, 4 * M],
            [-1, 0, 1],
        ];
        let eligible = [true, true, true, true, false, true];
        let index = Index::new(&points, &eligible);
        let found = index.within(&points, [0, 0], 8 * M);
        let numbers: Vec<u32> = found.iter().map(|n| n.point).collect();
        // Point 3 is 9.2 m away, point 2 30 m, point 4 is not eligible.
        assert_eq!(numbers, vec![0, 1, 5]);
        assert_eq!(found[1].distance_squared, 25 * (M as u128) * (M as u128));
        let all = index.within(&points, [0, 0], 40 * M);
        assert_eq!(all.len(), 5);
        // Places below zero (negative cells) are found as well.
        let low = index.within(&points, [-6 * M, -7 * M], M);
        assert_eq!(low.len(), 1);
        assert_eq!(low[0].point, 3);
    }

    #[test]
    fn weights_leave_out_the_points_that_get_nothing() {
        let near = [
            Near {
                point: 1,
                distance_squared: 0,
            },
            Near {
                point: 2,
                distance_squared: (i128::from(10 * M) * i128::from(10 * M)) as u128 - 1,
            },
        ];
        let w = weighted(&near, Falloff::Smooth, 10 * M);
        assert_eq!(w[0], (1, FULL));
        // The weight a hair inside the edge is under a thousandth: kept only if it is not 0.
        assert!(w.len() == 1 || w[1].1 < 4);
    }

    /// Two quads side by side that share two points: points 2 and 3.
    fn two_faces() -> (CourseImage, Vec<Class>, PointUsers) {
        let mut image = super::super::image::tests::straight(2, 0, 0);
        image.faces.truncate(2);
        image.points.truncate(4);
        image.points.extend([[0, 0, 8 * M], [8 * M, 0, 8 * M]]);
        for (k, p) in [2u32, 3, 4, 5].into_iter().enumerate() {
            super::super::image::set_dword_for_tests(&mut image.faces[1], 4 + 4 * k, p);
        }
        let users = image.point_users();
        (image, vec![Class::Ground, Class::Road], users)
    }

    #[test]
    fn ground_moves_and_what_the_road_shares_stays() {
        let (image, classes, users) = two_faces();
        let shared: Vec<u32> = image
            .face_points(&image.faces[0])
            .into_iter()
            .filter(|p| image.face_points(&image.faces[1]).contains(p))
            .collect();
        let none = |_| false;
        let stay = eligible(&image, &classes, &users, none, Reach::default());
        let only_ground: Vec<u32> = image
            .face_points(&image.faces[0])
            .into_iter()
            .filter(|p| !shared.contains(p))
            .collect();
        for &p in &shared {
            assert!(!stay[p as usize], "shared point {p} stays");
        }
        for &p in &only_ground {
            assert!(stay[p as usize], "ground point {p} moves");
        }
        let moving = eligible(
            &image,
            &classes,
            &users,
            none,
            Reach {
                road: true,
                walls: false,
            },
        );
        for &p in &shared {
            assert!(moving[p as usize], "with the road, {p} moves");
        }
        // A face that is taken away counts for nothing.
        let gone = eligible(&image, &classes, &users, |f| f == 1, Reach::default());
        for &p in &shared {
            assert!(gone[p as usize], "the road is away, {p} moves");
        }
    }

    #[test]
    fn walls_hold_their_points_unless_asked() {
        let (image, _, users) = two_faces();
        let classes = vec![Class::Ground, Class::Wall];
        let none = |_| false;
        let held = eligible(&image, &classes, &users, none, Reach::default());
        let with = eligible(
            &image,
            &classes,
            &users,
            none,
            Reach {
                road: false,
                walls: true,
            },
        );
        let wall_points = image.face_points(&image.faces[1]);
        assert!(wall_points.iter().all(|&p| !held[p as usize]));
        assert!(wall_points.iter().all(|&p| with[p as usize]));
    }

    #[test]
    fn a_stage_made_again_takes_the_old_ground_heights() {
        let ground = Look {
            texture: 7,
            ..Look::default()
        };
        let road = Look {
            texture: 9,
            ..Look::default()
        };
        let build = |height: i32| {
            let mut image = super::super::image::tests::straight(2, 0, 0);
            image.faces.truncate(2);
            for face in image.faces.iter_mut() {
                ground.put(face);
            }
            for p in &mut image.points[..8] {
                p[1] = height;
            }
            image
        };
        let flat = 10 * M;
        let mut old = build(flat);
        // Raise the second quad by 3 m, all four of its points.
        for p in &mut old.points[4..8] {
            p[1] += 3 * M;
        }
        let mut new = build(flat);
        // The third point of the first quad is a road's: it stays.
        road.put(&mut new.faces[0]);
        let moved = carry_heights(&old, None, &mut new, &ground, flat);
        // Quad 1 (points 4..8) is all ground in the new stage: it is 3 m up. Quad 0 is a road.
        assert_eq!(moved, 4);
        assert!(new.points[4..8].iter().all(|p| p[1] == flat + 3 * M));
        assert!(new.points[..4].iter().all(|p| p[1] == flat));
    }

    #[test]
    fn what_the_road_made_is_not_carried_as_sculpting() {
        let ground = Look {
            texture: 7,
            ..Look::default()
        };
        let build = |height: i32| {
            let mut image = super::super::image::tests::straight(2, 0, 0);
            image.faces.truncate(2);
            for face in image.faces.iter_mut() {
                ground.put(face);
            }
            for p in &mut image.points[..8] {
                p[1] = height;
            }
            image
        };
        let flat = 10 * M;
        // The road made the ground 5 m high; a sculpt raised the second quad 2 m more.
        let reference = build(flat + 5 * M);
        let mut old = build(flat + 5 * M);
        for p in &mut old.points[4..8] {
            p[1] += 2 * M;
        }
        // Made again 8 m high: only the 2 m of sculpting come along.
        let mut new = build(flat + 8 * M);
        // The first quad is a road's in the new stage, as in the test above.
        Look {
            texture: 9,
            ..Look::default()
        }
        .put(&mut new.faces[0]);
        let moved = carry_heights(&old, Some(&reference), &mut new, &ground, flat);
        assert_eq!(moved, 4);
        assert!(new.points[4..8].iter().all(|p| p[1] == flat + 10 * M));
        assert!(new.points[..4].iter().all(|p| p[1] == flat + 8 * M));
    }
}
