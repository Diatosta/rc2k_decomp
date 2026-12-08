//! Building new faces for the editor: a ground face from picked or new corners, and a wall (upright
//! two-sided faces along a run of ground points, with the ground faces beside it made solid). The
//! result is a plan of what to add (`Plan`), which the session adds as one step.

use super::EditError;
use super::describe::flatness;
use super::image::{CourseImage, FaceBytes, Point, PointUsers, UNIT, is_drawn};
use super::look::{AddedFace, Look, NO_LIGHT, NOT_DRIVEN_ON, WALL_A, WALL_B};
use super::thick_wall;
use std::collections::BTreeMap;

/// A face's kind bit that makes it two-sided (drawn from both sides, as the game's own fences are).
pub const TWO_SIDED: u8 = 8;

/// A face whose normal's height share is above this is flat ground (it faces up); below, it stands.
const FLAT_ABOVE: f64 = 0.5;

/// A corner of a new face: a point the course has, or one to be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    Point(u32),
    New(Point),
}

/// What to add: new points, new faces (their corners numbered as the course will have them) and the
/// looks the course's own faces get (the ground made solid beside a wall).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub points: Vec<Point>,
    pub faces: Vec<AddedFace>,
    /// Faces of the course whose look changes, with the look they get.
    pub looks: Vec<(u32, Look)>,
    /// What the editor tells the player about the plan (a side of a wall that is not solid).
    pub notes: Vec<String>,
}

/// The course's point nearest `at` that is within `reach` of it (both in the points' fixed
/// point), if there is one.
pub fn nearest_point(image: &CourseImage, at: Point, reach: i32) -> Option<u32> {
    let reach2 = i128::from(reach) * i128::from(reach);
    image
        .points
        .iter()
        .enumerate()
        .filter_map(|(n, p)| {
            let d2: i128 = (0..3)
                .map(|k| {
                    let d = i128::from(p[k]) - i128::from(at[k]);
                    d * d
                })
                .sum();
            (d2 <= reach2).then_some((n as u32, d2))
        })
        .min_by_key(|&(_, d2)| d2)
        .map(|(n, _)| n)
}

/// The place of a corner.
fn place(image: &CourseImage, corner: Corner) -> Result<Point, EditError> {
    match corner {
        Corner::New(p) => Ok(p),
        Corner::Point(n) => image
            .points
            .get(n as usize)
            .copied()
            .ok_or_else(|| EditError::new(format!("point {n} is not in the course"))),
    }
}

/// The height share of the normal of the first triangle of corners (0 upright, 1 flat) and its
/// sign (whether it faces up): `None` for no area.
fn facing(points: [Point; 3]) -> Option<(f64, bool)> {
    let v = |a: usize, b: usize| -> [f64; 3] {
        std::array::from_fn(|k| f64::from(points[b][k]) - f64::from(points[a][k]))
    };
    let (u, w) = (v(0, 1), v(0, 2));
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (length > 0.0).then(|| (n[1].abs() / length, n[1] > 0.0))
}

/// The corners put in the numbers the course will have for them (new points after its own).
fn numbered(
    image: &CourseImage,
    corners: &[Corner],
    plan: &mut Plan,
) -> Result<Vec<u32>, EditError> {
    let mut numbers = Vec::with_capacity(corners.len());
    for &corner in corners {
        place(image, corner)?;
        numbers.push(match corner {
            Corner::Point(n) => n,
            Corner::New(p) => {
                // A new point twice at one place is one point.
                let at = plan.points.iter().position(|q| *q == p).unwrap_or_else(|| {
                    plan.points.push(p);
                    plan.points.len() - 1
                });
                (image.points.len() + at) as u32
            }
        });
    }
    Ok(numbers)
}

/// A ground face over three or four corners given in a ring (round the edge): a triangle, or a quad
/// the game's way (its triangles are corners 0, 1, 2 and 3, 2, 1). A flat face is turned to face
/// up. `like` is a face of the stage whose lights it takes. Refused: not three or four corners, two
/// corners at one place, no area.
pub fn ground_face(
    image: &CourseImage,
    ring: &[Corner],
    look: Look,
    like: Option<&FaceBytes>,
) -> Result<Plan, EditError> {
    if !(3..=4).contains(&ring.len()) {
        return Err(EditError::new("a face has three or four corners"));
    }
    let places: Vec<Point> = ring
        .iter()
        .map(|&c| place(image, c))
        .collect::<Result<_, _>>()?;
    for (k, p) in places.iter().enumerate() {
        if places[..k].contains(p) {
            return Err(EditError::new("two corners are at one place"));
        }
    }
    let game_order = |ring: &[Corner]| -> Vec<Corner> {
        match ring {
            [a, b, c, d] => vec![*a, *b, *d, *c],
            [a, b, c] => vec![*a, *b, *c],
            _ => ring.to_vec(),
        }
    };
    let mut order = game_order(ring);
    let first: Vec<Point> = order
        .iter()
        .take(3)
        .map(|&c| place(image, c))
        .collect::<Result<_, _>>()?;
    let (flat, up) = facing([first[0], first[1], first[2]])
        .ok_or_else(|| EditError::new("the corners enclose no area"))?;
    if flat > FLAT_ABOVE && !up {
        let mut turned = ring.to_vec();
        turned.reverse();
        order = game_order(&turned);
    }
    let mut plan = Plan::default();
    let n = numbered(image, &order, &mut plan)?;
    let points = [n[0], n[1], n[2], n.get(3).copied().unwrap_or(n[2])];
    plan.faces.push(AddedFace::new(look, points, like));
    Ok(plan)
}

/// What a wall is shaped like.
#[derive(Clone, Debug, PartialEq)]
pub struct WallShape {
    /// The height, in units.
    pub height: f64,
    /// Whether the ground faces beside the run get the wall bits.
    pub solid: bool,
    /// The thickness in units; 0 is one two-sided face.
    pub thickness: f64,
    /// The texture of a thick wall's top; 0 is the wall's own.
    pub top_texture: u16,
    /// Where a thick wall stands in relation to the run.
    pub stands: thick_wall::Stands,
    /// The bands above the first one (which is `height` high, with the look's texture), from the
    /// ground up: like the game's tree walls, a stack with a picture each.
    pub bands: Vec<thick_wall::Band>,
}

/// The two flat ground faces beside the edge from point `a` to point `b` (at `from` and `to`), as
/// (left, right) of the way from `a` to `b` in the ground's plane (x, z); `Err(count)` when the edge
/// has another number of them.
fn ground_beside(
    image: &CourseImage,
    users: &PointUsers,
    a: u32,
    b: u32,
    from: Point,
    to: Point,
) -> Result<(u32, u32), usize> {
    let beside: Vec<u32> = users
        .of(a)
        .iter()
        .copied()
        .filter(|f| users.of(b).contains(f))
        .filter(|&f| {
            image.faces.get(f as usize).is_some_and(|bytes| {
                is_drawn(bytes) && flatness(image, bytes).is_some_and(|share| share > FLAT_ABOVE)
            })
        })
        .collect();
    if beside.len() != 2 {
        return Err(beside.len());
    }
    let side = |f: u32| -> f64 {
        let bytes = &image.faces[f as usize];
        let corners = image.corners(bytes);
        let (cx, cz) = corners.iter().fold((0.0, 0.0), |(x, z), c| {
            (
                x + f64::from(c[0]) / corners.len() as f64,
                z + f64::from(c[2]) / corners.len() as f64,
            )
        });
        (f64::from(to[0]) - f64::from(from[0])) * (cz - f64::from(from[2]))
            - (f64::from(to[2]) - f64::from(from[2])) * (cx - f64::from(from[0]))
    };
    Ok(if side(beside[0]) > side(beside[1]) {
        (beside[0], beside[1])
    } else {
        (beside[1], beside[0])
    })
}

/// What a texture is to the road rule of `stands_away_from_road`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// A driving surface (tarmac, gravel).
    Road,
    /// Beside the road: a verge, grass.
    Verge,
}

/// The side a wall along `run` should stand on to be away from the road: the run goes along the
/// edge of a road when, along every edge of it, the ground face on one side is road and the one on the
/// other is not (`class` says what a texture is, `None` when it cannot tell), and the same side is
/// the road all along. `Stands::Centred` when that is not so cleanly the case.
pub fn stands_away_from_road(
    image: &CourseImage,
    users: &PointUsers,
    run: &[u32],
    class: &dyn Fn(u16) -> Option<Ground>,
) -> thick_wall::Stands {
    let mut road_on_left: Option<bool> = None;
    for pair in run.windows(2) {
        let (Some(a), Some(b)) = (
            place(image, Corner::Point(pair[0])).ok(),
            place(image, Corner::Point(pair[1])).ok(),
        ) else {
            return thick_wall::Stands::Centred;
        };
        let Ok((left, right)) = ground_beside(image, users, pair[0], pair[1], a, b) else {
            return thick_wall::Stands::Centred;
        };
        let of = |f: u32| class(Look::of(&image.faces[f as usize]).texture);
        let left_is_road = match (of(left), of(right)) {
            (Some(Ground::Road), Some(Ground::Verge)) => true,
            (Some(Ground::Verge), Some(Ground::Road)) => false,
            _ => return thick_wall::Stands::Centred,
        };
        if road_on_left.is_some_and(|before| before != left_is_road) {
            return thick_wall::Stands::Centred;
        }
        road_on_left = Some(left_is_road);
    }
    match road_on_left {
        Some(true) => thick_wall::Stands::Right,
        Some(false) => thick_wall::Stands::Left,
        None => thick_wall::Stands::Centred,
    }
}

/// The most bands a wall or fence may have (the first and those above it).
pub const MOST_BANDS: usize = 1 + super::lines::MORE_BANDS;

/// The bands of an upright wall of the course, from the ground up: the look of the lowest (kind,
/// switches, texture), its height, and the bands above it.
#[derive(Clone, Debug, PartialEq)]
pub struct PickedBands {
    pub look: Look,
    pub height: f64,
    pub more: Vec<thick_wall::Band>,
    /// Whether the wall had more bands than `MOST_BANDS` and the highest were left out.
    pub cut: bool,
}

/// The bands of the wall that includes `face` (an upright face): the faces that stand on it and
/// those it stands on, as far as each shares its upper edge with the next one's lower edge (the
/// game's tree walls are such stacks: trunks, then leaves), found by the points they share. Faces
/// that lie flat or lean right over (a canopy) end the stack. Each band's height is the mean height
/// of its edges' difference.
pub fn bands_of_wall(
    image: &CourseImage,
    users: &PointUsers,
    face: u32,
) -> Result<PickedBands, EditError> {
    let standing = |f: u32| -> Option<[u32; 4]> {
        let bytes = image.faces.get(f as usize)?;
        if !is_drawn(bytes) || flatness(image, bytes).is_none_or(|share| share > FLAT_ABOVE) {
            return None;
        }
        let corners = image.corner_numbers(bytes);
        if corners.len() != 4 {
            return None;
        }
        let mut ordered = [corners[0], corners[1], corners[2], corners[3]];
        ordered.sort_by_key(|&c| image.points[c as usize][1]);
        // Lowest two, then highest two.
        (image.points[ordered[2] as usize][1] > image.points[ordered[1] as usize][1])
            .then_some(ordered)
    };
    let Some(start) = standing(face) else {
        return Err(EditError::new(
            "that face is not an upright wall (four corners, standing)",
        ));
    };
    // Each band: (face, its lower pair, its upper pair).
    let pairs = |o: [u32; 4]| ([o[0], o[1]], [o[2], o[3]]);
    let mut stack: Vec<(u32, [u32; 2], [u32; 2])> = vec![(face, pairs(start).0, pairs(start).1)];
    let next = |shared: [u32; 2], up: bool, seen: &[(u32, [u32; 2], [u32; 2])]| {
        users
            .of(shared[0])
            .iter()
            .copied()
            .filter(|&g| users.of(shared[1]).contains(&g) && !seen.iter().any(|s| s.0 == g))
            .find_map(|g| {
                let o = standing(g)?;
                let (low, high) = pairs(o);
                let (own, other) = if up { (low, high) } else { (high, low) };
                (own.contains(&shared[0]) && own.contains(&shared[1]))
                    .then_some((g, low, high, other))
            })
    };
    loop {
        let top = stack[stack.len() - 1].2;
        let Some((g, low, high, _)) = next(top, true, &stack) else {
            break;
        };
        stack.push((g, low, high));
    }
    loop {
        let bottom = stack[0].1;
        let Some((g, low, high, _)) = next(bottom, false, &stack) else {
            break;
        };
        stack.insert(0, (g, low, high));
    }
    let height_of = |(_, low, high): &(u32, [u32; 2], [u32; 2])| -> f64 {
        let y = |c: u32| f64::from(image.points[c as usize][1]);
        ((y(high[0]) + y(high[1])) - (y(low[0]) + y(low[1]))) / 2.0 / f64::from(UNIT)
    };
    let cut = stack.len() > MOST_BANDS;
    stack.truncate(MOST_BANDS);
    let look = Look::of(&image.faces[stack[0].0 as usize]);
    Ok(PickedBands {
        look,
        height: height_of(&stack[0]),
        more: stack[1..]
            .iter()
            .map(|b| thick_wall::Band {
                height: height_of(b),
                texture: Look::of(&image.faces[b.0 as usize]).texture,
            })
            .collect(),
        cut,
    })
}

/// A wall along `run`, points of the course in order (two or more): for each two neighbours a
/// two-sided upright face from the ground points up by `height` units. With `solid` the ground faces
/// on the two sides of each edge get the game's wall bits, so that a car crossing the edge meets a
/// wall (it needs a ground face on each side of the edge; an edge without is left a fence, and said
/// so in the plan's notes). `look` is the fence's: its switches are made "not driven on". With a
/// thickness the wall is a block (`thick_wall`) centred on the run: the ground bits stay on the
/// run's own edges, the middle of the block.
pub fn wall(
    image: &CourseImage,
    users: &PointUsers,
    run: &[u32],
    shape: &WallShape,
    look: Look,
) -> Result<Plan, EditError> {
    let WallShape {
        height,
        solid,
        thickness,
        top_texture,
        stands,
        bands: extra,
    } = shape.clone();
    if run.len() < 2 {
        return Err(EditError::new("a wall needs two points or more"));
    }
    if !(height.is_finite() && height > 0.0 && height < 10_000.0) {
        return Err(EditError::new("a wall's height is above 0 units"));
    }
    let bands = thick_wall::bands(height, look.texture, &extra)?;
    let ground: Vec<Point> = run
        .iter()
        .map(|&p| place(image, Corner::Point(p)))
        .collect::<Result<_, _>>()?;
    for pair in run.windows(2) {
        if pair[0] == pair[1] {
            return Err(EditError::new("a wall runs between two different points"));
        }
    }
    let mut plan = Plan::default();
    let fence_look = Look {
        kind: look.kind | TWO_SIDED,
        switches: (look.switches | NOT_DRIVEN_ON) & !(WALL_A | WALL_B),
        ..look
    };
    let unlit = |look: Look, points: [u32; 4]| AddedFace {
        lights: [NO_LIGHT; 4],
        back_lights: [NO_LIGHT; 4],
        fog: [0; 4],
        back_fog: [0; 4],
        ..AddedFace::new(look, points, None)
    };
    if thickness > 0.0 {
        let block = thick_wall::block(&ground, &bands.tops, thickness, stands)?;
        let first = image.points.len() as u32;
        plan.points.extend_from_slice(&block.points);
        let top_look = Look {
            texture: if top_texture == 0 {
                look.texture
            } else {
                top_texture
            },
            ..fence_look
        };
        for (corners, part) in &block.faces {
            let n = corners.map(|c| first + c as u32);
            let look = match part {
                thick_wall::Part::Top => top_look,
                thick_wall::Part::Side(b) | thick_wall::Part::Cap(b) => Look {
                    texture: bands.textures[*b],
                    ..fence_look
                },
            };
            plan.faces.push(unlit(look, n));
        }
    }
    // The top of each band over each ground point of the run: one new point, shared by the faces on
    // its sides; per band, a list over the run (the first band stands on the ground points).
    let mut levels: Vec<Vec<u32>> = vec![run.to_vec()];
    if thickness <= 0.0 {
        for &top in &bands.tops {
            let row: Vec<u32> = ground
                .iter()
                .map(|p| {
                    plan.points.push([p[0], p[1].saturating_add(top), p[2]]);
                    (image.points.len() + plan.points.len() - 1) as u32
                })
                .collect();
            levels.push(row);
        }
    }
    let mut bits: BTreeMap<u32, u16> = BTreeMap::new();
    for (k, pair) in run.windows(2).enumerate() {
        if thickness <= 0.0 {
            for (b, texture) in bands.textures.iter().enumerate() {
                let (below, above) = (&levels[b], &levels[b + 1]);
                let look = Look {
                    texture: *texture,
                    ..fence_look
                };
                plan.faces.push(unlit(
                    look,
                    [above[k], above[k + 1], below[k], below[k + 1]],
                ));
            }
        }
        if solid {
            match ground_beside(image, users, pair[0], pair[1], ground[k], ground[k + 1]) {
                Ok((left, right)) => {
                    *bits.entry(left).or_default() |= WALL_A;
                    *bits.entry(right).or_default() |= WALL_B;
                }
                Err(count) => {
                    plan.notes.push(format!(
                        "the edge between points {} and {} has {} ground face(s) beside it, not two: \
                         that part of the wall is a fence only",
                        pair[0], pair[1], count
                    ));
                }
            }
        }
    }
    for (face, set) in bits {
        let before = Look::of(&image.faces[face as usize]);
        let after = before.with_switches(set, 0);
        if after != before {
            plan.looks.push((face, after));
        }
        if set == WALL_A | WALL_B {
            plan.notes.push(format!(
                "ground face {face} is on both sides of the wall: it is a wall on every side"
            ));
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::super::image::{FACE, dword};
    use super::*;

    fn shape(height: f64, solid: bool) -> WallShape {
        WallShape {
            height,
            solid,
            thickness: 0.0,
            top_texture: 0,
            stands: thick_wall::Stands::Centred,
            bands: Vec::new(),
        }
    }

    fn ground_look() -> Look {
        Look {
            texture: 3,
            ..Look::default()
        }
    }

    #[test]
    fn the_nearest_point_within_reach_is_found() {
        let image = straight(2, 0, 0);
        let p = image.points[3];
        let near = [p[0] + UNIT / 10, p[1], p[2]];
        assert_eq!(nearest_point(&image, near, UNIT / 2), Some(3));
        assert_eq!(nearest_point(&image, near, UNIT / 100), None);
        assert_eq!(nearest_point(&image, [i32::MAX; 3], UNIT), None);
    }

    #[test]
    fn a_ground_face_faces_up_whichever_way_it_was_picked_round() {
        let image = straight(1, 0, 0);
        let at = |x: i32, z: i32| Corner::New([x * UNIT, 70 * UNIT, z * UNIT]);
        for ring in [
            [at(0, 0), at(5, 0), at(5, 5), at(0, 5)],
            [at(0, 5), at(5, 5), at(5, 0), at(0, 0)],
        ] {
            let plan = ground_face(&image, &ring, ground_look(), None).unwrap();
            assert_eq!(plan.points.len(), 4);
            let face = &plan.faces[0];
            assert!(!face.is_triangle());
            // The first triangle's normal points up whichever way round the ring was picked.
            let mut copy = image.clone();
            copy.points.extend_from_slice(&plan.points);
            let bytes = face.to_bytes();
            let c = copy.corners(&bytes);
            let (u, w): (Vec<i64>, Vec<i64>) = (
                (0..3)
                    .map(|k| i64::from(c[1][k]) - i64::from(c[0][k]))
                    .collect(),
                (0..3)
                    .map(|k| i64::from(c[2][k]) - i64::from(c[0][k]))
                    .collect(),
            );
            assert!(u[2] * w[0] - u[0] * w[2] > 0, "faces down");
        }
    }

    #[test]
    fn a_face_takes_existing_points_and_makes_new_ones_once() {
        let image = straight(2, 0, 0);
        let n = image.points.len() as u32;
        let new = Corner::New([40 * UNIT, 50 * UNIT, 40 * UNIT]);
        let plan = ground_face(
            &image,
            &[Corner::Point(0), Corner::Point(1), new],
            ground_look(),
            None,
        )
        .unwrap();
        assert_eq!(plan.points.len(), 1);
        assert!(plan.faces[0].is_triangle());
        assert!(plan.faces[0].points.contains(&n));
        assert!(plan.faces[0].points.contains(&0));
        for bad in [
            vec![Corner::Point(0), Corner::Point(1)],
            vec![Corner::Point(0), Corner::Point(1), Corner::Point(1)],
            vec![Corner::Point(0), Corner::Point(1), Corner::Point(9999)],
            vec![Corner::Point(0); 5],
        ] {
            assert!(ground_face(&image, &bad, ground_look(), None).is_err());
        }
        // Three corners in a line enclose nothing.
        let line = [0, 1, 2].map(|k| Corner::New([k * UNIT, 50 * UNIT, 0]));
        assert!(ground_face(&image, &line, ground_look(), None).is_err());
    }

    /// Two ground quads side by side (x 0 .. 8 and 8 .. 16, z 0 .. 8), the points of their shared
    /// edge found by their places.
    fn two_quads() -> (CourseImage, [u32; 2]) {
        let at = |x: i32, z: i32| [x * UNIT, 10 * UNIT, -z * UNIT];
        let mut image = CourseImage {
            header: [0; super::super::image::HEADER],
            points: vec![at(0, 0), at(8, 0), at(0, 8), at(8, 8), at(16, 0), at(16, 8)],
            faces: Vec::new(),
        };
        for corners in [[0u32, 1, 2, 3], [1, 4, 3, 5]] {
            let mut face = [0u8; FACE];
            for (k, p) in corners.iter().enumerate() {
                face[4 + 4 * k..8 + 4 * k].copy_from_slice(&p.to_le_bytes());
            }
            face[1] = 3;
            image.faces.push(face);
        }
        (image, [1, 3])
    }

    #[test]
    fn a_wall_along_a_road_edge_stands_away_from_the_road() {
        let (mut image, edge) = two_quads();
        for (face, texture) in [(0, 6), (1, 5)] {
            let look = Look {
                texture,
                ..ground_look()
            };
            look.put(&mut image.faces[face]);
        }
        let users = image.point_users();
        let class = |t: u16| match t {
            5 => Some(Ground::Road),
            6 => Some(Ground::Verge),
            _ => None,
        };
        // Walking from point 1 to point 3 the road (face 1, x above 8) is on the left.
        assert_eq!(
            stands_away_from_road(&image, &users, &edge, &class),
            thick_wall::Stands::Right
        );
        let back = [edge[1], edge[0]];
        assert_eq!(
            stands_away_from_road(&image, &users, &back, &class),
            thick_wall::Stands::Left
        );
        // Not told apart, or no ground on both sides: centred.
        assert_eq!(
            stands_away_from_road(&image, &users, &edge, &|_| None),
            thick_wall::Stands::Centred
        );
        assert_eq!(
            stands_away_from_road(&image, &users, &[0, 2], &class),
            thick_wall::Stands::Centred
        );
    }

    #[test]
    fn a_wall_made_of_bands_is_found_again_by_its_shared_points() {
        let (image, edge) = two_quads();
        let users = image.point_users();
        let shape = WallShape {
            bands: vec![
                thick_wall::Band {
                    height: 2.0,
                    texture: 7,
                },
                thick_wall::Band {
                    height: 1.5,
                    texture: 8,
                },
            ],
            ..shape(3.0, false)
        };
        let plan = wall(&image, &users, &edge, &shape, ground_look()).unwrap();
        // Three bands, each a face between rows of points.
        assert_eq!(plan.faces.len(), 3);
        assert_eq!(plan.points.len(), 6);
        let mut copy = image.clone();
        copy.points.extend_from_slice(&plan.points);
        for f in &plan.faces {
            copy.faces.push(f.to_bytes());
        }
        let users = copy.point_users();
        // Picking the middle band finds all three, ground up.
        let middle = (image.faces.len() + 1) as u32;
        let found = bands_of_wall(&copy, &users, middle).unwrap();
        assert!((found.height - 3.0).abs() < 1e-6);
        assert_eq!(found.more.len(), 2);
        assert_eq!(
            found.more.iter().map(|b| b.texture).collect::<Vec<_>>(),
            vec![7, 8]
        );
        assert!(!found.cut);
        // Ground is not a wall.
        assert!(bands_of_wall(&copy, &users, 0).is_err());
    }

    #[test]
    fn a_wall_is_upright_two_sided_faces_over_the_run_and_marks_the_ground_beside_it() {
        let (image, edge) = two_quads();
        let users = image.point_users();
        let plan = wall(&image, &users, &edge, &shape(3.0, true), ground_look()).unwrap();
        assert_eq!(plan.points.len(), 2);
        assert_eq!(plan.faces.len(), 1);
        let fence = plan.faces[0];
        assert_eq!(fence.look.kind & TWO_SIDED, TWO_SIDED);
        assert_eq!(fence.look.switches & NOT_DRIVEN_ON, NOT_DRIVEN_ON);
        // Its ground corners are the run's points; its tops are 3 units above them.
        assert_eq!(&fence.points[2..], &edge);
        let n = image.points.len() as u32;
        assert_eq!(&fence.points[..2], &[n, n + 1]);
        assert_eq!(plan.points[0][1], 13 * UNIT);
        // The two ground faces got one wall bit each, the two different ones.
        assert_eq!(plan.looks.len(), 2);
        let bits: Vec<u16> = plan.looks.iter().map(|(_, l)| l.switches & 0xC00).collect();
        assert!(bits.contains(&WALL_A) && bits.contains(&WALL_B), "{bits:?}");
        assert!(plan.notes.is_empty());
        // Without solid: the fence only.
        let fence_only = wall(&image, &users, &edge, &shape(3.0, false), ground_look()).unwrap();
        assert!(fence_only.looks.is_empty());
        // The picked side does not depend on the order of the run's points.
        let back = wall(
            &image,
            &users,
            &[edge[1], edge[0]],
            &shape(3.0, true),
            ground_look(),
        )
        .unwrap();
        let by_face = |p: &Plan, f: u32| p.looks.iter().find(|(n, _)| *n == f).unwrap().1.switches;
        assert_ne!(by_face(&plan, 0), by_face(&back, 0));
    }

    #[test]
    fn a_wall_along_an_edge_without_ground_on_both_sides_is_a_fence_and_says_so() {
        let (image, _) = two_quads();
        let users = image.point_users();
        // The outer edge of the first quad has one face beside it.
        let plan = wall(&image, &users, &[0, 2], &shape(2.0, true), ground_look()).unwrap();
        assert_eq!(plan.faces.len(), 1);
        assert!(plan.looks.is_empty());
        assert_eq!(plan.notes.len(), 1);
        assert!(plan.notes[0].contains("fence only"));
    }

    #[test]
    fn a_thick_wall_is_a_block_with_its_own_top_and_the_same_wall_bits() {
        let image = straight(2, 0, 0);
        let users = image.point_users();
        let run = [0, 1, 2];
        let thin = wall(&image, &users, &run, &shape(3.0, true), ground_look()).unwrap();
        let thick_shape = WallShape {
            thickness: 2.0,
            top_texture: 9,
            ..shape(3.0, true)
        };
        let thick = wall(&image, &users, &run, &thick_shape, ground_look()).unwrap();
        // Two pieces: 2 sides and a top each, and two caps; 4 points for each point of the run.
        assert_eq!(thick.faces.len(), 2 * 3 + 2);
        assert_eq!(thick.points.len(), 12);
        assert_eq!(thick.looks, thin.looks);
        let tops = thick.faces.iter().filter(|f| f.look.texture == 9).count();
        assert_eq!(tops, 2);
    }

    #[test]
    fn a_wall_beside_its_run_keeps_the_same_wall_bits_on_the_run() {
        let image = straight(2, 0, 0);
        let users = image.point_users();
        let run = [0, 1, 2];
        let centred = WallShape {
            thickness: 2.0,
            ..shape(3.0, true)
        };
        let beside = WallShape {
            stands: thick_wall::Stands::Left,
            ..centred.clone()
        };
        let a = wall(&image, &users, &run, &centred, ground_look()).unwrap();
        let b = wall(&image, &users, &run, &beside, ground_look()).unwrap();
        assert_eq!(a.looks, b.looks);
        assert_ne!(a.points, b.points);
        // The run's places are on the block's inner face: the lower right corners are the run.
        for (k, &p) in run.iter().enumerate() {
            assert_eq!(b.points[4 * k + 2], image.points[p as usize]);
        }
    }

    #[test]
    fn a_wall_runs_through_several_points_sharing_its_tops() {
        let image = straight(3, 0, 0);
        let users = image.point_users();
        let run = [0, 1, 3];
        let plan = wall(&image, &users, &run, &shape(2.0, false), ground_look()).unwrap();
        assert_eq!(plan.points.len(), 3, "one top for each point of the run");
        assert_eq!(plan.faces.len(), 2);
        assert_eq!(plan.faces[0].points[1], plan.faces[1].points[0]);
        for bad in [
            (vec![0], 2.0),
            (vec![0, 0], 2.0),
            (vec![0, 1], 0.0),
            (vec![0, 1], f64::NAN),
            (vec![0, 9999], 2.0),
        ] {
            assert!(wall(&image, &users, &bad.0, &shape(bad.1, false), ground_look()).is_err());
        }
        // Everything it makes is addable as the course will number it.
        let mut copy = image.clone();
        copy.points.extend_from_slice(&plan.points);
        assert!(plan.faces.iter().all(|f| {
            f.points.iter().all(|&p| (p as usize) < copy.points.len())
                && dword(&f.to_bytes(), 4) == f.points[0]
        }));
    }
}
