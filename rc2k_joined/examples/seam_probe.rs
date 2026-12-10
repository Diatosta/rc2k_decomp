//! Land vertices that lie under or over a wall's foot line in plan but not at its height (a
//! measuring tool): usage seam_probe <record dir> <mod programs dir> <target> [x,z,radius to list]
#![allow(
    clippy::disallowed_methods,
    clippy::type_complexity,
    clippy::needless_range_loop,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::doc_entries;
use rc2k_joined::inspect::{self, Class};
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};
use std::collections::HashMap;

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
    let list: Option<Vec<f64>> = a
        .get(3)
        .map(|s| s.split(',').filter_map(|w| w.parse().ok()).collect());
    let (places, direction) = doc_entries::legacy_stages_of(target).unwrap();
    let built = program::build(&mut files, &Request::game(places, direction), "").unwrap();
    let image = CourseImage::parse(&built.course.file()).unwrap();
    let n = image.faces.len();
    // Level vertices by 4 m cell: (face, corner, place).
    let mut cells: HashMap<(i32, i32), Vec<(usize, usize, [f64; 3])>> = HashMap::new();
    let mut feet = Vec::new();
    let mut tops: Vec<(usize, [f64; 3], [f64; 3])> = Vec::new();
    let mut made = vec![false; n];
    for i in 0..n {
        let Some(info) = inspect::describe(&image, &built.course.origins, i) else {
            continue;
        };
        made[i] = built
            .course
            .origins
            .get(i)
            .copied()
            .flatten()
            .is_some_and(|o| o.stage == 0);
        let f = info.flatness.unwrap_or(1.0);
        if f >= 0.5 {
            for (k, p) in info.corners.iter().enumerate() {
                cells
                    .entry(((p[0] / 4.0).floor() as i32, (p[2] / 4.0).floor() as i32))
                    .or_default()
                    .push((i, k, *p));
            }
        } else if matches!(info.class, Class::Wall | Class::Fence | Class::Slope)
            && info.corners.len() == 4
        {
            // The foot: the two lowest corners.
            let mut order = [0usize, 1, 2, 3];
            order.sort_by(|&x, &y| info.corners[x][1].total_cmp(&info.corners[y][1]));
            let (p, q) = (info.corners[order[0]], info.corners[order[1]]);
            if (p[0] - q[0]).hypot(p[2] - q[2]) > 0.5 {
                feet.push((i, p, q));
            }
            // The top edge: the two highest corners.
            tops.push((i, info.corners[order[2]], info.corners[order[3]]));
        }
    }
    // A foot that is another face's top edge is the join of two rows of a stack, not a foot.
    let key = |p: [f64; 3]| {
        (
            (p[0] * 20.0).round() as i64,
            (p[1] * 20.0).round() as i64,
            (p[2] * 20.0).round() as i64,
        )
    };
    let mut top_set = std::collections::HashSet::new();
    for &(_, p, q) in &tops {
        top_set.insert((key(p), key(q)));
        top_set.insert((key(q), key(p)));
    }
    feet.retain(|&(_, p, q)| !top_set.contains(&(key(p), key(q))));
    let mut total = [0usize; 2];
    // Plan places of the made faces' corners by 16 m cell, to tell stage faces near them.
    let mut made_cells: std::collections::HashSet<(i32, i32)> = std::collections::HashSet::new();
    for i in 0..n {
        if made[i]
            && let Some(info) = inspect::describe(&image, &built.course.origins, i)
        {
            for p in &info.corners {
                made_cells.insert(((p[0] / 16.0).floor() as i32, (p[2] / 16.0).floor() as i32));
            }
        }
    }
    let near_made = |p: [f64; 3]| {
        let (cx, cz) = ((p[0] / 16.0).floor() as i32, (p[2] / 16.0).floor() as i32);
        (cx - 4..=cx + 4).any(|x| (cz - 4..=cz + 4).any(|z| made_cells.contains(&(x, z))))
    };
    // [land made][wall made or near][bucket]
    let mut hist = [[[0usize; 6]; 2]; 3];
    let bounds = [0.1, 0.25, 0.5, 1.0, 2.0, 3.0];
    let mut seen = std::collections::HashSet::new();
    let mut rows = Vec::new();
    for &(face, p, q) in &feet {
        let (dx, dz) = (q[0] - p[0], q[2] - p[2]);
        let len2 = dx * dx + dz * dz;
        let (x0, x1) = (p[0].min(q[0]) - 0.5, p[0].max(q[0]) + 0.5);
        let (z0, z1) = (p[2].min(q[2]) - 0.5, p[2].max(q[2]) + 0.5);
        for cx in ((x0 / 4.0).floor() as i32)..=((x1 / 4.0).floor() as i32) {
            for cz in ((z0 / 4.0).floor() as i32)..=((z1 / 4.0).floor() as i32) {
                for &(lf, k, v) in cells.get(&(cx, cz)).into_iter().flatten() {
                    let t = (((v[0] - p[0]) * dx + (v[2] - p[2]) * dz) / len2).clamp(0.0, 1.0);
                    let (fx, fy, fz) = (p[0] + t * dx, p[1] + t * (q[1] - p[1]), p[2] + t * dz);
                    let plan = (v[0] - fx).hypot(v[2] - fz);
                    let dy = v[1] - fy;
                    if plan < 0.3 && dy.abs() > 0.03 && dy.abs() < 3.0 {
                        total[usize::from(made[lf])] += 1;
                        rows.push((face, made[face], lf, k, v, plan, dy));
                        let pk = (
                            (v[0] * 100.0).round() as i64,
                            (v[1] * 100.0).round() as i64,
                            (v[2] * 100.0).round() as i64,
                        );
                        if seen.insert((pk, face)) {
                            let group = if made[lf] {
                                0
                            } else if near_made(v) {
                                1
                            } else {
                                2
                            };
                            let b = bounds.iter().position(|&l| dy.abs() <= l).unwrap_or(5);
                            hist[group][usize::from(made[face])][b] += 1;
                        }
                    }
                }
            }
        }
    }
    if let Ok(count) = std::env::var("CAMS") {
        // Cameras at the largest offsets: a spot 14 m out from the wall's foot on the land's side,
        // looking at the foot (x y z yaw pitch).
        let count: usize = count.parse().unwrap_or(5);
        let band: Vec<f64> = std::env::var("DY")
            .unwrap_or_else(|_| "0.0,9.0".into())
            .split(',')
            .filter_map(|w| w.parse().ok())
            .collect();
        let mut order: Vec<usize> = (0..rows.len())
            .filter(|&i| {
                made[rows[i].2]
                    && made[rows[i].0]
                    && rows[i].6.abs() >= band[0]
                    && rows[i].6.abs() <= band[1]
                    && rows[i].5 < 0.05
            })
            .collect();
        order.sort_by(|&a, &b| rows[b].6.abs().total_cmp(&rows[a].6.abs()));
        let mut shown: Vec<[f64; 3]> = Vec::new();
        for i in order {
            let r = &rows[i];
            if shown
                .iter()
                .any(|s| (s[0] - r.4[0]).hypot(s[2] - r.4[2]) < 150.0)
            {
                continue;
            }
            let Some(land) = inspect::describe(&image, &built.course.origins, r.2) else {
                continue;
            };
            let (dx, dz) = (land.centre[0] - r.4[0], land.centre[2] - r.4[2]);
            let l = dx.hypot(dz).max(1e-6);
            let (dx, dz) = (dx / l, dz / l);
            let cam = [r.4[0] + dx * 14.0, r.4[1] + 6.0, r.4[2] + dz * 14.0];
            let yaw = (-dx).atan2(-dz).to_degrees();
            let pitch = -(6.0f64 / 14.0).atan().to_degrees();
            println!(
                "cam {:.1} {:.1} {:.1} {:.1} {:.1}   (land {} corner {} dy {:.2} wall {})",
                cam[0], cam[1], cam[2], yaw, pitch, r.2, r.3, r.6, r.0
            );
            shown.push(r.4);
            if shown.len() >= count {
                break;
            }
        }
    }
    if std::env::var("MADE").is_ok() {
        for r in &rows {
            if made[r.2] {
                let o = built.course.origins[r.2].unwrap().face;
                let wo = built.course.origins[r.0].map(|o| (o.stage, o.face));
                println!(
                    "land face {} (made {o}) corner {} at {:.2},{:.2},{:.2} wall face {} {:?} plan {:.2} dy {:.2}",
                    r.2, r.3, r.4[0], r.4[1], r.4[2], r.0, wo, r.5, r.6
                );
            }
        }
    }
    for r in &rows {
        if let Some(v) = &list
            && (r.4[0] - v[0]).hypot(r.4[2] - v[1]) < v[2]
        {
            println!(
                "wall face {} (made {}) land face {} corner {} at {:.2},{:.2},{:.2}: plan {:.2} dy {:.2}",
                r.0, r.1, r.2, r.3, r.4[0], r.4[1], r.4[2], r.5, r.6
            );
        }
    }
    for (g, name) in [
        "made land",
        "stage land near made faces (<64 m)",
        "stage land far",
    ]
    .iter()
    .enumerate()
    {
        println!(
            "  {name}: against stage walls {:?}, against made walls {:?}  (|dy| <0.1 <0.25 <0.5 <1 <2 <3)",
            hist[g][0], hist[g][1]
        );
    }
    let mut feet_hit: std::collections::HashSet<usize> = std::collections::HashSet::new();
    for r in &rows {
        if made[r.2] {
            feet_hit.insert(r.0);
        }
    }
    println!(
        "{target}: walls' feet with builder's land off their height: {}",
        feet_hit.len()
    );
    println!(
        "{target}: land corners within 0.3 m (plan) of a wall foot but 3 cm to 3 m off its height: stage land {}, made land {}",
        total[0], total[1]
    );
}
