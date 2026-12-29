//! The race's start after the stage is loaded ("RACEINIT : ..." logged before each part): the
//! best line (`race::store_loaded_best_line`; with fewer than two checkpoints the fatal error
//! 0x80600D1E, unless `editor_mode` is set), the cars' places, objects, game mode, messages, car
//! parts and timers, fifty settling steps (`drive::race_cars_step`, `drive::share_all_cars`,
//! `effects::frame_marks`, `effects::run_frame`), the slots again and the damage messages. Not
//! the race's step loop: a run of fifty steps at the stage's start. Refuses what its parts
//! refuse.

use crate::errors::{FatalError, Refused};
use crate::race::owner::Race;
use rc2k_core::drive::race_steps;

fn indent_by(by: u32) {
    crate::logfile::write_line::state::INDENT.fetch_add(by, std::sync::atomic::Ordering::Relaxed);
}

fn log(text: &std::ffi::CStr) {
    crate::logfile::log_write::log_nul(&text, true, 1);
}

/// The log indented by 3 round a part.
fn indented(part: &mut dyn FnMut() -> Result<(), Refused>) -> Result<(), Refused> {
    indent_by(race_steps::LOG_INDENT);
    part()?;
    indent_by(race_steps::LOG_INDENT.wrapping_neg());
    Ok(())
}

/// The length in metres of the game stage a stage of a mod selected is driven as (0 when none is
/// selected): what its arcade clock is fitted from.
fn base_stage_metres(o: &crate::owners::Owners<'static>) -> u32 {
    use crate::records::stages_store::TrackField;
    let Some(stage) = crate::mods::stage_redirect::current() else {
        return 0;
    };
    o.system
        .records()
        .stage_tables()
        .trak_pak
        .tracks
        .get(stage.def.base_track as usize)
        .map_or(0, |entry| {
            rc2k_core::mods::stage::metres_of_hundredths_of_a_mile(entry.get(TrackField::Length))
        })
}

/// A value handed on to `race::checkpoint_distances` is never read there: that function is
/// reached only with two checkpoints or more.
pub fn race_init(o: crate::owners::Owners<'static>, race: &Race) -> Result<(), Refused> {
    let (sound, scene, effects) = (o.sound, o.scene, o.race.effects.get());
    let race_owner = race;
    crate::drive::pilot::new_race();
    crate::programs::hud::new_race();
    crate::logfile::load_times::mark("setbestline");
    log(c"RACEINIT : setbestline");
    indent_by(race_steps::LOG_INDENT);
    crate::race::best_line::store_loaded_best_line(race, scene)?;
    if race_steps::no_best_line(race_owner.shared.vars().checkpoint_count) {
        if race_owner.shared.switches.borrow().editor_mode {
            return Ok(());
        }
        return Err(FatalError {
            code: race_steps::NO_BEST_LINE,
            message: "Race initialisation failed - no best line",
        }
        .into());
    }
    indent_by(race_steps::LOG_INDENT.wrapping_neg());
    crate::logfile::load_times::mark("initcarpositions");
    log(c"RACEINIT : initcarpositions");
    indented(&mut || crate::race::car_starts::start_cars(race, &o.net.race_slot))?;
    crate::logfile::load_times::mark("initobjectsoncourse");
    log(c"RACEINIT : initobjectsoncourse");
    indented(&mut || crate::race::course_data::reset_face_lights(race))?;
    crate::logfile::load_times::mark("gamemodestuff_init");
    log(c"RACEINIT : gamemodestuff_init");
    indented(&mut || {
        {
            crate::race::race_cars::set_up_cars(
                race,
                scene,
                &o.net.race_slot,
                base_stage_metres(&o),
            )
        }
        .map(drop)?;
        // A network race's computer drivers (the cars were all set up as players').
        crate::net::bots::make_drivers(race, o.net)?;
        Ok(())
    })?;
    crate::logfile::load_times::mark("messagesystem_init");
    log(c"RACEINIT : messagesystem_init");
    indented(&mut || {
        crate::race::race_init::reset_car_race_state(race)?;
        Ok(())
    })?;
    crate::logfile::load_times::mark("carparts_init");
    log(c"RACEINIT : carparts_init");
    indented(&mut || {
        crate::race::race_init::clear_race_slots(&race.shared);
        Ok(())
    })?;
    crate::logfile::load_times::mark("resettimers");
    log(c"RACEINIT : resettimers");
    indented(&mut || {
        {
            crate::race::race_init::reset_car_starts(&race.shared)?;
            crate::race::race_init::seed_car_randoms(&race.shared)?;
        }
        Ok(())
    })?;
    crate::logfile::load_times::mark("singlecarinit");
    log(c"RACEINIT : singlecarinit");
    indent_by(race_steps::LOG_INDENT);
    for _ in 0..race_steps::SETTLING_STEPS {
        { crate::drive::race_cars_step::race_cars_step(o, race) }?;
        race.effects_settings_mut().other_marks_shown = 1;
        {
            let view = crate::drive::set_listener::ListenerView::before_any_view(race, scene);
            crate::drive::share_all_cars::share_all_cars(race, sound, view, &o.net.race_slot)
        }?;
        race.effects_settings_mut().other_marks_shown = 0;
        crate::effects::frame_marks::frame_marks(race, scene, effects)?;
        // No view of the race drawn yet (`EffectsView::before_any_view`).
        let view = crate::effects::run_frame::EffectsView::before_any_view(race, scene);
        crate::effects::run_frame::run_frame(
            &o.scene.scratch.game_scratch().vertices,
            race,
            scene,
            effects,
            o.system,
            o.gfx,
            sound,
            view,
        )?;
    }
    crate::race::race_init::clear_race_slots(&race.shared);
    indent_by(race_steps::LOG_INDENT.wrapping_neg());
    crate::logfile::load_times::mark("resetalldamagemessages");
    log(c"RACEINIT : resetalldamagemessages");
    indented(&mut || {
        crate::race::car_grades::grade_all_cars(&race.shared, scene)?;
        Ok(())
    })?;
    crate::logfile::load_times::mark("end");
    log(c"RACEINIT : end");
    Ok(())
}
