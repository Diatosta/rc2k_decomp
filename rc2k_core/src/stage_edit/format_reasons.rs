//! Which format a stage's course is saved in, and why: the game's own course format whenever the
//! stage can be written in it, the extended one (`extended_course`) only when something in the
//! stage cannot. The reasons are listed so that a modder who wants the game's format can see what
//! forces the other and take it out.

use crate::race::extended_course::Extras;
use crate::race::faces::BYTE_TEXTURES;

/// Whether a stage whose faces name `used` textures (one more than the highest number) and whose
/// extras are `extras` needs the extended format: it is the only way to carry textures from 256 on
/// and the tables of objects and pictures.
pub fn needs_extended(used: usize, extras: &Extras) -> bool {
    used > BYTE_TEXTURES
        || !extras.object_slots.is_empty()
        || !extras.skins.is_empty()
        || !extras.face_pictures.is_empty()
}
