//! The race's shell (`race::single_rally_race`, `single_rally`'s race, and `race::run_race`): what
//! runs round a stage's loading and its run.
use crate::race::owner::Race;
use crate::race::owner_physics::Physics;
use crate::race::owner_shared::RaceShared;
use crate::race::trap::Trap;
use rc2k_core::race::outcome::RaceOutcome;

pub const KIND_ORDER_LEN: u32 = rc2k_core::race::cars::KIND_ORDER_LEN;

/// Posts the race's end command to the input thread.
pub fn release_controls(input: &crate::input::owner::Input) {
    input
        .devices
        .commands
        .post(rc2k_core::input::devices::DeviceCommand::EndRace);
}

/// Clears the eight blocks' `stop_state`.
pub fn clear_player_absences(race: &Race) {
    // Each car block's `stop_state`: the player absent.
    for car in &mut race.car_blocks_mut().cars[..8] {
        car.stop_state = RaceOutcome::RACING;
    }
}

/// Whether a kind is unusable: past the table or 6.
pub fn kind_unusable(eax: u32) -> (bool, bool) {
    // Logic in `rc2k_core::race::cars::kind_unusable`.
    let f = rc2k_core::race::cars::kind_unusable(eax);
    (f.carry, f.zero)
}

/// The place of kind `kind` in `kind_order` (the first of equals), 0 for none.
pub fn index_of_kind(shared: &RaceShared, kind: u32) -> Result<u32, BadInput> {
    // Logic in `rc2k_core::race::cars::index_of_kind`; the table read entry by entry.
    // `kind_order` holds 32 of the 0x22 kinds: the last two are read from the two dwords after it
    // (`view_share`, `camera_turn_step`).
    let trap = Trap::new();
    let order = (0..KIND_ORDER_LEN).map(|n| {
        trap.keep_read(
            shared
                .tables()
                .dword_from(crate::race::tables_store::Listed::KindOrder, n as usize),
        )
    });
    let place = rc2k_core::race::cars::index_of_kind(kind, order).unwrap_or(0);
    trap.finish()?;
    Ok(place)
}

/// Sets the screen mode (`gfx::set_screen_mode`) to the race's screen mode.
pub fn set_race_screen_mode(gfx: &crate::gfx::owner::Gfx, system: &crate::system::owner::System) {
    crate::shell::screen::set_mode_now(gfx.display.mode.race_mode.get(), gfx, system);
}

use crate::errors::{BadInput, Refused};

/// Releases the stage's textures (`gfx::release_all_textures`).
pub(super) fn release_stage_textures(gfx: &crate::gfx::owner::Gfx) {
    crate::draw_calls::texture_store::allocate::release_all_textures(gfx);
}

/// Seals the stage time: the first block's time (`stage_time`, held to 0x22550FF unsigned; its
/// `stop_state` if that is negative) xor-ed and turned right by its low five bits, into the dword.
pub(super) fn seal_stage_time(race: &Race) -> Result<(), BadInput> {
    let replay = &race.replay;
    // Logic in `rc2k_core::race::seal::seal_time`.
    {
        let key = replay.seal_key();
        let sealed = rc2k_core::race::seal::seal_time(
            race.car_blocks().cars[0].stop_state,
            || race.car_blocks().cars[0].stage_time,
            key,
        );
        race.shared.replay_file_mut().index.seal = sealed;
    }
    Ok(())
}

/// Copies the league table: with a source (`RaceState.settings.rivals`), its ten records' name dword
/// into `names` and their sixteen figure dwords into column n of the sixteen rows.
pub fn copy_league_table(
    race: &Race,
    tables: &crate::saves::best_times::BestTables,
) -> Result<(), BadInput> {
    let course = &race.course;
    // Logic in `rc2k_core::race::results::league`.
    use rc2k_core::race::results::league;
    {
        // The standings summary (`settings.rivals` 1 while it is there).
        if race.shared.state.data().settings.rivals == 0 {
            return Ok(());
        }
        let rows = tables.summary.with(|t| t.rows.map(|r| r.dwords()))?;
        // The core reads a row's dwords by offset (0x50 a row).
        let failed = std::cell::Cell::new(false);
        let l = league(|n, off| {
            rows.get(n)
                .and_then(|r| r.get(off as usize / 4))
                .copied()
                .unwrap_or_else(|| {
                    failed.set(true);
                    0
                })
        });
        if failed.get() {
            return Err(BadInput("a league record past the summary"));
        }
        let mut league = course.league_mut();
        league.names = l.firsts;
        for (k, row) in l.rows.iter().enumerate() {
            league.rows[10 * k..10 * k + 10].copy_from_slice(row);
        }
    }
    Ok(())
}

/// A kind's value for `set_start_states`: the start dword of the kind's record (the kind held
/// to the last car) when its limit (`CarSpecs.cars[0].engine_top`) is 0x1B58 or less, else 0. A car a
/// mod adds goes by its limit alone.
fn start_value(physics: &Physics, kind: u32) -> u32 {
    use rc2k_core::race::cars::{added_car_start_value, start_record, start_state_value};
    let cars = &physics.car_specs().cars;
    let place = start_record(kind, cars.len());
    let record = &cars[place];
    if place >= rc2k_core::race::car_def::CARS {
        return added_car_start_value(record.engine_top);
    }
    start_state_value(record.engine_top, || record.drive_kind)
}

/// Whether a kind is one with its flag (`kind_has_views`) set (a car of the tables).
fn flagged(race: &Race, kind: u32) -> bool {
    race.kind_tables()
        .kind_has_views
        .get(kind as usize)
        .is_some_and(|&has| has != 0)
}

/// A block's camera view (`camera_view`) of 2 or 3 made 4.
fn settle_state(view: &mut u32) {
    if let Some(v) = rc2k_core::race::cars::settled_state(*view) {
        *view = v;
    }
}

/// Sets the two players' needle signs (`Panel::start_values`: the rev counter's dial, which
/// goes by the car's kind) for cars of kinds `first` and `second`.
fn set_needle_signs(race: &Race, first: u32, second: u32) {
    let values = [
        start_value(&race.physics, first),
        start_value(&race.physics, second),
    ];
    race.frame.panel.borrow_mut().start_values = values;
}

/// A replay's needle signs: the rev counter's dial of the replay's own cars (its header's kinds,
/// read first), as a race of the same cars has it. A replay watched later has no race before it
/// to leave them.
pub fn set_replay_needle_signs(race: &Race) {
    let kinds = race.shared.vars().race_car_kinds;
    set_needle_signs(race, kinds[0], kinds[1]);
}

/// Sets `start_values` to the start values of the first car's kind (the chosen car's, `player`,
/// with `session` 1) and of `RaceVars.race_car_kinds[1]`; then with `session` 1: `split` 0 and,
/// unless the chosen car's kind is flagged, its block's camera view 2 or 3 made 4; else `split` 0
/// (one player) or held to 1 .. 2 (two), and, when the first car's kind is not flagged or there
/// are two players, the first two blocks' camera view 2 or 3 made 4. Refuses, with `session` 1, a
/// chosen car past 7, before anything.
pub fn set_start_states(
    race: &Race,
    net_race: &rc2k_core::net::net_race::NetRaceSlot,
) -> Result<(), Refused> {
    let shared = &race.shared;
    // Logic in `rc2k_core::race::cars::{start_record, start_state_value, held_split,
    // settled_state}`.
    {
        let net_race = net_race.get();
        let one = net_race.is_some();
        let chosen: u32 = net_race.map_or(0, |n| n.player);
        if one && chosen > 7 {
            return Err(BadInput("a chosen car past the eight").into());
        }
        // A car a mod adds is a car of this race only while the mod is in force; in a network
        // game the mods in force are the session's, the same on every machine.
        let (cars, limit) = if one {
            let race_cars = shared.view().race_cars as usize;
            (
                race_cars.clamp(1, 8),
                crate::race::active_cars::count() as u32,
            )
        } else {
            (
                crate::race::race_cars::seats(race),
                crate::race::active_cars::count() as u32,
            )
        };
        if shared.vars().race_car_kinds[..cars]
            .iter()
            .any(|&kind| kind >= limit)
        {
            return Err(BadInput(if one {
                "a car the session's mods do not have"
            } else {
                "a car that is not one of the cars in force"
            })
            .into());
        }
        let first_kind: u32 = if one {
            shared.vars().race_car_kinds[chosen as usize]
        } else {
            shared.vars().race_car_kinds[0]
        };
        set_needle_signs(race, first_kind, shared.vars().race_car_kinds[1]);
        if one {
            shared.vars_mut().split = 0u32;
            let kind = shared.race_car(chosen as usize)?.car_kind;
            if !flagged(race, kind) {
                settle_state(&mut shared.race_car_mut(chosen as usize)?.camera_view);
            }
            return Ok(());
        }
        let two = shared.view().players == 2;
        let held = rc2k_core::race::cars::held_split(two, shared.vars().split as i32);
        shared.vars_mut().split = held as u32;
        let kind_0: u32 = race.car_blocks().cars[0].car_kind;
        if !flagged(race, kind_0) || shared.view().players >= 2 {
            settle_state(&mut race.car_blocks_mut().cars[0].camera_view);
            settle_state(&mut race.car_blocks_mut().cars[1].camera_view);
        }
    }
    Ok(())
}

/// Stores the results by `run_kind`: 2 the first block's `time_left` to
/// `RaceState.results.figure_ffc`, its start-place dword to `RaceState.results.figure_000` and
/// `start_place`, its `stage_time` to `RaceState.results.results[0].time`; 0 the first two blocks'
/// `stage_time` to `RaceState.results.results[0].time` / `RaceState.results.results[1].time` and
/// `stage_car_total` x 100 less each, held to 0 .. 300000, to `RaceState.results.results[0].word` /
/// `RaceState.results.results[1].word`; 1 and 3 the two `stage_time`s; others nothing.
pub(super) fn store_results_by_mode(race: &Race) {
    let physics = &race.physics;
    let shared = &race.shared;
    // Logic in `rc2k_core::race::cars::margin`.
    use rc2k_core::race::cars::margin;
    let run_kind = shared.vars().run_kind;
    match run_kind {
        2 => {
            let (time_left, place, stage_time) = {
                let cars = race.car_blocks();
                (
                    cars.cars[0].time_left,
                    cars.cars[0].mode2_place,
                    cars.cars[0].stage_time,
                )
            };
            {
                let mut data = shared.state.data_mut();
                data.results.figure_ffc = time_left;
                data.results.figure_000 = place;
                data.results.results[0].time = stage_time;
            }
            shared.tables_mut().start_place = place;
        }
        0 => {
            let total = physics.split_tables().stage_car_total;
            let times: [u32; 4] = std::array::from_fn(|k| race.car_blocks().cars[k].stage_time);
            let mut data = shared.state.data_mut();
            data.results.results[0].time = times[0];
            data.results.results[1].time = times[1];
            data.results.results[0].word = margin(total, times[0]);
            data.results.results[1].word = margin(total, times[1]);
            // The third and fourth players of a larger split screen.
            let players = (shared.view().players as usize).min(4);
            for (k, &time) in times.iter().enumerate().take(players).skip(2) {
                let result = data.result_mut(k);
                result.time = time;
                result.word = margin(total, time);
            }
        }
        1 | 3 => {
            let times: [u32; 4] = std::array::from_fn(|k| race.car_blocks().cars[k].stage_time);
            let mut data = shared.state.data_mut();
            data.results.results[0].time = times[0];
            data.results.results[1].time = times[1];
            let players = (shared.view().players as usize).min(4);
            for (k, &time) in times.iter().enumerate().take(players).skip(2) {
                data.result_mut(k).time = time;
            }
        }
        _ => {}
    }
}
