//! The credits' race (the demonstration the films play between them): sets `replay_mode` 0,
//! `hold_car_revs` 0, `noise_seed` 0x12345678, `arcade_kind` 2 and `editor_mode` 0; runs
//! `set_up_credits_race`, `set_up_arcade_cars` and `set_start_states`; sets `in_credits`; logs
//! "INIT CREDITS - track", the stage, "car" and the car kinds (level 1); loads the stage, starts
//! `roll_credits`, sets `after_credits` 0, plays the race, clears `in_credits`, tidies
//! everything and puts the menus' screen mode back.

use crate::errors::Refused;
use crate::logfile::log_int::log_int;
use crate::race::owner::Race;

const WORDS: [&std::ffi::CStr; 2] = [c"INIT CREDITS - track", c"car"];

/// The steps in order.
pub fn credits_race(race: &'static Race, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let frame = &race.frame;
    crate::program_log::log("race::credits_race: the demonstration starts");
    race.course.set_replay_mode(0);
    race.shared.replay_file_mut().hold_car_revs = false;
    race.shared.tables_mut().noise_seed = 0x1234_5678;
    race.physics.split_tables_mut().arcade_kind = 2;
    race.shared.switches.borrow_mut().editor_mode = false;
    crate::race::set_up_credits_race::set_up_credits_race(race, &o)?;
    // The demonstration is the original's: its three opponents, no ghost mode.
    crate::race::opponents::clear(race);
    crate::race::race_cars::set_up_arcade_cars(race)?;
    crate::race::race_shell::set_start_states(race, &o.net.race_slot)?;
    race.shared.work_mut().in_credits = 1;
    let word = |n: usize| &WORDS[n];
    crate::logfile::log_write::log_nul(word(0), false, 1);
    log_int(race.shared.vars().stage_number as i32, false, 1);
    crate::logfile::log_write::log_nul(word(1), false, 1);
    log_int(race.shared.vars().race_car_kinds[0] as i32, true, 1);
    // The demonstration is drawn in the race's frame (the window's size), not the menus' 800 x 600.
    crate::race::race_shell::set_race_screen_mode(o.gfx, o.system);
    crate::race::stage_loading::load_stage(race, o)?;
    crate::race::frame_text::roll_credits(
        o.string_owners(),
        frame,
        0,
        &mut crate::text::draw_text::GameCanvas::new(o.gfx),
        &mut || crate::race::frame_text::credits_tune(o),
        o.system,
        o.audio,
    )?;
    race.shared.view_mut().after_credits = 0;
    crate::drive::play_race::play_race(race, o)?;
    race.shared.work_mut().in_credits = 0;
    crate::race::race_end::tidy_everything(race, o)?;
    // Back to the menus' size, which the pictures of the screen after it are read for.
    crate::shell::screen::set_menu_mode_now(o.gfx, o.system);
    Ok(())
}
