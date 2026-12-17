//! `scene::reload_system_textures`: every system texture gets the picture it should have
//! ("reload system plates").
//!
//! - Two lines in the game's log (a rule and "Reload system plates - start").
//! - Each kind's first texture, where it has one, wants the kind's picture
//!   (`TexturePlaces.kind_pictures`; 0 counts as none, -1).
//! - For each of the `TexturePlaces.totals[3]` system textures: `Grading.reading` = 1 and the
//!   size pictures are read at (`Grading.saturation`, `Grading.scale`) = the scene's
//!   (`StagePrefs.scene_size_a`, `StagePrefs.scene_size_b`), or 256 x 256 for picture 0x3DE and
//!   pictures 0x706 .. 0x7CF; `scene::load_changed_texture_picture`; the loading bar moves on.
//! - `Grading.reading` = 0 and the size 256 x 256 again; `scene::load_hud_car_icons`; the map
//!   pictures known to hold no drawn map (`race::map_scroll::forget_map_pictures`); two lines in
//!   the log.
//!
//! Refuses more than 0x400 system textures and a first texture past the table.
//!
//! The kinds' pictures and the read sizes are in the core crate (`rc2k_core::scene::pictures`).

use crate::errors::{BadInput, Refused};
use crate::scene::load_changed_texture_picture::{TEXTURES, load_changed_texture_picture};
use crate::scene::load_hud_car_icons::load_hud_car_icons;
use crate::scene::textures::KINDS;
use rc2k_core::scene::pictures::{kind_picture, read_size};
use rc2k_core::scene::textures::NONE;

// ---- game data ----

/// `StagePrefs.scene_size_a`, `StagePrefs.scene_size_b`: the scene's size for them.
const TEXTS: [&std::ffi::CStr; 4] = [
    c"-----------------------------",
    c"Reload system plates - start",
    c"Reload system plates - finis",
    c"-----------------------------",
];

/// Reads the picture `texture` wants (when it is another than it has) at the size `size` (the
/// scene's sizes) gives it.
fn read_picture(
    o: crate::owners::Owners<'static>,
    texture: u32,
    size: [u32; 2],
) -> Result<(), Refused> {
    let grading = &o.gfx.grading;
    grading.reading.set(1u32);
    let wanted = o.scene.texture_places().wanted_pictures[texture as usize];
    let [scale, saturation] = read_size(wanted, size);
    grading.scale.set(scale);
    grading.saturation.set(saturation);
    load_changed_texture_picture(o.race, o.gfx, texture, o.scene, o.system)
}

/// The pictures are read at their own sizes no more.
fn end_reading(o: crate::owners::Owners<'static>) {
    let grading = &o.gfx.grading;
    grading.reading.set(0u32);
    grading.scale.set(0x100);
    grading.saturation.set(0x100);
}

/// The textures of the kinds `kinds` get the pictures their kinds name now (`kind_pictures`), when
/// they have others: for kinds whose pictures are set after the scene was set up.
pub fn reload_kinds(
    o: crate::owners::Owners<'static>,
    kinds: std::ops::Range<u32>,
) -> Result<(), Refused> {
    let scene = o.scene;
    let size = {
        let prefs = o.race.course.stage_prefs.borrow();
        [prefs.scene_size_a, prefs.scene_size_b]
    };
    for kind in kinds {
        if kind >= KINDS {
            return Err(BadInput("a kind past the kinds' table").into());
        }
        let texture = scene.textures.first_textures()[kind as usize];
        if texture == NONE {
            return Err(BadInput("a kind with no texture to hold a picture").into());
        }
        if texture >= TEXTURES {
            return Err(BadInput("a kind's first texture past the pictures' table").into());
        }
        let picture = kind_picture(scene.texture_places().kind_pictures[kind as usize]);
        scene.texture_places_mut().wanted_pictures[texture as usize] = picture;
        read_picture(o, texture, size)?;
    }
    end_reading(o);
    Ok(())
}

// Logic: `rc2k_core::scene::pictures::{kind_picture, read_size}`
pub fn reload_system_textures(
    o: crate::owners::Owners<'static>,
    progress: &mut dyn crate::race::loading_bar_frame::Progress,
) -> Result<(), Refused> {
    let (race, scene) = (o.race, o.scene);
    let course = &race.course;
    let textures: u32 = scene.texture_places().system_textures;
    if textures == 0 || textures > TEXTURES {
        return Err(BadInput("no system textures, or more than the table has").into());
    }
    let first = |kind: u32| scene.textures.first_textures()[kind as usize];
    if (0..KINDS).any(|kind| first(kind) != NONE && first(kind) >= TEXTURES) {
        return Err(BadInput("a kind's first texture past the pictures' table").into());
    }
    crate::logfile::log_write::log_nul(&TEXTS[0], true, 1);
    crate::logfile::log_write::log_nul(&TEXTS[1], true, 1);
    for kind in 0..KINDS {
        let texture = first(kind);
        if texture == NONE {
            continue;
        }
        let picture = kind_picture(scene.texture_places().kind_pictures[kind as usize]);
        scene.texture_places_mut().wanted_pictures[texture as usize] = picture;
    }
    let size = {
        let prefs = course.stage_prefs.borrow();
        [prefs.scene_size_a, prefs.scene_size_b]
    };
    for texture in 0..textures {
        read_picture(o, texture, size)?;
        progress.textures_done(textures, texture)?;
    }
    end_reading(o);
    crate::logfile::load_times::mark("load_hud_car_icons");
    load_hud_car_icons(scene, race, o.gfx, o.system, &o.net.race_slot)?;
    // The map pictures hold their kinds' pictures again, no drawn map.
    crate::race::map_scroll::forget_map_pictures(race);
    crate::logfile::log_write::log_nul(&TEXTS[2], true, 1);
    crate::logfile::log_write::log_nul(&TEXTS[3], true, 1);
    Ok(())
}
