//! `race::single_rally_race` (`single_rally`'s race): the chosen track is looked up in the track
//! list, the settings and the players' records are copied into the race variables, the race runs
//! (`race::race_from_menu`, with the sound objects and screen modes set round it), and the
//! results are copied back into the players' records.
//!
//! Plain Rust: copies between a record and the race variables, the calls (`Call`, done by
//! `step`), the track search as a loop, two divisions by 10 and one float-to-integer conversion.
//! The test at the end of the file compares it with recorded results (`cfg(test)` only).

use crate::errors::{BadInput, FatalError, Refused};
use crate::game_data::players_store::PlayerSlots;
use crate::memory::session::Bytes;
use crate::menu::owner::Menus;
#[cfg(test)]
use crate::owners::Owners;
use crate::race::owner::Race;
use crate::race::state_store::{PlayerControls, RaceCar, RaceData, RaceResult};
use rc2k_core::menu::event::MIN_SPLIT_PLAYERS;
use rc2k_core::menu::player::{Participation, Player};
use rc2k_core::race::outcome::RaceOutcome;

/// A player's record.
type Record<'a> = crate::game_data::players_store::PlayerCell<'a>;

// The front end's words the race reads and writes (`Menus`):
// - ChampView.summary: the block of the standings summary while it is taken
//   (`BestTables::summary`), its number copied to `RaceState.settings.rivals`.
// - Event.sparks_mode, copied to `after_loading_copy` after the loading picture.
// - ScreenFlow.kept: kept over the race (`RaceState.settings.kept`).
// - Event.player_count: the number of players.
// - Event.event_kind: the event mode (5, 4, 0xF, 0xA: the events' one-car races).
// - Event.current_player: the current player's number.
// - Arcade.scene_let_go: the run's start argument (1: no loading picture after).
// The race's (`RaceState.settings`, `RaceState.results`):
// - settings.rivals: a copy of the summary word (the summary's block id, as the race reads
//   it: `race::copy_league_table`, `physics::fill_rival_table`).
// - settings.stage: the stage chosen; settings.run_kind: the run's kind argument.
// - settings.no_replay: 1 when the race is not an event's and has more than one player.
// - settings.race_mode: 1, or 2 in the events' one-car modes.
// - settings.kept: a copy of ScreenFlow.kept, put back after the race.
// - results.results[0].result / results.results[1].result: the current / the first car's
//   result (-1 none, -2 left).
// - settings.cars[0].view: the second set's word that mode 2 takes from the record's
//   `second_view`.
#[cfg(test)]
fn set_summary(o: Owners<'static>, value: u32) {
    o.menus.play.champ_view.write().summary = std::num::NonZeroU32::new(value);
}
#[cfg(test)]
fn set_after_loading(o: Owners<'static>, value: u32) {
    o.menus.screens.event.write().sparks_mode = value;
}
#[cfg(test)]
fn set_player_count(o: Owners<'static>, value: u32) {
    o.menus.screens.event.write().player_count = value;
}
#[cfg(test)]
fn set_event_mode(o: Owners<'static>, value: u32) {
    o.menus.screens.event.write().event_kind = rc2k_core::menu::event::EventKind::from_word(value);
}
#[cfg(test)]
fn set_current(o: Owners<'static>, value: u32) {
    o.menus.screens.event.write().current_player = value;
}
#[cfg(test)]
fn set_switch(o: Owners<'static>, value: u32) {
    o.menus.play.arcade.write().scene_let_go = value;
}
/// One player's side of the race variables: the player's number (its settings, car kind, result
/// and words in the race's data) and its controls, which the input thread reads too. Player 1's
/// side is 1, the current player's 0.
struct Side<'a> {
    k: usize,
    controls: &'a PlayerControls,
}

/// Player `k`'s side (0 the current player's, 1 player 1's, 2 and 3 the split screen's third and
/// fourth).
fn side(race: &Race, k: usize) -> Side<'_> {
    Side {
        k,
        controls: &race.shared.state.controls[k],
    }
}

/// Player 1's side.
fn first_side(race: &Race) -> Side<'_> {
    side(race, 1)
}

/// The current player's side.
fn current_side(race: &Race) -> Side<'_> {
    side(race, 0)
}

/// Car `car`'s four rally-time words (set to `times`) and the word after them (set to `extra`).
#[cfg(test)]
fn set_rally_times(o: Owners<'static>, car: usize, times: [u32; 4], extra: u32) {
    let mut data = o.race.shared.state.data_mut();
    let wear = &mut data.settings.cars[car].wear;
    wear[10..14].copy_from_slice(&times);
    wear[14] = extra;
}

/// The fatal error of a track number not in the list.
const UNKNOWN_TRACK: FatalError = FatalError {
    code: 0x8073_9281,
    message: "Unknown Shaun TrakNum",
};

#[cfg(test)]
fn set_field(rec: Record, off: u32, v: u32) -> Result<(), BadInput> {
    rec.update(|p| p.store(&[(off as usize, v)]));
    Ok(())
}

/// `players`[n].
pub fn player(slots: &PlayerSlots, n: u32) -> Result<Record<'_>, BadInput> {
    crate::game_data::player::player(slots, n).ok_or(BadInput("a player past the four"))
}

/// The 12 key bytes of a record into a car's `keys`.
fn take_keys(p: &Player, keys: &Bytes<12>) {
    for (k, &b) in p.keys.iter().enumerate() {
        keys.set(k, b);
    }
}

/// A record into a side's variables: the car, set-up, HUD choices, state, and (with `condition`)
/// the damage and wear. The car's `wear[9]` (from `damage[12]`) and the first side's `view` (from
/// `view`, then `second_view`) are not written here: a later write replaces them, so only that
/// one is made.
fn take_player(p: &Player, data: &mut RaceData, side: &Side, condition: bool) {
    let k = side.k;
    *data.car_kind_mut(k) = p.car_number;
    *data.service_spent_mut(k) = p.service_spent;
    *data.flags_mut(k) = p.state_flags;
    *data.hud_bits_mut(k) = p.hud_bits as u32;
    let car = data.car_mut(k);
    car.tyre = p.tyre;
    car.brake_balance = p.brake_balance;
    car.ride_height = p.ride_height;
    car.suspension_stiffness = p.suspension_stiffness;
    car.steering_sensitivity = p.steering_sensitivity;
    car.gear_ratio = p.gear_ratio;
    car.map_area = p.map_area;
    car.rear_mirror = p.rear_mirror;
    car.rev_counter = p.rev_counter;
    car.message_display = p.message_display;
    car.car_info = p.car_info;
    car.driver_info = p.driver_info;
    car.progress_bar = p.progress_bar;
    car.pace_notes = p.pace_notes;
    car.metric_units = p.metric_units;
    car.race_number = p.race_number;
    car.codriver_sex = p.codriver_sex;
    car.view = p.view;
    side.controls.take_settings(p);
    if condition {
        // Record damage words 0 .. 12 and 13 (the word 12 has no variable).
        car.damage[..12].copy_from_slice(&p.damage[..12]);
        car.damage[12] = p.damage[13];
        let wear = p.parts_wear.iter().chain(&p.tyre_wear);
        for (cell, &word) in car.wear.iter_mut().zip(wear) {
            *cell = word;
        }
    }
}

/// The 0x20 bytes (`impact_marks`) of a record into a result.
fn take_block(p: &Player, data: &mut RaceData, side: &Side) {
    data.result_mut(side.k).impact_marks = p.impact_marks;
}

/// The total a record keeps in `damage[1]`: a tenth of the sum of the car's four times, and a
/// tenth of six times the extra word. A division by 10 cannot fail, so there is no error path.
fn total(car: &RaceCar) -> u32 {
    let sum = car.wear[10]
        .wrapping_add(car.wear[11])
        .wrapping_add(car.wear[12])
        .wrapping_add(car.wear[13]);
    (sum / 10).wrapping_add(car.wear[14].wrapping_mul(6) / 10)
}

/// A side's variables back into its record. The damage words are written from the car's damage
/// first, then `damage[1]` is replaced by the total and `damage[5]`, `[9]`, `[11]` and `[13]` by
/// the wear words 22, 27, 30 and 35; `damage[12]` takes `wear[9]`. The earlier writes of `[13]`
/// are overwritten, as they always were.
fn give_player(p: &mut Player, data: &RaceData, side: &Side) {
    let car = data.car(side.k);
    p.hud_bits = data.hud_bits(side.k) as i32;
    p.state_flags = data.flags(side.k);
    p.damage[..12].copy_from_slice(&car.damage[..12]);
    p.damage[12] = car.wear[9];
    p.damage[13] = car.damage[12];
    let wear = p.parts_wear.iter_mut().chain(&mut p.tyre_wear);
    for (word, &cell) in wear.zip(&car.wear) {
        *word = cell;
    }
    p.impact_marks = data.result(side.k).impact_marks;
    p.damage[1] = total(car);
    p.damage[9] = car.wear[27];
    p.damage[13] = car.wear[35];
    p.damage[11] = car.wear[30];
    p.damage[5] = car.wear[22];
    p.codriver_sex = car.codriver_sex;
    p.view = car.view;
}

/// A side's variables and its car's outcome back into its record.
fn give_side(p: &mut Player, data: &RaceData, side: &Side) {
    give_player(p, data, side);
    give_outcome(p, data.result(side.k));
    // A race the computer drove for the player, or a debug tool moved or froze the car in, leaves
    // no time, record figure or split times.
    if !crate::drive::pilot::counts(side.k as u32) {
        p.drop_uncounted_result();
    }
}

/// A car's outcome into its record: no result or a race left sets the time to `event::NO_TIME` and the entry
/// out; any other copies the time, the result word, the seconds rounded times 10
/// (`figure`) and the 0x40 bytes of data (`best_line`).
fn give_outcome(p: &mut Player, result: &RaceResult) {
    if matches!(result.result, RaceOutcome::Left | RaceOutcome::NoResult) {
        p.time = rc2k_core::menu::event::NO_TIME;
        p.set_participation(Participation::Out);
    } else {
        p.time = result.time;
        p.result_word = result.word;
        let secs = crate::math::x87::to_int(result.secs) as u32;
        p.figure = secs.wrapping_mul(10);
        p.best_line = result.data_bytes();
    }
}

/// `race::single_rally_race`: `start` the run's start (1: the loading picture is not shown again
/// after), `kind` the kind (3: the rally's times copied first). Refuses, before anything, a missing
/// player record (player 1 or `Event.current_player`).
pub fn single_rally_race(
    o: crate::owners::Owners<'static>,
    start: u32,
    kind: u32,
) -> Result<(), Refused> {
    let result = guarded(o, start, kind, &mut |call| step(o, call));
    // What the race was made of by a program is not the next race's.
    crate::programs::race_setup::race_over();
    // The stage of a mod was for this race: the stage choice selects it again for the next.
    crate::mods::stage_redirect::clear();
    crate::race::program_course::finish();
    result?;
    crate::saves::auto_save::save_replay(o)?;
    crate::menu::launch::race_over(o);
    Ok(())
}

/// The refusal, then the race, its calls done by `step`.
fn guarded(
    o: crate::owners::Owners<'static>,
    start: u32,
    kind: u32,
    step: &mut dyn FnMut(Call) -> Result<(), Refused>,
) -> Result<(), Refused> {
    player(&o.data.slots, 1)?;
    player(&o.data.slots, o.menus.screens.event.read().current_player)?;
    single_rally(o, start, kind, step)
}

/// The end of the race: the kept word put back, then the tune.
fn finish(
    menus: &Menus,
    race: &Race,
    step: &mut dyn FnMut(Call) -> Result<(), Refused>,
) -> Result<(), Refused> {
    menus.screens.flow.write().kept = race.shared.state.data().settings.kept;
    step(Call::PlayTune3)
}

/// For a race no menu leads to (the debug UI's test races, the picture of the service area): the
/// players' records into the race's settings as a race does (the HUD, the keys, the set-up, ...),
/// without their damage and wear.
pub fn player_settings_in(
    menus: &Menus,
    race: &Race,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let (first_side, current_side) = (first_side(race), current_side(race));
    // As `single_rally`'s start: the last race's outcome, else the car starts out of it.
    {
        let mut data = race.shared.state.data_mut();
        data.results.results[0].result = RaceOutcome::RACING;
        data.results.results[1].result = RaceOutcome::RACING;
    }
    let first = player(&data.slots, 1)?.get();
    first_side.controls.take_settings(&first);
    take_keys(&first, &first_side.controls.keys);
    let current = player(&data.slots, menus.screens.event.read().current_player)?.get();
    take_player(
        &current,
        &mut race.shared.state.data_mut(),
        &current_side,
        false,
    );
    take_keys(&current, &current_side.controls.keys);
    Ok(())
}

/// The race is over: the programs that registered for its end are told how each of the first
/// `players` cars ended (`programs::race_events`). A championship's race is one stage of the
/// rally; any other is the whole event.
fn tell_programs(o: crate::owners::Owners<'static>, kind: u32, players: usize) {
    use rc2k_core::programs::race_events::CarEnd;
    use rc2k_core::race::snapshot::gauge_value;
    let race = o.race;
    let cars: Vec<CarEnd> = {
        let data = race.shared.state.data();
        let blocks = race.car_blocks();
        (0..players)
            .map(|k| {
                let result = data.result(k);
                let block = &blocks.cars[k];
                let gauges = crate::physics::reset_car_grades::gauge_bits(block);
                CarEnd {
                    outcome: result.result,
                    broken: block.damage_failed,
                    time: result.time,
                    splits: block.split_times[..(block.splits_passed as usize).min(16)].to_vec(),
                    gauges: std::array::from_fn(|n| gauge_value(gauges[n])),
                    counts: crate::drive::pilot::counts(k as u32),
                }
            })
            .collect()
    };
    let ended = if kind == rc2k_core::menu::flow::RaceKind::Championship.word() {
        crate::programs::race_events::Ended::Stage
    } else {
        crate::programs::race_events::Ended::Race
    };
    crate::programs::race_events::race_ended(o, ended, &cars);
}

/// The whole race; `step(call)` does the call `call`.
fn single_rally(
    o: crate::owners::Owners<'static>,
    start: u32,
    kind: u32,
    step: &mut dyn FnMut(Call) -> Result<(), Refused>,
) -> Result<(), Refused> {
    let data = o.data;
    let (race, menus, system) = (o.race, o.menus, o.system);
    let state = &race.shared.state;
    let event = &menus.screens.event;
    let arcade = &menus.play.arcade;
    let (first_side, current_side) = (first_side(race), current_side(race));
    // Closed on a menu whose item leads here (a window's close, MENU + START): the screen is left
    // as if chosen, with no stage yet.
    if system.session.flags.quitting.is_set() {
        crate::standalone::leave_on_close(o);
    }
    if kind == 3 {
        step(Call::CopyRallyTimes)?;
    }
    {
        let mut data = state.data_mut();
        data.settings.rivals = menus.play.champ_view.read().summary_word();
        arcade.write().scene_let_go = start;
        data.settings.run_kind = kind;
        for result in &mut data.results.results {
            result.result = RaceOutcome::RACING;
        }
        data.settings.kept = 0;
        data.settings.race_mode = 1;
    }
    step(Call::StopMusic)?;
    step(Call::SetRaceScreenMode)?;
    step(Call::ShowLoadingPicture)?;
    race.effects_settings_mut().after_loading_copy = event.read().sparks_mode;

    // The stage's entry in the track list: the tracks, then the pack's closing -1.
    let stage = state.data().settings.stage;
    let (temperature, wind) = {
        let stages = system.records().stage_tables();
        let pack = &stages.trak_pak;
        let mut at = 0;
        let entry = loop {
            let entry = pack
                .tracks
                .get(at)
                .ok_or(BadInput("a track past the pack"))?;
            if entry.stage == stage {
                break entry;
            }
            at += 1;
            let next_first = match pack.tracks.get(at) {
                Some(next) => next.name,
                None => pack.end,
            };
            if next_first == u32::MAX {
                return Err(UNKNOWN_TRACK.into());
            }
        };
        (entry.temperature, entry.wind)
    };
    // The entry's temperature and wind into the race variables.
    {
        let mut data = state.data_mut();
        data.settings.track_1c = temperature;
        data.settings.track_20 = wind;
        data.settings
            .set_visual_options(&menus.options.snapshot().visual());
    }
    // The look and the rain or snow the stage's rally gives it, if it gives any (read now, as a
    // program's race's are when it is asked for).
    let rally_stage = crate::mods::stage_redirect::rally_conditions()
        .map(|given| crate::race::given_look::read_rally_stage(&given))
        .transpose()
        .map_err(|why| {
            crate::program_log::log(&format!(
                "race::single_rally: the look of the rally's stage cannot be read: {why}"
            ));
            BadInput("a stage of a mod's rally is given a look that cannot be read")
        })?;
    // The race a program asked for, if this is it: the field's table from this stage, and what
    // the cars start with, below.
    let started = crate::programs::race_setup::race_starting(
        |field| {
            let stage = menus.screens.event.read().stage;
            let classes = crate::records::stages_store::event_stage_row(
                &system.records().stage_tables(),
                stage.group,
                stage.sub,
                stage.number,
            )
            .and_then(|record| {
                Ok(record
                    .record(&system.records().stage_tables())?
                    .class_times())
            })
            .map_err(|e| e.0.to_owned())?;
            Ok(crate::programs::race_setup::rival_rows(field, classes))
        },
        rally_stage,
        menus.screens.event.read().current_player,
    )
    .map_err(|why| {
        crate::program_log::log(&format!(
            "race::single_rally: the field cannot be made: {why}"
        ));
        BadInput("a program's opponents asked for a stage whose times the game does not have")
    })?;
    let start_gauges = |k: usize, data: &mut RaceData| {
        let car = started.as_ref().and_then(|s| s.setup.cars.get(k));
        if let Some(car) = car.filter(|c| !c.start.is_empty()) {
            crate::race::settings_copy::set_start_gauges(data.car_mut(k), &car.start);
        }
    };
    let first = player(&data.slots, 1)?.get();
    first_side.controls.take_settings(&first);
    take_keys(&first, &first_side.controls.keys);

    // The players of the one-car events' split screen: two, or three or four in the single
    // rally's larger one and a program's series (modes 5 and 0xA with that many players).
    let split = {
        let event = event.read();
        event.event_kind.split_players(event.player_count)
    };
    let one_car = split.is_some();
    let split_players = split.unwrap_or(MIN_SPLIT_PLAYERS);
    if one_car {
        {
            let mut data = state.data_mut();
            data.settings.kept = menus.screens.flow.read().kept;
            data.settings.race_mode = split_players;
            if first.participation() != Participation::TakesPart {
                data.results.results[1].result = RaceOutcome::NoResult;
            }
            take_player(&first, &mut data, &first_side, true);
            take_block(&first, &mut data, &first_side);
            start_gauges(first_side.k, &mut data);
            data.car_mut(first_side.k).view = first.second_view;
        }
        event.write().current_player = 0;
        // The third and fourth players of a larger split screen, as the first.
        for k in 2..split_players as usize {
            let p = player(&data.slots, k as u32)?.get();
            let extra = side(race, k);
            {
                let mut data = state.data_mut();
                if p.participation() != Participation::TakesPart {
                    data.result_mut(k).result = RaceOutcome::NoResult;
                }
                take_player(&p, &mut data, &extra, true);
                take_block(&p, &mut data, &extra);
                start_gauges(k, &mut data);
                data.car_mut(k).view = p.second_view;
            }
            take_keys(&p, &extra.controls.keys);
        }
    } else if player(&data.slots, event.read().current_player)?
        .get()
        .participation()
        != Participation::TakesPart
    {
        // The current player's record is not in use: no race. The screen goes back to the menus'
        // mode: the next menu picture is made at the screen's size, and at a race size above the
        // menus' it would not fit the picture buffer.
        state.data_mut().results.results[0].result = RaceOutcome::NoResult;
        step(Call::MenuScreenModeWithoutRace)?;
        return finish(menus, race, step);
    }

    // The current player's record (player 0 after an event's one-car race).
    let rec = player(&data.slots, event.read().current_player)?.get();
    {
        let mut data = state.data_mut();
        if rec.participation() != Participation::TakesPart {
            data.results.results[0].result = RaceOutcome::NoResult;
        }
        take_player(&rec, &mut data, &current_side, true);
        take_block(&rec, &mut data, &current_side);
        start_gauges(current_side.k, &mut data);
        if data.settings.race_mode >= 2 {
            data.settings.cars[0].view = rec.second_view;
        }
    }
    take_keys(&rec, &current_side.controls.keys);

    // The profiles the devices read through are those of the players whose controls the cars
    // took.
    o.input.race_players[0].store(
        event.read().current_player,
        std::sync::atomic::Ordering::Relaxed,
    );
    o.input.race_players[1].store(1, std::sync::atomic::Ordering::Relaxed);
    for (k, player) in o.input.race_players[..split_players as usize]
        .iter()
        .enumerate()
        .skip(2)
    {
        player.store(k as u32, std::sync::atomic::Ordering::Relaxed);
    }

    // The race.
    state.data_mut().settings.no_replay = 0;
    if !one_car && event.read().player_count != 1 {
        state.data_mut().settings.no_replay = 1;
    }
    step(Call::SetUpRaceSoundObjects)?;
    step(Call::SetUpRaceSounds)?;
    crate::programs::race_events::race_started(o);
    step(Call::RaceFromMenu)?;
    step(Call::StopMusic)?;
    step(Call::SetMenuScreenMode)?;
    if arcade.read().scene_let_go != 1 {
        step(Call::ShowLoadingPicture)?;
    }
    step(Call::ClearRaceSoundObjects)?;
    step(Call::ApplySettings)?;

    // The outcome back into the records.
    if one_car {
        player(&data.slots, 1)?.update(|p| give_side(p, &state.data(), &first_side));
        for k in 2..split_players as usize {
            let extra = side(race, k);
            player(&data.slots, k as u32)?.update(|p| give_side(p, &state.data(), &extra));
        }
        event.write().current_player = 0;
    }
    player(&data.slots, event.read().current_player)?
        .update(|p| give_side(p, &state.data(), &current_side));
    tell_programs(o, kind, if one_car { split_players as usize } else { 1 });

    if arcade.read().scene_let_go != 1 {
        step(Call::SetUpEngine)?;
        step(Call::SetUpFrontEndScene)?;
        step(Call::SetUpEngine)?;
    }
    step(Call::TakeKey)?;
    finish(menus, race, step)
}

/// The calls into the rest of the game that the race makes, in the order they are numbered in the
/// tests' record of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// `race::copy_rally_times`.
    CopyRallyTimes = 1,
    /// `sound::stop_music`.
    StopMusic,
    /// `race::set_race_screen_mode`.
    SetRaceScreenMode,
    /// `menu::show_loading_picture`.
    ShowLoadingPicture,
    /// `race::set_up_race_sound_objects`.
    SetUpRaceSoundObjects,
    /// `sound::set_up_race_sounds`.
    SetUpRaceSounds,
    /// `race::race_from_menu`.
    RaceFromMenu,
    /// `gfx::set_menu_screen_mode`.
    SetMenuScreenMode,
    /// `race::clear_race_sound_objects`.
    ClearRaceSoundObjects,
    /// `sound::apply_settings`.
    ApplySettings,
    /// `scene::set_up_engine`.
    SetUpEngine,
    /// `scene::set_up_front_end_scene`.
    SetUpFrontEndScene,
    /// `input::take_key`.
    TakeKey,
    /// `sound::play_tune_3`.
    PlayTune3,
    /// `gfx::set_menu_screen_mode` on a stage with no race (not in the original: see
    /// `single_rally`).
    MenuScreenModeWithoutRace,
}

/// Does one of the race's calls.
pub fn step(o: crate::owners::Owners<'static>, call: Call) -> Result<(), Refused> {
    let (sound, race) = (o.sound, o.race);
    match call {
        Call::CopyRallyTimes => {
            crate::race::rally::copy_rally_times(o.system, o.menus, &o.saves.best_tables)?;
        }
        Call::StopMusic => crate::sound::stop_music::stop_music(o),
        Call::SetRaceScreenMode => crate::race::race_shell::set_race_screen_mode(o.gfx, o.system),
        Call::ShowLoadingPicture => {
            crate::menu::show_loading_picture::show_loading_picture_in(o)?;
        }
        Call::SetUpRaceSoundObjects => crate::race::sound_tables::set_up_race_sound_objects(
            o,
            &crate::race::sound_tables::ObjectVars::of(sound),
        )?,
        Call::SetUpRaceSounds => crate::sound::set_up_race_sounds::set_up_race_sounds(o)?,
        Call::RaceFromMenu => crate::race::race_end::race_from_menu(o)?,
        Call::SetMenuScreenMode | Call::MenuScreenModeWithoutRace => {
            crate::shell::screen::set_menu_mode_now(o.gfx, o.system);
        }
        Call::ClearRaceSoundObjects => {
            crate::race::sound_tables::clear_race_sound_objects(o)?;
        }
        Call::ApplySettings => crate::sound::apply_settings::apply_settings(o)?,
        Call::SetUpEngine => crate::scene::set_up_engine::set_up_engine_in(race, o.scene)?,
        Call::SetUpFrontEndScene => {
            crate::scene::set_up_front_end_scene::set_up_front_end_scene_in(o)?;
        }
        Call::TakeKey => crate::system::pause::forget_presses(o),
        Call::PlayTune3 => crate::sound::play_tune_3::play_tune_3(o),
    }
    Ok(())
}

/// The plain version against recorded results (`test_support::race_vectors`): for each case the
/// result, the calls in order with the memory at each, and the memory left.
#[cfg(test)]
mod vector_tests {
    use super::*;
    use crate::owners::Owners;
    use crate::test_support::race_vectors::{Kind, Vectors};
    use crate::test_support::state::{Snapshot, walk};

    const STATE: &str = "owners.race.shared.state";
    const CONTROLS: &str = "owners.race.shared.controls";
    /// The arcade store is plain fields: its one range here, `scene_let_go`, is read and
    /// written by hand.
    const ARCADE: &str = "owners.menus.play.arcade";
    /// The screens' flow store is plain fields: its one range here, `kept`, is read and
    /// written by hand.
    const FLOW: &str = "owners.menus.screens.flow";
    /// The event store is plain fields: its four ranges here are read and written by hand.
    const EVENT: &str = "owners.menus.screens.event";
    /// The championship view is plain fields: its one range here, `summary`, is read and
    /// written by hand (as the block's number, 0 for none).
    const CHAMP: &str = "owners.menus.play.champ_view";
    /// The options store is plain fields: its five ranges here are read and written by hand.
    const OPTIONS: &str = "owners.menus.options";

    const RECORDS: &str = "owners.data.slots.records";

    /// The player a record range (`[n]` of the players' records) names.
    fn record_index(name: &str, path: &str) -> Option<usize> {
        (name == RECORDS).then(|| path[1..path.len() - 1].parse().expect("a record number"))
    }

    /// The word of a plain store's range, if `name` is one.
    fn plain_word(name: &str, path: &str) -> Option<u32> {
        let menus = Owners::the().menus;
        match (name, path) {
            (ARCADE, _) => Some(menus.play.arcade.read().scene_let_go),
            (CHAMP, _) => Some(menus.play.champ_view.read().summary_word()),
            (FLOW, _) => Some(menus.screens.flow.read().kept),
            (OPTIONS, ".lens_flare") => Some(menus.options.read().lens_flare),
            (OPTIONS, ".reflections") => Some(menus.options.read().reflections),
            (OPTIONS, ".car_shadows") => Some(menus.options.read().car_shadows),
            (OPTIONS, ".car_detail") => Some(menus.options.read().car_detail),
            (OPTIONS, ".headlights") => Some(menus.options.read().headlights),
            (EVENT, ".sparks_mode") => Some(menus.screens.event.read().sparks_mode),
            (EVENT, ".player_count") => Some(menus.screens.event.read().player_count),
            (EVENT, ".event_kind") => Some(menus.screens.event.read().event_kind.word()),
            (EVENT, ".current_player") => Some(menus.screens.event.read().current_player),
            _ => None,
        }
    }

    /// Sets the word of a plain store's range.
    fn set_plain_word(name: &str, path: &str, word: u32) {
        let menus = Owners::the().menus;
        match (name, path) {
            (ARCADE, _) => menus.play.arcade.write().scene_let_go = word,
            (CHAMP, _) => {
                menus.play.champ_view.write().summary = std::num::NonZeroU32::new(word);
            }
            (FLOW, _) => menus.screens.flow.write().kept = word,
            (OPTIONS, ".lens_flare") => menus.options.write().lens_flare = word,
            (OPTIONS, ".reflections") => menus.options.write().reflections = word,
            (OPTIONS, ".car_shadows") => menus.options.write().car_shadows = word,
            (OPTIONS, ".car_detail") => menus.options.write().car_detail = word,
            (OPTIONS, ".headlights") => menus.options.write().headlights = word,
            (EVENT, ".sparks_mode") => menus.screens.event.write().sparks_mode = word,
            (EVENT, ".player_count") => menus.screens.event.write().player_count = word,
            (EVENT, ".event_kind") => {
                menus.screens.event.write().event_kind =
                    rc2k_core::menu::event::EventKind::from_word(word);
            }
            (EVENT, ".current_player") => menus.screens.event.write().current_player = word,
            _ => unreachable!("{name}{path} is not a plain store"),
        }
    }

    /// The memory the function and its calls' stand-ins read and write: (store, field, byte of the
    /// field's cells to start at, bytes).
    #[rustfmt::skip]
    const RANGES: [(&str, &str, usize, usize); 246] = [
        ("owners.menus.screens.event", ".sparks_mode", 0, 0x4),
        ("owners.menus.screens.event", ".player_count", 0, 0x4),
        ("owners.menus.screens.event", ".event_kind", 0, 0x4),
        ("owners.menus.screens.event", ".current_player", 0, 0x4),
        ("owners.menus.screens.flow", ".kept", 0, 0x4),
        ("owners.menus.options", ".lens_flare", 0, 0x4),
        ("owners.menus.options", ".reflections", 0, 0x4),
        ("owners.menus.options", ".car_shadows", 0, 0x4),
        ("owners.menus.options", ".car_detail", 0, 0x4),
        ("owners.menus.options", ".headlights", 0, 0x4),
        ("owners.data.slots.records", "[0]", 0, 0x28c),
        ("owners.data.slots.records", "[1]", 0, 0x28c),
        ("owners.data.slots.records", "[2]", 0, 0x28c),
        ("owners.data.slots.records", "[3]", 0, 0x28c),
        ("owners.menus.play.arcade", ".scene_let_go", 0, 0x4),
        ("owners.menus.play.champ_view", ".summary", 0, 0x4),
        ("owners.race.replay.marks_settings", ".after_loading_copy", 0, 0x4),
        ("owners.race.shared.state", ".settings.rivals", 0, 0x4),
        ("owners.race.shared.state", ".settings.stage", 0, 0x4),
        ("owners.race.shared.state", ".settings.run_kind", 0, 0x4),
        ("owners.race.shared.state", ".settings.no_replay", 0, 0x4),
        ("owners.race.shared.state", ".settings.race_mode", 0, 0x4),
        ("owners.race.shared.state", ".settings.kept", 0, 0x4),
        ("owners.race.shared.state", ".settings.car_kind_current", 0, 0x4),
        ("owners.race.shared.state", ".settings.car_kind_first", 0, 0x4),
        ("owners.race.shared.state", ".settings.track_1c", 0, 0x4),
        ("owners.race.shared.state", ".settings.track_20", 0, 0x4),
        ("owners.race.shared.state", ".settings.lens_flare", 0, 0x4),
        ("owners.race.shared.state", ".settings.reflections", 0, 0x4),
        ("owners.race.shared.state", ".settings.car_shadows", 0, 0x4),
        ("owners.race.shared.state", ".settings.car_detail", 0, 0x4),
        ("owners.race.shared.state", ".settings.headlights", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].tyre", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].brake_balance", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].ride_height", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].suspension_stiffness", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].steering_sensitivity", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].gear_ratio", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[0]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[1]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[2]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[3]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[4]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[5]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[6]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[7]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[8]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[9]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[10]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[11]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].damage[12]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[0]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[1]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[2]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[3]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[4]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[5]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[6]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[7]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[8]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[9]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[10]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[11]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[12]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[13]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[14]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[15]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[16]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[17]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[18]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[19]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[20]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[21]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[22]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[23]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[24]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[25]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[26]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[27]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[28]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[29]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[30]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[31]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[32]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[33]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[34]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].wear[35]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].map_area", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].rear_mirror", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].rev_counter", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].metric_units", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].message_display", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].car_info", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].progress_bar", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].driver_info", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].pace_notes", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].race_number", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].codriver_sex", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[0].view", 0, 0x4),
        ("owners.race.shared.controls", "[0].controller", 0, 0x4),
        ("owners.race.shared.controls", "[0].gearing", 0, 0x4),
        ("owners.race.shared.controls", "[0].sensitivity_level", 0, 0x4),
        ("owners.race.shared.controls", "[0].axis_codes", 0, 0x4),
        ("owners.race.shared.controls", "[0].controller_mode", 0, 0x4),
        ("owners.race.shared.controls", "[0].end_zone_pct", 0, 0x4),
        ("owners.race.shared.controls", "[0].centre_dead_zone_pct", 0, 0x4),
        ("owners.race.shared.controls", "[0].strength", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[0]", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[1]", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[2]", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[3]", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[4]", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[5]", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[6]", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[7]", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[8]", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[10]", 0, 0x4),
        ("owners.race.shared.controls", "[0].bindings[11]", 0, 0x4),
        ("owners.race.shared.controls", "[0].keys", 0, 0x1),
        ("owners.race.shared.controls", "[0].keys", 1, 0x1),
        ("owners.race.shared.controls", "[0].keys", 2, 0x1),
        ("owners.race.shared.controls", "[0].keys", 3, 0x1),
        ("owners.race.shared.controls", "[0].keys", 4, 0x1),
        ("owners.race.shared.controls", "[0].keys", 5, 0x1),
        ("owners.race.shared.controls", "[0].keys", 6, 0x1),
        ("owners.race.shared.controls", "[0].keys", 7, 0x1),
        ("owners.race.shared.controls", "[0].keys", 8, 0x1),
        ("owners.race.shared.controls", "[0].keys", 9, 0x1),
        ("owners.race.shared.controls", "[0].keys", 10, 0x1),
        ("owners.race.shared.controls", "[0].keys", 11, 0x1),
        ("owners.race.shared.state", ".settings.cars[1].tyre", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].brake_balance", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].ride_height", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].suspension_stiffness", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].steering_sensitivity", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].gear_ratio", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[0]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[1]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[2]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[3]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[4]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[5]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[6]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[7]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[8]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[9]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[10]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[11]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].damage[12]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[0]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[1]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[2]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[3]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[4]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[5]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[6]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[7]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[8]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[9]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[10]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[11]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[12]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[13]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[14]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[15]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[16]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[17]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[18]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[19]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[20]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[21]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[22]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[23]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[24]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[25]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[26]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[27]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[28]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[29]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[30]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[31]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[32]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[33]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[34]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].wear[35]", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].map_area", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].rear_mirror", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].rev_counter", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].metric_units", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].message_display", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].car_info", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].progress_bar", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].driver_info", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].pace_notes", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].race_number", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].codriver_sex", 0, 0x4),
        ("owners.race.shared.state", ".settings.cars[1].view", 0, 0x4),
        ("owners.race.shared.controls", "[1].controller", 0, 0x4),
        ("owners.race.shared.controls", "[1].gearing", 0, 0x4),
        ("owners.race.shared.controls", "[1].sensitivity_level", 0, 0x4),
        ("owners.race.shared.controls", "[1].axis_codes", 0, 0x4),
        ("owners.race.shared.controls", "[1].controller_mode", 0, 0x4),
        ("owners.race.shared.controls", "[1].end_zone_pct", 0, 0x4),
        ("owners.race.shared.controls", "[1].centre_dead_zone_pct", 0, 0x4),
        ("owners.race.shared.controls", "[1].strength", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[0]", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[1]", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[2]", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[3]", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[4]", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[5]", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[6]", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[7]", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[8]", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[10]", 0, 0x4),
        ("owners.race.shared.controls", "[1].bindings[11]", 0, 0x4),
        ("owners.race.shared.controls", "[1].keys", 0, 0x1),
        ("owners.race.shared.controls", "[1].keys", 1, 0x1),
        ("owners.race.shared.controls", "[1].keys", 2, 0x1),
        ("owners.race.shared.controls", "[1].keys", 3, 0x1),
        ("owners.race.shared.controls", "[1].keys", 4, 0x1),
        ("owners.race.shared.controls", "[1].keys", 5, 0x1),
        ("owners.race.shared.controls", "[1].keys", 6, 0x1),
        ("owners.race.shared.controls", "[1].keys", 7, 0x1),
        ("owners.race.shared.controls", "[1].keys", 8, 0x1),
        ("owners.race.shared.controls", "[1].keys", 9, 0x1),
        ("owners.race.shared.controls", "[1].keys", 10, 0x1),
        ("owners.race.shared.controls", "[1].keys", 11, 0x1),
        ("owners.race.shared.state", ".results.service_spent_current", 0, 0x4),
        ("owners.race.shared.state", ".results.service_spent_first", 0, 0x4),
        ("owners.race.shared.state", ".results.hud_bits_current", 0, 0x4),
        ("owners.race.shared.state", ".results.hud_bits_first", 0, 0x4),
        ("owners.race.shared.state", ".results.flags_current", 0, 0x4),
        ("owners.race.shared.state", ".results.flags_first", 0, 0x4),
        ("owners.race.shared.state", ".results.results[0].time", 0, 0x4),
        ("owners.race.shared.state", ".results.results[0].word", 0, 0x4),
        ("owners.race.shared.state", ".results.results[0].secs", 0, 0x4),
        ("owners.race.shared.state", ".results.results[0].result", 0, 0x4),
        ("owners.race.shared.state", ".results.results[0].data", 0, 0x40),
        ("owners.race.shared.state", ".results.results[0].impact_marks[0]", 0, 0x20),
        ("owners.race.shared.state", ".results.results[1].time", 0, 0x4),
        ("owners.race.shared.state", ".results.results[1].word", 0, 0x4),
        ("owners.race.shared.state", ".results.results[1].secs", 0, 0x4),
        ("owners.race.shared.state", ".results.results[1].result", 0, 0x4),
        ("owners.race.shared.state", ".results.results[1].data", 0, 0x40),
        ("owners.race.shared.state", ".results.results[1].impact_marks[0]", 0, 0x20),
    ];

    /// The stores the test writes.
    const STORES: [&str; 3] = [
        "owners.race.replay.marks_settings",
        "owners.race.shared.state",
        "owners.race.shared.controls",
    ];

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 16) as u32
        }
        fn pick<T: Copy>(&mut self, list: &[T]) -> T {
            list[self.next() as usize % list.len()]
        }
    }

    #[derive(Clone, Debug)]
    struct Case {
        start: u32,
        kind: u32,
        mode: u32,
        count: u32,
        current: u32,
        /// The `d0` word of each record.
        d0: [u32; 4],
        /// Records `players` has no entry for (0).
        stage: u32,
        /// The entry of the track list holding the stage, or the entry the list ends at.
        entry: usize,
        found: bool,
        result: Option<u32>,
        result_2: Option<u32>,
        secs: u32,
        secs_2: u32,
        /// What the call at place 9 leaves in `switch()`.
        switch_after: Option<u32>,
        /// How the race leaves the sums of times: 0 random, 1 zero, 2 wrapping to zero, 3 small.
        sums: u32,
        sums_2: u32,
        extra: u32,
        extra_2: u32,
        fail_at: Option<u32>,
        seed: u64,
    }

    /// The calls' stand-ins: they log (place, the memory then), may fail, and write what the real
    /// calls would change that the function reads after.
    struct Calls<'a> {
        o: Owners<'static>,
        case: &'a Case,
        log: Vec<(u32, u64)>,
        rng: Rng,
    }

    /// The ranges' bytes, hashed.
    fn digest() -> u64 {
        crate::test_support::hash(&ranges_bytes())
    }

    /// Whether the range is the last record, after which a table of four dwords (the players'
    /// record addresses, gone) stood in the ranges: the recorded digests and the recorded draws
    /// of the cases' random bytes still count it.
    fn is_before_removed_table(name: &str, path: &str) -> bool {
        (name, path) == ("owners.data.slots.records", "[3]")
    }

    /// The ranges' bytes, as the recorded digests count them.
    fn ranges_bytes() -> Vec<u8> {
        let mut out = Vec::new();
        for (name, path, skip, len) in RANGES {
            out.extend_from_slice(&read_range(name, path, skip, len));
            if is_before_removed_table(name, path) {
                // The removed table's four dwords, 0 .. 3 as the cases set them.
                out.extend((0u32..4).flat_map(u32::to_le_bytes));
            }
        }
        out
    }

    /// `len` bytes of the cells from byte `skip` of the field `path` of the store `name`.
    fn read_range(name: &str, path: &str, skip: usize, len: usize) -> Vec<u8> {
        if let Some(n) = record_index(name, path) {
            let bytes = Owners::the().data.slots.records[n].get().to_le_bytes();
            return bytes[skip..skip + len].to_vec();
        }
        if let Some(word) = plain_word(name, path) {
            return word.to_le_bytes()[skip..skip + len].to_vec();
        }
        let mut cells = walk(name).range_bytes(path, skip + len);
        assert_eq!(cells.len(), skip + len, "{name}{path}");
        cells.drain(..skip);
        cells
    }

    /// The cells `read_range` names set from `bytes`.
    fn write_range(name: &str, path: &str, skip: usize, bytes: &[u8]) {
        if let Some(n) = record_index(name, path) {
            let record = &Owners::the().data.slots.records[n];
            let mut whole = record.get().to_le_bytes();
            whole[skip..skip + bytes.len()].copy_from_slice(bytes);
            record.set(Player::from_le_bytes(whole));
            return;
        }
        if let Some(word) = plain_word(name, path) {
            let mut word = word.to_le_bytes();
            word[skip..skip + bytes.len()].copy_from_slice(bytes);
            set_plain_word(name, path, u32::from_le_bytes(word));
            return;
        }
        let store = walk(name);
        let mut cells = store.range_bytes(path, skip + bytes.len());
        assert_eq!(cells.len(), skip + bytes.len(), "{name}{path}");
        cells[skip..].copy_from_slice(bytes);
        assert!(store.set_range_bytes(path, &cells), "{name}{path}");
    }

    impl Calls<'_> {
        fn call(&mut self, place: u32) -> Result<(), Refused> {
            let c = self.case;
            let o = self.o;
            // The fixed path's call has no counterpart in the recorded results.
            if place == Call::MenuScreenModeWithoutRace as u32 {
                return Ok(());
            }
            self.log.push((place, digest()));
            if c.fail_at == Some(place) {
                return Err(BadInput("injected").into());
            }
            match place {
                1 => set_summary(o, self.rng.next()),
                3 => o.race.shared.state.data_mut().settings.stage = c.stage,
                4 => set_after_loading(o, self.rng.next()),
                7 => {
                    // The race changes everything the results are copied from.
                    let (kept, kept_2) = {
                        let data = o.race.shared.state.data();
                        (
                            data.results.results[0].result,
                            data.results.results[1].result,
                        )
                    };
                    // The state's words from the lens flare setting to the results' stage, in the
                    // order the game kept them: the options and the first car's settings, its
                    // controls, the second car's settings and controls, the results' words before
                    // the stage.
                    let words: Vec<u8> = (0..255)
                        .flat_map(|_| self.rng.next().to_le_bytes())
                        .collect();
                    let mut rest = &words[..];
                    for (store, path, len) in [
                        (STATE, ".settings.lens_flare", 74 * 4),
                        (CONTROLS, "[0].controller", 24 * 4),
                        (STATE, ".settings.cars[1].tyre", 67 * 4),
                        (CONTROLS, "[1].controller", 24 * 4),
                        (STATE, ".results.race_stage", 66 * 4),
                    ] {
                        let (piece, after) = rest.split_at(len);
                        write_range(store, path, 0, piece);
                        rest = after;
                    }
                    assert!(rest.is_empty());
                    for (car, sums, e) in [(1, c.sums, c.extra), (0, c.sums_2, c.extra_2)] {
                        let v: [u32; 4] = match sums {
                            1 => [0; 4],
                            2 => [1, u32::MAX, 0, 0],
                            3 => [3, 0, 2, 1],
                            _ => [(); 4].map(|_| self.rng.next()),
                        };
                        set_rally_times(o, car, v, e);
                    }
                    let mut data = o.race.shared.state.data_mut();
                    data.results.results[0].result = c.result.map_or(kept, RaceOutcome::from_word);
                    data.results.results[1].result =
                        c.result_2.map_or(kept_2, RaceOutcome::from_word);
                    data.results.results[0].secs = f32::from_bits(c.secs);
                    data.results.results[1].secs = f32::from_bits(c.secs_2);
                }
                9 => {
                    if let Some(s) = c.switch_after {
                        set_switch(o, s);
                    }
                }
                13 => o.race.shared.state.data_mut().settings.kept = self.rng.next(),
                _ => {}
            }
            Ok(())
        }
    }

    /// Puts the case's memory in place: the ranges' bytes random, then what the case says.
    fn setup(o: Owners<'static>, c: &Case) {
        let slots = &o.data.slots;
        let mut rng = Rng(c.seed | 1);
        for (name, path, skip, len) in RANGES {
            let bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
            write_range(name, path, skip, &bytes);
            if is_before_removed_table(name, path) {
                // The draws of the removed table stay, so that every later range keeps its bytes.
                (0..0x10).for_each(|_| _ = rng.next());
            }
        }
        for (k, r) in slots.records.iter().enumerate() {
            set_field(r, 0xD0, c.d0[k]).expect("the record is there");
        }
        set_event_mode(o, c.mode);
        set_player_count(o, c.count);
        set_current(o, c.current);
        // The track list: the stage's number in its entry; -1 at the start of the entry the list
        // ends at.
        let mut stages = o.system.records().stage_tables_mut();
        let tracks = &mut stages.trak_pak.tracks;
        for (k, track) in tracks.iter_mut().take(6).enumerate() {
            let mut id = rng.next();
            if id == c.stage {
                id ^= 1;
            }
            track.stage = id;
            if k > 0 {
                let mut s = rng.next();
                if s == u32::MAX {
                    s = 0;
                }
                track.name = s;
            }
        }
        if c.found {
            tracks[c.entry].stage = c.stage;
        } else {
            tracks[c.entry].name = u32::MAX;
        }
    }

    /// A case's outcome as words: the result (0 done, 1 a fatal error with its code and its
    /// message's hash, 2 the injected failure), the calls (their count and a hash of the places
    /// with the memory at each) and the hash of the memory left.
    fn outcome(result: &Result<(), Refused>, log: &[(u32, u64)]) -> [u32; 8] {
        let (kind, code, message) = match result {
            Ok(()) => (0, 0, 0),
            Err(Refused::Fatal(f)) => {
                let h = crate::test_support::hash(f.message.as_bytes());
                (1, f.code, h as u32)
            }
            Err(Refused::BadInput(BadInput("injected"))) => (2, 0, 0),
            Err(e) => panic!("an unexpected refusal: {e:?}"),
        };
        let mut calls = Vec::new();
        for &(place, memory) in log {
            calls.extend_from_slice(&place.to_le_bytes());
            calls.extend_from_slice(&memory.to_le_bytes());
        }
        let calls = crate::test_support::hash(&calls);
        let left = digest();
        [
            kind,
            code,
            message,
            log.len() as u32,
            calls as u32,
            (calls >> 32) as u32,
            left as u32,
            (left >> 32) as u32,
        ]
    }

    fn run_new(o: Owners<'static>, c: &Case) -> (Result<(), Refused>, Vec<(u32, u64)>) {
        let mut calls = Calls {
            o,
            case: c,
            log: Vec::new(),
            rng: Rng(c.seed ^ 0x55AA),
        };
        let result = guarded(o, c.start, c.kind, &mut |call| calls.call(call as u32));
        (result, calls.log)
    }

    fn cases() -> Vec<Case> {
        let mut rng = Rng(0x1234_5678_9ABC_DEF1);
        let floats = [
            0.0f32.to_bits(),
            1.5f32.to_bits(),
            2.5f32.to_bits(),
            12.75f32.to_bits(),
            (-3.5f32).to_bits(),
            123456.7f32.to_bits(),
            3e9f32.to_bits(),
            0x7FC0_0000,
        ];
        let results = [None, Some(-2i32 as u32), Some(u32::MAX), Some(0), Some(7)];
        let mut out = Vec::new();
        let make = |rng: &mut Rng, kind, start, mode, count, current| {
            let found = !rng.next().is_multiple_of(8);
            Case {
                start,
                kind,
                mode,
                count,
                current,
                d0: [(); 4].map(|_| rng.pick(&[1, 1, 0, 2])),
                stage: rng.next(),
                entry: if found {
                    rng.pick(&[0, 1, 2, 4])
                } else {
                    rng.pick(&[1, 2, 3])
                },
                found,
                result: rng.pick(&results),
                result_2: rng.pick(&results),
                secs: rng.pick(&floats),
                secs_2: rng.pick(&floats),
                switch_after: rng.pick(&[None, Some(0), Some(1)]),
                sums: rng.pick(&[0, 1, 2, 3]),
                sums_2: rng.pick(&[0, 1, 2, 3]),
                extra: {
                    let r = rng.next();
                    rng.pick(&[0, 1, 2, 0x2AAA_AAAB, r])
                },
                extra_2: {
                    let r = rng.next();
                    rng.pick(&[0, 1, 2, 0x2AAA_AAAB, r])
                },
                fail_at: None,
                seed: rng.next() as u64 | 1 << 40,
            }
        };
        for kind in [3, 1, 7] {
            for start in [1, 0, 2] {
                for mode in [5, 4, 0xF, 0xA, 9, 0x12] {
                    for count in [1, 2] {
                        for current in [0, 1, 2, 3] {
                            for _ in 0..3 {
                                out.push(make(&mut rng, kind, start, mode, count, current));
                            }
                        }
                    }
                }
            }
        }
        // Each call failing, in both families of modes, with a track found.
        for place in 1..=14 {
            for mode in [5, 9] {
                for start in [1, 0] {
                    let mut c = make(&mut rng, 3, start, mode, 2, 1);
                    c.found = true;
                    c.entry = 1;
                    c.d0 = [1; 4];
                    c.fail_at = Some(place);
                    out.push(c);
                }
            }
        }
        out
    }

    /// The plain version gives the recorded result, calls with the memory at each, and memory
    /// left, case by case.
    #[test]
    fn single_rally_is_the_originals() {
        let kept = Snapshot::of(&STORES);
        let kept_tracks: Vec<(u32, u32)> = Owners::the()
            .system
            .records()
            .stage_tables()
            .trak_pak
            .tracks
            .iter()
            .map(|track| (track.stage, track.name))
            .collect();
        let kept_records = Owners::the()
            .data
            .slots
            .records
            .each_ref()
            .map(crate::game_data::players_store::PlayerRecord::get);
        let kept_arcade = Owners::the().menus.play.arcade.read();
        let kept_flow = Owners::the().menus.screens.flow.read();
        let kept_event = Owners::the().menus.screens.event.read();
        let kept_champ = Owners::the().menus.play.champ_view.read();
        let kept_options = Owners::the().menus.options.read();
        let mut vectors = Vectors::open("race.single_rally.cases", Kind::Bits, 8);
        let (mut done, mut fatal, mut failed, mut engine, mut early, mut results) =
            (0, 0, 0, 0, 0, 0);
        let o = Owners::the();
        for (n, c) in cases().iter().enumerate() {
            setup(o, c);
            let (result, log) = run_new(o, c);
            let got = outcome(&result, &log);
            vectors.check(&got, |a, b| a == b, || format!("case {n}: {c:?}"));
            match result {
                Ok(()) => done += 1,
                Err(Refused::Fatal(_)) => fatal += 1,
                _ => failed += 1,
            }
            let places: Vec<u32> = log.iter().map(|&(p, _)| p).collect();
            engine += places.contains(&11) as u32;
            early += (places.last() == Some(&14) && !places.contains(&5)) as u32;
            results += (places.contains(&7) && c.result == Some(u32::MAX)) as u32;
        }
        kept.restore();
        for (track, &(stage, name)) in Owners::the()
            .system
            .records()
            .stage_tables_mut()
            .trak_pak
            .tracks
            .iter_mut()
            .zip(&kept_tracks)
        {
            track.stage = stage;
            track.name = name;
        }
        for (record, saved) in Owners::the().data.slots.records.iter().zip(kept_records) {
            record.set(saved);
        }
        *Owners::the().menus.play.arcade.write() = kept_arcade;
        *Owners::the().menus.screens.flow.write() = kept_flow;
        *Owners::the().menus.screens.event.write() = kept_event;
        *Owners::the().menus.play.champ_view.write() = kept_champ;
        *Owners::the().menus.options.write() = kept_options;
        vectors.finish();
        assert!(
            done > 100 && fatal > 10 && failed > 20 && engine > 20 && early > 5 && results > 10,
            "coverage: {done} {fatal} {failed} {engine} {early} {results}"
        );
    }
}
