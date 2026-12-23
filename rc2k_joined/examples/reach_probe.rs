//! How far from 0 the joins of each target lie, and how far its course reaches (a measuring tool).
//! usage: reach_probe <install dir> <joins.toml> [target]
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::doc_entries;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};

struct Files {
    install: String,
    joins: String,
}

impl Source for Files {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        if key == JOINS_FILE {
            return std::fs::read(&self.joins).map_err(|_| ReadError::NotFound);
        }
        if let Some(rest) = key.strip_prefix("srclvls/") {
            if !rest.ends_with("/cdat00c") {
                return Err(ReadError::NotFound);
            }
            let path = format!("{}/files/levels/{}.SQ", self.install, rest.to_uppercase());
            let packed = std::fs::read(path).map_err(|_| ReadError::NotFound)?;
            let unpacked = u32::from_le_bytes(packed[12..16].try_into().unwrap()) as usize * 4
                + (packed.len() & 3);
            let mut buffer = vec![0u8; unpacked + packed.len() + 0x10];
            buffer[..packed.len()].copy_from_slice(&packed);
            let n = rc2k_core::files::packed::unpack(&mut buffer, packed.len()).unwrap();
            buffer.truncate(n);
            return Ok(buffer);
        }
        let mut path = std::path::PathBuf::from(&self.install);
        for part in key.split('/') {
            let found = std::fs::read_dir(&path)
                .map_err(|_| ReadError::NotFound)?
                .filter_map(Result::ok)
                .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))
                .ok_or(ReadError::NotFound)?;
            path = found.path();
        }
        std::fs::read(path).map_err(|_| ReadError::NotFound)
    }
    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        install: a[0].clone(),
        joins: a[1].clone(),
    };
    for target in doc_entries::legacy_targets() {
        if a.get(2).is_some_and(|t| *t != target) {
            continue;
        }
        let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
        let request = Request::game(places, direction);
        let built = program::build(&mut files, &request, "").unwrap();
        let first = program::output(&built).unwrap();
        let (_, frame) = program::course_of(&mut files, &first, &request).unwrap();
        let far = |p: &[f64; 3]| p.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
        let mut most = (0.0, 0.0);
        let mut beyond = Vec::new();
        for (join, stages) in frame.joins().enumerate() {
            let (at, toward) = frame.join_view(join).unwrap();
            most = (far(&at).max(most.0), far(&toward).max(most.1));
            if far(&at).max(far(&toward)) > 16_384.0 {
                beyond.push(format!("{}-{}", stages[0], stages[1]));
            }
        }
        let image = CourseImage::parse(&built.course.file()).unwrap();
        let (mut low, mut high) = ([i32::MAX; 3], [i32::MIN; 3]);
        for p in &image.points {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        let m = |v: i32| f64::from(v) / 65536.0;
        println!(
            "{target}: joins at {:.0} toward {:.0}, beyond 16384: {beyond:?}; course x {:.0}..{:.0} z {:.0}..{:.0}",
            most.0,
            most.1,
            m(low[0]),
            m(high[0]),
            m(low[2]),
            m(high[2])
        );
    }
}
