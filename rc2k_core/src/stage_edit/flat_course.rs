//! A flat stage's course for the tests of what reads a mod's stage: the sample mod's stage
//! (`mods/sample_track/stages/flat`), its faces showing a texture of the game in the place of the
//! stage's own, so that the course stands without the stage's pictures.

use super::image::{CourseImage, is_drawn};
use crate::race::faces::{second_texture_of, store_textures, texture_of};

/// The sample stage's course file.
const FILE: &[u8] = include_bytes!("../../../mods/sample_track/stages/flat/cdat00c");
/// The textures a stage has without any of its own: a face's number below this is the game's.
const GAME_TEXTURES: u16 = 256;
/// The game's texture the faces show in the place of one of the stage's own.
const STAND_IN: u16 = 3;

/// The sample stage's course: a short flat road on open ground with its start, splits and finish.
pub fn flat_course() -> CourseImage {
    let (mut image, _) = CourseImage::parse_file(FILE).expect("the sample stage's course is read");
    for face in image.faces.iter_mut().filter(|face| is_drawn(face)) {
        let game = |texture: u16, instead: u16| {
            if texture < GAME_TEXTURES {
                texture
            } else {
                instead
            }
        };
        let (first, second) = (texture_of(face), second_texture_of(face));
        store_textures(face, game(first, STAND_IN), game(second, 0));
    }
    image
}
