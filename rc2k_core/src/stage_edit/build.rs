//! Building new faces for the editor: a ground face from picked or new corners, and a wall (upright
//! two-sided faces along a run of ground points, with the ground faces beside it made solid). The
//! result is a plan of what to add (`Plan`), which the session adds as one step.

use super::EditError;
use super::describe::flatness;
use super::image::{CourseImage, FaceBytes, Point, PointUsers, UNIT, is_drawn};
use super::look::{AddedFace, Look};
use super::thick_wall;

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
    /// The faces of the bands, from the ground up.
    pub faces: Vec<u32>,
    /// The two points of the lowest band's foot.
    pub foot: [u32; 2],
}

/// The foot and the head of an upright four-cornered face: its two lower corners and, over each, the
/// upper one, by their places in the face's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Upright {
    pub(super) low: [usize; 2],
    pub(super) high: [usize; 2],
}

/// The foot and head of the upright face with corners `corners` (as the face lists them: 0 to 1 and 2
/// to 3 are two opposite sides, 0 to 2 and 1 to 3 the other two). The sides that rise are the two
/// that are the shorter on the ground plan: on a steep hill a low wall's head at one end is below
/// its foot at the other, so the heights of the corners alone do not tell the foot. `None` when a
/// side that should rise does not.
pub(super) fn upright(image: &CourseImage, corners: [u32; 4]) -> Option<Upright> {
    let at = |k: usize| image.points[corners[k] as usize].map(f64::from);
    let plan = |(a, b): (usize, usize)| {
        let d = [0, 2].map(|k| at(b)[k] - at(a)[k]);
        (d[0] * d[0] + d[1] * d[1]).sqrt()
    };
    let (down, across) = ([(0, 2), (1, 3)], [(0, 1), (2, 3)]);
    let long = |sides: [(usize, usize); 2]| plan(sides[0]) + plan(sides[1]);
    let sides = if long(down) <= long(across) {
        down
    } else {
        across
    };
    let rising = sides.map(|(a, b)| if at(a)[1] < at(b)[1] { (a, b) } else { (b, a) });
    rising
        .iter()
        .all(|&(low, high)| at(low)[1] < at(high)[1])
        .then_some(Upright {
            low: rising.map(|(low, _)| low),
            high: rising.map(|(_, high)| high),
        })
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
    // Each face that stands: its lower pair of corners and its upper pair.
    let standing = |f: u32| -> Option<([u32; 2], [u32; 2])> {
        let bytes = image.faces.get(f as usize)?;
        if !is_drawn(bytes) || flatness(image, bytes).is_none_or(|share| share > FLAT_ABOVE) {
            return None;
        }
        let corners: [u32; 4] = image.corner_numbers(bytes).try_into().ok()?;
        let Upright { low, high } = upright(image, corners)?;
        Some((low.map(|k| corners[k]), high.map(|k| corners[k])))
    };
    let Some(start) = standing(face) else {
        return Err(EditError::new(
            "that face is not an upright wall (four corners, standing)",
        ));
    };
    // Each band: (face, its lower pair, its upper pair).
    let mut stack: Vec<(u32, [u32; 2], [u32; 2])> = vec![(face, start.0, start.1)];
    let next = |shared: [u32; 2], up: bool, seen: &[(u32, [u32; 2], [u32; 2])]| {
        users
            .of(shared[0])
            .iter()
            .copied()
            .filter(|&g| users.of(shared[1]).contains(&g) && !seen.iter().any(|s| s.0 == g))
            .find_map(|g| {
                let (low, high) = standing(g)?;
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
    let faces: Vec<u32> = stack.iter().map(|b| b.0).collect();
    let foot = stack[0].1;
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
        faces,
        foot,
    })
}

/// A millimetre's share of a metre, to tell two places of the plan apart.
const PLAN_MM: f64 = 1000.0;

/// The foot of an upright face: the places (metres, on the ground plan) of its two lowest corners.
/// `None` for a face that is not upright, or whose corners all lie over one place.
fn foot_of(image: &CourseImage, face: u32) -> Option<[[f64; 2]; 2]> {
    let bytes = image.faces.get(face as usize)?;
    if !is_drawn(bytes) || flatness(image, bytes).is_none_or(|share| share > FLAT_ABOVE) {
        return None;
    }
    let mut corners = image.corner_numbers(bytes);
    corners.sort_by_key(|&c| image.points[c as usize][1]);
    let plan = |c: u32| {
        let p = image.points[c as usize];
        [
            f64::from(p[0]) / f64::from(UNIT),
            f64::from(p[2]) / f64::from(UNIT),
        ]
    };
    let low = plan(*corners.first()?);
    // The next lowest corner over another place: a face's foot is an edge.
    let other = corners
        .iter()
        .map(|&c| plan(c))
        .find(|q| (q[0] - low[0]).abs() > 0.5 / PLAN_MM || (q[1] - low[1]).abs() > 0.5 / PLAN_MM)?;
    Some([low, other])
}

/// The feet of the upright `faces` strung into one line along them: where they stand, in order
/// from one end of the wall to the other (a closed wall ends where it began). `None` when some
/// face is not upright or the feet do not make one unbranched line (a wall that forks, or two
/// walls apart). The feet of end caps and fins (faces standing square across the wall) are left out.
pub fn wall_foot_line(image: &CourseImage, faces: &[u32]) -> Option<Vec<[f64; 2]>> {
    let mut edges: Vec<[[f64; 2]; 2]> = Vec::new();
    for &f in faces {
        edges.push(foot_of(image, f)?);
    }
    chain_edges(&without_caps(edges))
}

/// The longest an end cap's foot is taken to be, in metres.
const CAP_LONGEST: f64 = 5.0;
/// How far from a right angle, as the cosine of the turn, a cap's foot may lie off the wall's.
const CAP_SQUARE: f64 = 0.17;

/// `edges` (feet of upright faces) without the feet of end caps and fins: an edge with a free end
/// that stands square (within about ten degrees) across another edge it meets, and is no longer
/// than that edge nor than `CAP_LONGEST`, is not the wall's foot but a face across it. Taken away
/// one by one, so a cap on a cap goes too.
fn without_caps(mut edges: Vec<[[f64; 2]; 2]>) -> Vec<[[f64; 2]; 2]> {
    let key = |p: [f64; 2]| {
        (
            (p[0] * PLAN_MM).round() as i64,
            (p[1] * PLAN_MM).round() as i64,
        )
    };
    let length =
        |e: &[[f64; 2]; 2]| ((e[1][0] - e[0][0]).powi(2) + (e[1][1] - e[0][1]).powi(2)).sqrt();
    // An edge given twice (layers stacked on each other) counts once.
    let mut seen: Vec<((i64, i64), (i64, i64))> = Vec::new();
    edges.retain(|e| {
        let (a, b) = (key(e[0]), key(e[1]));
        let id = (a.min(b), a.max(b));
        let new = !seen.contains(&id);
        seen.push(id);
        new
    });
    loop {
        let touching = |at: (i64, i64)| {
            edges
                .iter()
                .filter(|e| key(e[0]) == at || key(e[1]) == at)
                .count()
        };
        let cap = edges.iter().position(|e| {
            // The free end is the end only this edge has; the other end is where it meets the wall.
            let (free, joined) = if touching(key(e[0])) == 1 {
                (e[0], e[1])
            } else if touching(key(e[1])) == 1 {
                (e[1], e[0])
            } else {
                return false;
            };
            let across = [joined[0] - free[0], joined[1] - free[1]];
            edges.iter().any(|w| {
                if std::ptr::eq(w, e) || (key(w[0]) != key(joined) && key(w[1]) != key(joined)) {
                    return false;
                }
                let other = if key(w[0]) == key(joined) { w[1] } else { w[0] };
                let along = [other[0] - joined[0], other[1] - joined[1]];
                let (a, b) = (length(e), length(w));
                a > 0.0
                    && b > 0.0
                    && a <= b.min(CAP_LONGEST)
                    && ((across[0] * along[0] + across[1] * along[1]) / (a * b)).abs() <= CAP_SQUARE
            })
        });
        match cap {
            Some(at) if edges.len() > 1 => {
                edges.remove(at);
            }
            _ => return edges,
        }
    }
}

/// `edges` (pairs of places in metres) strung end to end into one line, edges joined where their
/// ends lie within a millimetre; an edge given twice counts once. `None` when they do not make a
/// single line without forks.
pub fn chain_edges(edges: &[[[f64; 2]; 2]]) -> Option<Vec<[f64; 2]>> {
    let key = |p: [f64; 2]| {
        (
            (p[0] * PLAN_MM).round() as i64,
            (p[1] * PLAN_MM).round() as i64,
        )
    };
    let mut nodes: Vec<((i64, i64), [f64; 2])> = Vec::new();
    let mut node_of = |p: [f64; 2]| -> usize {
        let k = key(p);
        nodes.iter().position(|n| n.0 == k).unwrap_or_else(|| {
            nodes.push((k, p));
            nodes.len() - 1
        })
    };
    let mut joins: Vec<(usize, usize)> = Vec::new();
    for e in edges {
        let (a, b) = (node_of(e[0]), node_of(e[1]));
        let join = (a.min(b), a.max(b));
        if a != b && !joins.contains(&join) {
            joins.push(join);
        }
    }
    if joins.is_empty() {
        return None;
    }
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for &(a, b) in &joins {
        next[a].push(b);
        next[b].push(a);
    }
    if next.iter().any(|n| n.len() > 2) {
        return None;
    }
    // A line starts at an end; a closed wall has none and starts anywhere.
    let start = next.iter().position(|n| n.len() == 1).unwrap_or(0);
    let mut order = vec![start];
    let mut before = usize::MAX;
    let mut here = start;
    while let Some(&to) = next[here].iter().find(|&&n| n != before) {
        if to == start {
            order.push(start);
            break;
        }
        before = here;
        here = to;
        order.push(here);
    }
    // Every place reached once (the closing return to the start aside): one line, not several.
    let closed = order.len() > 1 && order.last() == order.first();
    let reached = order.len() - usize::from(closed);
    (reached == nodes.len()).then(|| order.iter().map(|&n| nodes[n].1).collect())
}

#[cfg(test)]
mod tests {
    use super::super::image::FACE;
    use super::super::image::tests::straight;
    use super::*;

    /// An upright face over the foot from `a` to `b` (metres on the plan), 3 m high.
    fn upright(image: &mut CourseImage, a: [f64; 2], b: [f64; 2]) -> u32 {
        let unit = f64::from(UNIT);
        let at = |p: [f64; 2], y: f64| {
            [
                (p[0] * unit) as i32,
                (y * unit) as i32,
                (p[1] * unit) as i32,
            ]
        };
        let first = image.points.len() as u32;
        image
            .points
            .extend([at(a, 3.0), at(b, 3.0), at(a, 0.0), at(b, 0.0)]);
        let mut quad = [0u8; FACE];
        for k in 0..4 {
            super::super::image::set_dword(&mut quad, 4 + 4 * k, first + k as u32);
        }
        image.faces.push(quad);
        image.faces.len() as u32 - 1
    }

    #[test]
    fn a_walls_end_caps_and_fins_do_not_change_its_foot_line() {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; super::super::image::HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        // A bent wall of three faces, a cap across each end and a fin across its middle.
        let wall = [
            upright(&mut image, [0.0, 0.0], [10.0, 0.0]),
            upright(&mut image, [10.0, 0.0], [20.0, 2.0]),
            upright(&mut image, [20.0, 2.0], [30.0, 2.0]),
        ];
        let caps = [
            upright(&mut image, [0.0, 0.0], [0.0, 3.0]),
            upright(&mut image, [30.0, 2.0], [30.0, 5.0]),
            upright(&mut image, [10.0, 0.0], [10.0, -3.0]),
        ];
        let plain = wall_foot_line(&image, &wall).unwrap();
        assert_eq!(plain.len(), 4);
        let all: Vec<u32> = wall.iter().chain(&caps).copied().collect();
        let with = wall_foot_line(&image, &all).unwrap();
        let ends = |line: &[[f64; 2]]| [line[0], line[line.len() - 1]];
        let mut a = ends(&plain);
        let mut b = ends(&with);
        a.sort_by(|p, q| p[0].total_cmp(&q[0]));
        b.sort_by(|p, q| p[0].total_cmp(&q[0]));
        assert_eq!(with.len(), 4);
        assert_eq!(a, b);
    }

    #[test]
    fn a_long_leg_at_a_right_angle_is_a_wall_not_a_cap() {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; super::super::image::HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        let faces = [
            upright(&mut image, [0.0, 0.0], [10.0, 0.0]),
            upright(&mut image, [10.0, 0.0], [10.0, 10.0]),
        ];
        assert_eq!(wall_foot_line(&image, &faces).unwrap().len(), 3);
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
            pictures: Default::default(),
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
    fn a_wall_made_of_bands_is_found_again_by_its_shared_points() {
        let (image, edge) = two_quads();
        // A wall of three bands over the edge, as a line makes it: a row of points over the edge's
        // points for each band's top, and a face between each two rows.
        let mut copy = image.clone();
        let feet: Vec<Point> = edge.iter().map(|&p| image.points[p as usize]).collect();
        let mut rows: Vec<Vec<u32>> = vec![edge.to_vec()];
        for up in [3, 5, 6] {
            let row: Vec<u32> = feet
                .iter()
                .map(|p| {
                    copy.points.push([p[0], p[1] + up * UNIT, p[2]]);
                    copy.points.len() as u32 - 1
                })
                .collect();
            rows.push(row);
        }
        for (b, texture) in [3u16, 7, 8].into_iter().enumerate() {
            let look = Look {
                kind: TWO_SIDED,
                texture,
                ..Look::default()
            };
            let corners = [rows[b + 1][0], rows[b + 1][1], rows[b][0], rows[b][1]];
            copy.faces
                .push(AddedFace::new(look, corners, None).to_bytes());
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
    fn edges_are_strung_into_one_line_in_order() {
        let e = |a: f64, b: f64| [[a, 0.0], [b, 0.0]];
        // Given out of order, one reversed, one twice.
        let line = chain_edges(&[e(2.0, 3.0), e(1.0, 0.0), e(1.0, 2.0), e(2.0, 3.0)]).unwrap();
        let xs: Vec<f64> = line.iter().map(|p| p[0]).collect();
        assert!(
            xs == [0.0, 1.0, 2.0, 3.0] || xs == [3.0, 2.0, 1.0, 0.0],
            "{xs:?}"
        );
    }

    #[test]
    fn a_closed_wall_ends_where_it_began_and_forks_or_gaps_make_no_line() {
        let p = |x: f64, z: f64| [x, z];
        let triangle = [
            [p(0.0, 0.0), p(1.0, 0.0)],
            [p(1.0, 0.0), p(1.0, 1.0)],
            [p(1.0, 1.0), p(0.0, 0.0)],
        ];
        let line = chain_edges(&triangle).unwrap();
        assert_eq!(line.len(), 4);
        assert_eq!(line[0], line[3]);
        let fork = [
            [p(0.0, 0.0), p(1.0, 0.0)],
            [p(1.0, 0.0), p(2.0, 0.0)],
            [p(1.0, 0.0), p(1.0, 1.0)],
        ];
        assert!(chain_edges(&fork).is_none());
        let apart = [[p(0.0, 0.0), p(1.0, 0.0)], [p(5.0, 0.0), p(6.0, 0.0)]];
        assert!(chain_edges(&apart).is_none());
        assert!(chain_edges(&[]).is_none());
    }
}
