//! Where a stage's drawn faces lie on top of each other: two faces that are nearly in one plane
//! and share more than a sliver of area. The game draws them with a depth test, so where they
//! come within the depth buffer's resolution of each other the two pictures fight and flicker
//! (z-fighting), and the one underneath is wasted work at best. The stage editor shows them in
//! magenta; they are found from the faces and points of the course image alone.
//!
//! Faces are taken as triangles (a quad's two). Two triangles of different faces overlap when they
//! face the same way, every corner of each lies within `Rules::separation` of the other's plane,
//! and the part of the plane they share is at least `Rules::smallest_area` for the two faces
//! together. Faces back to back (facing opposite ways, as the two sides of a fence) are not
//! looked at: one of them is always culled.

use super::gaps::{Metres, cross, dot, face_metres, length, sub, triangles};
use super::image::CourseImage;
use std::collections::HashMap;

/// How far every corner of a triangle may lie from the plane of the one it overlaps, in metres.
/// The game's depth buffer separates surfaces a few centimetres apart at the distances the
/// stage editor and the car look from, so a pair nearer than this may flicker.
pub const SEPARATION: f64 = 0.05;

/// The least a pair's normals must agree (their dot product, so about 11 degrees): faces
/// crossing at a steeper angle only touch along a line.
pub const LEAST_AGREEMENT: f64 = 0.98;

/// The least area two faces share to count as overlapping, in square metres (a sliver along a
/// shared edge is only rounding).
pub const SMALLEST_AREA: f64 = 0.1;

/// The least area of a triangle that has a plane to compare, in square metres.
const LEAST_TRIANGLE: f64 = 1e-6;

/// The side of a cell of the grid the triangles are kept in, in metres.
const GRID: f64 = 4.0;

/// The distances the overlap finder works with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// How far a corner may lie from the other triangle's plane, in metres.
    pub separation: f64,
    /// The least dot product of the two triangles' unit normals.
    pub agreement: f64,
    /// The least shared area of two faces, in square metres.
    pub smallest_area: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            separation: SEPARATION,
            agreement: LEAST_AGREEMENT,
            smallest_area: SMALLEST_AREA,
        }
    }
}

/// Two faces lying on each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlap {
    /// The face of the pair with the lower number (drawn first, as a rule).
    pub lower: u32,
    /// The face with the higher number: the one to take away to clean the pair.
    pub upper: u32,
    /// The area they share, in square metres.
    pub area: f64,
    /// The middle of the shared part, in metres.
    pub at: Metres,
}

struct Triangle {
    face: u32,
    corners: [Metres; 3],
    normal: Metres,
    low: Metres,
    high: Metres,
}

fn triangle_of(face: u32, corners: [Metres; 3]) -> Option<Triangle> {
    let n = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
    let double_area = length(n);
    if double_area * 0.5 < LEAST_TRIANGLE {
        return None;
    }
    let normal = n.map(|v| v / double_area);
    let low = std::array::from_fn(|k| corners.iter().map(|c| c[k]).fold(f64::MAX, f64::min));
    let high = std::array::from_fn(|k| corners.iter().map(|c| c[k]).fold(f64::MIN, f64::max));
    Some(Triangle {
        face,
        corners,
        normal,
        low,
        high,
    })
}

impl Triangle {
    /// How far a point lies from this triangle's plane (absolute).
    fn off_plane(&self, p: Metres) -> f64 {
        dot(self.normal, sub(p, self.corners[0])).abs()
    }
}

/// A cell's number, its two coordinates side by side.
fn cell_key(x: i32, z: i32) -> u64 {
    (u64::from(x as u32) << 32) | u64::from(z as u32)
}

fn cell_of(x: f64, z: f64) -> (i32, i32) {
    ((x / GRID).floor() as i32, (z / GRID).floor() as i32)
}

/// The area and middle (in metres, on the plane of `a`) that two triangles share, or `None`
/// when they are not near-coplanar facing one way.
fn shared(a: &Triangle, b: &Triangle, rules: &Rules) -> Option<(f64, Metres)> {
    if dot(a.normal, b.normal) < rules.agreement {
        return None;
    }
    if b.corners.iter().any(|&c| a.off_plane(c) > rules.separation)
        || a.corners.iter().any(|&c| b.off_plane(c) > rules.separation)
    {
        return None;
    }
    // Both are laid on the plane of `a`, dropping its steepest axis, and `b` is clipped by `a`.
    let drop = (0..3)
        .max_by(|&i, &j| a.normal[i].abs().total_cmp(&a.normal[j].abs()))
        .unwrap_or(1);
    let (u, v) = match drop {
        0 => (1, 2),
        1 => (2, 0),
        _ => (0, 1),
    };
    let flat = |p: Metres| [p[u], p[v]];
    let clip: Vec<[f64; 2]> = a.corners.iter().map(|&p| flat(p)).collect();
    let mut shape: Vec<[f64; 2]> = b.corners.iter().map(|&p| flat(p)).collect();
    let turn = signed_area(&clip).signum();
    if turn == 0.0 {
        return None;
    }
    for k in 0..3 {
        let (from, to) = (clip[k], clip[(k + 1) % 3]);
        let inside = |p: [f64; 2]| {
            turn * ((to[0] - from[0]) * (p[1] - from[1]) - (to[1] - from[1]) * (p[0] - from[0]))
                >= 0.0
        };
        let input = std::mem::take(&mut shape);
        for (i, &p) in input.iter().enumerate() {
            let q = input[(i + 1) % input.len()];
            match (inside(p), inside(q)) {
                (true, true) => shape.push(q),
                (true, false) => shape.push(crossing(p, q, from, to)),
                (false, true) => {
                    shape.push(crossing(p, q, from, to));
                    shape.push(q);
                }
                (false, false) => {}
            }
        }
        if shape.len() < 3 {
            return None;
        }
    }
    let plane_area = signed_area(&shape).abs();
    let area = plane_area / a.normal[drop].abs();
    let n = shape.len() as f64;
    let mid = [
        shape.iter().map(|p| p[0]).sum::<f64>() / n,
        shape.iter().map(|p| p[1]).sum::<f64>() / n,
    ];
    // The height over the middle on the plane of `a`.
    let mut at = [0.0; 3];
    at[u] = mid[0];
    at[v] = mid[1];
    let base = a.corners[0];
    let along = a.normal[u] * (at[u] - base[u]) + a.normal[v] * (at[v] - base[v]);
    at[drop] = base[drop] - along / a.normal[drop];
    Some((area, at))
}

fn signed_area(polygon: &[[f64; 2]]) -> f64 {
    let n = polygon.len();
    (0..n)
        .map(|i| {
            let (p, q) = (polygon[i], polygon[(i + 1) % n]);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum::<f64>()
        * 0.5
}

/// Where the segment `p q` crosses the line `from to`.
fn crossing(p: [f64; 2], q: [f64; 2], from: [f64; 2], to: [f64; 2]) -> [f64; 2] {
    let side =
        |r: [f64; 2]| (to[0] - from[0]) * (r[1] - from[1]) - (to[1] - from[1]) * (r[0] - from[0]);
    let (sp, sq) = (side(p), side(q));
    let t = if sp == sq { 0.0 } else { sp / (sp - sq) };
    [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]
}

/// The pairs of faces among `faces` lying on each other, whose shared part's middle is within
/// `radius` metres of `centre` on the plan; `faces` should reach a little further than `radius`
/// (as `gaps::faces_near` gives them) so that the neighbours are known. In order of the upper
/// face's number, then the lower's.
pub fn overlaps(
    image: &CourseImage,
    centre: (f64, f64),
    radius: f64,
    faces: &[u32],
) -> Vec<Overlap> {
    overlaps_with(image, centre, radius, faces, Rules::default())
}

/// `overlaps` with distances of its own.
pub fn overlaps_with(
    image: &CourseImage,
    centre: (f64, f64),
    radius: f64,
    faces: &[u32],
    rules: Rules,
) -> Vec<Overlap> {
    let mut all: Vec<Triangle> = Vec::new();
    for &face in faces {
        let corners = face_metres(image, face);
        all.extend(
            triangles(&corners)
                .into_iter()
                .filter_map(|t| triangle_of(face, t)),
        );
    }
    // Each triangle is entered under every cell its box reaches; sorted, a cell's triangles are
    // one run.
    let mut entries: Vec<(u64, u32)> = Vec::new();
    for (i, t) in all.iter().enumerate() {
        let (x0, z0) = cell_of(t.low[0] - rules.separation, t.low[2] - rules.separation);
        let (x1, z1) = cell_of(t.high[0] + rules.separation, t.high[2] + rules.separation);
        for x in x0..=x1 {
            for z in z0..=z1 {
                entries.push((cell_key(x, z), i as u32));
            }
        }
    }
    entries.sort_unstable();
    let mut pairs: HashMap<(u32, u32), (f64, Metres)> = HashMap::new();
    for run in entries.chunk_by(|a, b| a.0 == b.0) {
        for (n, &(key, i)) in run.iter().enumerate() {
            for &(_, j) in &run[n + 1..] {
                let (i, j) = (i as usize, j as usize);
                let (a, b) = (&all[i], &all[j]);
                if a.face == b.face {
                    continue;
                }
                // A pair that shares several cells is looked at in the first cell both reach.
                let first = cell_of(
                    a.low[0].max(b.low[0]) - rules.separation,
                    a.low[2].max(b.low[2]) - rules.separation,
                );
                if cell_key(first.0, first.1) != key {
                    continue;
                }
                let apart = (0..3).any(|k| {
                    a.low[k] > b.high[k] + rules.separation
                        || b.low[k] > a.high[k] + rules.separation
                });
                if apart {
                    continue;
                }
                let Some((area, at)) = shared(a, b, &rules) else {
                    continue;
                };
                let pair = (a.face.min(b.face), a.face.max(b.face));
                let entry = pairs.entry(pair).or_insert((0.0, [0.0; 3]));
                entry.1 = std::array::from_fn(|k| entry.1[k] + at[k] * area);
                entry.0 += area;
            }
        }
    }
    let mut out: Vec<Overlap> = pairs
        .into_iter()
        .filter(|&(_, (area, _))| area >= rules.smallest_area)
        .map(|((lower, upper), (area, sum))| Overlap {
            lower,
            upper,
            area,
            at: sum.map(|v| v / area),
        })
        .filter(|o| {
            let (dx, dz) = (o.at[0] - centre.0, o.at[2] - centre.1);
            dx * dx + dz * dz <= radius * radius
        })
        .collect();
    out.sort_by_key(|o| (o.upper, o.lower));
    out
}

#[cfg(test)]
mod tests {
    use super::super::image::{FACE, UNIT, set_dword_for_tests as set_dword};
    use super::*;

    /// A course with one quad per entry: x0, z0, x1, z1 (metres) at a height and a slope in y per
    /// metre of x, corners in the game's order, wound to face up when `up`.
    fn course(quads: &[([f64; 4], f64, f64, bool)]) -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; super::super::image::HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        for &([x0, z0, x1, z1], y, slope, up) in quads {
            let at = |x: f64, z: f64| -> [i32; 3] {
                [x, y + slope * x, z].map(|v| (v * f64::from(UNIT)) as i32)
            };
            let base = image.points.len() as u32;
            // A quad's corners run 0, 1, 2, 3 over a z-row then the next; flipped to face down.
            let corners = if up {
                [at(x0, z0), at(x1, z0), at(x0, z1), at(x1, z1)]
            } else {
                [at(x0, z0), at(x0, z1), at(x1, z0), at(x1, z1)]
            };
            image.points.extend(corners);
            let mut quad = [0u8; FACE];
            quad[1] = 3;
            for k in 0..4 {
                set_dword(&mut quad, 4 + 4 * k, base + k as u32);
            }
            image.faces.push(quad);
        }
        image
    }

    fn find(image: &CourseImage) -> Vec<Overlap> {
        let all: Vec<u32> = (0..image.faces.len() as u32).collect();
        overlaps(image, (0.0, 0.0), 100.0, &all)
    }

    #[test]
    fn a_quad_laid_on_another_overlaps_it_with_the_whole_area() {
        let image = course(&[
            ([0.0, 0.0, 8.0, 4.0], 10.0, 0.0, true),
            ([0.0, 0.0, 8.0, 4.0], 10.01, 0.0, true),
        ]);
        let found = find(&image);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].lower, found[0].upper), (0, 1));
        assert!((found[0].area - 32.0).abs() < 1e-6, "{}", found[0].area);
        assert!((found[0].at[0] - 4.0).abs() < 0.3 && (found[0].at[2] - 2.0).abs() < 0.3);
    }

    #[test]
    fn a_half_overlap_has_the_shared_half() {
        let image = course(&[
            ([0.0, 0.0, 8.0, 4.0], 10.0, 0.0, true),
            ([4.0, 0.0, 12.0, 4.0], 10.0, 0.0, true),
        ]);
        let found = find(&image);
        assert_eq!(found.len(), 1);
        assert!((found[0].area - 16.0).abs() < 1e-6, "{}", found[0].area);
        assert!((found[0].at[0] - 6.0).abs() < 0.3);
    }

    #[test]
    fn neighbours_faces_far_apart_and_back_to_back_faces_do_not() {
        let neighbours = course(&[
            ([0.0, 0.0, 8.0, 4.0], 10.0, 0.0, true),
            ([8.0, 0.0, 16.0, 4.0], 10.0, 0.0, true),
        ]);
        assert!(find(&neighbours).is_empty());
        let apart = course(&[
            ([0.0, 0.0, 8.0, 4.0], 10.0, 0.0, true),
            ([0.0, 0.0, 8.0, 4.0], 10.5, 0.0, true),
        ]);
        assert!(find(&apart).is_empty());
        let back_to_back = course(&[
            ([0.0, 0.0, 8.0, 4.0], 10.0, 0.0, true),
            ([0.0, 0.0, 8.0, 4.0], 10.0, 0.0, false),
        ]);
        assert!(find(&back_to_back).is_empty());
    }

    #[test]
    fn faces_crossing_at_an_angle_do_not_overlap_but_a_slight_slope_does() {
        // The second slopes 1 in 2: they cross along a line.
        let crossing = course(&[
            ([0.0, 0.0, 8.0, 4.0], 0.0, 0.0, true),
            ([0.0, 0.0, 8.0, 4.0], 0.0, 0.5, true),
        ]);
        assert!(find(&crossing).is_empty());
        // Both slope the same, one a little over the other: a pair.
        let sloped = course(&[
            ([0.0, 0.0, 8.0, 4.0], 0.0, 0.1, true),
            ([0.0, 0.0, 8.0, 4.0], 0.02, 0.1, true),
        ]);
        assert_eq!(find(&sloped).len(), 1);
    }

    #[test]
    fn only_overlaps_within_the_radius_are_found_and_a_sliver_is_not() {
        let image = course(&[
            ([100.0, 0.0, 108.0, 4.0], 10.0, 0.0, true),
            ([100.0, 0.0, 108.0, 4.0], 10.0, 0.0, true),
            ([0.0, 0.0, 8.0, 4.0], 10.0, 0.0, true),
            ([7.99, 0.0, 16.0, 4.0], 10.0, 0.0, true),
        ]);
        let all: Vec<u32> = (0..4).collect();
        assert!(overlaps(&image, (0.0, 0.0), 30.0, &all).is_empty());
        let far = overlaps(&image, (104.0, 2.0), 30.0, &all);
        assert_eq!(far.len(), 1);
        assert_eq!((far[0].lower, far[0].upper), (0, 1));
    }

    /// A measuring run over the game's own stages (`RC2K_LEVELS=<install>/files/levels cargo test
    /// --release -p rc2k_core measure_the_game_stages -- --ignored --nocapture`): how many pairs
    /// each stage has, for three separations, and the first few of the default.
    #[test]
    #[ignore = "needs the game's files"]
    fn measure_the_game_stages() {
        use crate::files::packed;
        let Ok(dir) = std::env::var("RC2K_LEVELS") else {
            return;
        };
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        names.sort();
        let (mut total, mut stages) = (0, 0);
        for path in names {
            let Ok(file) = std::fs::read(path.join("CDAT00C.SQ")) else {
                continue;
            };
            let words = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
            let mut buffer = file.clone();
            buffer.resize(words * 4 + file.len() + 64, 0);
            let Ok(out) = packed::unpack(&mut buffer, file.len()) else {
                continue;
            };
            buffer.truncate(out);
            let Ok(image) = CourseImage::parse(&buffer) else {
                continue;
            };
            let all: Vec<u32> = (0..image.faces.len() as u32).collect();
            let mut line = format!(
                "{:?}: {} faces",
                path.file_name().unwrap(),
                image.faces.len()
            );
            for separation in [0.02, SEPARATION, 0.15] {
                let rules = Rules {
                    separation,
                    ..Rules::default()
                };
                let begun = std::time::Instant::now();
                let found = overlaps_with(&image, (0.0, 0.0), f64::INFINITY, &all, rules);
                line += &format!(
                    " | {separation}: {} ({} ms)",
                    found.len(),
                    begun.elapsed().as_millis()
                );
                if separation == SEPARATION {
                    total += found.len();
                    for o in found.iter().take(3) {
                        let f = |n: u32| {
                            let b = &image.faces[n as usize];
                            format!(
                                "{n} type {} tex {:02x}{:02x} sw {:04x}",
                                b[0],
                                b[0x31],
                                b[0x30],
                                super::super::image::switches(b)
                            )
                        };
                        line += &format!(
                            "\n    {} over {} ({:.2} m2 at {:.0} {:.1} {:.0})",
                            f(o.upper),
                            f(o.lower),
                            o.area,
                            o.at[0],
                            o.at[1],
                            o.at[2]
                        );
                    }
                }
            }
            println!("{line}");
            stages += 1;
        }
        println!("{stages} stages, {total} pairs at the default");
    }
}
