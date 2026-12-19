//! The connected rallies' courses, built with their documents, compared between two versions of
//! the builder with the route markers' pace-note slots left out: what a change of the co-driver's
//! calls changes, and that it changes nothing else (a checking tool).
//!
//! usage: pace_slots_diff dump <install> <joins.toml> <documents dir> <out dir>
//!        pace_slots_diff compare <dir before> <dir after>
//!
//! `dump` builds the twelve drives (each of the six rallies both ways) as a race builds them, with
//! the documents' entries (`<documents dir>/<drive>.toml`), from an install (names matched without
//! regard to case, a stage's course read from its packed copy), and writes each output block as
//! `<drive>.bin`. `compare` reads two such folders and tells, for each drive, every difference: in
//! the course (points, faces; a route marker's slots apart) and in the output's other records.
#![allow(
    clippy::disallowed_methods,
    reason = "a checking tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::{CHAIN, CHAIN_BACK, CourseImage, FaceBytes, MARKER};
use rc2k_joined::doc_entries;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Source};
use rc2k_program::block::Block;
use rc2k_program::tags::course_builder as tag;
use std::path::{Path, PathBuf};

/// A route marker's pace-note slots (the face's bytes): the same in every version of the builder.
const SLOT_BYTES: [usize; 8] = [0x28, 0x29, 0x2A, 0x2B, 0x19, 0x1A, 0x1B, 0x20];

struct Install {
    install: PathBuf,
    joins: PathBuf,
    documents: PathBuf,
}

impl Source for Install {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        if key == JOINS_FILE {
            return std::fs::read(&self.joins).map_err(|_| ReadError::NotFound);
        }
        if let Some(name) = key.strip_prefix("programs/joins/") {
            return std::fs::read(self.documents.join(name)).map_err(|_| ReadError::NotFound);
        }
        let (key, packed) = match key.strip_prefix("srclvls/") {
            Some(rest) => (format!("files/levels/{rest}.sq"), true),
            None => (key.to_owned(), false),
        };
        let mut path = self.install.clone();
        for part in key.split('/') {
            let found = std::fs::read_dir(&path)
                .map_err(|_| ReadError::NotFound)?
                .flatten()
                .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))
                .ok_or(ReadError::NotFound)?;
            path = found.path();
        }
        let bytes = std::fs::read(path).map_err(|_| ReadError::NotFound)?;
        Ok(if packed { unpacked(&bytes) } else { bytes })
    }

    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

fn unpacked(file: &[u8]) -> Vec<u8> {
    let dwords = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
    let mut buffer = vec![0u8; dwords * 4 + file.len() + 0x10];
    buffer[..file.len()].copy_from_slice(file);
    let written = rc2k_core::files::packed::unpack(&mut buffer, file.len()).unwrap();
    buffer.truncate(written);
    buffer
}

fn dump(a: &[String]) {
    let mut files = Install {
        install: PathBuf::from(&a[0]),
        joins: PathBuf::from(&a[1]),
        documents: PathBuf::from(&a[2]),
    };
    let out = Path::new(&a[3]);
    std::fs::create_dir_all(out).unwrap();
    for target in doc_entries::legacy_targets() {
        let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
        let backwards = direction == rc2k_joined::Direction::Backward;
        let stages: Vec<rc2k_core::programs::output::StageInput> = places
            .iter()
            .map(|&p| rc2k_core::programs::output::StageInput::game(p, backwards))
            .collect();
        let input = rc2k_core::programs::output::course_builder_input_documented(
            program::REVISION,
            &stages,
            &[],
            Some(&target),
            None,
        )
        .unwrap();
        let output = program::run(&mut files, &input).unwrap();
        std::fs::write(out.join(format!("{target}.bin")), &output).unwrap();
        println!("{target}: {} bytes", output.len());
    }
}

/// Whether a face is a route marker.
fn is_route_marker(face: &FaceBytes) -> bool {
    face[0] == MARKER && (face[1] == CHAIN || face[1] == CHAIN_BACK)
}

/// The face with its pace-note slots emptied, when it is a route marker.
fn without_slots(face: &FaceBytes) -> FaceBytes {
    let mut face = *face;
    if is_route_marker(&face) {
        for at in SLOT_BYTES {
            face[at] = 0;
        }
    }
    face
}

fn compare(a: &[String]) {
    let (before, after) = (Path::new(&a[0]), Path::new(&a[1]));
    let mut all_same = true;
    for target in doc_entries::legacy_targets() {
        let name = format!("{target}.bin");
        let (was, now) = (
            std::fs::read(before.join(&name)).unwrap(),
            std::fs::read(after.join(&name)).unwrap(),
        );
        let (was, now) = (Block::parse(&was).unwrap(), Block::parse(&now).unwrap());
        let mut differ: Vec<String> = Vec::new();
        // The records but the course and the report, byte for byte.
        let records = |b: &Block<'_>| -> Vec<(u16, Vec<u8>)> {
            b.records()
                .filter(|r| r.tag != tag::OUT_COURSE && r.tag != tag::OUT_REPORT)
                .map(|r| (r.tag, r.data.to_vec()))
                .collect()
        };
        if records(&was) != records(&now) {
            differ.push("the output's records other than the course and the report".into());
        }
        let course =
            |b: &Block<'_>| CourseImage::parse(b.required(tag::OUT_COURSE).unwrap()).unwrap();
        let (c0, c1) = (course(&was), course(&now));
        if c0.header != c1.header {
            differ.push("the course's header".into());
        }
        if c0.points != c1.points {
            differ.push("the course's points".into());
        }
        if c0.faces.len() != c1.faces.len() {
            differ.push(format!(
                "faces {} against {}",
                c0.faces.len(),
                c1.faces.len()
            ));
        }
        let (mut other, mut markers, mut slots) = (0, 0, 0);
        for (f0, f1) in c0.faces.iter().zip(&c1.faces) {
            if f0 == f1 {
                continue;
            }
            if without_slots(f0) == without_slots(f1) {
                markers += 1;
                slots += SLOT_BYTES.iter().filter(|&&at| f0[at] != f1[at]).count();
            } else {
                other += 1;
            }
        }
        if other > 0 {
            differ.push(format!(
                "{other} faces differ beyond a route marker's slots"
            ));
        }
        let report = |b: &Block<'_>| {
            String::from_utf8_lossy(b.required(tag::OUT_REPORT).unwrap()).into_owned()
        };
        let (r0, r1) = (report(&was), report(&now));
        let report_lines = r1.lines().filter(|l| !r0.contains(l)).count();
        println!(
            "{target}: {markers} route markers with other slots ({slots} slot bytes), {report_lines} report lines new; {}",
            if differ.is_empty() {
                "nothing else differs".to_owned()
            } else {
                format!("DIFFERS: {}", differ.join("; "))
            }
        );
        all_same &= differ.is_empty();
    }
    println!(
        "{}",
        if all_same {
            "RESULT: only the route markers' slots (and the report) differ"
        } else {
            "RESULT: more than the slots differ"
        }
    );
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("dump") if a.len() == 5 => dump(&a[1..]),
        Some("compare") if a.len() == 3 => compare(&a[1..]),
        _ => eprintln!(
            "usage: pace_slots_diff dump <install> <joins.toml> <documents dir> <out dir>\n       pace_slots_diff compare <dir before> <dir after>"
        ),
    }
}
