//! The two-player / replay race's step (`drive::race_tick`'s): `drive::choose_shown_cars`, the
//! replay's frame kept and, playing, read; the skid marks begun again at a frame change; then
//! for each car its input words (recorded or played), `drive::load_car`, and, when running,
//! controls, gear rules, steering, pedals, the reset key, `physics::car_physics_step`, the
//! network's step, the clocks + 1 and `drive::store_car`; then the stage's animation, the
//! race-mode cars, the duel's sound levels, the count down's beeps, the two cars' order, the hold
//! count and the replay's writing and clock. Refuses (before anything) a cars' count of 0 or past
//! 8, and what its calls refuse (the cars' blocks, the work car and the physics' variables put
//! back).

use crate::errors::Refused;
use crate::race::owner::Race;
use rc2k_core::drive::race_steps;

/// One car's step.
fn car_step(o: crate::owners::Owners<'static>, race: &Race) -> Result<(), Refused> {
    let (scene, input, net) = (o.scene, o.input, o.net);
    crate::drive::car_input_words::car_input_words(race, input, net)?;
    crate::drive::record_inputs_if::record_inputs_if(race, net)?;
    crate::drive::play_inputs_if::play_inputs_if(race)?;
    let slot = race_steps::block_slot(race.shared.work().current_car);
    let block = race.shared.work().car_block(slot as usize);
    race.shared.work_mut().work_block = block;
    crate::drive::load_car::load_car(&race.shared)?;
    if race.shared.car().driver_kind.is_car() && !crate::drive::replay_v2_step::run_is_over(race) {
        crate::drive::pilot::take_wheel(race, net)?;
        crate::drive::teleport::apply(race, net)?;
        crate::drive::read_car_controls::read_car_controls(race, scene, net)?;
        crate::physics::gear_input_rules::gear_input_rules(
            &mut race.shared.car_mut(),
            &mut race.shared.run_mut().gear_inputs,
            &race.shared.vars(),
        );
        crate::drive::steer_inputs::steer_inputs(race, scene);
        crate::drive::pedal_inputs::pedal_inputs(race);
        crate::drive::reset_request::reset_request(race)?;
        crate::physics::car_physics_step::car_physics_step(o, race)?;
        crate::net::race_step::race_step(race, net)?;
    }
    let value = race.shared.car().step_clock.wrapping_add(1);
    race.shared.car_mut().step_clock = value;
    let value = race.shared.car().run_ticks.wrapping_add(1);
    race.shared.car_mut().run_ticks = value;
    crate::drive::store_car::store_car(&race.shared)?;
    crate::drive::replay_v2_step::after_step(race)?;
    crate::race::note_run::note_step(race)?;
    Ok(())
}

pub fn replay_step(o: crate::owners::Owners<'static>, race: &Race) -> Result<(), Refused> {
    let (sound, scene) = (o.sound, o.scene);
    let shared = &race.shared;
    race_steps::check_cars(shared.view().race_cars)?;
    crate::drive::choose_shown_cars::choose_shown_cars_in(race, o.net)?;
    crate::drive::keep_replay_frame::keep_replay_frame(race)?;
    crate::drive::play_replay_frame::play_replay_frame(race, o.system)?;
    if race_steps::skids_restart(
        race.car_blocks().cars[0].step_clock,
        race.car_blocks().cars[0].previous_step_clock,
    ) {
        crate::race::stage_prefs::init_skidmarks(race)?;
    }
    let value = race.car_blocks().cars[0].step_clock;
    race.car_blocks_mut().cars[0].previous_step_clock = value;
    race_steps::each_car(
        || shared.work().current_car,
        || shared.view().race_cars,
        |n| shared.work_mut().current_car = n,
        || car_step(o, race),
    )?;
    crate::drive::replay_check::note(race)?;
    crate::drive::animate_stage::animate_stage(race, scene)?;
    crate::drive::race_mode_cars::race_mode_cars(race)?;
    crate::drive::duel_sound_levels::duel_sound_levels(race, sound);
    crate::drive::countdown_beeps::countdown_beeps(race, o.audio)?;
    crate::drive::two_car_order::two_car_order(race)?;
    crate::drive::flush_replay_if::flush_replay_if(race, o.system, o.net)?;
    crate::drive::replay_clock_tick::replay_clock_tick(&race.replay);
    Ok(())
}
