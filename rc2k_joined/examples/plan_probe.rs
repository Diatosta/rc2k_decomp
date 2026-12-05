//! Draws a plan of a built course's faces as text (a measuring tool): a cell is `B` where only the
//! builder's faces cover it, `S` only a stage's, `X` both, a space where no face that lies down
//! covers it (the sky shows there, or the face that covers it is a wall).
//! usage: plan_probe <record dir> <mod programs dir> <target> <x0> <z0> <x1> <z1> <cell metres>
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::{CourseImage, is_geometry};
use rc2k_joined::doc_entries;
use rc2k_joined::inspect;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};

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

fn inside(p: (f64, f64), t: [[f64; 3]; 3]) -> bool {
    let e = |a: [f64; 3], b: [f64; 3]| (b[0] - a[0]) * (p.1 - a[2]) - (b[2] - a[2]) * (p.0 - a[0]);
    let (d0, d1, d2) = (e(t[0], t[1]), e(t[1], t[2]), e(t[2], t[0]));
    (d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0) || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        record: a[0].clone(),
        programs: a[1].clone(),
    };
    let (places, direction) = doc_entries::stages_of(&a[2]).unwrap();
    let built = program::build(&mut files, &Request { places, direction }, "").unwrap();
    let image = CourseImage::parse(&built.course.file()).unwrap();
    let num = |i: usize| -> f64 { a[i].parse().unwrap() };
    let (x0, z0, x1, z1, cell) = (num(3), num(4), num(5), num(6), num(7));
    let (w, h) = (((x1 - x0) / cell) as usize, ((z1 - z0) / cell) as usize);
    let mut grid = vec![0u8; w * h];
    let mut who = vec![usize::MAX; w * h];
    for n in 0..image.faces.len() {
        if !is_geometry(&image.faces[n]) {
            continue;
        }
        let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
            continue;
        };
        if info.flatness.is_none_or(|f| f < 0.3) {
            continue;
        }
        let ring = inspect::ring(&info.corners);
        let made = info.made.is_some();
        let tris: Vec<[[f64; 3]; 3]> = (1..ring.len() - 1)
            .map(|k| [ring[0], ring[k], ring[k + 1]])
            .collect();
        for r in 0..h {
            for c in 0..w {
                let p = (x0 + (c as f64 + 0.5) * cell, z0 + (r as f64 + 0.5) * cell);
                if tris.iter().any(|t| inside(p, *t)) {
                    grid[r * w + c] |= if made { 1 } else { 2 };
                    who[r * w + c] = n;
                }
            }
        }
    }
    // BOWTIES=1: the faces whose triangles (the game's two, or the fan the quad is drawn as) are
    // wound opposite ways on the plan: seen from above half of one is drawn and half is not.
    if std::env::var_os("BOWTIES").is_some() {
        let area = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
            (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])
        };
        let (mut stage_bad, mut made_bad) = (0, 0);
        for n in 0..image.faces.len() {
            let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                continue;
            };
            let c = &info.corners;
            if c.len() != 4 || info.flatness.is_none_or(|f| f < 0.5) {
                continue;
            }
            let tri = [area(c[0], c[1], c[2]), area(c[3], c[2], c[1])];
            let fan = [area(c[0], c[1], c[3]), area(c[0], c[3], c[2])];
            let signs = |v: [f64; 2]| v[0] * v[1] < 0.0;
            if signs(tri) || signs(fan) {
                if info.made.is_some() {
                    made_bad += 1
                } else {
                    stage_bad += 1
                }
                if std::env::var("BOWTIES").unwrap_or_default() == "list" {
                    println!(
                        "bowtie face {n} builder {} tri {tri:?} fan {fan:?} at ({:.0},{:.0})",
                        info.made.is_some(),
                        info.centre[0],
                        info.centre[2]
                    );
                }
            }
        }
        println!("bowties: stage {stage_bad}, builder {made_bad}");
    }
    // DUMP="n,n": the bytes of those faces.
    for n in std::env::var("DUMP")
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
    {
        let n: usize = n.parse().unwrap();
        let hex: Vec<String> = image.faces[n].iter().map(|b| format!("{b:02x}")).collect();
        println!("face {n}: {}", hex.join(" "));
    }
    // RAY="ox,oy,oz,dx,dy,dz": the faces a ray meets, nearest first, with the way each triangle
    // faces (the dot of its up-normal with the ray: negative faces the eye).
    if let Ok(ray) = std::env::var("RAY") {
        let v: Vec<f64> = ray.split(',').map(|n| n.parse().unwrap()).collect();
        let (o, d) = ([v[0], v[1], v[2]], [v[3], v[4], v[5]]);
        let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let mut hits = Vec::new();
        for n in 0..image.faces.len() {
            let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                continue;
            };
            // The two triangles the game draws: corners 0, 1, 2 and 3, 2, 1.
            let c = &info.corners;
            let drawn: Vec<[usize; 3]> = if c.len() == 4 {
                vec![[0, 1, 2], [3, 2, 1]]
            } else {
                vec![[0, 1, 2]]
            };
            for (k, t) in drawn.into_iter().enumerate() {
                let (a, b, c) = (c[t[0]], c[t[1]], c[t[2]]);
                let (e1, e2) = (sub(b, a), sub(c, a));
                let p = cross(d, e2);
                let det = dot(e1, p);
                if det.abs() < 1e-12 {
                    continue;
                }
                let t0 = sub(o, a);
                let u = dot(t0, p) / det;
                let q = cross(t0, e1);
                let w = dot(d, q) / det;
                let t = dot(e2, q) / det;
                if u >= 0.0 && w >= 0.0 && u + w <= 1.0 && t > 0.0 {
                    let normal = cross(e1, e2);
                    hits.push((t, n, k, dot(normal, d), info.made.is_some(), info.class));
                }
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (t, n, k, side, made, class) in hits {
            println!(
                "ray t {t:.3} face {n} triangle {k} builder {made} {class:?} normal.dir {side:.2}"
            );
        }
    }
    // RENDER="x,y,z,yaw,pitch,cx,cy,su,sv,u0,v0,u1,v1,step": a map of the nearest face under each
    // pixel (a letter by face number, `.` where none), the view being the editor's.
    if let Ok(spec) = std::env::var("RENDER") {
        let v: Vec<f64> = spec.split(',').map(|n| n.parse().unwrap()).collect();
        let o = [v[0], v[1], v[2]];
        let (yaw, pitch) = (v[3].to_radians(), v[4].to_radians());
        let f = [
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        let r = [yaw.cos(), 0.0, -yaw.sin()];
        let up = [
            f[1] * r[2] - f[2] * r[1],
            f[2] * r[0] - f[0] * r[2],
            f[0] * r[1] - f[1] * r[0],
        ];
        let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        // FOCUS="x,z,reach": the faces with a corner that near (on the plan) are cast against.
        let focus: Vec<f64> = std::env::var("FOCUS")
            .unwrap_or_else(|_| "-3185,980,30".to_owned())
            .split(',')
            .map(|n| n.parse().unwrap())
            .collect();
        let mut tris: Vec<(usize, usize, [[f64; 3]; 3], bool)> = Vec::new();
        for n in 0..image.faces.len() {
            let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                continue;
            };
            let c = &info.corners;
            if !c
                .iter()
                .any(|p| (p[0] - focus[0]).hypot(p[2] - focus[1]) < focus[2])
            {
                continue;
            }
            let set: Vec<[usize; 3]> = if c.len() == 4 {
                vec![[0, 1, 2], [3, 2, 1]]
            } else {
                vec![[0, 1, 2]]
            };
            for (k, t) in set.into_iter().enumerate() {
                tris.push((n, k, [c[t[0]], c[t[1]], c[t[2]]], info.shape & 8 != 0));
            }
        }
        let mut names: Vec<(usize, usize)> = Vec::new();
        let glyphs: Vec<char> = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
            .chars()
            .collect();
        for u in (v[9] as i32..v[11] as i32).step_by(v[13] as usize) {
            let mut line = String::new();
            for w in (v[10] as i32..v[12] as i32).step_by(v[13] as usize) {
                let (x, y) = ((f64::from(u) - v[5]) / v[7], (v[6] - f64::from(w)) / v[8]);
                let d = [
                    f[0] + r[0] * x + up[0] * y,
                    f[1] + r[1] * x + up[1] * y,
                    f[2] + r[2] * x + up[2] * y,
                ];
                let mut best: Option<(f64, usize, usize)> = None;
                for &(n, k, [a, b, c], two_sided) in &tris {
                    let (e1, e2) = (sub(b, a), sub(c, a));
                    let p = cross(d, e2);
                    let det = dot(e1, p);
                    if det.abs() < 1e-12 {
                        continue;
                    }
                    let t0 = sub(o, a);
                    let uu = dot(t0, p) / det;
                    let q = cross(t0, e1);
                    let ww = dot(d, q) / det;
                    let t = dot(e2, q) / det;
                    // The game draws a triangle that faces the eye (or any, of a two-sided face).
                    let faces_eye = dot(cross(e1, e2), d) < 0.0 || two_sided;
                    if faces_eye
                        && uu >= 0.0
                        && ww >= 0.0
                        && uu + ww <= 1.0
                        && t > 0.0
                        && best.is_none_or(|b| t < b.0)
                    {
                        best = Some((t, n, k));
                    }
                }
                line.push(match best {
                    None => '.',
                    Some((_, n, k)) => {
                        let idx = names.iter().position(|&m| m == (n, k)).unwrap_or_else(|| {
                            names.push((n, k));
                            names.len() - 1
                        });
                        glyphs[idx % glyphs.len()]
                    }
                });
            }
            println!("{u:5} {line}");
        }
        for (i, (n, k)) in names.iter().enumerate() {
            println!("{} = face {n} triangle {k}", glyphs[i % glyphs.len()]);
        }
    }
    // XRAY="x,z;x,z": every face that lies down over each place, with its height there.
    for spot in std::env::var("XRAY")
        .unwrap_or_default()
        .split(';')
        .filter(|s| !s.is_empty())
    {
        let (px, pz) = spot.split_once(',').unwrap();
        let p = (px.parse::<f64>().unwrap(), pz.parse::<f64>().unwrap());
        println!("at {p:?}");
        for n in 0..image.faces.len() {
            let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                continue;
            };
            let ring = inspect::ring(&info.corners);
            for k in 1..ring.len().saturating_sub(1) {
                let t = [ring[0], ring[k], ring[k + 1]];
                if inside(p, t) {
                    let up = info.flatness.unwrap_or(0.0);
                    println!(
                        "  face {n} {:?} made {:?} stage {:?} tex {} flat {up:.2}: {:?}",
                        info.class,
                        info.made,
                        info.origin,
                        info.texture,
                        ring.iter()
                            .map(|c| format!("({:.1},{:.1},{:.1})", c[0], c[1], c[2]))
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
    }
    for r in 0..h {
        let line: String = (0..w)
            .map(|c| match grid[r * w + c] {
                0 => ' ',
                1 => 'B',
                2 => 'S',
                _ => 'X',
            })
            .collect();
        println!("{:8.1} {line}", z0 + (r as f64 + 0.5) * cell);
    }
    println!("x from {x0} step {cell}");
}
