//! `menu::arcade_finale`: after an arcade level is won. The finishing player is player 0's `race_number`,
//! the cars' kind and a second figure take its `car_number`, the kept value copy is cleared, the arcade
//! race index becomes 5 - the level and the finish flag is cleared. Then come the race's sound
//! objects and sounds (`race::set_up_race_sound_objects`, `sound::set_up_race_sounds`), the
//! loading picture, the 3D tidied (`render3d_tidy`, `objects_tidy`, `release_textures`),
//! `drive::finish_race_0`, the music stopped, the menu's screen mode, the loading picture,
//! `scene::set_up_engine`, `set_up_front_end_scene`, `set_up_engine` again, the music stopped,
//! tune 3, and the pending key taken. What `finish_race_0` shows is a reading (the level's
//! ending drive).
//!
//! Refuses (before anything) a missing player 0.

use crate::errors::Refused;
use crate::owners::Owners;

pub fn arcade_finale(o: Owners<'static>) -> Result<(), Refused> {
    let data = o.data;
    let (menus, sound, race) = (o.menus, o.sound, o.race);
    let play = &menus.play;
    let first = data.slots.records[0].get();
    race.shared.state.data_mut().results.finish_player = first.race_number;
    // The finale shows the car as its model: a mod's car may not be there later.
    let car = crate::race::active_cars::model_of(first.car_number);
    race.shared.state.data_mut().results.finish_kind = car;
    race.shared.state.data_mut().settings.car_kind_current = car;
    race.shared.state.data_mut().settings.kept = 0;
    let level = play.arcade.read().level;
    race.shared.state.data_mut().results.stage_index = rc2k_core::menu::arcade::levels_left(level);
    race.shared.state.data_mut().results.finished = 0;
    crate::race::sound_tables::set_up_race_sound_objects(
        o,
        &crate::race::sound_tables::ObjectVars::of(sound),
    )?;
    crate::sound::set_up_race_sounds::set_up_race_sounds(o)?;
    crate::menu::show_loading_picture::show_loading_picture_in(o)?;
    crate::race::stage_free::render3d_tidy(race, &o.scene.scratch)?;
    crate::race::stage_free::objects_tidy(race, &o.scene.scratch)?;
    crate::race::race_end::release_textures(o.scene, o.gfx);
    crate::drive::finish_race_0::finish_race_0(race, o)?;
    crate::sound::stop_music::stop_music(o);
    crate::shell::screen::set_menu_mode_now(o.gfx, o.system);
    crate::menu::show_loading_picture::show_loading_picture_in(o)?;
    crate::scene::set_up_engine::set_up_engine_in(race, o.scene)?;
    crate::scene::set_up_front_end_scene::set_up_front_end_scene_in(o)?;
    crate::scene::set_up_engine::set_up_engine_in(race, o.scene)?;
    crate::sound::stop_music::stop_music(o);
    crate::sound::play_tune_3::play_tune_3(o);
    // The pending key is taken and dropped.
    crate::input::take_key::take_key(o.input);
    Ok(())
}
