//! The championship's finish routine: the stage (`finish_stages[stage_index]` into the stage
//! number), the cars' kind and the finish player logged; one car in mode 3 set up (some thirty
//! settings and block words); the stage loaded (`race::load_stage`); `after_credits` 0;
//! `drive::finish_run`; everything tidied (`race::tidy_everything`); `race_done` and the finish
//! variables 0; logged. Refuses what its calls refuse.

use crate::drive::race_parts::log_line;
use crate::errors::Refused;
use crate::memory::plain_place::WordMut;
use crate::physics::car_store::Car;
use crate::race::owner::Race;
use rc2k_core::drive::finish_routine::{self, Lead, Set, Var};

fn log_text(text: &std::ffi::CStr) {
    crate::logfile::log_write::log_nul(&text, false, 1);
}

fn log_number(v: u32) {
    crate::logfile::log_int::log_int(v as i32, true, 1);
}

/// Writes a finish routine variable: a word of the race's shared state, a drawing store's plain
/// cell (the finish routine's own variables, the view records), or a field of its owner.
fn set_var(race: &Race, v: Var, value: u32) {
    let mut vars = race.shared.vars_mut();
    match v {
        Var::D60101C => race.physics.split_tables_mut().arcade_kind = value,
        Var::D621514 => race.shared.switches.borrow_mut().editor_mode = value != 0,
        Var::D623854 => vars.direction = value,
        Var::D6235FC => vars.car_tyres[0] = value,
        Var::RaceMode => vars.run_kind = value,
        Var::D6238A4 => vars.split = value,
        Var::RaceCars => race.shared.view_mut().players = value,
        Var::D63DB90 => race.shared.view_mut().race_cars = value,
        Var::D6238A8 => vars.graphics.lens_flare = value,
        Var::D6238AC => vars.graphics.reflections = value,
        Var::D6238B0 => vars.graphics.car_shadows = value,
        Var::D6238B4 => vars.graphics.car_detail = value,
        Var::D6238B8 => vars.graphics.headlights = value,
        Var::D621890 => race.shared.switches.borrow_mut().view_marks_on = value != 0,
        Var::D6238CC => vars.race_level = value,
        Var::D6238D0 => vars.race_stage = value,
        Var::D64BB18 => race.replay.finish_mut().no_place = value != 0,
        Var::D5C2F88 => race.effects_settings_mut().race_done = value,
        // View record 6's first two angles (the finish camera's).
        Var::D606744 => race.frame.view_and_records.borrow_mut().records[6].angles[0] = value,
        Var::D606748 => race.frame.view_and_records.borrow_mut().records[6].angles[1] = value,
        Var::D63DB84 => race.shared.view_mut().after_credits = value,
    }
}

fn lead_cell(car: &mut Car, field: Lead) -> WordMut<'_> {
    match field {
        Lead::CameraView => (&mut car.camera_view).into(),
        Lead::GearRatioSetting => (&mut car.gear_ratio_setting).into(),
        Lead::SuspensionStiffness => (&mut car.suspension_stiffness).into(),
        Lead::RideHeight => (&mut car.ride_height).into(),
        Lead::BrakeBalance => (&mut car.brake_balance).into(),
        Lead::SteeringSensitivity => (&mut car.steering_sensitivity).into(),
        Lead::PartsPresent => (&mut car.parts_present).into(),
        Lead::ImpactMark(k) => (&mut car.impact_octant_marks[k as usize]).into(),
    }
}

pub(crate) fn set_up(race: &Race) {
    for (at, v) in finish_routine::set_up() {
        match at {
            Set::Var(x) => set_var(race, x, v),
            Set::Lead(field) => lead_cell(&mut race.car_blocks_mut().cars[0], field).set_bits(v),
        }
    }
}

pub fn finish_race(race: &'static Race, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let race_owner = race;
    let replay = &race.replay;
    // The stage index is not checked against the seven (a read past them reads the fields
    // after the table).
    let finish_stage = replay
        .finish()
        .finish_stage(race_owner.shared.state.data().results.stage_index as usize)?;
    let finish_kind = race_owner.shared.state.data().results.finish_kind;
    {
        let mut vars = race_owner.shared.vars_mut();
        vars.stage_number = finish_stage;
        vars.race_car_kinds[0] = finish_kind;
    }
    race.car_blocks_mut().cars[0].car_kind = finish_kind;
    race.car_blocks_mut().cars[0].start_slot_value =
        race_owner.shared.state.data().results.finish_player;
    log_line(c"----------------------");
    log_line(c"CALLING FINISH ROUTINE");
    log_text(c"[shauntracknum]");
    log_number(race_owner.shared.vars().stage_number);
    log_text(c"[shauncarnum1]");
    log_number(race_owner.shared.vars().race_car_kinds[0]);
    log_text(c"[car1.ctd_carnum]");
    log_number(race.car_blocks().cars[0].start_slot_value);
    set_up(race);
    // The ending scene is drawn in the race's frame (the window's size), not the menus' 800 x 600;
    // the tidying below puts the menus' mode back.
    crate::race::race_shell::set_race_screen_mode(o.gfx, o.system);
    crate::race::stage_loading::load_stage(race, o)?;
    set_var(race, finish_routine::BEFORE_RUN, 0);
    crate::drive::finish_run::finish_run(race, o)?;
    // `race::tidy_everything` takes no real input from `finish_run`'s leftover, which has
    // no reader: a scratch.
    crate::race::race_end::tidy_everything(race, o)?;
    for x in finish_routine::AFTER {
        set_var(race, x, 0);
    }
    log_line(c"EXITING FINISH ROUTINE");
    log_line(c"----------------------");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn old_offset(field: Lead) -> usize {
        match field {
            Lead::CameraView => 0x684,
            Lead::GearRatioSetting => 0x28,
            Lead::SuspensionStiffness => 0x34,
            Lead::RideHeight => 0x30,
            Lead::BrakeBalance => 0x20,
            Lead::SteeringSensitivity => 0x3C,
            Lead::PartsPresent => 0x298,
            Lead::ImpactMark(k) => 0x64 + 4 * k as usize,
        }
    }

    #[test]
    fn the_lead_fields_are_the_offsets_they_replace() {
        use crate::physics::car_offsets_1999::{bytes_1999, car_with_1999_bytes, store_1999};
        let pattern = |n: usize| (n * 11 + 1) as u8;
        let mut named = car_with_1999_bytes(pattern);
        let mut by_offset = car_with_1999_bytes(pattern);
        let before = bytes_1999(&named);
        for (at, v) in finish_routine::set_up() {
            if let Set::Lead(field) = at {
                lead_cell(&mut named, field).set_bits(v);
                store_1999(&mut by_offset, old_offset(field), v);
            }
        }
        assert!(
            bytes_1999(&named) == bytes_1999(&by_offset),
            "the named fields wrote other bytes than the offsets"
        );
        assert_ne!(bytes_1999(&named), before);
    }
}
