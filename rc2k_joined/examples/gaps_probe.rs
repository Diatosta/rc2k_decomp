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
    for target in doc_entries::targets() {
        if only.is_some_and(|t| *t != target) {
            continue;
        }
        let (places, direction) = doc_entries::stages_of(&target).unwrap();
        let built = program::build(&mut files, &Request { places, direction }, "").unwrap();
        let image = CourseImage::parse(&built.course.file()).unwrap();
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
        if let Ok(list) = std::env::var("FACES") {
            for n in list
                .split(',')
                .filter_map(|w| w.trim().parse::<usize>().ok())
            {
                let o = built.course.origins.get(n).copied().flatten();
                let c = inspect::face_corners(&image, &image.faces[n]);
                println!(
                    "face {n} origin {:?} bytes {:02x?}",
                    o.map(|o| (o.stage, o.face)),
                    &image.faces[n][..4]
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
                    "face {n} o{:?} {:?} tex{} sw{:04x} flat {:.2} {}",
                    o.map(|o| (o.stage, o.face)),
                    info.class,
                    info.texture,
                    info.switches,
                    info.flatness.unwrap_or(-1.0),
                    ring.join(" ")
                );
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
                println!(
                    "gap face {} origin {:?} from {:.2},{:.2},{:.2} to {:.2},{:.2},{:.2}",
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
