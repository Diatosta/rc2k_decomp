//! What the game reads again when the mods in force change in the menus (`rc2k_core::mods::switch`
//! says which reads a changed mod's files touch). Everything here is read from the files at the
//! front end's start, or each time the front end's scene is set up, and nowhere else:
//!
//! - the language (`language::load_language`: texts, units, keyboard, letter cases);
//! - the fonts and the buttons' sprites (`gfx::build_fonts`, `gfx::build_menu_sprites`: the
//!   `files\d\fnt` pictures, the jade font, `mbuts`);
//! - the menus' sounds (command 3 of the audio thread, `sound::apply_settings`);
//! - the front end's scene (`scene::set_up_front_end_scene`: the menu models and the car models
//!   the car choice shows, their textures, the kinds' tables `objsinfo`, `carsinfo`, `frntinfo`,
//!   `extrinfo`);
//! - the players' cars, which were one of a mod that is gone;
//! - the records in use: the rallies' tables and records, and the game's own records while mods
//!   that change its play are in force (`saves::mod_records`, `saves::game_records`).
//!
//! What a screen, a film, a tune, a map or a race loads when it is shown or starts needs no
//! reading here: its file is looked for in the overlay then. The sounds, models, courses and
//! tables of a race are loaded by the race.

use crate::errors::Refused;
use crate::owners::Owners;
use rc2k_core::mods::switch::Reloads;

/// What changed read again. `records`: the rallies the mods in force add, or the mods in force
/// that change the game's play, are not the same, so the records in use are not.
pub(super) fn run(o: Owners<'static>, reloads: Reloads, records: bool) -> Result<(), Refused> {
    crate::program_log::log(&format!(
        "mods: reading again {reloads:?}, records {records}"
    ));
    super::reset_stale_cars(o)?;
    if reloads.language {
        language(o)?;
    }
    if reloads.fonts {
        fonts(o)?;
    }
    if reloads.sounds {
        sounds(o)?;
    }
    if records {
        crate::saves::mod_records::set_up_again(o)?;
    }
    if reloads.scene {
        scene(o, reloads.courses)?;
    }
    if reloads.sounds || reloads.scene {
        // The sounds' set-up stopped the music.
        crate::sound::play_tune_4::play_tune_4(o);
    }
    Ok(())
}

/// The language's files, with the player's units kept: the language sets them to its own.
fn language(o: Owners<'static>) -> Result<(), Refused> {
    let units = crate::strings::units::units(o.strings);
    let players: Vec<u32> = o
        .menus
        .play
        .slots
        .records
        .iter()
        .map(|p| p.get().metric_units)
        .collect();
    let compile = &mut || {
        crate::language::compile_lexicon::compile_lexicon(o.strings, &o.system.work().files)
    };
    crate::language::load_language::load_language(o, compile)?;
    crate::strings::units::set_units(o.strings, units);
    for (record, units) in o.menus.play.slots.records.iter().zip(players) {
        record.update(|p| p.metric_units = units);
    }
    Ok(())
}

/// The fonts and the menu's sprites, built again as the graphics page does after a new mode.
fn fonts(o: Owners<'static>) -> Result<(), Refused> {
    let gfx = o.gfx;
    crate::gfx::free_fonts::free_fonts(&gfx.fonts)?;
    crate::gfx::free_glyph_tables::free_glyph_tables(gfx)?;
    crate::gfx::build_fonts::build_fonts_in(gfx, o.system, o.strings)?;
    crate::gfx::build_menu_sprites::build_menu_sprites(gfx, o.system, o.menus, o.strings)?;
    Ok(())
}

/// The menus' sounds given back and loaded again.
fn sounds(o: Owners<'static>) -> Result<(), Refused> {
    crate::sound::stop_music::stop_music(o);
    crate::sound::queue::send_command_in(o.audio, rc2k_core::audio::commands::Command::Free);
    crate::sound::wait_for_commands::wait_in_game(o);
    crate::sound::apply_settings::apply_settings(o)
}

/// The front end's scene tidied away and set up again, as after a new screen mode; with the
/// engine's own set-up around it (which looks for the courses) when the courses changed.
fn scene(o: Owners<'static>, courses: bool) -> Result<(), Refused> {
    crate::race::stage_free::render3d_tidy(o.race, &o.scene.scratch)?;
    crate::race::stage_free::objects_tidy(o.race, &o.scene.scratch)?;
    crate::race::race_end::release_textures(o.scene, o.gfx);
    if courses {
        crate::scene::set_up_engine::set_up_engine_in(o.race, o.scene)?;
    }
    crate::scene::set_up_front_end_scene::set_up_front_end_scene_in(o)?;
    if courses {
        crate::scene::set_up_engine::set_up_engine_in(o.race, o.scene)?;
    }
    Ok(())
}
