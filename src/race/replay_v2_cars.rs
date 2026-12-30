//! The cars of a replay of the own format (`rc2k_core::race::replay_v2`), made when a race's
//! recording begins: every car of the race with its model, its driver's name, whether a player
//! or the computer drives it, and how it is recorded. In a network race the cars of the other
//! machines (their players and the computer drivers) are recorded by their motion at each step,
//! as this machine showed them; every car this machine drives keeps its inputs and its state at
//! each second. With them, the two tables the race ranks split times against.

use crate::net::owner::Net;
use crate::race::owner::Race;
use rc2k_core::race::replay_v2::{CarEntry, Extension, MAX_CARS, NAME_LEN, flag};

/// A name cut at its end mark and held to the file's room.
fn held(name: &[u8]) -> Vec<u8> {
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    name[..end.min(NAME_LEN - 1)].to_vec()
}

/// The race's cars: the players' (local ones named by the front end, the network's by their
/// records), then the computer's.
pub(super) fn cars_of_race(
    race: &Race,
    net: &Net,
    saves: &crate::saves::owner::Saves,
    data: &crate::game_data::owner::GameData,
    menus: &crate::menu::owner::Menus,
    stages: &crate::records::stages_store::StageTables,
) -> Extension {
    let view = race.shared.view();
    let cars = (view.race_cars as usize).clamp(1, MAX_CARS);
    let network = net.race_slot.is_on();
    let players = if network {
        net.race_slot.players() as usize
    } else {
        view.players as usize
    };
    let mut entries = Vec::with_capacity(cars);
    for car in 0..cars {
        let number = race.shared.vars().race_car_kinds[car];
        // A car a mod adds is kept by its model and its content id.
        let (kind, added) = match crate::race::active_cars::active().added_car(number) {
            Some(added) => (added.car.model as u32, Some(added.id.clone())),
            None => (number, None),
        };
        let player = car < players;
        let (flags, name) = if player && network {
            let own = car as u32 == net.race_slot.player();
            let name = net
                .vars
                .player_block(car as u32)
                .map(|block| held(&block.name.read()))
                .unwrap_or_default();
            let flags = flag::PLAYER
                | if own {
                    flag::LOCAL | flag::OWN
                } else {
                    flag::STATES
                };
            (flags, name)
        } else if player {
            let name = held(&crate::game_data::player_names::name_bytes(
                &data.slots,
                car,
            ));
            let own = if car == 0 { flag::OWN } else { 0 };
            (flag::PLAYER | flag::LOCAL | own, name)
        } else {
            let flags = flag::COMPUTER | if network { flag::STATES } else { flag::LOCAL };
            (
                flags,
                format!("Computer {}", car + 1 - players).into_bytes(),
            )
        };
        entries.push(CarEntry {
            kind,
            added,
            flags,
            name,
        });
    }
    // The rivals the race ranks split times against, for a replay played back later.
    let rivals =
        crate::physics::fill_rival_table::race_rivals(&race.shared.vars(), &saves.best_tables).ok();
    // The league table the race compares split times against (a time trial's, a championship's).
    let league = {
        let league = race.course.league();
        rc2k_core::race::replay_v2::LeagueTable {
            names: league.names,
            rows: league.rows,
            // `physics::compare_split_times` compares a car with its own class's drives.
            by_class: true,
        }
    };
    let mut ext = Extension {
        cars: entries,
        // The mods are those the race needed, below.
        mods: Vec::new(),
        needed_only: true,
        stage: crate::mods::stage_redirect::current().map(|s| s.content_id),
        rally: crate::records::mod_rallies::rally_of_event(menus, stages),
        program: crate::race::program_course::record(),
        rivals,
        league: Some(league),
        play: crate::programs::race_setup::play_record(),
        // The way the race drives its stage, which the viewer loads it in.
        direction: Some(race.shared.vars().direction),
        arcade: crate::race::arcade_level::record(&race.shared.vars()),
        // Each car teleported in the race goes in as it is put (`drive::teleport`).
        teleports: Vec::new(),
        runs: Vec::new(),
        // The opponents' settings and ghost mode, when they are not the original's.
        rules: crate::race::opponents::record(race),
    };
    // Only the mods whose files or settings decided this race, by what it was set up with: an
    // edit to another mod, or its being missing, does not stop the replay.
    let uses = rc2k_core::mods::race_uses::Uses::of(&ext, race.shared.vars().stage_number);
    ext.mods = crate::mods::needed_records(&uses);
    ext
}

/// The number a replay's car has among the cars in force: its own for one of the game's, the
/// place of the car a mod adds. Refused when the car a replay names is not in force.
pub(super) fn number_of_entry(car: &CarEntry) -> Result<u32, crate::errors::BadInput> {
    match &car.added {
        None => Ok(car.kind),
        Some(id) => {
            crate::race::active_cars::active()
                .number_of(id)
                .ok_or(crate::errors::BadInput(
                    "a car of the replay that the mods in force do not have",
                ))
        }
    }
}
