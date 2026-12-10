//! Counts the course's faces by who made them, how they stand and whether they are two-sided (a
//! measuring tool): usage: sides_probe <record dir> <mod programs dir> [target]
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
    for target in doc_entries::legacy_targets() {
        if only.is_some_and(|t| *t != target) {
            continue;
        }
        let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
        let built = program::build(&mut files, &Request::game(places, direction), "").unwrap();
        let image = CourseImage::parse(&built.course.file()).unwrap();
        // [made, stage] x [upright, flat] -> (faces, two-sided)
        let mut count = [[(0usize, 0usize); 2]; 2];
        let mut textures: std::collections::BTreeMap<(bool, u16), (usize, usize)> =
            Default::default();
        for n in 0..image.faces.len() {
            let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                continue;
            };
            let made = built
                .course
                .origins
                .get(n)
                .copied()
                .flatten()
                .is_some_and(|o| o.stage == 0);
            let flat = info.flatness.is_some_and(|f| f >= inspect::UPRIGHT_BELOW);
            let two = image.faces[n][0] & 8 != 0;
            let c = &mut count[usize::from(!made)][usize::from(flat)];
            c.0 += 1;
            c.1 += usize::from(two);
            if !flat && matches!(info.class, inspect::Class::Fence | inspect::Class::Wall) {
                let t = textures.entry((made, info.texture)).or_default();
                t.0 += 1;
                t.1 += usize::from(two);
            }
        }
        // The made walls whose front is turned from the road: the nearest drivable ground's centre (the stages' too)
        // lies behind them (the front is where the builder's `face_toward` puts it).
        let mut ground: std::collections::HashMap<(i32, i32), Vec<[f64; 3]>> = Default::default();
        for n in 0..image.faces.len() {
            if let Some(info) = inspect::describe(&image, &built.course.origins, n)
                && info.class == inspect::Class::Ground
            {
                ground
                    .entry((
                        (info.centre[0] / 8.0).floor() as i32,
                        (info.centre[2] / 8.0).floor() as i32,
                    ))
                    .or_default()
                    .push(info.centre);
            }
        }
        let mut seen_from_back = [0usize; 2];
        let mut walls = [0usize; 2];
        for n in 0..image.faces.len() {
            if built
                .course
                .origins
                .get(n)
                .copied()
                .flatten()
                .is_none_or(|o| o.stage != 0)
            {
                continue;
            }
            let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                continue;
            };
            if info.flatness.is_some_and(|f| f >= inspect::UPRIGHT_BELOW) || info.corners.len() != 4
            {
                continue;
            }
            let c = &info.corners;
            let ring = [c[0], c[1], c[3], c[2]];
            let mut normal = (0.0, 0.0);
            for k in 0..4 {
                let (a, b) = (ring[k], ring[(k + 1) % 4]);
                normal.0 += a[1] * b[2] - a[2] * b[1];
                normal.1 += a[0] * b[1] - a[1] * b[0];
            }
            let (cx, cz) = (
                (info.centre[0] / 8.0).floor() as i32,
                (info.centre[2] / 8.0).floor() as i32,
            );
            let mut best: Option<([f64; 3], f64)> = None;
            for r in 0..=10 {
                for x in cx - r..=cx + r {
                    for z in cz - r..=cz + r {
                        if (x - cx).abs().max((z - cz).abs()) != r {
                            continue;
                        }
                        for g in ground.get(&(x, z)).into_iter().flatten() {
                            let d = (g[0] - info.centre[0]).hypot(g[2] - info.centre[2]);
                            if best.is_none_or(|b| d < b.1) {
                                best = Some((*g, d));
                            }
                        }
                    }
                }
                if best.is_some() {
                    break;
                }
            }
            let Some((g, _)) = best else { continue };
            let facing = normal.0 * (g[0] - info.centre[0]) + normal.1 * (g[2] - info.centre[2]);
            let two = image.faces[n][0] & 8 != 0;
            walls[usize::from(two)] += 1;
            if facing < 0.0 {
                seen_from_back[usize::from(two)] += 1;
            }
        }
        println!(
            "{target}: made walls one-sided {} (front away from the road: {}), two-sided {} (front away: {})",
            walls[0], seen_from_back[0], walls[1], seen_from_back[1]
        );
        println!(
            "{target}: made upright {} ({} two-sided), made flat {} ({}), stage upright {} ({}), stage flat {} ({})",
            count[0][0].0,
            count[0][0].1,
            count[0][1].0,
            count[0][1].1,
            count[1][0].0,
            count[1][0].1,
            count[1][1].0,
            count[1][1].1
        );
        if std::env::var("TEXTURES").is_ok() {
            for ((made, texture), (n, two)) in textures {
                if n > 100 {
                    println!(
                        "   {} texture {texture}: {n} faces, {two} two-sided",
                        if made { "made" } else { "stage" }
                    );
                }
            }
        }
    }
}
