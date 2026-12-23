//! A video texture made to hold a system texture: `scene::load_texture`.

use super::levels::{LEVELS_MEMORY, surface_number};
use super::{LEVELS, MOST};
use crate::draw_calls::fans::noted::flush;
use crate::draw_calls::handles::record_at;
use crate::program_log::log;

/// `scene::load_texture` for Rust callers: video texture `video` holds system texture
/// `system`. Every register kept.
pub fn load_texture(system: u32, video: u32) {
    hold_texture("scene::load_texture", system, video);
}

/// The mirror's picture, which the card holds for system texture `system`, loaded into video texture
/// `video` on the card: whether it was (else the game's pixels are loaded as for any texture). The
/// video texture must have the format of the picture the card holds, the usual 32-bit one.
fn load_mirror_on_card(system: u32, video: u32) -> bool {
    let (from, to) = (record_at(0, system).get(), record_at(1, video).get());
    if from.format != to.format {
        crate::fatal::raise::end(
            "the mirror's video texture",
            crate::errors::BadInput("not in the format of the picture it is loaded with"),
        );
    }
    let first_level = LEVELS_MEMORY
        .lock()
        .unwrap()
        .get(surface_number(1, video, 0))
        .and_then(|l| l.as_ref())
        .map(|l| l.id);
    match first_level {
        Some(id) => crate::render::mirror::load(system, id, (to.width, to.height)),
        None if crate::render::mirror::kept_for(system) => crate::fatal::raise::end(
            "the mirror's video texture",
            crate::errors::BadInput("has no first level to load the card's picture into"),
        ),
        None => false,
    }
}

/// Video texture `video` made to hold system texture `system` (`scene::load_texture`,
/// `draw_calls::texture_store::copy_to_device_texture`): its record's `holds` the system one, its levels the
/// system one's where both have the level.
pub fn hold_texture(caller: &str, system: u32, video: u32) {
    flush();
    if system >= MOST || video >= MOST {
        log(&format!(
            "platform: {caller}: texture {system:#x} into {video:#x} is past the records"
        ));
        return;
    }
    record_at(1, video).update(|held| held.holds = system);
    if crate::render::mirror::kept_for(system) && load_mirror_on_card(system, video) {
        return;
    }
    let levels = record_at(0, system).get().levels.min(LEVELS);
    let mut memory = LEVELS_MEMORY.lock().unwrap();
    for level in 0..levels {
        let from = surface_number(0, system, level);
        let to = surface_number(1, video, level);
        let (pixels, source) = match memory.get(from).and_then(|l| l.as_ref()) {
            Some(level) => (level.pixels.to_vec(), level.id),
            None => continue,
        };
        if let Some(Some(target)) = memory.get_mut(to) {
            // The video level takes the system level's picture below, not what it had.
            crate::render::hires::forget(target.id);
            crate::render::texture_written(target.id);
            let n = pixels.len().min(target.pixels.len());
            let _ = target
                .pixels
                .write_at(0, &pixels[..n], "the video texture's pixels");
            if level == 0 {
                // After the write, which drops what the level had: the picture that goes
                // with the system texture's copy goes with this one.
                crate::render::hires::carry(source, target.id);
            }
        }
    }
}
