//! Lists the upright faces of a built target near a place, with the stage and face they come from
//! (a measuring tool).
//! usage: wall_probe <record dir> <mod programs dir> <target> <x> <z> <reach>
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::{CourseImage, MADE_STAGE, UNIT, is_geometry};
use rc2k_joined::doc_entries;
use rc2k_joined::inspect;
use rc2k_joined::land::Land;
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
    let (places, direction) = doc_entries::legacy_stages_of(&a[2]).unwrap();
    let built = program::build(&mut files, &Request::game(places, direction), "").unwrap();
    let image = CourseImage::parse(&built.course.file()).unwrap();
    let num = |i: usize| -> f64 { a[i].parse().unwrap() };
    let (x, z, reach) = (num(3), num(4), num(5));
    // The land of the stages and of the builder, to say what a wall's foot stands on.
    let (mut stage_land, mut builder_land) = (Land::default(), Land::default());
    for n in 0..image.faces.len() {
        if !is_geometry(&image.faces[n]) {
            continue;
        }
        let c: Vec<[i32; 3]> = (0..4).map(|k| image.corner(&image.faces[n], k)).collect();
        if built
            .course
            .origins
            .get(n)
            .copied()
            .flatten()
            .is_none_or(|o| o.stage == MADE_STAGE)
        {
            builder_land.add_face(&c);
        } else {
            stage_land.add_face(&c);
        }
    }
    let m = |p: [i32; 3]| p.map(|v| f64::from(v) / f64::from(UNIT));
    for n in 0..image.faces.len() {
        if !is_geometry(&image.faces[n]) {
            continue;
        }
        let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
            continue;
        };
        if let Ok(want) = std::env::var("ORIGIN") {
            let w: Vec<u32> = want.split(',').map(|v| v.parse().unwrap()).collect();
            if info
                .origin
                .is_some_and(|o| o.stage == w[0] && o.face == w[1])
            {
                println!("origin {want} is face {n} centre {:.1?}", info.centre);
            }
        }
        if info.flatness.is_none_or(|f| f >= 0.5) && std::env::var_os("ALL").is_none() {
            continue;
        }
        if (info.centre[0] - x).hypot(info.centre[2] - z) > reach {
            continue;
        }
        let (lo, hi) = info
            .corners
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, h), c| (l.min(c[1]), h.max(c[1])));
        let c: Vec<[f64; 3]> = (0..4)
            .map(|k| m(image.corner(&image.faces[n], k)))
            .collect();
        let mut order = [0, 1, 2, 3];
        order.sort_by(|&p, &q| c[p][1].total_cmp(&c[q][1]));
        let (fa, fb) = (c[order[0]], c[order[1]]);
        let (mut on_stage, mut on_builder, mut tight) = (0, 0, 0);
        for k in 0..5 {
            let t = k as f64 / 4.0;
            let (x, y, z) = (
                fa[0] + (fb[0] - fa[0]) * t,
                fa[1] + (fb[1] - fa[1]) * t,
                fa[2] + (fb[2] - fa[2]) * t,
            );
            tight += usize::from(
                stage_land
                    .top(x, z)
                    .is_some_and(|top| (top - y).abs() <= 0.8),
            );
            on_stage += usize::from(
                stage_land
                    .top(x, z)
                    .is_some_and(|top| (top - y).abs() <= 3.0),
            );
            on_builder += usize::from(
                builder_land
                    .top(x, z)
                    .is_some_and(|top| (top - y).abs() <= 3.0),
            );
        }
        // How far the top edge lies from the foot in the plan (a leaning or drawn-out wall).
        let skew = {
            let (ta, tb) = (c[order[2]], c[order[3]]);
            let mid = |p: [f64; 3], q: [f64; 3]| [(p[0] + q[0]) / 2.0, (p[2] + q[2]) / 2.0];
            let (f, t) = (mid(fa, fb), mid(ta, tb));
            (f[0] - t[0]).hypot(f[1] - t[1])
        };
        // The stage's land under the face's middle: how far (metres) the face is above it.
        let mid_h = c.iter().map(|q| q[1]).sum::<f64>() / 4.0;
        let (mx, mz) = (
            c.iter().map(|q| q[0]).sum::<f64>() / 4.0,
            c.iter().map(|q| q[2]).sum::<f64>() / 4.0,
        );
        let over = stage_land
            .top(mx, mz)
            .map_or("none".to_string(), |t| format!("{:.1}", mid_h - t));
        println!(
            "over {over} skew {skew:.1} tight {tight}/5 stage-land {on_stage}/5 builder-land {on_builder}/5 face {n} {} tex {} {:?} centre ({:.1},{:.1},{:.1}) y {:.1}..{:.1} {}",
            info.origin.map_or("builder".to_string(), |o| format!(
                "stage {} face {}",
                o.stage, o.face
            )),
            info.texture,
            info.class,
            info.centre[0],
            info.centre[1],
            info.centre[2],
            lo,
            hi,
            if info.made.is_some() { "made" } else { "" }
        );
    }
}
