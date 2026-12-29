//! Sets this machine's player up for the network game from player 1: its name, its record
//! (state 0, car, colours, nationality, stage and direction, race number, a random byte, time and
//! total 0) and the race's copy of the player's settings (co-driver, race number, view, HUD
//! switches, steering) with the HUD bits -1. Stage 0 becomes 0x29 with direction 0.

use crate::errors::Refused;
use crate::game_data::player::Player;
use crate::game_data::players_store::PlayerSlots;
use crate::menu::options_store::OptionsSnapshot;
use crate::net::owner::Net;
use crate::race::owner::Race;
use crate::race::state_store::RaceCar;
use rc2k_core::net::record;

/// The settings copied: player 1's record into the race's first car.
fn take_settings(car: &mut RaceCar, p: &Player) {
    car.codriver_sex = p.codriver_sex;
    car.race_number = p.race_number;
    car.view = p.view;
    car.map_area = p.map_area;
    car.rear_mirror = p.rear_mirror;
    car.rev_counter = p.rev_counter;
    car.message_display = p.message_display;
    car.car_info = p.car_info;
    car.driver_info = p.driver_info;
    car.progress_bar = p.progress_bar;
    car.pace_notes = p.pace_notes;
    car.metric_units = p.metric_units;
    car.steering_sensitivity = p.steering_sensitivity;
}

/// Fills the own player's lobby record from the first player's slot and its name.
pub fn fill_own_player(
    race: &Race,
    net: &Net,
    slots: &PlayerSlots,
    options: &OptionsSnapshot,
) -> Result<(), Refused> {
    let name = slots.names.player_names.read();
    // `strings::copy_printable` with 0x1F room: at most 0x1E characters of `name` looked at.
    let printable = crate::strings::copy_printable::printable_from(&name, 0x1F)?;
    net.setup()
        .player_name
        .write_at(0, &printable, "a printable name")?;
    // The logic is in `rc2k_core::net::record::own_record`.
    let player = slots.records[0].get();
    let own = record::own_record(
        player.gearing as u8,
        player.nationality as u8,
        race.shared.state.data().settings.stage as u8,
        race.shared.state.data().settings.direction as u8,
        player.race_number as u8,
    );
    net.vars.own.update(|r| {
        for (n, b) in own.into_iter().enumerate() {
            r.set_byte(n, b);
        }
    });
    let random = { race.shared.random.next_random() } as u8;
    net.vars.own.update(|r| {
        r.set_byte(record::RANDOM, random);
        // The player's settings of the opponents: the race takes the host's.
        r.set_byte(record::OPPONENTS, crate::race::opponents::chosen().byte());
        r.set_car(player.car_number);
        r.set_race_time(0);
        r.set_total(0);
    });
    {
        let mut data = race.shared.state.data_mut();
        take_settings(&mut data.settings.cars[0], &player);
        data.results.hud_bits_current = u32::MAX;
        data.settings.set_visual_options(&options.visual());
        data.results.finished = 0;
    }
    Ok(())
}
