//! Lists each join of the targets with what the builder reports about it (a measuring tool): the
//! places of its two ends, and the report's lines.
//! usage: transition_probe <record dir | game install> <mod programs dir> [target]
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
            // The install's files, the names matched without regard to case; a stage's source
            // course is the packed one.
            let (key, packed) = match key.strip_prefix("srclvls/") {
                Some(rest) => (format!("files/levels/{rest}.sq"), true),
                None => (key.to_owned(), false),
            };
            let mut path = std::path::PathBuf::from(&self.record);
            for part in key.split('/') {
                let found = std::fs::read_dir(&path)
                    .map_err(|_| ReadError::NotFound)?
                    .flatten()
                    .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))
                    .ok_or(ReadError::NotFound)?;
                path = found.path();
            }
            let bytes = std::fs::read(path).map_err(|_| ReadError::NotFound)?;
            if !packed {
                return Ok(bytes);
            }
            let dwords = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
            let mut buffer = vec![0u8; dwords * 4 + bytes.len() + 0x10];
            buffer[..bytes.len()].copy_from_slice(&bytes);
            let written = rc2k_core::files::packed::unpack(&mut buffer, bytes.len())
                .map_err(|_| ReadError::NotFound)?;
            buffer.truncate(written);
            return Ok(buffer);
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
        if std::env::var_os("REPORT").is_some() {
            for line in built.report.lines() {
                println!("REPORT {target} {line}");
            }
        }
        let joins: Vec<[u32; 2]> = frame.joins().collect();
        for (join, stages) in joins.iter().enumerate() {
            let (from, to) = frame.ends(join).unwrap();
            let total = to - from;
            let ground = |x: f64, z: f64| {
                let near = inspect::faces_near(&image, (x, z), 30.0);
                inspect::ground_below(&image, &near, [x, 1.0e6, z], None)
            };
            for (end, at) in [("start", 0.0), ("middle", total / 2.0), ("end", total)] {
                let ((x, z), (dx, dz), _) = frame.point_at(join, at).unwrap();
                println!(
                    "JOIN {target} {join} {}-{} {end} {x:.1} {:.1} {z:.1} {dx:.3} {dz:.3} {total:.0}",
                    stages[0],
                    stages[1],
                    ground(x, z).unwrap_or(0.0),
                );
                // The views of the place: a driver's, and one from above and behind.
                let yaw = dx.atan2(dz).to_degrees();
                for (view, back, up, pitch) in
                    [("drive", 20.0, 1.3, -4.0), ("high", 38.0, 10.0, -15.0)]
                {
                    let (cx, cz) = (x - dx * back, z - dz * back);
                    let y = ground(cx, cz).or(ground(x, z)).unwrap_or(0.0) + up;
                    println!(
                        "CAM {target} j{join}_{}_{}_{end}_{view} {cx:.1} {y:.1} {cz:.1} {yaw:.1} {pitch:.1}",
                        stages[0], stages[1]
                    );
                }
            }
        }
    }
}
