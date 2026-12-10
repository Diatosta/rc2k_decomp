//! Counts and lists the open edges of a built course (a measuring tool): builds each target from
//! the game's files recorded as `<dir>/<key with / as __>` and the mod's joins files, and prints
//! the gaps found by the editor's gaps rule over the whole course.
//! usage: gaps_probe <record dir> <mod programs dir> [target] [face of the course to list around]
#![allow(
    clippy::disallowed_methods,
    clippy::type_complexity,
    clippy::needless_range_loop,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::doc_entries;
use rc2k_joined::inspect;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};

/// The metres a level face of the other kind may lie from a gap for it to be a seam.
const SEAM_REACH: f64 = 2.0;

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

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        record: a[0].clone(),
        programs: a[1].clone(),
    };
    let only = a.get(2).filter(|t| !t.is_empty());
    let mut total = 0;
    for target in doc_entries::legacy_targets() {
        if only.is_some_and(|t| *t != target) {
            continue;
        }
        let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
        // A target whose stage files the record directory lacks is left out.
        let built = match program::build(&mut files, &Request::game(places, direction), "") {
            Ok(built) => built,
            Err(reason) => {
                println!("{target}: left out ({reason})");
                continue;
            }
        };
        let image = CourseImage::parse(&built.course.file()).unwrap();
        println!(
            "{target}: {} floating walls taken",
            built.report.floating_walls
        );
        if std::env::var("REPORT").is_ok() {
            for r in &built.report.roads {
                println!(
                    "road {}->{}: {:.0} m\n  from: {}\n  to: {}",
                    r.from, r.to, r.length, r.from_look, r.to_look
                );
            }
        }
        let all: Vec<usize> = (0..image.faces.len()).collect();
        let gaps = inspect::gaps(&image, (0.0, 0.0), 1.0e9, &all);
        let made = gaps
            .iter()
            .filter(|g| {
                built
                    .course
                    .origins
                    .get(g.face)
                    .copied()
                    .flatten()
                    .is_some_and(|o| o.stage == 0)
            })
            .count();
        println!(
            "{target}: {} faces, {} gaps, {made} on the builder's faces",
            image.faces.len(),
            gaps.len()
        );
        total += gaps.len();
        // Bow-ties among the builder's faces (drawn half, unless two-sided).
        let bow_ties = (0..image.faces.len())
            .filter(|&n| {
                image.faces[n][0] & 0x08 == 0
                    && built
                        .course
                        .origins
                        .get(n)
                        .copied()
                        .flatten()
                        .is_some_and(|o| o.stage == 0)
                    && inspect::describe(&image, &built.course.origins, n).is_some_and(|info| {
                        <&[[f64; 3]; 4]>::try_from(info.corners.as_slice())
                            .is_ok_and(rc2k_joined::bow_tie::is_bow_tie)
                    })
            })
            .count();
        println!("{target}: {bow_ties} bow-ties among the builder's faces");
        // Seams: open edges of level land (a gap on a level face) with level land of the other
        // kind (the builder's against a stage's) lying within `SEAM_REACH` metres of the gap.
        let is_made = |n: usize| {
            built
                .course
                .origins
                .get(n)
                .copied()
                .flatten()
                .is_some_and(|o| o.stage == 0)
        };
        let mut level: std::collections::HashMap<(i32, i32), Vec<(bool, [[f64; 3]; 2])>> =
            std::collections::HashMap::new();
        let mut flat = vec![false; image.faces.len()];
        for n in 0..image.faces.len() {
            let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                continue;
            };
            if info.flatness.is_some_and(|f| f >= 0.5) {
                flat[n] = true;
                for p in &info.corners {
                    level
                        .entry(((p[0] / 4.0).floor() as i32, (p[2] / 4.0).floor() as i32))
                        .or_default()
                        .push((is_made(n), [*p, *p]));
                }
            }
        }
        let seams = gaps
            .iter()
            .filter(|g| flat[g.face])
            .filter(|g| {
                let mine = is_made(g.face);
                let mid = [
                    (g.from[0] + g.to[0]) / 2.0,
                    (g.from[1] + g.to[1]) / 2.0,
                    (g.from[2] + g.to[2]) / 2.0,
                ];
                [g.from, mid, g.to].iter().any(|q| {
                    let (cx, cz) = ((q[0] / 4.0).floor() as i32, (q[2] / 4.0).floor() as i32);
                    (cx - 1..=cx + 1).any(|x| {
                        (cz - 1..=cz + 1).any(|z| {
                            level.get(&(x, z)).is_some_and(|v| {
                                v.iter().any(|(m, c)| {
                                    *m != mine
                                        && (c[0][0] - q[0]).hypot(c[0][2] - q[2]) < SEAM_REACH
                                })
                            })
                        })
                    })
                })
            })
            .count();
        println!("{target}: seams {seams}");
        if let Ok(list) = std::env::var("FACES") {
            for n in list
                .split(',')
                .filter_map(|w| w.trim().parse::<usize>().ok())
            {
                let o = built.course.origins.get(n).copied().flatten();
                let c = inspect::face_corners(&image, &image.faces[n]);
                println!(
                    "face {n} origin {:?} bytes {:02x?} light {:02x?} back light {:02x?}",
                    o.map(|o| (o.stage, o.face)),
                    &image.faces[n][..4],
                    &image.faces[n][0x14..0x18],
                    &image.faces[n][0x28..0x2C]
                );
                for (k, p) in c.iter().enumerate() {
                    println!(
                        "   point {} {:.3},{:.3},{:.3}",
                        rc2k_joined::course::dword(&image.faces[n], 4 + 4 * k),
                        p[0],
                        p[1],
                        p[2]
                    );
                }
            }
        }
        if let Ok(list) = std::env::var("NEAR") {
            let v: Vec<f64> = list
                .split(',')
                .filter_map(|w| w.trim().parse().ok())
                .collect();
            for n in 0..image.faces.len() {
                let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                    continue;
                };
                if (info.centre[0] - v[0]).hypot(info.centre[2] - v[1]) > v[2] {
                    continue;
                }
                let ring: Vec<String> = info
                    .corners
                    .iter()
                    .map(|p| format!("({:.2},{:.2},{:.2})", p[0], p[1], p[2]))
                    .collect();
                let o = built.course.origins.get(n).copied().flatten();
                println!(
                    "face {n} o{:?} {:?} tex{} sw{:04x} flat {:.2} {} light {:02x?}",
                    o.map(|o| (o.stage, o.face)),
                    info.class,
                    info.texture,
                    info.switches,
                    info.flatness.unwrap_or(-1.0),
                    ring.join(" "),
                    &image.faces[n][0x14..0x18]
                );
            }
        }
        if let Ok(list) = std::env::var("CHAIN") {
            // The route's checkpoints near a place (x, z, radius): number, place, the step in height
            // from the one before and the heading's turn there, in degrees.
            let v: Vec<f64> = list
                .split(',')
                .filter_map(|w| w.trim().parse().ok())
                .collect();
            let chain = image.chain().unwrap();
            let unit = f64::from(rc2k_joined::course::UNIT);
            let at = |c: usize| {
                let p = image.marker_place(c);
                [
                    f64::from(p[0]) / unit,
                    f64::from(p[1]) / unit,
                    f64::from(p[2]) / unit,
                ]
            };
            let mut before: Option<([f64; 3], f64)> = None;
            for (k, &c) in chain.iter().enumerate() {
                let p = at(c);
                let heading = chain
                    .get(k + 1)
                    .map(|&d| {
                        let q = at(d);
                        (q[0] - p[0]).atan2(q[2] - p[2]).to_degrees()
                    })
                    .unwrap_or(0.0);
                if (p[0] - v[0]).hypot(p[2] - v[1]) <= v[2] {
                    let (step, turn, run) = before.map_or((0.0, 0.0, 0.0), |(b, h)| {
                        let mut t = heading - h;
                        while t > 180.0 {
                            t -= 360.0;
                        }
                        while t < -180.0 {
                            t += 360.0;
                        }
                        (p[1] - b[1], t, (p[0] - b[0]).hypot(p[2] - b[2]))
                    });
                    println!(
                        "check {k} {:.1},{:.2},{:.1} step {step:.2} over {run:.1} m turn {turn:.1}",
                        p[0], p[1], p[2]
                    );
                }
                before = Some((p, heading));
            }
        }
        if let Ok(list) = std::env::var("POINTS") {
            for id in list.split(',').filter_map(|w| w.trim().parse::<u32>().ok()) {
                let p = image.points[id as usize];
                println!(
                    "point {id}: {:.3},{:.3},{:.3}",
                    f64::from(p[0]) / 256.0,
                    f64::from(p[1]) / 256.0,
                    f64::from(p[2]) / 256.0
                );
                for (n, f) in image.faces.iter().enumerate() {
                    if f[0] < 0x10 && (0..4).any(|k| rc2k_joined::course::dword(f, 4 + 4 * k) == id)
                    {
                        println!("   used by face {n}");
                    }
                }
            }
        }
        if let Ok(list) = std::env::var("ORIGIN") {
            let want: Vec<u32> = list
                .split(',')
                .filter_map(|w| w.trim().parse().ok())
                .collect();
            for (n, o) in built.course.origins.iter().enumerate() {
                if o.is_some_and(|o| o.stage == want[0] && o.face == want[1]) {
                    println!("course face {n} is stage {} face {}", want[0], want[1]);
                }
            }
        }
        if only.is_some() && std::env::var("QUIET").is_err() {
            for g in &gaps {
                let o = built.course.origins.get(g.face).copied().flatten();
                let class = inspect::describe(&image, &built.course.origins, g.face)
                    .map(|i| format!("{:?}", i.class))
                    .unwrap_or_default();
                println!(
                    "gap face {} origin {:?} class {class} from {:.2},{:.2},{:.2} to {:.2},{:.2},{:.2}",
                    g.face,
                    o.map(|o| (o.stage, o.face)),
                    g.from[0],
                    g.from[1],
                    g.from[2],
                    g.to[0],
                    g.to[1],
                    g.to[2]
                );
            }
        }
    }
    println!("total {total}");
}
