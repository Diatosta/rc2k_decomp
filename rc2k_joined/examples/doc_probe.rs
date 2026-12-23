//! Builds a rally with a document's entries (a measuring tool): the first phase with the before-build
//! entries, the second with the after-build ones as the editor asks for them, and prints what the
//! second phase left out and how the others found their faces, then, for a spot, the course's points
//! and faces round it.
//! usage: doc_probe <record dir> <mod programs dir> <target> <document.toml | -> [x,y,z,radius]
//! (the record dir holds the game's files as `<key with / as __>`, as `gaps_probe` reads them)
#![allow(
    clippy::disallowed_methods,
    clippy::needless_range_loop,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::doc_entries::{self, DocEntry};
use rc2k_joined::program::{self, Finish, JOINS_FILE, ReadError, Request, Source};
use rc2k_program::block::Block;
use rc2k_program::built::Parts;
use rc2k_program::tags::course_builder as tag;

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
    let target = &a[2];
    let (places, direction) = doc_entries::legacy_stages_of(target).unwrap();
    let request = Request::game(places, direction);
    let backward = direction == rc2k_joined::Direction::Backward;
    let entries: Vec<DocEntry> = if a[3] == "-" {
        Vec::new()
    } else {
        doc_entries::parse_document(&std::fs::read_to_string(&a[3]).unwrap()).unwrap()
    };
    let numbers: Vec<u32> = (0..entries.len() as u32).collect();
    let before = doc_entries::joins_text(&entries, &request.places, backward, |k| {
        !doc_entries::is_after_build(k)
    });
    let built = program::build(&mut files, &request, &before).unwrap();
    let first = program::output(&built).unwrap();
    let after = doc_entries::joins_text_numbered(
        &entries,
        &numbers,
        &request.places,
        backward,
        doc_entries::is_after_build,
    );
    println!(
        "{} entries, {} after the build",
        entries.len(),
        after.lines.len()
    );
    let out = if after.text.is_empty() {
        first
    } else {
        program::second_numbered(&mut files, &first, &request, &after, Finish::Keep).unwrap()
    };
    let block = Block::parse(&out).unwrap();
    let parts = Parts::read(&block).unwrap();
    let report = String::from_utf8_lossy(block.required(tag::OUT_REPORT).unwrap()).into_owned();
    for line in report.lines().take(40) {
        println!("{line}");
    }
    // The course's bytes in one number: two builds that print the same made the same course.
    let course = block.required(tag::OUT_COURSE).unwrap();
    let hash = course.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    println!("course: {} bytes, hash {hash:016x}", course.len());
    println!("{} entries skipped:", parts.skipped.len());
    for s in &parts.skipped {
        println!("  entry {}: {}", s.entry, s.reason);
    }
    let Some(spot) = a.get(4) else { return };
    if spot == "dups" {
        duplicates(&block, parts);
        return;
    }
    let s: Vec<f64> = spot.split(',').filter_map(|w| w.parse().ok()).collect();
    let (at, radius) = ([s[0], s[1], s[2]], s[3]);
    let image = CourseImage::parse(block.required(tag::OUT_COURSE).unwrap()).unwrap();
    let origins = parts.origins.unwrap();
    let metres = |p: [i32; 3]| p.map(|v| f64::from(v) / f64::from(rc2k_joined::course::UNIT));
    let near = |p: [f64; 3]| (0..3).map(|k| (p[k] - at[k]).powi(2)).sum::<f64>().sqrt() <= radius;
    let mut users: Vec<Vec<(usize, usize)>> = vec![Vec::new(); image.points.len()];
    for (n, face) in image.faces.iter().enumerate() {
        for k in 0..4 {
            let p = rc2k_joined::course::dword(face, 4 + 4 * k) as usize;
            if p < users.len() && !users[p].contains(&(n, k)) {
                users[p].push((n, k));
            }
        }
    }
    let mut list: Vec<usize> = (0..image.points.len())
        .filter(|&p| near(metres(image.points[p])))
        .collect();
    list.sort_by(|&p, &q| image.points[p].cmp(&image.points[q]));
    println!("{} points within {radius} m of {at:?}:", list.len());
    for &p in &list {
        let m = metres(image.points[p]);
        let faces: Vec<String> = users[p]
            .iter()
            .filter(|&&(n, _)| image.faces[n][0] != 0x80)
            .map(|&(n, k)| {
                let (src, num) = origins.faces[n];
                format!("{}#{num}/{k}(f{n})", origins.sources[usize::from(src)])
            })
            .collect();
        println!(
            "  p{p} ({:.3}, {:.3}, {:.3}) {}",
            m[0],
            m[1],
            m[2],
            faces.join(" ")
        );
    }
    // Pairs of points within 1 cm of each other.
    println!("near-duplicate points (under 1 cm apart):");
    for (i, &p) in list.iter().enumerate() {
        for &q in &list[i + 1..] {
            let (a, b) = (metres(image.points[p]), metres(image.points[q]));
            let d = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
            if d < 0.01 {
                println!("  p{p} and p{q}: {:.1} mm", d * 1000.0);
            }
        }
    }
}

/// Lists the pairs of points of the course that are between 1 mm and 2 cm apart (points closer than
/// 1 mm are one place to the editor), by who made them: the builder or a stage.
fn duplicates(block: &Block<'_>, parts: Parts) {
    use std::collections::HashMap;
    let image = CourseImage::parse(block.required(tag::OUT_COURSE).unwrap()).unwrap();
    let origins = parts.origins.unwrap();
    let unit = f64::from(rc2k_joined::course::UNIT);
    let metres = |p: [i32; 3]| p.map(|v| f64::from(v) / unit);
    // Which faces use each point, and whether the builder made any of them.
    let mut made = vec![None::<bool>; image.points.len()];
    for (n, face) in image.faces.iter().enumerate() {
        if face[0] == 0x80 || face[0] == 0xFF {
            continue;
        }
        let (src, _) = origins.faces[n];
        let by_builder = origins.sources[usize::from(src)].starts_with("made by");
        for k in 0..4 {
            let p = rc2k_joined::course::dword(face, 4 + 4 * k) as usize;
            if p < made.len() {
                made[p] = Some(made[p].unwrap_or(false) || by_builder);
            }
        }
    }
    let cell = |v: f64| (v / 0.02).floor() as i64;
    let mut grid: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (id, p) in image.points.iter().enumerate() {
        if made[id].is_some() {
            let m = metres(*p);
            grid.entry([cell(m[0]), cell(m[1]), cell(m[2])])
                .or_default()
                .push(id);
        }
    }
    let mut counts = [[0usize; 2]; 2];
    let mut shown = 0;
    for (id, p) in image.points.iter().enumerate() {
        let Some(mine) = made[id] else { continue };
        let m = metres(*p);
        let c = [cell(m[0]), cell(m[1]), cell(m[2])];
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for &other in grid
                        .get(&[c[0] + dx, c[1] + dy, c[2] + dz])
                        .into_iter()
                        .flatten()
                    {
                        if other <= id {
                            continue;
                        }
                        let o = metres(image.points[other]);
                        let d = (0..3).map(|k| (m[k] - o[k]).powi(2)).sum::<f64>().sqrt();
                        if (0.001..0.02).contains(&d) {
                            counts[usize::from(mine)][usize::from(made[other].unwrap())] += 1;
                            if shown < 25 {
                                shown += 1;
                                println!(
                                    "  p{id} ({:.3}, {:.3}, {:.3}) {} / p{other} {}: {:.1} mm",
                                    m[0],
                                    m[1],
                                    m[2],
                                    if mine { "builder" } else { "stage" },
                                    if made[other].unwrap() {
                                        "builder"
                                    } else {
                                        "stage"
                                    },
                                    d * 1000.0
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    println!(
        "pairs between 1 mm and 2 cm apart: stage-stage {}, stage-builder {}, builder-builder {}",
        counts[0][0],
        counts[0][1] + counts[1][0],
        counts[1][1]
    );
}
