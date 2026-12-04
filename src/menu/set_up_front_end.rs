//! `menu::set_up_front_end`: what the main menu's loop does first, in this order:
//! - `menu::add_clio_car` if the Clio update is there; `menu::link_player_names`; the loading
//!   picture; `gfx::build_menu_sprites`; `menu::fit_player_names`;
//! - the music and other volume settings from the options;
//! - `saves::allocate_best_times` (the nine tables are typed, `saves::best_times`; the summary's
//!   variable is set to 1, for the race's rivals);
//! - unless the best times were loaded: the six fillers of made-up times
//!   (the checkpoint times guessed only for `default_checkpoint_times`);
//! - unless the options were loaded: `records::default_stage_records` on each of the thirteen
//!   record tables.
//!
//! Refuses what its parts refuse; such a refusal comes with the work half done.

use crate::errors::Refused;
use crate::saves::default_times::to_the_log;
use crate::system::owner::System;

/// The record tables that get made-up records: the championship's and the twelve events'.
pub(crate) fn record_tables(system: &System) -> [crate::records::stages_store::RecordTable; 13] {
    let t = &system.records().stage_tables();
    let mut all = [t.championship(); 13];
    for (n, k) in [5, 4, 3, 2, 1, 0, 6, 7, 8, 9, 10, 11]
        .into_iter()
        .enumerate()
    {
        all[n + 1] = t.event_table(k);
    }
    all
}

/// Made-up best times for the tables the best times file holds and the championship's rallies, as
/// the game makes them when it has no file (and for the records of a set of mods that change
/// play, which start as the game's do).
pub(crate) fn make_up_best_times(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let (menus, system, race, saves, data) = (o.menus, o.system, o.race, o.saves, o.data);
    use crate::saves::{
        default_best_scores, default_championship_times, default_checkpoint_times,
        default_class_times, default_stage_times, default_stage_times_alt,
    };
    default_best_scores::default_best_scores(o.string_owners(), data, race, &saves.best_tables)?;
    default_championship_times::default_championship_times(
        o.string_owners(),
        menus,
        race,
        system,
        saves,
        &mut to_the_log,
        data,
    )?;
    default_checkpoint_times::default_checkpoint_times(
        o.string_owners(),
        menus,
        race,
        &saves.best_tables,
        system,
        &mut to_the_log,
        data,
    )?;
    default_class_times::default_class_times(o.string_owners(), data, race, &saves.best_tables)?;
    default_stage_times::default_stage_times(
        o.string_owners(),
        menus,
        race,
        &saves.best_tables,
        system,
        &mut to_the_log,
        data,
    )?;
    default_stage_times_alt::default_stage_times_alt(
        o.string_owners(),
        menus,
        race,
        &saves.best_tables,
        system,
        &mut to_the_log,
        data,
    )
}

/// Made-up record holders for every stage of the thirteen record tables (those without one).
pub(crate) fn make_up_stage_records(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let system = o.system;
    for table in record_tables(system) {
        crate::records::default_stage_records::default_stage_records(
            o.string_owners(),
            &o.race.shared.random,
            &mut system.records().stage_tables_mut(),
            table,
            o.data,
        )?;
    }
    Ok(())
}

/// `fit_player_names` gets an x that is not looked at: it is where a measuring starts, which
/// a width does not depend on.
pub(super) fn set_up_front_end(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let data = o.data;
    let (menus, sound, system, gfx) = (o.menus, o.sound, o.system, o.gfx);
    let saves = o.saves;
    let best_times = &saves.best_times;
    use crate::saves::allocate_best_times;
    if o.install.vars.has_clio.get() {
        crate::menu::add_clio_car::add_clio_car(data)?;
    }
    crate::menu::link_player_names::link_player_names(data)?;
    crate::menu::show_loading_picture::show_loading_picture_in(o)?;
    crate::gfx::build_menu_sprites::build_menu_sprites(gfx, system, menus, o.strings)?;
    crate::menu::fit_player_names::fit_player_names(o.gfx, data)?;
    // The two dwords: the music volumes, then the tables' copies.
    let volumes = menus.options.snapshot();
    {
        let mut kept = sound.menu.options.write();
        kept.music_volume = volumes.menu_music_volume;
        kept.race_music_volume = volumes.race_music_level;
    }
    allocate_best_times::allocate_best_times(
        best_times,
        &saves.best_tables,
        &system.records().stage_tables(),
        system.records().stage_tables().championship(),
    )?;
    // Every table is typed now (`saves::best_times`): none is copied; the summary's
    // variable says it is there, for the race's rivals.
    menus.play.champ_view.write().summary = saves
        .best_tables
        .summary
        .is_taken()
        .then_some(crate::menu::champ_store::SUMMARY_BLOCK);
    if !best_times.state().loaded {
        make_up_best_times(o)?;
        best_times.state_mut().loaded = true;
    }
    if !menus.screens.loop_flags.read().options_loaded {
        make_up_stage_records(o)?;
    }
    // After the game's own, so what they draw by lot is what it always was.
    crate::saves::mod_records::set_up(o)?;
    Ok(())
}
