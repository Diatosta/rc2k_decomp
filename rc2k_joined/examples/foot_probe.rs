//! The light of the land's corners by their distance from the nearest wall foot, for the land and
//! walls the stages made and for those the builder made (a measuring tool).
//! usage: foot_probe <record dir> <mod programs dir> [target]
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
        } else {
            format!("{}/{}", self.record, key.replace('/', "__"))
        };
        std::fs::read(path).map_err(|_| ReadError::NotFound)
    }
    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

const BUCKETS: [f64; 8] = [0.3, 1.0, 2.0, 4.0, 6.0, 9.0, 14.0, 1e9];

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        record: a[0].clone(),
        programs: a[1].clone(),
    };
    let target = a.get(2).map_or("wales_fwd", String::as_str);
    let (places, direction) = doc_entries::legacy_stages_of(target).unwrap();
    let built = program::build(&mut files, &Request::game(places, direction), "").unwrap();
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
    // Feet per made-or-not, in 8 m cells.
    let mut feet: [HashMap<(i32, i32), Vec<[f64; 4]>>; 2] = Default::default();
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
        for x in ((p[0].min(q[0]) - 20.0) / 8.0).floor() as i32
            ..=((p[0].max(q[0]) + 20.0) / 8.0).floor() as i32
        {
            for z in ((p[2].min(q[2]) - 20.0) / 8.0).floor() as i32
                ..=((p[2].max(q[2]) + 20.0) / 8.0).floor() as i32
            {
                feet[usize::from(!made(n))]
                    .entry((x, z))
                    .or_default()
                    .push(seg);
            }
        }
    }
    let mut seen: HashSet<(usize, bool)> = HashSet::new();
    let mut stats: BTreeMap<(bool, usize), Vec<u8>> = BTreeMap::new();
    for n in 0..image.faces.len() {
        let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
            continue;
        };
        if info.class
            != if std::env::var_os("SCENERY").is_some() {
                inspect::Class::Scenery
            } else {
                inspect::Class::Ground
            }
            || info.corners.len() != 4
        {
            continue;
        }
        let mine = made(n);
        for k in 0..4 {
            let point = rc2k_joined::course::dword(&image.faces[n], 4 + 4 * k) as usize;
            if !seen.insert((point, mine)) {
                continue;
            }
            let c = info.corners[k];
            let Some(list) = feet[usize::from(!mine)]
                .get(&((c[0] / 8.0).floor() as i32, (c[2] / 8.0).floor() as i32))
            else {
                continue;
            };
            let d = list
                .iter()
                .map(|s| {
                    let (dx, dz) = (s[2] - s[0], s[3] - s[1]);
                    let l = dx * dx + dz * dz;
                    let t = if l < 1e-9 {
                        0.0
                    } else {
                        (((c[0] - s[0]) * dx + (c[2] - s[1]) * dz) / l).clamp(0.0, 1.0)
                    };
                    (c[0] - s[0] - t * dx).hypot(c[2] - s[1] - t * dz)
                })
                .fold(f64::MAX, f64::min);
            if d > 20.0 {
                continue;
            }
            let b = BUCKETS.iter().position(|&e| d < e).unwrap();
            stats
                .entry((mine, b))
                .or_default()
                .push(image.faces[n][0x14 + k]);
        }
    }
    for ((mine, b), mut v) in stats {
        v.sort_unstable();
        let q = |f: f64| v[((v.len() - 1) as f64 * f) as usize];
        println!(
            "{} < {:>5.1} m n {:>6} light p10 {:3} p30 {:3} p50 {:3} p70 {:3} p90 {:3}",
            if mine { "builder" } else { "stage  " },
            BUCKETS[b],
            v.len(),
            q(0.1),
            q(0.3),
            q(0.5),
            q(0.7),
            q(0.9)
        );
    }
}
