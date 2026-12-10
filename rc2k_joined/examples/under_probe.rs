//! Counts the builder's land that lies under the stages' own land (a measuring tool): builds each
//! target from the game's files recorded as `<dir>/<key with / as __>` and the mod's joins files,
//! and prints, per target, the faces of the builder's that have land of a stage over them on the
//! plan (within `MOST_UNDER` metres above), and the area of the plan they lie under it.
//! usage: under_probe <record dir> <mod programs dir> [target]
//! With `LIST=1` each such face is printed with its under-area and the depth.
#![allow(
    clippy::disallowed_methods,
    clippy::type_complexity,
    clippy::needless_range_loop,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::doc_entries;
use rc2k_joined::inspect::{self, Class};
use rc2k_joined::land::Land;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};
use rc2k_joined::stitch::MOST_UNDER;
use std::collections::HashMap;

/// The share of a metre square under which an overlap is not counted.
const LEAST_AREA: f64 = 0.02;
/// The side of a cell of the plan the stage's triangles are kept in, in metres.
const CELL: f64 = 8.0;

struct Files {
    record: String,
    programs: String,
}

impl Source for Files {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        let path = if key == JOINS_FILE {
            format!("{}/joins.toml", self.programs)
        } else if let Some(name) = key.strip_prefix("programs/joins/") {
            format!("{}/joins/{name}", self.programs)
        } else {
            format!("{}/{}", self.record, key.replace('/', "__"))
        };
        std::fs::read(path).map_err(|_| ReadError::NotFound)
    }
    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

type Tri = [[f64; 3]; 3];

fn cross(o: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - o[0]) * (b[2] - o[2]) - (a[2] - o[2]) * (b[0] - o[0])
}

/// The polygon (plan) of triangle `s` clipped to triangle `c` (Sutherland-Hodgman).
fn clip(s: &Tri, c: &Tri) -> Vec<[f64; 2]> {
    let mut c = *c;
    if cross(c[0], c[1], c[2]) < 0.0 {
        c.swap(1, 2);
    }
    let mut poly: Vec<[f64; 2]> = s.iter().map(|p| [p[0], p[2]]).collect();
    for k in 0..3 {
        let (a, b) = (c[k], c[(k + 1) % 3]);
        let inside =
            |p: [f64; 2]| (b[0] - a[0]) * (p[1] - a[2]) - (b[2] - a[2]) * (p[0] - a[0]) >= 0.0;
        let mut out = Vec::new();
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let (pi, qi) = (inside(p), inside(q));
            if pi != qi {
                let (dp, dq) = (
                    (b[0] - a[0]) * (p[1] - a[2]) - (b[2] - a[2]) * (p[0] - a[0]),
                    (b[0] - a[0]) * (q[1] - a[2]) - (b[2] - a[2]) * (q[0] - a[0]),
                );
                let t = dp / (dp - dq);
                out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
            if qi {
                out.push(q);
            }
        }
        poly = out;
        if poly.is_empty() {
            break;
        }
    }
    poly
}

fn area(poly: &[[f64; 2]]) -> f64 {
    let mut a = 0.0;
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        a += p[0] * q[1] - q[0] * p[1];
    }
    a.abs() / 2.0
}

/// The triangle's height at the plan place.
fn height(t: &Tri, x: f64, z: f64) -> f64 {
    let d = (t[1][2] - t[2][2]) * (t[0][0] - t[2][0]) + (t[2][0] - t[1][0]) * (t[0][2] - t[2][2]);
    if d.abs() < 1e-12 {
        return t[0][1];
    }
    let l0 = ((t[1][2] - t[2][2]) * (x - t[2][0]) + (t[2][0] - t[1][0]) * (z - t[2][2])) / d;
    let l1 = ((t[2][2] - t[0][2]) * (x - t[2][0]) + (t[0][0] - t[2][0]) * (z - t[2][2])) / d;
    l0 * t[0][1] + l1 * t[1][1] + (1.0 - l0 - l1) * t[2][1]
}

fn triangles(corners: &[[f64; 3]]) -> Vec<Tri> {
    match corners.len() {
        3 => vec![[corners[0], corners[1], corners[2]]],
        4 => vec![
            [corners[0], corners[1], corners[2]],
            [corners[3], corners[2], corners[1]],
        ],
        _ => Vec::new(),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        record: a[0].clone(),
        programs: a[1].clone(),
    };
    let only = a.get(2).filter(|t| !t.is_empty());
    let list = std::env::var("LIST").is_ok();
    let (mut all_faces, mut all_area) = (0usize, 0.0f64);
    for target in doc_entries::legacy_targets() {
        if only.is_some_and(|t| *t != target) {
            continue;
        }
        let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
        let built = program::build(&mut files, &Request::game(places, direction), "").unwrap();
        let image = CourseImage::parse(&built.course.file()).unwrap();
        let is_made = |n: usize| {
            built
                .course
                .origins
                .get(n)
                .copied()
                .flatten()
                .is_some_and(|o| o.stage == 0)
        };
        let mut cells: HashMap<(i32, i32), Vec<Tri>> = HashMap::new();
        let mut land = Land::default();
        let mut mine: Vec<(usize, Class, Vec<Tri>)> = Vec::new();
        for n in 0..image.faces.len() {
            let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                continue;
            };
            if info.flatness.is_none_or(|f| f < 0.4) || info.class == Class::Fence {
                continue;
            }
            let tris = triangles(&info.corners);
            if is_made(n) {
                mine.push((n, info.class, tris));
            } else {
                let ring: Vec<[i32; 3]> = info
                    .corners
                    .iter()
                    .map(|c| c.map(|v| (v * 65536.0) as i32))
                    .collect();
                land.add_face(&ring);
                for t in tris {
                    let xs = t.map(|p| p[0]);
                    let zs = t.map(|p| p[2]);
                    let f = |v: [f64; 3], m: fn(f64, f64) -> f64, s: f64| v.into_iter().fold(s, m);
                    let (x0, x1) = (f(xs, f64::min, 1e18), f(xs, f64::max, -1e18));
                    let (z0, z1) = (f(zs, f64::min, 1e18), f(zs, f64::max, -1e18));
                    for cx in (x0 / CELL).floor() as i32..=(x1 / CELL).floor() as i32 {
                        for cz in (z0 / CELL).floor() as i32..=(z1 / CELL).floor() as i32 {
                            cells.entry((cx, cz)).or_default().push(t);
                        }
                    }
                }
            }
        }
        let (mut faces, mut total, mut ground, mut scenery) = (0usize, 0.0f64, 0usize, 0.0f64);
        for (n, class, tris) in &mine {
            let mut under = 0.0;
            let mut deepest = 0.0f64;
            for t in tris {
                let xs = t.map(|p| p[0]);
                let zs = t.map(|p| p[2]);
                let mut seen: Vec<Tri> = Vec::new();
                let (x0, x1) = (
                    xs.into_iter().fold(1e18, f64::min),
                    xs.into_iter().fold(-1e18, f64::max),
                );
                let (z0, z1) = (
                    zs.into_iter().fold(1e18, f64::min),
                    zs.into_iter().fold(-1e18, f64::max),
                );
                for cx in (x0 / CELL).floor() as i32..=(x1 / CELL).floor() as i32 {
                    for cz in (z0 / CELL).floor() as i32..=(z1 / CELL).floor() as i32 {
                        for s in cells.get(&(cx, cz)).into_iter().flatten() {
                            if seen.contains(s) {
                                continue;
                            }
                            seen.push(*s);
                            let poly = clip(t, s);
                            if poly.len() < 3 {
                                continue;
                            }
                            let ar = area(&poly);
                            if ar < LEAST_AREA {
                                continue;
                            }
                            let cxm = poly.iter().map(|p| p[0]).sum::<f64>() / poly.len() as f64;
                            let czm = poly.iter().map(|p| p[1]).sum::<f64>() / poly.len() as f64;
                            let gap = height(s, cxm, czm) - height(t, cxm, czm);
                            if gap > 0.0 && gap <= MOST_UNDER {
                                under += ar;
                                deepest = deepest.max(gap);
                            }
                        }
                    }
                }
            }
            if under >= LEAST_AREA {
                faces += 1;
                total += under;
                if *class == Class::Ground {
                    ground += 1;
                } else {
                    scenery += under;
                }
                if list {
                    let ring: Vec<String> = tris
                        .iter()
                        .flatten()
                        .map(|c| match land.top(c[0], c[2]) {
                            Some(top) => format!("{:.1}/{:.2}", c[1], top - c[1]),
                            None => format!("{:.1}/-", c[1]),
                        })
                        .collect();
                    let at: Vec<[f64; 3]> = tris.iter().flatten().copied().collect();
                    let (cx, cy, cz) = (
                        at.iter().map(|c| c[0]).sum::<f64>() / at.len() as f64,
                        at.iter().map(|c| c[1]).sum::<f64>() / at.len() as f64,
                        at.iter().map(|c| c[2]).sum::<f64>() / at.len() as f64,
                    );
                    println!(
                        "  face {n} {class:?} under {under:.2} m2 up to {deepest:.2} m at {cx:.1} {cy:.1} {cz:.1} {}",
                        ring.join(" ")
                    );
                }
            }
        }
        println!(
            "{target}: {faces} built faces under a stage's land ({ground} ground), {total:.1} m2 ({scenery:.1} m2 of scenery)"
        );
        all_faces += faces;
        all_area += total;
    }
    println!("total {all_faces} faces, {all_area:.1} m2");
}
