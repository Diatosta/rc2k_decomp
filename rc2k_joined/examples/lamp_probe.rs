//! Lists the lamp-lit faces of a built connected course: how many each stage has and the
//! builder's, and the faces near a place with their light and lamp bytes (a measuring tool).
//! usage: INSTALL=1 lamp_probe <game install> <mod programs dir> <target> [x z radius]
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::{LAMP_LIT_BIT, is_geometry, switches};
use rc2k_joined::doc_entries;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};
use std::collections::BTreeMap;

struct Files {
    install: String,
    programs: String,
}

impl Source for Files {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        if key == JOINS_FILE {
            return std::fs::read(format!("{}/joins.toml", self.programs))
                .map_err(|_| ReadError::NotFound);
        }
        if let Some(name) = key.strip_prefix("programs/joins/") {
            return std::fs::read(format!("{}/joins/{name}", self.programs))
                .map_err(|_| ReadError::NotFound);
        }
        // The install's files, the names matched without regard to case; a stage's source course
        // is the packed one.
        let (key, packed) = match key.strip_prefix("srclvls/") {
            Some(rest) => (format!("files/levels/{rest}.sq"), true),
            None => (key.to_owned(), false),
        };
        let mut path = std::path::PathBuf::from(&self.install);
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
        Ok(buffer)
    }
    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        install: a[0].clone(),
        programs: a[1].clone(),
    };
    let (places, direction) = doc_entries::legacy_stages_of(&a[2]).unwrap();
    let request = Request::game(places, direction);
    let built = program::build(&mut files, &request, "").unwrap();
    for line in built.report.lines().iter().filter(|l| l.contains("lamp")) {
        println!("{line}");
    }
    let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
    let origins = &built.course.origins;
    let mut counts: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !is_geometry(face) {
            continue;
        }
        let stage = origins
            .get(n)
            .copied()
            .flatten()
            .map_or(-1, |o| i64::from(o.stage));
        let c = counts.entry(stage).or_default();
        c.0 += 1;
        if switches(face) & LAMP_LIT_BIT != 0 {
            c.1 += 1;
        }
    }
    for (stage, (faces, lit)) in counts {
        println!("stage {stage}: {faces} faces, {lit} lamp lit");
    }
    if a.len() >= 6 {
        let v: Vec<f64> = a[3..6].iter().map(|v| v.parse().unwrap()).collect();
        for (n, face) in image.faces.iter().enumerate() {
            if !is_geometry(face) {
                continue;
            }
            let c = image.corner(face, 0).map(|v| f64::from(v) / 65536.0);
            if (c[0] - v[0]).hypot(c[2] - v[1]) > v[2] {
                continue;
            }
            let stage = origins
                .get(n)
                .copied()
                .flatten()
                .map_or(-1, |o| i64::from(o.stage));
            println!(
                "face {n} stage {stage} at {:.1},{:.1},{:.1} kind {:02x} sw {:04x} light {:?} lamp a {:?} b {:?}",
                c[0],
                c[1],
                c[2],
                face[0],
                switches(face),
                &face[0x14..0x18],
                &face[0x28..0x2C],
                &face[0x2C..0x30],
            );
        }
    }
}
