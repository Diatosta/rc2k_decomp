//! Lists each stage's flagged checkpoints (a measuring tool): the marks (1) and the timed lines (2)
//! with their place along the route and from its end.
//! usage: lines_probe <record dir | game install> <stage>...
//! (a game install is read as it is when the environment variable INSTALL is set)
#![allow(
    clippy::disallowed_methods,
    clippy::type_complexity,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::program::{JOINS_FILE, ReadError, Source};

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
        programs: String::new(),
    };
    for stage in a[1..].iter().map(|s| s.parse::<u32>().unwrap()) {
        let file = files
            .read(&format!("srclvls/level{stage:02}/cdat00c"))
            .unwrap();
        let image = CourseImage::parse(&file).unwrap();
        let chain = image.chain().unwrap();
        let unit = f64::from(rc2k_joined::course::UNIT);
        let place = |k: usize| {
            let p = image.marker_place(chain[k]);
            (f64::from(p[0]) / unit, f64::from(p[2]) / unit)
        };
        let mut along = vec![0.0f64];
        for k in 1..chain.len() {
            let (a, b) = (place(k - 1), place(k));
            along.push(along[k - 1] + (b.0 - a.0).hypot(b.1 - a.1));
        }
        let total = along[chain.len() - 1];
        let marks: Vec<String> = (0..chain.len())
            .filter(|&k| image.faces[chain[k]][0x26] != 0)
            .map(|k| {
                format!(
                    "{}@{k}({:.0} m, {:.0} from end)",
                    image.faces[chain[k]][0x26],
                    along[k],
                    total - along[k]
                )
            })
            .collect();
        println!(
            "stage {stage}: {} checkpoints, {total:.0} m: {}",
            chain.len(),
            marks.join(" ")
        );
    }
}
