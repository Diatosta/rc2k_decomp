//! Copies player 1's record into the network game's settings (car, driving aids, HUD
//! switches, controls, co-driver, view) and sets the record's `entry` to 1.
//!
//! The record's `damage[12]` has no field to go to: the settings' `cars[0].wear[9]` is written
//! from it and then from `parts_wear[9]`, and only the second stays (kept as is).

use crate::game_data::players_store::PlayerSlots;
use crate::race::owner::Race;
use crate::race::state_store::RaceState;
use rc2k_core::menu::player::{Participation, Player};

/// Player 1's record into the network game's settings, its entry marked as taking part.
pub fn take_player_settings(race: &Race, slots: &PlayerSlots) {
    let player = &slots.records[0];
    player.update(|p| p.set_participation(Participation::TakesPart));
    copy_player_settings(&player.get(), &race.shared.state);
}

/// The record's fields into the state's settings and results.
fn copy_player_settings(p: &Player, state: &RaceState) {
    let mut data = state.data_mut();
    data.settings.car_kind_current = p.car_number;
    let car = &mut data.settings.cars[0];
    car.tyre = p.tyre;
    car.brake_balance = p.brake_balance;
    car.ride_height = p.ride_height;
    car.suspension_stiffness = p.suspension_stiffness;
    car.steering_sensitivity = p.steering_sensitivity;
    car.gear_ratio = p.gear_ratio;
    // The record's fourteen damage words: the last but one goes to nothing (see above).
    for n in 0..12 {
        car.damage[n] = p.damage[n];
    }
    car.damage[12] = p.damage[13];
    for (n, w) in p.parts_wear.iter().enumerate() {
        car.wear[n] = *w;
    }
    for (n, w) in p.tyre_wear.iter().enumerate() {
        car.wear[p.parts_wear.len() + n] = *w;
    }
    car.map_area = p.map_area;
    car.rear_mirror = p.rear_mirror;
    car.rev_counter = p.rev_counter;
    car.metric_units = p.metric_units;
    car.message_display = p.message_display;
    car.car_info = p.car_info;
    car.progress_bar = p.progress_bar;
    car.driver_info = p.driver_info;
    car.pace_notes = p.pace_notes;
    car.race_number = p.race_number;
    car.codriver_sex = p.codriver_sex;
    car.view = p.view;
    let controls = &state.controls[0];
    controls.controller.set(p.controller);
    controls.gearing.set(p.gearing);
    controls.sensitivity_level.set(p.sensitivity_level);
    controls.axis_codes.set(u32::from_le_bytes(p.axis_codes));
    controls.controller_mode.set(p.controller_mode);
    controls.end_zone_pct.set(p.end_zone_pct);
    controls.centre_dead_zone_pct.set(p.centre_dead_zone_pct);
    controls.strength.set(p.strength);
    for (cell, word) in controls.recorded_bindings().zip(p.bindings.words()) {
        cell.set(word);
    }
    for (n, b) in p.keys.iter().enumerate() {
        controls.keys.set(n, *b);
    }
    let r = &mut data.results;
    r.service_spent_current = p.service_spent;
    r.hud_bits_current = p.hud_bits as u32;
    r.flags_current = p.state_flags;
    for (n, w) in p.impact_marks.iter().enumerate() {
        r.results[0].impact_marks[n] = *w;
    }
}
