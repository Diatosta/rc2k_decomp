//! Makes the test course of the faces' own picture corners (a stage whose road tiles are cut in two,
//! each piece showing its half of the tile's picture): reads a course (a flat stage's `cdat00c`),
//! the base stage's `LOCALDAT` and the game's two `TEXTINFO` files, cuts the faces named on the
//! command line across their length at the middle and writes the course in the extended format.
//!
//! `cut_tile_stage <course> <localdat> <textinfo a> <textinfo b> <out> <face>...`
//!
//! With no face the drawn faces are listed (number, textures, first corner) and nothing is written.

use rc2k_core::race::extended_course::Extras;
use rc2k_core::race::faces::{second_texture_of, texture_of};
use rc2k_core::stage_edit::face_pictures::{cut_in_two, tile_corners};
use rc2k_core::stage_edit::image::{CourseImage, dword, is_drawn};
use rc2k_core::stage_edit::placement::FaceAxis;

/// Where the textures' kinds are in a `LOCALDAT`, and what a kind's record weighs in the info.
const KINDS_AT: usize = 0x100;
const KIND_RECORD: usize = 0x80;
/// The first texture info's size: the second follows it.
const INFO_A: usize = 0x1F_4000;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 5 {
        return Err(
            "cut_tile_stage <course> <localdat> <textinfo a> <textinfo b> <out> <face>...".into(),
        );
    }
    let read = |n: usize| std::fs::read(&args[n]).map_err(|e| format!("{}: {e}", args[n]));
    let (course, localdat, a, b) = (read(0)?, read(1)?, read(2)?, read(3)?);
    let (mut image, extras) = CourseImage::parse_file(&course).map_err(|e| e.0)?;
    let faces: Vec<usize> = args[5..]
        .iter()
        .map(|f| f.parse().map_err(|_| format!("{f} is no face number")))
        .collect::<Result<_, _>>()?;
    if faces.is_empty() {
        for (n, face) in image.faces.iter().enumerate().filter(|(_, f)| is_drawn(f)) {
            let p = image.points[dword(face, 4) as usize];
            println!(
                "{n}: textures {} {} order {} at x {} z {}",
                texture_of(face),
                second_texture_of(face),
                face[0] & 7,
                p[0] >> 16,
                p[2] >> 16
            );
        }
        return Ok(());
    }
    let record = |texture: u16| -> Result<(u32, Vec<u8>), String> {
        let at = KINDS_AT + 4 * usize::from(texture);
        let kind = localdat
            .get(at..at + 4)
            .map(|k| u32::from_le_bytes(k.try_into().expect("four bytes")) as usize)
            .ok_or("a texture past the LOCALDAT")?;
        let from = kind * KIND_RECORD;
        let info = if from < INFO_A { &a } else { &b };
        let from = from % INFO_A;
        info.get(from..from + KIND_RECORD)
            .map(|r| (kind as u32, r.to_vec()))
            .ok_or_else(|| format!("kind {kind} is not in the texture info"))
    };
    for face in faces {
        let (texture, order) = (texture_of(&image.faces[face]), image.faces[face][0] & 7);
        let (kind, record) = record(texture)?;
        let whole = tile_corners(&record, order, kind).map_err(|e| e.0)?;
        let new = cut_in_two(&mut image, face, FaceAxis::Down, 0.5, whole).map_err(|e| e.0)?;
        println!("face {face} cut in two: pieces {face} and {new}");
    }
    let file = image.to_file(&Extras { ..extras }).map_err(|e| e.0)?;
    std::fs::write(&args[4], file).map_err(|e| e.to_string())
}
