//! Lists the stage and file number of every face of a stage that a built target holds
//! (a measuring tool).
//! usage: origins_probe <record dir> <mod programs dir> <target>
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::{CourseImage, is_geometry};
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
    let (places, direction) = doc_entries::legacy_stages_of(&a[2]).unwrap();
    let built = program::build(&mut files, &Request::game(places, direction), "").unwrap();
    let image = CourseImage::parse(&built.course.file()).unwrap();
    for n in 0..image.faces.len() {
        if !is_geometry(&image.faces[n]) {
            continue;
        }
        let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
            continue;
        };
        if let Some(o) = info.origin {
            let (lo, hi) = info
                .corners
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), c| (l.min(c[1]), h.max(c[1])));
            println!(
                "{} {} {:?} ({:.0},{:.0},{:.0}) height {:.1}",
                o.stage,
                o.face,
                info.class,
                info.centre[0],
                info.centre[1],
                info.centre[2],
                hi - lo
            );
        }
    }
}
