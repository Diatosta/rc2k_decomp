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
    let (places, direction) = doc_entries::legacy_stages_of(target).unwrap();
    let request = Request::game(places, direction);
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
    if let Ok(near) = std::env::var("LATERAL") {
        // LATERAL=x,z,radius: the ground faces within the radius by their distance from the route
        // (the checkpoints' chain) in 3 m steps, with their textures and who made them.
        let v: Vec<f64> = near.split(',').map(|v| v.parse().unwrap()).collect();
        let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
        let chain = image.chain().unwrap();
        let route: Vec<[f64; 2]> = chain
            .iter()
            .map(|&c| {
                let p = image.marker_place(c);
                [f64::from(p[0]) / 65536.0, f64::from(p[2]) / 65536.0]
            })
            .collect();
        let mut seen = std::collections::BTreeMap::new();
        for (n, face) in image.faces.iter().enumerate() {
            if !rc2k_joined::course::is_ground(face) {
                continue;
            }
            let mid = (0..4).fold([0.0; 2], |m, k| {
                let c = image.corner(face, k);
                [
                    m[0] + f64::from(c[0]) / 65536.0 / 4.0,
                    m[1] + f64::from(c[2]) / 65536.0 / 4.0,
                ]
            });
            if (mid[0] - v[0]).hypot(mid[1] - v[1]) > v[2] {
                continue;
            }
            let d = route
                .iter()
                .map(|r| (r[0] - mid[0]).hypot(r[1] - mid[1]))
                .fold(f64::MAX, f64::min);
            let origin = built
                .course
                .origins
                .get(n)
                .copied()
                .flatten()
                .map_or(-1, |o| i64::from(o.stage));
            if std::env::var_os("SPANS").is_some() {
                let ds: Vec<f64> = (0..4)
                    .map(|k| {
                        let c = image.corner(face, k);
                        let c = [f64::from(c[0]) / 65536.0, f64::from(c[2]) / 65536.0];
                        route
                            .iter()
                            .map(|r| (r[0] - c[0]).hypot(r[1] - c[1]))
                            .fold(f64::MAX, f64::min)
                    })
                    .collect();
                println!(
                    "face {n} origin {origin} tex {} across {:.1}..{:.1} at {:.0},{:.0}",
                    rc2k_joined::course::texture_of(face),
                    ds.iter().fold(f64::MAX, |a, &b| a.min(b)),
                    ds.iter().fold(f64::MIN, |a, &b| a.max(b)),
                    mid[0],
                    mid[1]
                );
            }
            *seen
                .entry((
                    (d / 3.0) as i64 * 3,
                    origin,
                    rc2k_joined::course::texture_of(face),
                    rc2k_joined::course::second_texture_of(face),
                ))
                .or_insert(0usize) += 1;
        }
        for ((d, o, t, t2), n) in seen {
            println!("{d:>3} m origin {o} tex {t} second {t2}: {n}");
        }
    }
    if let Ok(near) = std::env::var("UPBITS") {
        // UPBITS=x,z,radius: the upright faces within the radius by which corners are their high
        // ones (a bit a corner), per texture and maker.
        let v: Vec<f64> = near.split(',').map(|v| v.parse().unwrap()).collect();
        let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
        let mut seen = std::collections::BTreeMap::new();
        for (n, face) in image.faces.iter().enumerate() {
            if !rc2k_joined::course::is_geometry(face) || rc2k_joined::course::is_ground(face) {
                continue;
            }
            let c: Vec<[f64; 3]> = (0..4)
                .map(|k| image.corner(face, k).map(|v| f64::from(v) / 65536.0))
                .collect();
            if (c[0][0] - v[0]).hypot(c[0][2] - v[1]) > v[2] {
                continue;
            }
            let mean = c.iter().map(|p| p[1]).sum::<f64>() / 4.0;
            let bits: String = c
                .iter()
                .map(|p| {
                    if p[1] > mean + 0.01 {
                        '1'
                    } else if p[1] < mean - 0.01 {
                        '0'
                    } else {
                        '='
                    }
                })
                .collect();
            let origin = built
                .course
                .origins
                .get(n)
                .copied()
                .flatten()
                .map_or(-1, |o| i64::from(o.stage));
            seen.entry((origin == 0, rc2k_joined::course::texture_of(face), bits))
                .or_insert_with(Vec::new)
                .push(n);
        }
        for ((made, t, bits), list) in seen {
            println!(
                "up {} tex {t} high {bits}: {} e.g. {:?}",
                if made { "builder" } else { "stage  " },
                list.len(),
                &list[..list.len().min(3)]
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
    if std::env::var_os("LOOKS").is_some() {
        for road in &built.report.roads {
            println!(
                "road {} to {} fade misses {}\n from: {}\n to: {}",
                road.from,
                road.to,
                road.fade_misses.len(),
                road.from_look,
                road.to_look
            );
        }
    }
    if std::env::var_os("MIDDLES").is_some() {
        // For each road, a camera for the editor ("x y z yaw pitch", as `remote.py editorcam`) over
        // the road's middle (where the textures fade), the road's start end and its finish end,
        // looking along the road from behind and above.
        let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
        let chain = image.chain().unwrap();
        let place = |c: usize| image.marker_place(chain[c]).map(|v| f64::from(v) / 65536.0);
        for (k, road) in built.report.roads.iter().enumerate() {
            let (a, b) = (
                built.report.stages[k].last_checkpoint,
                built.report.stages[k + 1].first_checkpoint,
            );
            for (name, at) in [
                ("start", a + (b - a) / 12),
                ("middle", (a + b) / 2),
                ("finish", b - (b - a) / 12),
            ] {
                let (p, q) = (place(at), place(at + 3));
                let yaw = (q[0] - p[0]).atan2(q[2] - p[2]).to_degrees();
                let back = 40.0;
                let (sx, sz) = (yaw.to_radians().sin(), yaw.to_radians().cos());
                println!(
                    "camera road {} to {} {name}: {:.1} {:.1} {:.1} {:.2} -28",
                    road.from,
                    road.to,
                    p[0] - sx * back,
                    p[1] + 22.0,
                    p[2] - sz * back,
                    yaw
                );
            }
        }
    }
    if let Some((a, b)) = std::env::var("ROUTE").ok().and_then(|r| {
        let (a, b) = r.split_once('-')?;
        Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?))
    }) {
        // The checkpoints `a` to `b` of the route (`ROUTE=a-b`): each one's number, place and the
        // yaw along the route there (an editor's camera stood on the road).
        let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
        let chain = image.chain().unwrap();
        let place = |c: usize| image.marker_place(chain[c]).map(|v| f64::from(v) / 65536.0);
        for at in a..b.min(chain.len() - 1) {
            let (p, q) = (place(at), place(at + 1));
            let yaw = (q[0] - p[0]).atan2(q[2] - p[2]).to_degrees();
            println!(
                "checkpoint {at}: {:.1} {:.1} {:.1} {yaw:.1}",
                p[0], p[1], p[2]
            );
        }
    }
    if std::env::var_os("MISSES").is_some() {
        // The faces of the texture fades that could not show both pictures: one line a face, and
        // the count of each road by reason and part.
        for road in &built.report.roads {
            let mut counts = std::collections::BTreeMap::new();
            for miss in &road.fade_misses {
                let part = if miss.middle { "middle" } else { "end" };
                *counts.entry((part, miss.why.words())).or_insert(0usize) += 1;
                println!(
                    "miss road {} to {} face {} band {} {part} at ({:.1},{:.1},{:.1}): {}",
                    road.from,
                    road.to,
                    miss.face,
                    miss.band,
                    miss.at[0],
                    miss.at[1],
                    miss.at[2],
                    miss.why.words()
                );
            }
            for ((part, why), n) in counts {
                println!(
                    "count road {} to {} {part}: {n} ({why})",
                    road.from, road.to
                );
            }
            println!(
                "road {} to {}: {} faces in all, {} in the fades, {} misses",
                road.from,
                road.to,
                road.faces,
                road.fade_faces,
                road.fade_misses.len()
            );
        }
    }
    if let Ok(list) = std::env::var("TEXTURES") {
        let v: Vec<usize> = list.split(',').map(|v| v.parse().unwrap()).collect();
        for k in v[0]..=v[1] {
            println!("texture {k}: {:?}", built.textures.get(k));
        }
    }
    if let Ok(list) = std::env::var("FACES") {
        // FACES=a,b,c: the corners (metres) of these faces, in the face's own order.
        let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
        for n in list.split(',').map(|v| v.parse::<usize>().unwrap()) {
            let face = &image.faces[n];
            let corners: Vec<String> = (0..4)
                .map(|k| {
                    let c = image.corner(face, k).map(|v| f64::from(v) / 65536.0);
                    format!("({:.1},{:.1},{:.1})", c[0], c[1], c[2])
                })
                .collect();
            println!(
                "face {n} tex {} kind {:02x} sw {:04x} {}",
                rc2k_joined::course::texture_of(face),
                face[0],
                rc2k_joined::course::switches(face),
                corners.join(" ")
            );
        }
    }
    println!("bytes {} hash {hash:016x}", bytes.len());
}
