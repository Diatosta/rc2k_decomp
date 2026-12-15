//! Lists the faces under a stage's checkpoints (a measuring tool): kind, texture, second texture
//! and switches of each face (once, however many checkpoints stand on it), run-length encoded, so the pictures a stage lays in turn along its road show.
//! usage: road_rows <record dir | game install> <stage> [first checkpoint] [how many]
//! (a game install is read as it is when the environment variable INSTALL is set)
#![allow(
    clippy::disallowed_methods,
    clippy::type_complexity,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::course::dword;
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
    let stage: u32 = a[1].parse().unwrap();
    let first: usize = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(0);
    let count: usize = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
    let file = files
        .read(&format!("srclvls/level{stage:02}/cdat00c"))
        .unwrap();
    let image = CourseImage::parse(&file).unwrap();
    let chain = image.chain().unwrap();
    let mut last = None;
    let mut run = 0;
    let mut face = usize::MAX;
    for (n, &c) in chain.iter().enumerate().skip(first).take(count) {
        let under = dword(&image.faces[c], 0x3C) as usize;
        // A face under several checkpoints is listed once.
        if under == face {
            continue;
        }
        face = under;
        let key = image.faces.get(under).map(|f| {
            (
                f[0],
                f[1],
                f[0x20],
                f[0x21],
                u16::from_le_bytes([f[2], f[3]]),
            )
        });
        if key != last {
            if let Some(k) = last {
                println!("{:5} x{run}: {k:02x?}", n - run);
            }
            last = key;
            run = 0;
        }
        run += 1;
    }
    println!("{} checkpoints; last run x{run}: {last:02x?}", chain.len());
}
