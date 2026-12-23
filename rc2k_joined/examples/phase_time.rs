//! Builds a rally from an install's files and prints the build's time and its output's hash (a measuring tool).
//! usage: phase_time <install dir> <joins.toml> [target]
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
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
    let target = a.get(2).map_or("wales_fwd", String::as_str);
    let (places, direction) = doc_entries::legacy_stages_of(target).unwrap();
    let request = Request::game(places, direction);
    let begun = std::time::Instant::now();
    let built = program::build(&mut files, &request, "").unwrap();
    eprintln!("build {:?}", begun.elapsed());
    let begun = std::time::Instant::now();
    let bytes = program::output(&built).unwrap();
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    eprintln!(
        "output {:?} ({} bytes) hash {hash:016x}",
        begun.elapsed(),
        bytes.len()
    );
}
