//! Lists the seams of each target (a measuring tool): the open edges of level land that have level land
//! of the other kind (the builder's against a stage's) within `SEAM_REACH` metres, one line each:
//! `SEAM target x y z length nearest_distance height_difference made`.
//! usage: seam_stats <record dir> <mod programs dir> [target]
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
    for target in doc_entries::legacy_targets() {
        if only.is_some_and(|t| *t != target) {
            continue;
        }
        let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
        let built = program::build(&mut files, &Request::game(places, direction), "").unwrap();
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
        for g in gaps.iter().filter(|g| flat[g.face]) {
            let mine = is_made(g.face);
            let mid = [
                (g.from[0] + g.to[0]) / 2.0,
                (g.from[1] + g.to[1]) / 2.0,
                (g.from[2] + g.to[2]) / 2.0,
            ];
            let mut best: Option<(f64, f64)> = None;
            let (cx, cz) = ((mid[0] / 4.0).floor() as i32, (mid[2] / 4.0).floor() as i32);
            for x in cx - 1..=cx + 1 {
                for z in cz - 1..=cz + 1 {
                    for (m, c) in level.get(&(x, z)).into_iter().flatten() {
                        if *m == mine {
                            continue;
                        }
                        let d = (c[0][0] - mid[0]).hypot(c[0][2] - mid[2]);
                        if d < SEAM_REACH && best.is_none_or(|b| d < b.0) {
                            best = Some((d, c[0][1] - mid[1]));
                        }
                    }
                }
            }
            if let Some((d, dy)) = best {
                let len = ((g.to[0] - g.from[0]).powi(2)
                    + (g.to[1] - g.from[1]).powi(2)
                    + (g.to[2] - g.from[2]).powi(2))
                .sqrt();
                println!(
                    "SEAM {target} {:.1} {:.1} {:.1} {len:.2} {d:.2} {dy:.2} {}",
                    mid[0],
                    mid[1],
                    mid[2],
                    u8::from(mine)
                );
            }
        }
    }
}
