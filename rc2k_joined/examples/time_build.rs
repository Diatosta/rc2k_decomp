//! Times the build of one target from a record dir of the stage files (a measuring tool).
//! usage: time_build <record dir> <mod programs dir> [target]
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::doc_entries;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};

struct Files {
    record: String,
    programs: String,
}

impl Source for Files {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        let path = if key == JOINS_FILE {
            format!("{}/joins.toml", self.programs)
        } else {
            format!("{}/{}", self.record, key.replace('/', "__"))
        };
        std::fs::read(path).map_err(|_| ReadError::NotFound)
    }
    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        record: a[0].clone(),
        programs: a[1].clone(),
    };
    let target = a.get(2).map_or("wales_fwd", String::as_str);
    let (places, direction) = doc_entries::stages_of(target).unwrap();
    let request = Request { places, direction };
    let begun = std::time::Instant::now();
    let built = program::build(&mut files, &request, "").unwrap();
    println!("build {:?}", begun.elapsed());
    let bytes = program::output(&built).unwrap();
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    if std::env::var_os("SECONDS").is_some() {
        let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
        let mut counts = std::collections::BTreeMap::new();
        for face in image
            .faces
            .iter()
            .filter(|f| rc2k_joined::course::is_geometry(f))
        {
            let second = rc2k_joined::course::second_texture_of(face);
            if second != 0 {
                let opaque = face[0x22..0x26].iter().any(|&o| o != 0);
                *counts.entry((second, opaque)).or_insert(0usize) += 1;
            }
        }
        for ((second, opaque), n) in counts {
            let t = built.textures.get(usize::from(second));
            println!(
                "second {second} shown {opaque} faces {n} entry {:?}",
                t.map(|t| t.number)
            );
        }
    }
    if let Ok(near) = std::env::var("NEAR") {
        // NEAR=x,z,radius: the faces of the built course whose first corner lies within the radius.
        let v: Vec<f64> = near.split(',').map(|v| v.parse().unwrap()).collect();
        let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
        for (n, face) in image.faces.iter().enumerate() {
            if !rc2k_joined::course::is_geometry(face) {
                continue;
            }
            let c = image.corner(face, 0).map(|v| f64::from(v) / 65536.0);
            if (c[0] - v[0]).hypot(c[2] - v[1]) > v[2] {
                continue;
            }
            if let Ok(find) = std::env::var("FIND") {
                let f: Vec<u16> = find.split(',').map(|v| v.parse().unwrap()).collect();
                if rc2k_joined::course::texture_of(face) != f[0]
                    || rc2k_joined::course::second_texture_of(face) != f[1]
                {
                    continue;
                }
            }
            let origin = built.course.origins.get(n).copied().flatten();
            let t = |k: u16| built.textures.get(usize::from(k)).map(|t| t.number);
            println!(
                "face {n} at {:.1},{:.1},{:.1} kind {:02x} tex {} ({:?}) second {} ({:?}) 0x20 {:02x} op {:?} sw {:04x} 26 {:02x} origin {}",
                c[0],
                c[1],
                c[2],
                face[0],
                rc2k_joined::course::texture_of(face),
                t(rc2k_joined::course::texture_of(face)),
                rc2k_joined::course::second_texture_of(face),
                t(rc2k_joined::course::second_texture_of(face)),
                face[0x20],
                &face[0x22..0x26],
                rc2k_joined::course::switches(face),
                face[0x26],
                origin.map_or(-1, |o| i64::from(o.stage))
            );
        }
    }
    if std::env::var_os("CROSS").is_some() {
        // Upright faces taller than 4 m whose foot crosses the route's line.
        let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
        let chain = image.chain().unwrap();
        let route: Vec<[f64; 2]> = chain
            .iter()
            .map(|&c| {
                let p = image.marker_place(c);
                [f64::from(p[0]) / 65536.0, f64::from(p[2]) / 65536.0]
            })
            .collect();
        let mut found = 0;
        for (n, face) in image.faces.iter().enumerate() {
            if !rc2k_joined::course::is_geometry(face) {
                continue;
            }
            let c: Vec<[f64; 3]> = (0..4)
                .map(|k| image.corner(face, k).map(|v| f64::from(v) / 65536.0))
                .collect();
            let (lo, hi) = c
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[1]), h.max(p[1])));
            if hi - lo < 4.0 {
                continue;
            }
            let mut order = [0usize, 1, 2, 3];
            order.sort_by(|&a, &b| c[a][1].total_cmp(&c[b][1]));
            let (p, q) = (c[order[0]], c[order[1]]);
            if (p[0] - q[0]).hypot(p[2] - q[2]) < 0.5 {
                continue;
            }
            for w in route.windows(2) {
                let (a, b) = (w[0], w[1]);
                let d1 = [q[0] - p[0], q[2] - p[2]];
                let d2 = [b[0] - a[0], b[1] - a[1]];
                let det = d1[0] * d2[1] - d1[1] * d2[0];
                if det.abs() < 1e-9 {
                    continue;
                }
                let r = [a[0] - p[0], a[1] - p[2]];
                let t = (r[0] * d2[1] - r[1] * d2[0]) / det;
                let u = (r[0] * d1[1] - r[1] * d1[0]) / det;
                if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                    let origin = built
                        .course
                        .origins
                        .get(n)
                        .copied()
                        .flatten()
                        .map_or(-1, |o| i64::from(o.stage));
                    println!(
                        "cross face {n} origin {origin} foot {:.1},{:.1} -> {:.1},{:.1} h {:.1} tex {}",
                        p[0],
                        p[2],
                        q[0],
                        q[2],
                        hi - lo,
                        rc2k_joined::course::texture_of(face)
                    );
                    found += 1;
                    break;
                }
            }
        }
        println!("crossings {found}");
    }
    if std::env::var_os("PICS").is_some() {
        let mut p: Vec<u32> = built.extra_pictures.iter().map(|e| e.picture).collect();
        p.sort_unstable();
        println!("extra pictures {p:?}");
    }
    println!("bytes {} hash {hash:016x}", bytes.len());
}
