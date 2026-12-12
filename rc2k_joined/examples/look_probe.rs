//! Prints the report of each target's build (the looks the builder found at each stage's ends)
//! (a measuring tool).
//! usage: look_probe <record dir> <mod programs dir> [target]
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
    for target in doc_entries::legacy_targets() {
        if only.is_some_and(|t| *t != target) {
            continue;
        }
        let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
        let request = Request::game(places, direction);
        let built = program::build(&mut files, &request, "").unwrap();
        println!("== {target}");
        if let Ok(want) = std::env::var("NUMBER") {
            // NUMBER=n: the faces of the built course with the texture number n, by origin and place.
            let want: u32 = want.parse().unwrap();
            let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
            for n in 0..image.faces.len() {
                let face = &image.faces[n];
                let t = rc2k_joined::course::texture_of(face);
                if built.textures.get(usize::from(t)).map(|e| e.number) != Some(want) {
                    continue;
                }
                let c = image.corner(face, 0).map(|v| f64::from(v) / 65536.0);
                println!(
                    "face {n} kind {:02x} at {:.1},{:.1},{:.1} origin {:?}",
                    face[0],
                    c[0],
                    c[1],
                    c[2],
                    built.course.origins.get(n).copied().flatten()
                );
            }
            continue;
        }
        if let Ok(spec) = std::env::var("WALLS") {
            // WALLS=x,z,r: the upright faces within r metres of the place, counted by who made
            // them, their kind and their texture's number.
            let v: Vec<f64> = spec.split(',').map(|v| v.parse().unwrap()).collect();
            let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
            let mut counts = std::collections::BTreeMap::new();
            for n in 0..image.faces.len() {
                if !rc2k_joined::course::is_geometry(&image.faces[n]) {
                    continue;
                }
                let Some(info) = rc2k_joined::inspect::describe(&image, &built.course.origins, n)
                else {
                    continue;
                };
                if info.flatness.is_none_or(|f| f >= 0.5)
                    || (info.centre[0] - v[0]).hypot(info.centre[2] - v[1]) > v[2]
                {
                    continue;
                }
                let face = &image.faces[n];
                let t = rc2k_joined::course::texture_of(face);
                let number = built.textures.get(usize::from(t)).map(|e| e.number);
                let made = info.origin.map(|o| o.stage);
                let (lo, hi) = info
                    .corners
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(l, h), c| (l.min(c[1]), h.max(c[1])));
                let e = counts
                    .entry((made, face[0], number))
                    .or_insert((0, f64::MAX, 0.0f64));
                e.0 += 1;
                e.1 = e.1.min(hi - lo);
                e.2 = e.2.max(hi - lo);
                if e.0 == 1 {
                    println!("  first at {:.0?}", info.centre);
                }
            }
            for ((made, kind, number), n) in counts {
                println!(
                    "made {made:?} kind {kind:02x} number {number:?} faces {} height {:.1}..{:.1}",
                    n.0, n.1, n.2
                );
            }
            continue;
        }
        if let Ok(range) = std::env::var("FACES") {
            // FACES=a,b: the faces a..b of the built course with their textures' numbers.
            let v: Vec<usize> = range.split(',').map(|v| v.parse().unwrap()).collect();
            let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
            for n in v[0]..v[1] {
                let face = &image.faces[n];
                let t = rc2k_joined::course::texture_of(face);
                let c = image.corner(face, 0).map(|v| f64::from(v) / 65536.0);
                let ys: Vec<String> = (0..4)
                    .map(|k| format!("{:.1}", f64::from(image.corner(face, k)[1]) / 65536.0))
                    .collect();
                println!("  corner heights {ys:?}");
                println!(
                    "face {n} kind {:02x} at {:.1},{:.1},{:.1} tex {t} number {:?} origin {:?}",
                    face[0],
                    c[0],
                    c[1],
                    c[2],
                    built.textures.get(usize::from(t)).map(|e| e.number),
                    built.course.origins.get(n).copied().flatten()
                );
            }
            continue;
        }
        for line in built.report.lines() {
            if line.contains("leaves:") || line.contains("arrives:") || line.contains("road ") {
                println!("{line}");
            }
        }
    }
}
