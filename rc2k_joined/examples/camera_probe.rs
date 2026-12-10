//! Lists the replay cameras of a built target, and for the checkpoints along the route the nearest
//! camera of each set (a measuring tool).
//! usage: camera_probe <record dir | game install> <mod programs dir> <target> [every]
//! (a game install is read as it is when the environment variable INSTALL is set)
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::{CAMERA_FIRST, CAMERA_SECOND, CourseImage, UNIT, is_marker};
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

fn metres(p: [i32; 3]) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        record: a[0].clone(),
        programs: a[1].clone(),
    };
    let every: usize = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(50);
    let (places, direction) = doc_entries::legacy_stages_of(&a[2]).unwrap();
    let built = program::build(&mut files, &Request::game(places, direction), "").unwrap();
    for line in built.report.lines().iter().filter(|l| l.contains("camera")) {
        println!("{line}");
    }
    println!("per road: {:?}", built.report.cameras.roads);
    let image = CourseImage::parse(&built.course.file()).unwrap();
    let chain = image.chain().unwrap();
    println!("faces {} chain {}", image.faces.len(), chain.len());
    let sets = [("first", CAMERA_FIRST), ("second", CAMERA_SECOND)];
    let mut cams: Vec<Vec<usize>> = Vec::new();
    for (name, kind) in sets {
        let list: Vec<usize> = (0..image.faces.len())
            .filter(|&f| is_marker(&image.faces[f], kind))
            .collect();
        println!("set {name}: {} cameras", list.len());
        cams.push(list);
    }
    let along = |c: usize| metres(image.marker_place(chain[c]));
    // per camera: nearest chain point (xz), side offset, height above that point
    for (s, list) in cams.iter().enumerate() {
        for &f in list {
            let p = metres(image.marker_place(f));
            let (best, d) = (0..chain.len())
                .map(|c| {
                    let q = along(c);
                    (c, (p[0] - q[0]).hypot(p[2] - q[2]))
                })
                .min_by(|x, y| x.1.total_cmp(&y.1))
                .unwrap();
            let q = along(best);
            if std::env::var_os("ALL").is_some() {
                println!(
                    "cam set{s} face {f} at ({:.1},{:.1},{:.1}) near cp {best} side-dist {d:.1} above {:.1}",
                    p[0],
                    p[1],
                    p[2],
                    p[1] - q[1]
                );
            }
        }
    }
    // The runs of checkpoints made by the builder (no stage's own), and of far cameras.
    let made = |c: usize| {
        built
            .course
            .origins
            .get(chain[c])
            .is_none_or(|o| o.is_none_or(|o| o.stage == rc2k_joined::course::MADE_STAGE))
    };
    let mut runs = Vec::new();
    let mut start = None;
    for c in 0..=chain.len() {
        let m = c < chain.len() && made(c);
        match (m, start) {
            (true, None) => start = Some(c),
            (false, Some(s)) => {
                runs.push((s, c - 1));
                start = None;
            }
            _ => {}
        }
    }
    println!("built checkpoint runs: {runs:?}");
    if std::env::var_os("VARIANTS").is_some() {
        for ((name, _), list) in sets.iter().zip(&cams) {
            let mut seen: std::collections::BTreeMap<Vec<u8>, usize> = Default::default();
            for &f in list {
                let mut b = image.faces[f].to_vec();
                b[4..8].fill(0);
                b[0x3C..0x40].fill(0);
                *seen.entry(b).or_default() += 1;
            }
            println!("{name}: {} distinct", seen.len());
            for (b, n) in seen.iter().take(4) {
                println!(
                    "  x{n}: {}",
                    b.iter()
                        .map(|v| format!("{v:02x}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                );
            }
        }
    }
    if let Some(list) = std::env::var_os("DUMP") {
        for f in list
            .to_string_lossy()
            .split(',')
            .filter_map(|v| v.parse::<usize>().ok())
        {
            let b = &image.faces[f];
            println!(
                "face {f}: {}",
                b.iter()
                    .map(|v| format!("{v:02x}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            let named = rc2k_joined::course::dword(b, 0x3C) as usize;
            if named < image.faces.len() {
                println!(
                    "   names face {named} kind {:02x} tex {}",
                    image.faces[named][0],
                    rc2k_joined::course::texture_of(&image.faces[named])
                );
            }
        }
    }
    if std::env::var_os("STATS").is_some() {
        let mut land = rc2k_joined::land::Land::default();
        for face in &image.faces {
            if rc2k_joined::course::is_geometry(face) {
                let c: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
                land.add_face(&c);
            }
        }
        // Route distance of each checkpoint.
        let mut s = vec![0.0f64; chain.len()];
        for c in 1..chain.len() {
            let (p, q) = (along(c - 1), along(c));
            s[c] = s[c - 1] + (p[0] - q[0]).hypot(p[2] - q[2]);
        }
        println!(
            "route {:.0} m; checkpoint spacing {:.2} m",
            s[chain.len() - 1],
            s[chain.len() - 1] / chain.len() as f64
        );
        for (name, list) in sets.iter().zip(&cams) {
            let mut rows = Vec::new();
            let mut abovs: Vec<f64> = Vec::new();
            for &f in list {
                if built
                    .course
                    .origins
                    .get(f)
                    .is_some_and(|o| o.is_none_or(|o| o.stage == rc2k_joined::course::MADE_STAGE))
                {
                    continue;
                }
                let p = metres(image.marker_place(f));
                let best = (0..chain.len())
                    .min_by(|&x, &y| {
                        let (a, b) = (along(x), along(y));
                        (p[0] - a[0])
                            .hypot(p[2] - a[2])
                            .total_cmp(&(p[0] - b[0]).hypot(p[2] - b[2]))
                    })
                    .unwrap();
                let q = along(best);
                let n = (best + 1).min(chain.len() - 1).max(1);
                let (a, b) = (along(n - 1), along(n));
                let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
                let len = dx.hypot(dz).max(1e-9);
                let side = ((p[0] - q[0]) * dz - (p[2] - q[2]) * dx) / len;
                let ahead = ((p[0] - q[0]) * dx + (p[2] - q[2]) * dz) / len;
                let above = land.top(p[0], p[2]).map_or(f64::NAN, |top| p[1] - top);
                rows.push((s[best] + ahead, side, p[1] - q[1], f));
                abovs.push(above);
            }
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut gaps: Vec<f64> = rows.windows(2).map(|w| w[1].0 - w[0].0).collect();
            gaps.sort_by(f64::total_cmp);
            let mut sides: Vec<f64> = rows.iter().map(|r| r.1.abs()).collect();
            sides.sort_by(f64::total_cmp);
            let mut ups: Vec<f64> = rows.iter().map(|r| r.2).collect();
            ups.sort_by(f64::total_cmp);
            abovs.retain(|v| !v.is_nan());
            abovs.sort_by(f64::total_cmp);
            println!(
                "  above local land: p10 {:.2} p50 {:.2} p90 {:.2} ({} of {})",
                abovs[abovs.len() / 10],
                abovs[abovs.len() / 2],
                abovs[abovs.len() * 9 / 10],
                abovs.len(),
                rows.len()
            );
            if std::env::var_os("HIST").is_some() {
                let mut h = std::collections::BTreeMap::new();
                for v in &abovs {
                    *h.entry((v * 10.0).round() as i32).or_insert(0) += 1;
                }
                println!("  above histogram (0.1 m): {h:?}");
                let mut h = std::collections::BTreeMap::new();
                for r in &rows {
                    *h.entry((r.1.abs() / 1.0).round() as i32).or_insert(0) += 1;
                }
                println!("  side histogram (1 m): {h:?}");
            }
            let pc = |v: &Vec<f64>, q: f64| v[((v.len() - 1) as f64 * q) as usize];
            println!(
                "{} (stage cameras {}): gap p10 {:.1} p50 {:.1} p90 {:.1} | side p10 {:.1} p50 {:.1} p90 {:.1} | up p10 {:.1} p50 {:.1} p90 {:.1}; left {} right {}",
                name.0,
                rows.len(),
                pc(&gaps, 0.1),
                pc(&gaps, 0.5),
                pc(&gaps, 0.9),
                pc(&sides, 0.1),
                pc(&sides, 0.5),
                pc(&sides, 0.9),
                pc(&ups, 0.1),
                pc(&ups, 0.5),
                pc(&ups, 0.9),
                rows.iter().filter(|r| r.1 > 0.0).count(),
                rows.iter().filter(|r| r.1 < 0.0).count()
            );
            if std::env::var_os("ROWS").is_some() {
                for r in rows.iter().skip(200).take(40) {
                    println!("  s {:.0} side {:.1} up {:.1} face {}", r.0, r.1, r.2, r.3);
                }
            }
        }
    }
    // checkpoints: nearest camera by the game's rule (xz distance)
    for c in (0..chain.len()).step_by(every) {
        let q = along(c);
        let mut line = format!("cp {c} ({:.0},{:.0},{:.0})", q[0], q[1], q[2]);
        for list in &cams {
            let near = list
                .iter()
                .map(|&f| {
                    let p = metres(image.marker_place(f));
                    (f, (p[0] - q[0]).hypot(p[2] - q[2]), p)
                })
                .min_by(|x, y| x.1.total_cmp(&y.1));
            match near {
                Some((f, d, p)) => {
                    line.push_str(&format!(" | cam {f} d={d:.0} dy={:.1}", p[1] - q[1]));
                }
                None => line.push_str(" | none"),
            }
        }
        println!("{line}");
    }
}
