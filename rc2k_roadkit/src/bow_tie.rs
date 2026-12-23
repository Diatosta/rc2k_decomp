//! Faces the game would draw half of. It draws a quad as two triangles, corners 0, 1, 2 and
//! 3, 2, 1, and shows only the side of each that faces the eye: a quad whose two triangles face
//! opposite ways (a bow-tie, as when its corners are in an order that crosses itself) has half of it
//! undrawn from any side. The builder's such faces get their corners in an order that draws all of
//! them, every corner keeping its own light and opacity.

use super::course::{CourseImage, FaceBytes, UNIT, dword, is_geometry, set_dword};
use super::inspect::Metres;

/// The kind bit of a face drawn from both sides: both its triangles show whichever way they face.
const TWO_SIDED_KIND: u8 = 0x08;
/// The least area, in square metres, a triangle has to have a way it faces.
const LEAST_AREA: f64 = 0.05;
/// The share of a triangle's normal that points up (or down) from which the triangle is taken as
/// lying down (and a face of two such is laid facing up).
const LYING: f64 = 0.5;
/// How far back, as a share of the normals' lengths, standing triangles' normals point to be
/// facing opposite ways (a fold is not a bow-tie).
const OPPOSED: f64 = 0.5;

type Vector = [f64; 3];

fn sub(a: Metres, b: Metres) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn long(a: Vector) -> f64 {
    dot(a, a).sqrt()
}

/// The normals (twice the area long) of the two triangles the game draws of a quad with these
/// corners, in the way the corners wind: 0, 1, 2 and 3, 2, 1.
fn normals(c: &[Metres; 4]) -> [Vector; 2] {
    [
        cross(sub(c[1], c[0]), sub(c[2], c[0])),
        cross(sub(c[2], c[3]), sub(c[1], c[3])),
    ]
}

/// Whether a triangle with this normal lies down (its normal is up or down more than across).
fn lies(n: Vector) -> bool {
    n[1].abs() >= LYING * long(n)
}

/// Whether two triangles of a quad face opposite ways: seen from above (they lie down) one winds
/// the other way on the plan, else the normals point more than `OPPOSED` of the way back.
fn opposed(a: Vector, b: Vector) -> bool {
    if lies(a) && lies(b) {
        a[1] * b[1] < 0.0
    } else {
        dot(a, b) < -OPPOSED * long(a) * long(b)
    }
}

/// Whether a quad with these corners (metres) is a bow-tie: its two triangles face opposite ways.
pub fn is_bow_tie(c: &[Metres; 4]) -> bool {
    let [a, b] = normals(c);
    long(a) / 2.0 >= LEAST_AREA && long(b) / 2.0 >= LEAST_AREA && opposed(a, b)
}

/// The order of a quad's corners that draws all of it, `order[k]` the old corner that becomes
/// corner `k`; none where the quad is not a bow-tie (or has a triangle with no area to speak of).
fn unfolded(c: &[Metres; 4]) -> Option<[usize; 4]> {
    if !is_bow_tie(c) {
        return None;
    }
    let [a, b] = normals(c);
    let (la, lb) = (long(a) / 2.0, long(b) / 2.0);
    // A face that lies down faces up; a standing one the way its larger triangle does.
    let toward = if lies(a) && lies(b) {
        [0.0, 1.0, 0.0]
    } else if la >= lb {
        a
    } else {
        b
    };
    let mut best: Option<(f64, usize, [usize; 4])> = None;
    for order in PERMUTATIONS {
        let moved = (0..4).filter(|&k| order[k] != k).count();
        let at: [Metres; 4] = std::array::from_fn(|k| c[order[k]]);
        let [a, b] = normals(&at);
        let drawn = (long(a) + long(b)) / 2.0;
        if opposed(a, b)
            || dot(a, toward) <= 0.0
            || dot(b, toward) <= 0.0
            || drawn < 2.0 * LEAST_AREA
        {
            continue;
        }
        // The most of the quad drawn, then the fewest corners moved.
        let better = best.is_none_or(|(area, fewer, _)| {
            drawn > area * (1.0 + 1e-9) || (drawn >= area * (1.0 - 1e-9) && moved < fewer)
        });
        if better {
            best = Some((drawn, moved, order));
        }
    }
    best.map(|(_, _, order)| order)
}

/// Every order of four corners.
const PERMUTATIONS: [[usize; 4]; 24] = {
    let mut all = [[0; 4]; 24];
    let (mut n, mut a) = (0, 0);
    while a < 4 {
        let mut b = 0;
        while b < 4 {
            let mut c = 0;
            while c < 4 {
                let mut d = 0;
                while d < 4 {
                    if a != b && a != c && a != d && b != c && b != d && c != d {
                        all[n] = [a, b, c, d];
                        n += 1;
                    }
                    d += 1;
                }
                c += 1;
            }
            b += 1;
        }
        a += 1;
    }
    all
};

/// Puts the corners of `face` in `order` (see `unfolded`), each with its light, its back's light
/// (or its first lamp colour's amount) and its second picture's opacity, and a lamp-lit face's
/// second lamp colour's amount.
fn reorder(face: &mut FaceBytes, order: [usize; 4]) {
    let old = *face;
    let lamp_lit = super::course::switches(&old) & super::course::LAMP_LIT_BIT != 0;
    for (k, &from) in order.iter().enumerate() {
        set_dword(face, 4 + 4 * k, dword(&old, 4 + 4 * from));
        face[0x14 + k] = old[0x14 + from];
        face[0x28 + k] = old[0x28 + from];
        if lamp_lit {
            face[0x2C + k] = old[0x2C + from];
        }
    }
    let opacity: [u8; 4] = std::array::from_fn(|k| old[0x22 + order[k]]);
    super::course::set_second_opacity(face, opacity);
}

/// Puts the corners of the builder's quads (`mine` says which faces) that are bow-ties in an order
/// that draws all of them. How many faces it changed.
pub fn unfold(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> usize {
    let unit = f64::from(UNIT);
    let mut count = 0;
    for n in 0..image.faces.len() {
        let face = image.faces[n];
        if !mine(n) || !is_geometry(&face) || face[0] & TWO_SIDED_KIND != 0 {
            continue;
        }
        let corners: [Metres; 4] =
            std::array::from_fn(|k| image.corner(&face, k).map(|v| f64::from(v) / unit));
        if let Some(order) = unfolded(&corners) {
            reorder(&mut image.faces[n], order);
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, HEADER};

    fn image_with(corners: [[f64; 3]; 4]) -> CourseImage {
        let unit = f64::from(UNIT);
        let mut image = CourseImage {
            header: [0; HEADER],
            points: corners
                .iter()
                .map(|c| c.map(|v| (v * unit).round() as i32))
                .collect(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        };
        let mut face = [0u8; FACE];
        face[1] = 3;
        for k in 0..4 {
            set_dword(&mut face, 4 + 4 * k, k as u32);
            face[0x14 + k] = 10 * (k as u8 + 1);
        }
        image.faces.push(face);
        image
    }

    fn drawn_area(image: &CourseImage) -> f64 {
        let unit = f64::from(UNIT);
        let c: [Metres; 4] = std::array::from_fn(|k| {
            image
                .corner(&image.faces[0], k)
                .map(|v| f64::from(v) / unit)
        });
        let [a, b] = normals(&c);
        assert!(dot(a, b) > 0.0, "{a:?} {b:?}");
        (long(a) + long(b)) / 2.0
    }

    #[test]
    fn a_quad_whose_corners_cross_is_laid_so_that_all_of_it_is_drawn() {
        // Corners 2 and 3 are on the wrong sides: the quad's ring (0, 1, 3, 2) crosses itself.
        let mut image = image_with([
            [0.0, 0.0, 0.0],
            [8.0, 0.0, 0.0],
            [8.0, 0.0, 8.0],
            [0.0, 0.0, 8.0],
        ]);
        assert_eq!(unfold(&mut image, |_| true), 1);
        assert!((drawn_area(&image) - 64.0).abs() < 1e-6);
        // Each corner keeps its light.
        for k in 0..4 {
            let id = dword(&image.faces[0], 4 + 4 * k) as usize;
            assert_eq!(image.faces[0][0x14 + k], 10 * (id as u8 + 1));
        }
        // It faces up.
        let c: [Metres; 4] = std::array::from_fn(|k| {
            image
                .corner(&image.faces[0], k)
                .map(|v| f64::from(v) / f64::from(UNIT))
        });
        assert!(normals(&c)[0][1] > 0.0);
    }

    #[test]
    fn a_quad_that_is_drawn_whole_is_left_as_it_is() {
        let mut image = image_with([
            [0.0, 0.0, 0.0],
            [8.0, 0.0, 0.0],
            [0.0, 0.0, 8.0],
            [8.0, 0.0, 8.0],
        ]);
        let before = image.faces[0];
        // Wound the other way, it is still all of it drawn.
        assert_eq!(unfold(&mut image, |_| true), 0);
        assert_eq!(image.faces[0], before);
    }

    #[test]
    fn a_face_the_stage_made_or_drawn_from_both_sides_is_left() {
        let crossed = [
            [0.0, 0.0, 0.0],
            [8.0, 0.0, 0.0],
            [8.0, 0.0, 8.0],
            [0.0, 0.0, 8.0],
        ];
        let mut image = image_with(crossed);
        assert_eq!(unfold(&mut image, |_| false), 0);
        image.faces[0][0] |= TWO_SIDED_KIND;
        assert_eq!(unfold(&mut image, |_| true), 0);
    }

    #[test]
    fn a_standing_bow_tie_keeps_the_way_its_larger_half_faces() {
        // A wall in the x-y plane with corners 2 and 3 crossed.
        let mut image = image_with([
            [0.0, 0.0, 0.0],
            [8.0, 0.0, 0.0],
            [8.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
        ]);
        let c = |image: &CourseImage| -> [Metres; 4] {
            std::array::from_fn(|k| {
                image
                    .corner(&image.faces[0], k)
                    .map(|v| f64::from(v) / f64::from(UNIT))
            })
        };
        let [a, b] = normals(&c(&image));
        let larger = if long(a) >= long(b) { a } else { b };
        assert_eq!(unfold(&mut image, |_| true), 1);
        let [a, b] = normals(&c(&image));
        assert!(dot(a, larger) > 0.0 && dot(b, larger) > 0.0);
        assert!((drawn_area(&image) - 32.0).abs() < 1e-6);
    }
}
