//! Lists each join of the targets (a measuring tool): the places of its two ends on the plan with the
//! ground's height there, and the open edges (the editor's gaps rule) found within each end's reach,
//! so a survey can fly the editor's camera to each end and count the gaps there.
//! usage: survey_probe <record dir> <mod programs dir> [target]
//! One line per join end: `target join stages end x y z dx dz gaps_near gaps_join made_gaps_join`.
#![allow(
    clippy::disallowed_methods,
    clippy::type_complexity,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::doc_entries;
use rc2k_joined::inspect;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};

/// The metres round an end within which its gaps are counted.
const NEAR: f64 = 60.0;
/// The metres of ground beyond a join's two ends and to each side that count as the join's.
const MARGIN: f64 = 80.0;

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
        let first = program::output(&built).unwrap();
        let (_, frame) = program::course_of(&mut files, &first, &request).unwrap();
        let image = CourseImage::parse(&built.course.file()).unwrap();
        let all: Vec<usize> = (0..image.faces.len()).collect();
        let gaps = inspect::gaps(&image, (0.0, 0.0), 1.0e9, &all);
        let is_made = |n: usize| {
            built
                .course
                .origins
                .get(n)
                .copied()
                .flatten()
                .is_some_and(|o| o.stage == 0)
        };
        let joins: Vec<[u32; 2]> = frame.joins().collect();
        // Each gap's middle, with the join it lies in.
        let mids: Vec<([f64; 3], usize, bool)> = gaps
            .iter()
            .map(|g| {
                (
                    [
                        (g.from[0] + g.to[0]) / 2.0,
                        (g.from[1] + g.to[1]) / 2.0,
                        (g.from[2] + g.to[2]) / 2.0,
                    ],
                    g.face,
                    is_made(g.face),
                )
            })
            .collect();
        let faces: Vec<_> = (0..image.faces.len())
            .filter_map(|n| inspect::describe(&image, &built.course.origins, n))
            .collect();
        for (join, stages) in joins.iter().enumerate() {
            let (from, to) = frame.ends(join).unwrap();
            let in_join = |m: &[f64; 3]| {
                frame.locate((m[0], m[2])).is_some_and(|p| {
                    p.join == join
                        && p.at > -MARGIN
                        && p.to_second > -MARGIN
                        && p.side.abs() < MARGIN
                })
            };
            let total = mids.iter().filter(|(m, _, _)| in_join(m)).count();
            let made = mids
                .iter()
                .filter(|(m, _, made)| *made && in_join(m))
                .count();
            // The made gaps by zone (the first 60 m, the last 60 m, between) and face class.
            let mut zones: std::collections::BTreeMap<(&str, &str), usize> = Default::default();
            for (m, face, made) in &mids {
                if !*made {
                    continue;
                }
                let Some(p) = frame.locate((m[0], m[2])) else {
                    continue;
                };
                if p.join != join
                    || p.at < -MARGIN
                    || p.to_second < -MARGIN
                    || p.side.abs() > MARGIN
                {
                    continue;
                }
                let zone = if p.at < 60.0 {
                    "start"
                } else if p.to_second < 60.0 {
                    "end"
                } else {
                    "middle"
                };
                let class =
                    faces
                        .iter()
                        .find(|f| f.index == *face)
                        .map_or("?", |f| match f.class {
                            inspect::Class::Ground => "ground",
                            inspect::Class::Wall => "wall",
                            inspect::Class::Fence => "fence",
                            inspect::Class::Scenery => "scenery",
                            inspect::Class::Slope => "slope",
                        });
                *zones.entry((zone, class)).or_default() += 1;
            }
            println!("ZONES {target} {join} {zones:?}");
            for (end, at) in [("start", 0.0), ("end", to - from)] {
                let ((x, z), (dx, dz), _) = frame.point_at(join, at).unwrap();
                // The ground's height: the mean of the road's faces' centres within 8 m.
                let near: Vec<f64> = faces
                    .iter()
                    .filter(|f| (f.centre[0] - x).hypot(f.centre[2] - z) < 8.0)
                    .map(|f| f.centre[1])
                    .collect();
                let y = if near.is_empty() {
                    0.0
                } else {
                    near.iter().sum::<f64>() / near.len() as f64
                };
                let close = mids
                    .iter()
                    .filter(|(m, _, _)| (m[0] - x).hypot(m[2] - z) < NEAR)
                    .count();
                println!(
                    "{target} {join} {}-{} {end} {x:.1} {y:.1} {z:.1} {dx:.3} {dz:.3} {close} {total} {made} {:.0}",
                    stages[0],
                    stages[1],
                    to - from
                );
            }
        }
    }
}
