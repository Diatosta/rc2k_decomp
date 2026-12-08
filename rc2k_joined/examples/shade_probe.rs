//! Lists the land corners at a tree wall's foot that are lit, by who made the land and the wall
//! (a measuring tool).
//! usage: shade_probe <record dir | game install> <mod programs dir> [target]
//! (a game install is read as it is when the environment variable INSTALL is set)
#![allow(
    clippy::disallowed_methods,
    clippy::type_complexity,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::doc_entries;
use rc2k_joined::inspect;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};
use std::collections::{BTreeMap, HashMap, HashSet};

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
        } else if std::env::var_os("INSTALL").is_some() {
            format!("{}/{key}", self.record)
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
    let built = program::build(&mut files, &Request { places, direction }, "").unwrap();
    for line in built
        .report
        .lines()
        .iter()
        .filter(|l| l.contains("tree walls"))
    {
        println!("{line}");
    }
    let image = CourseImage::parse(&built.course.file()).unwrap();
    let made = |n: usize| {
        built
            .course
            .origins
            .get(n)
            .copied()
            .flatten()
            .is_some_and(|o| o.stage == 0)
    };
    let mut feet: HashMap<(i32, i32), Vec<([f64; 4], bool)>> = HashMap::new();
    for n in 0..image.faces.len() {
        let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
            continue;
        };
        if info.corners.len() != 4 || info.flatness.is_none_or(|f| f >= inspect::UPRIGHT_BELOW) {
            continue;
        }
        let (lo, hi) = info
            .corners
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, h), c| (l.min(c[1]), h.max(c[1])));
        if hi - lo < 4.0 {
            continue;
        }
        let mut order = [0usize, 1, 2, 3];
        order.sort_by(|&x, &y| info.corners[x][1].total_cmp(&info.corners[y][1]));
        let (p, q) = (info.corners[order[0]], info.corners[order[1]]);
        let seg = [p[0], p[2], q[0], q[2]];
        for x in ((p[0].min(q[0]) - 1.0) / 8.0).floor() as i32
            ..=((p[0].max(q[0]) + 1.0) / 8.0).floor() as i32
        {
            for z in ((p[2].min(q[2]) - 1.0) / 8.0).floor() as i32
                ..=((p[2].max(q[2]) + 1.0) / 8.0).floor() as i32
            {
                feet.entry((x, z)).or_default().push((seg, made(n)));
            }
        }
    }
    if let Ok(at) = std::env::var("POS") {
        let v: Vec<f64> = at.split(',').filter_map(|t| t.parse().ok()).collect();
        for n in 0..image.faces.len() {
            let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                continue;
            };
            if info
                .corners
                .iter()
                .any(|c| (c[0] - v[0]).hypot(c[2] - v[1]) < 12.0)
            {
                let lights: Vec<u8> = (0..info.corners.len())
                    .map(|k| image.faces[n][0x14 + k])
                    .collect();
                println!(
                    "face {n} kind {:02x} sw {:04x} tex {} {:?} mine {} corners {:?} light {lights:?}",
                    image.faces[n][1],
                    info.switches,
                    info.texture,
                    info.class,
                    made(n),
                    info.corners
                        .iter()
                        .map(|c| [
                            (c[0] * 10.0).round() / 10.0,
                            (c[1] * 10.0).round() / 10.0,
                            (c[2] * 10.0).round() / 10.0
                        ])
                        .collect::<Vec<_>>()
                );
            }
        }
    }
    let mut seen: HashSet<usize> = HashSet::new();
    let mut count: BTreeMap<(bool, bool, bool, bool), usize> = BTreeMap::new();
    let mut shown: HashMap<(bool, bool), usize> = HashMap::new();
    for n in 0..image.faces.len() {
        let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
            continue;
        };
        if !matches!(info.class, inspect::Class::Ground | inspect::Class::Scenery)
            || info.corners.len() != 4
        {
            continue;
        }
        let mine = made(n);
        let scenery = info.class == inspect::Class::Scenery;
        for k in 0..4 {
            let point = rc2k_joined::course::dword(&image.faces[n], 4 + 4 * k) as usize;
            if !seen.insert(point) {
                continue;
            }
            let c = info.corners[k];
            let Some(list) = feet.get(&((c[0] / 8.0).floor() as i32, (c[2] / 8.0).floor() as i32))
            else {
                continue;
            };
            let mut best = (f64::MAX, false);
            for (s, wm) in list {
                let (dx, dz) = (s[2] - s[0], s[3] - s[1]);
                let l = dx * dx + dz * dz;
                let t = if l < 1e-9 {
                    0.0
                } else {
                    (((c[0] - s[0]) * dx + (c[2] - s[1]) * dz) / l).clamp(0.0, 1.0)
                };
                let d = (c[0] - s[0] - t * dx).hypot(c[2] - s[1] - t * dz);
                if d < best.0 {
                    best = (d, *wm);
                }
            }
            if best.0 > 0.3 {
                continue;
            }
            let lit = image.faces[n][0x14 + k] >= 128;
            *count.entry((scenery, mine, best.1, lit)).or_default() += 1;
            if lit && (mine || best.1) {
                let e = shown.entry((mine, best.1)).or_default();
                *e += 1;
                if (mine || best.1) && *e % 4 == 1 {
                    println!(
                        "lit: land mine {mine} wall mine {} face {n} at {:.1} {:.1} {:.1} light {}",
                        best.1,
                        c[0],
                        c[1],
                        c[2],
                        image.faces[n][0x14 + k]
                    );
                }
            }
        }
    }
    for ((scenery, lm, wm, lit), n) in count {
        println!("scenery {scenery} land mine {lm} wall mine {wm} lit {lit}: {n}");
    }
}
