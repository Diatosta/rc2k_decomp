//! Race init's "cars" (`race::set_up_cars`): by the kind of race one of `race::set_up_mode_1_cars`
//! / `race::set_up_mode_4_cars` / `race::set_up_race_cars` / `race::set_up_mode_0_cars` (each: the
//! car blocks reset, a two-player rule, the two players' kinds) and the cars' data file read
//! (`race::read_stage_car_numbers`: per stage, three-digit numbers into `stage_numbers`).

use crate::errors::{BadInput, Refused};
use crate::math::x87_float as bh;
use crate::physics::car_store::Car;
use crate::race::owner::Race;
use crate::race::owner_shared::RaceShared;
use crate::race::tables_store::Listed;
use rc2k_core::physics::gearbox::GearboxKind;
use rc2k_core::race::cars::DriverKind;
use rc2k_core::race::outcome::RaceOutcome;
use rc2k_core::words::{optional_from_word, optional_to_word};

/// The eight car blocks (fixed; `car_blocks` lists them), 0xFE0 apart. Player n's (0, 1) kind, tyre
/// and gearbox choice word: `car_kinds[n]`, `car_tyres[n]`, `car_gearings[n]`.
fn player_kinds(shared: &RaceShared, n: usize) -> [u32; 3] {
    let v = shared.vars();
    [v.race_car_kinds[n], v.car_tyres[n], v.car_gearings[n]]
}
/// The text the digits are read from (`car_data_text`, 0x708 bytes).
pub const TEXT_LEN: usize = 0x708;

/// A selector of one 32-bit field of a car block: a whole number or a float.
#[derive(Clone, Copy)]
enum Field {
    Word(fn(&mut Car) -> &mut u32),
    Flag(fn(&mut Car) -> &mut bool),
    Driver(fn(&mut Car) -> &mut DriverKind),
    Gearbox(fn(&mut Car) -> &mut GearboxKind),
    Float(fn(&mut Car) -> &mut f32),
}

impl Field {
    /// Stores `v` into the field of `car` (a float field takes the float whose bits `v` is).
    fn set(self, car: &mut Car, v: u32) {
        match self {
            Field::Word(field) => *field(car) = v,
            Field::Flag(field) => *field(car) = v != 0,
            Field::Driver(field) => *field(car) = DriverKind::from_word(v),
            Field::Gearbox(field) => *field(car) = GearboxKind::from_word(v),
            Field::Float(field) => *field(car) = f32::from_bits(v),
        }
    }
}

/// The block fields `reset_block` sets to 0, in order.
const CLEARED: [Field; 22] = [
    Field::Flag(|c| &mut c.view_covered),
    Field::Word(|c| &mut c.splits_recorded),
    Field::Word(|c| &mut c.stage_time),
    Field::Word(|c| &mut c.finish_flag),
    Field::Word(|c| &mut c.go_stand_timer),
    Field::Word(|c| &mut c.started_stand_timer),
    Field::Flag(|c| &mut c.damage_failed),
    Field::Word(|c| &mut c.checkpoint),
    Field::Float(|c| &mut c.brake_heat[0]),
    Field::Float(|c| &mut c.brake_heat[1]),
    Field::Float(|c| &mut c.damper_wear[0]),
    Field::Float(|c| &mut c.damper_wear[1]),
    Field::Float(|c| &mut c.engine_heat),
    Field::Float(|c| &mut c.brake_fade),
    Field::Flag(|c| &mut c.handbrake_failed),
    Field::Flag(|c| &mut c.electrical_failures[0]),
    Field::Flag(|c| &mut c.electrical_failures[1]),
    Field::Flag(|c| &mut c.electrical_failures[2]),
    Field::Flag(|c| &mut c.electrical_failures[3]),
    Field::Flag(|c| &mut c.electrical_failures[4]),
    Field::Flag(|c| &mut c.electrical_failures[5]),
    Field::Flag(|c| &mut c.electrical_failures[6]),
];

/// What `race::reset_car_blocks` writes into car block `n` (field, value, in order): `driver_kind`
/// 1 for the race's cars (`cars`, unsigned) else 0, the `CLEARED` fields 0, `gearbox_kind` 1,
/// `time_left` the stage's number (`stage_numbers`) x 100.
fn reset_block(n: u32, cars: u32, number: u32) -> Vec<(Field, u32)> {
    let mut writes: Vec<(Field, u32)> =
        vec![(Field::Driver(|c| &mut c.driver_kind), u32::from(n < cars))];
    writes.extend(CLEARED.iter().map(|&field| (field, 0)));
    writes.push((Field::Gearbox(|c| &mut c.gearbox_kind), 1));
    writes.push((Field::Word(|c| &mut c.time_left), number.wrapping_mul(100)));
    writes
}

/// Resets each of the eight car blocks (by `car_blocks`): `driver_kind` 1 for the race's cars
/// (`race_cars`, unsigned) else 0, `gearbox_kind` 1, `time_left` `stage_numbers` x 100, the others
/// in `CLEARED` 0; then each block's `car_kind` its kind from `race_car_kinds`.
fn reset_car_blocks(race: &Race) -> Result<(), BadInput> {
    let physics = &race.physics;
    let shared = &race.shared;
    use rc2k_core::race::cars::CAR_BLOCKS as BLOCK_COUNT;
    {
        let cars: u32 = shared.view().race_cars;
        for n in 0..BLOCK_COUNT {
            let mut car = shared.race_car_mut(n as usize)?;
            for (field, v) in reset_block(n, cars, physics.split_tables().stage_numbers[0]) {
                field.set(&mut car, v);
            }
        }
        for n in 0..BLOCK_COUNT as usize {
            race.car_blocks_mut().cars[n].car_kind = shared.vars().race_car_kinds[n];
        }
    }
    Ok(())
}

/// Unless `run_kind` is 2 or 4, with `players` 2 (two players): the first player whose block's
/// `stop_state` is not racing (the first, else the second) is out: `driver_kind` 0, `view_covered` 1.
pub fn drop_absent_player(race: &Race) {
    let shared = &race.shared;
    // Logic in `rc2k_core::race::cars::absent_player`.
    {
        let out = {
            let blocks = race.car_blocks();
            rc2k_core::race::cars::absent_player(
                shared.vars().run_kind,
                || shared.view().players,
                |n| blocks.cars[n as usize].stop_state != RaceOutcome::RACING,
            )
        };
        if let Some(n) = out {
            let mut blocks = race.car_blocks_mut();
            blocks.cars[n as usize].driver_kind = DriverKind::Empty;
            blocks.cars[n as usize].view_covered = true;
        }
    }
}

/// The players' slots the race sets up: the two first players' always, and players 3 and 4's when
/// the split screen has them.
pub fn seats(race: &Race) -> usize {
    (race.shared.view().players as usize).clamp(2, 4)
}

/// Sets the players' blocks' `car_kind`, `tyre_kind` and `gearbox_kind`
/// from the players' chosen kinds.
fn set_player_car_kinds(race: &Race) {
    let shared = &race.shared;
    for n in 0..seats(race) {
        let mut blocks = race.car_blocks_mut();
        let car = &mut blocks.cars[n];
        let [car_kind, tyre_kind, gearing] = player_kinds(shared, n);
        car.car_kind = car_kind;
        car.tyre_kind = optional_from_word(tyre_kind);
        car.gearbox_kind = GearboxKind::from_word(gearing);
    }
}

/// The cars' data text from its start, as the bytes of its dwords.
fn text_data(shared: &RaceShared) -> Vec<u8> {
    shared
        .tables()
        .car_data_text
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect()
}

/// Runs `reset_car_blocks`, `drop_absent_player` and `set_player_car_kinds`.
fn set_up_race_cars(race: &Race) -> Result<(), BadInput> {
    reset_car_blocks(race)?;
    {
        drop_absent_player(race);
        set_player_car_kinds(race);
    }
    Ok(())
}

// ---- the set-ups ----

/// The most numbers `stage_car_numbers` holds (`split_colour_count` follows it).
pub const MOST_NUMBERS: usize = rc2k_core::race::stage::MOST_NUMBERS;
/// "autosetup", "t", "off", "h", "(0-255)", "s", "(0-255)", "g", "(0-4)", "g", "(0-5)".
const SET_UP_WORDS: [&std::ffi::CStr; 11] = [
    c"autosetup",
    c"t",
    c"off",
    c"h",
    c"(0-255)",
    c"s",
    c"(0-255)",
    c"g",
    c"(0-4)",
    c"g",
    c"(0-5)",
];

/// Log helpers: a text (with or without a line break), a number and a line break.
fn text(text: &std::ffi::CStr, newline: bool) {
    crate::logfile::log_write::log_nul(text.to_bytes(), newline, 1);
}

fn number(value: u32, newline: bool) {
    crate::logfile::log_int::log_int(value as i32, newline, 1);
}

fn newline() {
    text(c"", true);
}

fn word(n: usize) -> &'static std::ffi::CStr {
    SET_UP_WORDS[n]
}

/// Reads the stage's car numbers: sets `stage_car_total` 0 and `read_bytes` 0x708; in
/// `car_data_text` each 'l' or 'L' followed by two digits (0 for none) is a stage's line; on
/// `stage_number`'s, from three places on, three-digit numbers four apart go into
/// `stage_car_numbers` and are summed into `stage_car_total`, up to the text's end or a non-digit.
/// Refuses more than 0x100 numbers (worked out before anything is written). In the arcade a mod's
/// level that gives a share of the clock (`race::arcade_level`) has the numbers scaled by it.
pub(super) fn read_stage_car_numbers(race: &Race, base_metres: u32) -> Result<(), Refused> {
    let physics = &race.physics;
    // Logic in `rc2k_core::race::stage::stage_car_numbers`.
    let len = TEXT_LEN as u32;
    let found = rc2k_core::race::stage::stage_car_numbers(
        &text_data(&race.shared),
        len,
        race.shared.vars().stage_number,
    )?;
    let numbers = match course_numbers(race)? {
        Some(numbers) => numbers,
        // Only the arcade (mode 2) is played against its clock.
        None if race.shared.vars().run_kind == 2 => {
            mod_stage_numbers(race, &found.numbers, base_metres)?.unwrap_or(found.numbers)
        }
        None => found.numbers,
    };
    // A mod's arcade level may give a share of the clock (none for the game's own levels, whose
    // numbers stay as they are).
    let numbers = if race.shared.vars().run_kind == 2 {
        let level = crate::race::arcade_level::get();
        let scaled = level.clock_numbers(&numbers);
        if let Some(share) = level.clock {
            crate::program_log::log(&format!(
                "race::race_cars: the level's clock share {}: {} s in all of {}",
                f64::from(share) / 1000.0,
                scaled.iter().sum::<u32>(),
                numbers.iter().sum::<u32>()
            ));
        }
        scaled
    } else {
        numbers
    };
    let mut total = 0u32;
    for (k, &n) in numbers.iter().enumerate() {
        physics.split_tables_mut().stage_numbers[k] = n;
        total = total.wrapping_add(n);
    }
    physics.split_tables_mut().stage_car_total = total;
    Ok(())
}

/// A stage of a mod has its own arcade clock (`rc2k_core::mods::stage_arcade`): the numbers its
/// manifest sets, or its base stage's line (`base`, of a stage `base_metres` long) fitted to the
/// legs between the stage's own timed places. `None` for a race on a stage of the game. A clock that
/// does not fit the stage is refused with the reason.
fn mod_stage_numbers(
    race: &Race,
    base: &[u32],
    base_metres: u32,
) -> Result<Option<Vec<u32>>, Refused> {
    let Some(stage) = crate::mods::stage_redirect::current() else {
        return Ok(None);
    };
    let at = crate::race::course_splits::timed_places_metres(race)?;
    let legs: Vec<f64> = at.windows(2).map(|w| w[1] - w[0]).collect();
    let numbers = rc2k_core::mods::stage_arcade::numbers_for(
        stage.def.details.arcade.as_ref(),
        base,
        f64::from(base_metres),
        &legs,
    )
    .map_err(|why| {
        crate::program_log::log(&format!(
            "race::race_cars: the stage {}'s arcade clock: {why}",
            stage.content_id
        ));
        BadInput("a stage of a mod whose arcade clock does not fit its splits")
    })?;
    crate::program_log::log(&format!(
        "race::race_cars: the stage {}'s clock: {} s in all, numbers {numbers:?} over legs {legs:.0?} m",
        stage.content_id,
        numbers.iter().sum::<u32>()
    ));
    Ok(Some(numbers))
}

/// A course made of several stages has one clock for its drive (`rc2k_core::race::route_clock`):
/// its numbers, worked out from each stage's own line of the cars data text and its difficulty's
/// time percentage. `None` for any other race (one that is not a built course); a built course whose
/// clock cannot be worked out is refused, not given the first stage's.
fn course_numbers(race: &Race) -> Result<Option<Vec<u32>>, Refused> {
    use rc2k_core::race::route_clock::{StageClock, arcade_numbers};
    use rc2k_core::race::stage::{difficulty, rally_of, stage_car_numbers};
    let Some(places) = crate::race::course_splits::places() else {
        return Ok(None);
    };
    let text = text_data(&race.shared);
    let percentages = race.shared.tables().time_percentages;
    let mut stages: Vec<StageClock> = Vec::new();
    for (k, place) in places.places.iter().enumerate() {
        match stages.iter_mut().find(|s| s.number == place.stage) {
            Some(known) => {
                // The stage's length: from its first place to its last.
                known.length_metres = (places.at[k] - first_metres(&places, place.stage)) as u64;
            }
            None => {
                let numbers = stage_car_numbers(&text, TEXT_LEN as u32, place.stage)?.numbers;
                let rally = rally_of(place.stage)
                    .ok_or(BadInput("a course stage that belongs to no rally"))?;
                let level = difficulty(place.stage, rally) as usize;
                stages.push(StageClock {
                    number: place.stage,
                    numbers,
                    extra_percentage: percentages
                        .get(level)
                        .copied()
                        .ok_or(BadInput("a course stage without a time percentage"))?,
                    length_metres: 0,
                });
            }
        }
    }
    let numbers = arcade_numbers(&places.places, &places.at, &stages)
        .ok_or(BadInput("a course's clock cannot be worked out"))?;
    crate::program_log::log(&format!(
        "race::race_cars: the course's clock: {} s in all, numbers {numbers:?}",
        numbers.iter().sum::<u32>()
    ));
    Ok(Some(numbers))
}

/// The metres along the course of `stage`'s first place.
fn first_metres(places: &crate::race::course_splits::Places, stage: u32) -> f64 {
    places
        .places
        .iter()
        .position(|p| p.stage == stage)
        .map_or(0.0, |k| places.at[k])
}

/// Sets up car block `b`: `brake_balance`, `steering_sensitivity`, `ride_height` and
/// `suspension_stiffness` 0x80, `tyre_kind` none, `gear_ratio_setting` 2; logs "autosetup", "t" and
/// `stage_number`; for stages 0x15 .. 0x4F takes the set-up (stage - 0x15) / 10 x 6 +
/// (stage - 0x15) % 10 of `auto_setups`: `ride_height` its h, `suspension_stiffness` its s,
/// `gear_ratio_setting` its gear-ratio figure less one, `tyre_kind` its tyre figure, each logged with its range, then a
/// line break. Refuses stage 0x14, before anything.
pub(super) fn auto_set_up_car(race: &Race, car: &mut Car) -> Result<(), Refused> {
    let course = &race.course;
    {
        // Logic in `rc2k_core::race::cars::set_up_pick`.
        let stage: u32 = race.shared.vars().stage_number;
        let pick = rc2k_core::race::cars::set_up_pick(stage)?;
        car.brake_balance = 0x80;
        car.steering_sensitivity = 0x80;
        car.ride_height = 0x80;
        car.suspension_stiffness = 0x80;
        car.tyre_kind = None;
        car.gear_ratio_setting = 2;
        text(word(0), false);
        text(word(1), false);
        number(stage, false);
        let Some(pick) = pick else {
            return Ok(());
        };
        text(word(2), false);
        number(pick.index, false);
        // The pick's set-up: four dwords (h, s, g5, g4 + 1) of the 36, 0x10 bytes each.
        let set_up = |k: usize| {
            (pick.index as usize)
                .checked_mul(4)
                .and_then(|first| course.league().auto_setups.get(first + k).copied())
                .ok_or(BadInput("the auto set-ups"))
        };
        let ride_height = set_up(0)?;
        let suspension_stiffness = set_up(1)?;
        let gear_ratio_setting = set_up(3)?.wrapping_sub(1);
        let tyre_kind = set_up(2)?;
        // Each figure put in the block, then logged between its two words.
        let put = |value: u32, words: [usize; 2]| {
            text(word(words[0]), false);
            number(value, false);
            text(word(words[1]), false);
        };
        car.ride_height = ride_height;
        put(ride_height, [3, 4]);
        car.suspension_stiffness = suspension_stiffness;
        put(suspension_stiffness, [5, 6]);
        car.gear_ratio_setting = gear_ratio_setting;
        put(gear_ratio_setting, [7, 8]);
        car.tyre_kind = optional_from_word(tyre_kind);
        put(tyre_kind, [9, 10]);
        newline();
    }
    Ok(())
}

/// `RaceState.settings.cars[0].steering_sensitivity` /
/// `RaceState.settings.cars[1].steering_sensitivity` held for a block's `steering_sensitivity`:
/// below 0 is 0, 100 or more 0x100, else times 2.56.
fn brake_value(race: &Race, n: usize) -> u32 {
    let course = &race.course;
    // Logic in `rc2k_core::race::cars::held_brake` (the product the x87's).
    rc2k_core::race::cars::held_brake(
        race.shared.state.data().car(n).steering_sensitivity as i32,
        |v| crate::math::x87::int_times_to_int(v, course.numbers.brake_scale) as u32,
    )
}

/// Makes the first players' chosen tyres those their cars were just set up with. No tyres are chosen
/// in a network race: the choices are this machine's, left by its last race, and with them the first
/// two cars would grip and wear differently on each machine.
fn keep_set_up_tyres(race: &Race) {
    for n in 0..seats(race) {
        let set_up = optional_to_word(race.car_blocks_mut().cars[n].tyre_kind);
        race.shared.vars_mut().car_tyres[n] = set_up;
    }
}

/// Runs `reset_car_blocks`; without a network game, `drop_absent_player`, `set_player_car_kinds` and
/// `auto_set_up_car` of the two players, their `steering_sensitivity` from
/// `RaceState.settings.cars[0].steering_sensitivity` /
/// `RaceState.settings.cars[1].steering_sensitivity` (`brake_value`); else `auto_set_up_car` of
/// every car of the race, then `set_player_car_kinds` with the tyres of the set-up kept
/// (`keep_set_up_tyres`). Refuses, in a network game, no cars or more than 8, before anything.
fn set_up_mode_0_cars(
    race: &Race,
    net_race: &rc2k_core::net::net_race::NetRaceSlot,
) -> Result<(), Refused> {
    {
        // Logic in `rc2k_core::race::cars::{every_car_set_up, held_brake}`.
        let cars: u32 = race.shared.view().race_cars;
        let all = rc2k_core::race::cars::every_car_set_up(net_race.is_on(), cars)?;
        reset_car_blocks(race)?;
        if !all {
            drop_absent_player(race);
            set_player_car_kinds(race);
            for n in 0..seats(race) {
                auto_set_up_car(race, &mut race.car_blocks_mut().cars[n])?;
            }
            for n in 0..seats(race) {
                race.car_blocks_mut().cars[n].steering_sensitivity = brake_value(race, n);
            }
        } else {
            for n in 0..cars {
                auto_set_up_car(race, &mut *race.shared.race_car_mut(n as usize)?)?;
            }
            keep_set_up_tyres(race);
            set_player_car_kinds(race);
        }
    }
    Ok(())
}

/// Runs `reset_car_blocks`, `drop_absent_player` and `set_player_car_kinds`; sets the two players'
/// `stage_time` from `RaceState.results.service_spent_current` /
/// `RaceState.results.service_spent_first`.
fn set_up_mode_1_cars(race: &Race) -> Result<(), BadInput> {
    let shared = &race.shared;
    {
        reset_car_blocks(race)?;
        drop_absent_player(race);
        set_player_car_kinds(race);
        let spent = {
            let data = shared.state.data();
            [data.service_spent(0), data.service_spent(1)]
        };
        for (n, from) in spent.into_iter().enumerate() {
            race.car_blocks_mut().cars[n].stage_time = from;
        }
    }
    Ok(())
}

/// Sets `race_cars`, `players` and `views` to 1, then runs `reset_car_blocks`,
/// `drop_absent_player` and `set_player_car_kinds`.
fn set_up_mode_4_cars(race: &Race) -> Result<(), BadInput> {
    let shared = &race.shared;
    {
        shared.view_mut().race_cars = 1u32;
        shared.view_mut().players = 1u32;
        shared.view_mut().views = 1u32;
        reset_car_blocks(race)?;
        drop_absent_player(race);
        set_player_car_kinds(race);
    }
    Ok(())
}

// ---- the times, mode 2, the whole step ----

/// Zeroes entries 9 .. 0 of the thirteen tables (four of them overlap, one dword apart: the
/// points' tables from entries 0 .. 3).
fn clear_race_tables(shared: &RaceShared) {
    let mut w = shared.work_mut();
    for k in (0..10).rev() {
        w.driver_bend_to[k] = 0;
        w.driver_bend_noted[k] = 0;
        w.driver_steps[k] = 0;
        w.driver_reverse_left[k] = 0;
        w.driver_bend_turn[k] = 0;
        for first in 0..4 {
            w.driver_points_now[first + k] = 0;
            w.driver_points_then[first + k] = 0;
        }
    }
}

/// "numcheckposits =", "difficultyindex=", "time percentage=", "total time =", "extra time =",
/// "chkp", "orig time", "car time".
const TIME_WORDS: [&std::ffi::CStr; 8] = [
    c"numcheckposits =",
    c"difficultyindex=",
    c"time percentage=",
    c"total time =",
    c"extra time =",
    c"chkp",
    c"orig time",
    c"car time",
];

/// Sets the car times: `kind_factor` is the factor of the first car's kind (held to 0 .. 0x16);
/// for stages 0x15 .. 0x4E the difficulty (the stage's place in its rally of ten, plus 6 x the
/// rally's level), its time percentage (`time_percentages`) and the extra time (percentage x
/// `stage_car_total` / 100) go into `extra_time` and are added to the first number; each of the
/// `split_colour_count` numbers is multiplied by the factor; all is logged. Stages below 0x15 go
/// the first way too, their index wrapping below the table (a read of the tables before it).
/// Refuses, with a stage, a count of 0 or more than 0x100, before anything.
pub fn set_car_times(race: &Race, scene: &crate::scene::owner::Scene) -> Result<(), Refused> {
    let w = |n: usize| TIME_WORDS[n];
    {
        let stage: u32 = race.shared.vars().stage_number;
        let count: u32 = race.physics.split_tables().split_colour_count;
        if stage < rc2k_core::race::stage::UNTIMED_STAGES
            && (count == 0 || count as usize > MOST_NUMBERS)
        {
            return Err(BadInput("a checkpoint count of 0 or past the numbers").into());
        }
        // Logic in `rc2k_core::race::stage::{timed_kind, rally_of, difficulty}`; the factor's
        // float steps stay the x87's (whole numbers rounded from them).
        use rc2k_core::race::stage::{difficulty, rally_of, timed_kind};
        let kind = timed_kind(race.shared.vars().race_car_kinds[0] as i32);
        let factor =
            crate::math::x87::loaded(race.shared.tables().kind_time_factors[kind as usize]);
        race.physics.split_tables_mut().kind_factor = factor;
        let Some(rally) = rally_of(stage) else {
            return Ok(());
        };
        let level = difficulty(stage, rally);
        text(w(0), false);
        number(count, false);
        text(w(1), false);
        number(level, false);
        // The index is a stage's place in its rally plus 6 per level of the rally: at most 37
        // (`rally_of`: the stages 0x2F and 0x30 of the last-but-one rally give 36 and 37), and a
        // stage below the first rally's wraps far past the table. The table holds 36, and the two
        // after it read the first two kind time factors' bits.
        let percentage = {
            let tables = race.shared.tables();
            match level.checked_sub(36) {
                None => tables.time_percentages.get(level as usize).copied(),
                Some(k) => tables
                    .kind_time_factors
                    .get(k as usize)
                    .map(|factor| factor.to_bits()),
            }
        };
        let percentage = percentage.filter(|_| level <= 37).ok_or(BadInput(
            "a difficulty index past the time percentages and the factors after them",
        ))?;
        text(w(2), false);
        number(percentage, false);
        scene.draw_work_mut().scratch = percentage;
        let total: i32 = race.physics.split_tables().stage_car_total as i32;
        // A course of several stages has its start times in its clock already (each stage's,
        // with its own difficulty's percentage).
        let extra = if crate::race::course_splits::places().is_some() {
            0
        } else {
            bh::to_int(
                bh::int(percentage as i32) * bh::int(total) / race.course.numbers.hundred.ld(),
            )
        };
        race.physics.split_tables_mut().extra_time = extra as u32;
        text(w(3), false);
        number(total as u32, false);
        text(w(4), false);
        number(extra as u32, true);
        {
            let mut tables = race.physics.split_tables_mut();
            tables.stage_numbers[0] = tables.stage_numbers[0].wrapping_add(extra as u32);
        }
        // The guard above keeps the count within 1 ..= MOST_NUMBERS for a timed stage.
        for k in 0..count {
            let was = race.physics.split_tables().stage_numbers[k as usize];
            text(w(5), false);
            number(k, false);
            text(w(6), false);
            number(was, false);
            let n = crate::math::x87::int_times_to_int(was as i32, factor);
            race.physics.split_tables_mut().stage_numbers[k as usize] = n as u32;
            text(w(7), false);
            number(n as u32, true);
        }
    }
    Ok(())
}

/// The room `arcade_car_kinds` has (`number_before_first` follows it): a rival's place.
const MOST_ARCADE_CARS: u32 = rc2k_core::mods::rally::MOST_ARCADE_RIVALS;
/// "ARCADE GAME MODE INIT", "rallynum", "stagenum", "NUM arcadecars", "bestpos", "arc start pos
/// (1-n)", "numcarsbehind", " - cartypes ".
const ARCADE_WORDS: [&std::ffi::CStr; 8] = [
    c"ARCADE GAME MODE INIT",
    c"rallynum",
    c"stagenum",
    c"NUM arcadecars",
    c"bestpos",
    c"arc start pos (1-n)",
    c"numcarsbehind",
    c" - cartypes ",
];

/// Sets up the arcade race. From the rally's tables it logs the cars' count (`arcade_cars`),
/// `start_share_last`, `start_share_first`, the start place (the count with `arcade_kind` 2 or the
/// rally's first stage) and the best place. With one player and a block for each of the
/// opponents' different cars (three, or as many as `race::opponents` has in force) it runs
/// `reset_car_blocks` and `drop_absent_player`, sets the opponents' blocks' `steering_sensitivity`
/// 0x80 and `driver_kind` 0, runs `set_player_car_kinds`; from the noise seed `noise_seed` gives
/// each car a type among those blocks (never twice running) and a number (skipping the players'
/// `start_slot_value`), then shuffles the numbers; runs `clear_race_tables` and an
/// `auto_set_up_car` for each block; sets the player's
/// `steering_sensitivity` (`brake_value`), `pace_placed`, `pace_cars` and the next dword 0 and
/// `mode2_behind` the cars behind; logs the types. Refuses a count below 3 or above 89 (the
/// tables would be read past), before anything.
pub(super) fn set_up_mode_2_cars(race: &Race) -> Result<(), Refused> {
    let w = |n: usize| ARCADE_WORDS[n];
    let rally: u32 = race.shared.vars().race_level;
    // The arcade tables hold six by rally (`arcade_cars_by_rally` ..) or stage
    // (`arcade_best_place_by_stage`), back to back: an index past them reads on into the next.
    let pick = |table: Listed, n: u32| race.shared.tables().dword_from(table, n as usize);
    let by_rally = |table: Listed| pick(table, rally);
    // A mod's rally may set its level's number of rivals and their pace.
    let own = crate::race::arcade_level::get();
    let cars: u32 = match own.rivals {
        Some(n) => n,
        None => by_rally(Listed::ArcadeCarsByRally)?,
    };
    if !(rc2k_core::mods::rally::LEAST_ARCADE_RIVALS..=MOST_ARCADE_CARS).contains(&cars) {
        return Err(BadInput("an arcade car count below 3 or past the tables").into());
    }
    text(w(0), false);
    text(w(1), false);
    number(rally, false);
    text(w(2), false);
    let stage_in: u32 = race.shared.vars().race_stage;
    number(stage_in, false);
    race.shared.tables_mut().arcade_cars = cars;
    let (first, last) = match own.pace {
        Some((first, last)) => (first as f32 / 1000.0, last as f32 / 1000.0),
        None => (
            f32::from_bits(by_rally(Listed::StartShareFirstByRally)?),
            f32::from_bits(by_rally(Listed::StartShareLastByRally)?),
        ),
    };
    race.shared.tables_mut().start_share_last = last;
    race.shared.tables_mut().start_share_first = first;
    // Logic in `rc2k_core::race::cars::{arcade_start_is_last, arcade_number, arcade_type_draw,
    // arcade_swap_draw}`.
    use crate::scene::next_noise::next_noise;
    use rc2k_core::race::cars::{
        arcade_number, arcade_start_is_last, arcade_swap_draw, arcade_type_draw,
    };
    // A course of one drive is driven from the back of the field, whole.
    if arcade_start_is_last(race.physics.split_tables().arcade_kind, stage_in)
        || crate::race::program_course::is_active()
    {
        race.shared.tables_mut().start_place = cars;
    }
    // A course of several stages starts at its first joined stage's best place (the race moves it
    // on as the player crosses into the next); a course with no places known has the last
    // stage's of a level, the first place; a short level of a mod reads the tables back from the
    // last of six.
    let best_place = match crate::race::course_best_place::set_up(race)? {
        Some(first) => first,
        None if crate::race::program_course::is_active() => pick(
            Listed::BestPlaceByStage,
            rc2k_core::race::route_best_place::STEPS as u32 - 1,
        )?,
        None => pick(
            Listed::BestPlaceByStage,
            stage_in + crate::race::arcade_shift::get(),
        )?,
    };
    race.shared.tables_mut().best_place = best_place;
    text(w(3), false);
    number(cars, false);
    text(w(4), false);
    number(race.shared.tables().best_place, false);
    text(w(5), false);
    number(race.shared.tables().start_place, true);
    race.shared.view_mut().views = 1u32;
    race.shared.view_mut().players = 1u32;
    // The opponents' different cars (the original's three) have a block each after the
    // player's.
    let kinds = crate::race::opponents::in_force().kinds;
    let blocks = kinds + 1;
    race.shared.view_mut().race_cars = blocks;
    reset_car_blocks(race)?;
    drop_absent_player(race);
    for n in 1..blocks {
        race.car_blocks_mut().cars[n as usize].steering_sensitivity = 0x80u32;
    }
    for n in 1..blocks {
        race.car_blocks_mut().cars[n as usize].driver_kind = DriverKind::Empty;
    }
    set_player_car_kinds(race);
    race.shared.run_mut().noise_state = race.shared.tables().noise_seed;
    // Each car a type (never the last one's again) and a number.
    let mut last_type: Option<u32> = None;
    let mut number_next = 1u32;
    for car in 0..cars {
        let kind = loop {
            let first: u32 = race.car_blocks().cars[0].start_slot_value;
            let second = (race.shared.view().players != 1)
                .then(|| race.car_blocks().cars[1].start_slot_value);
            number_next = arcade_number(number_next, first, second);
            let (_, kind) = arcade_type_draw(next_noise(&race.shared), car, kinds);
            if Some(kind) != last_type {
                break kind;
            }
        };
        last_type = Some(kind);
        race.shared.tables_mut().arcade_car_kinds[car as usize] = kind + 1;
        race.shared.tables_mut().arcade_car_numbers[car as usize] = number_next;
        number_next += 1;
    }
    // The numbers shuffled.
    for car in 0..cars {
        let mine: u32 = race.shared.tables().arcade_car_numbers[car as usize];
        let (_, other_car) = arcade_swap_draw(next_noise(&race.shared), cars);
        let other: u32 = race.shared.tables().arcade_car_numbers[other_car as usize];
        race.shared.tables_mut().arcade_car_numbers[car as usize] = other;
        race.shared.tables_mut().arcade_car_numbers[other_car as usize] = mine;
    }
    clear_race_tables(&race.shared);
    for n in 0..blocks {
        auto_set_up_car(race, &mut race.car_blocks_mut().cars[n as usize])?;
    }
    race.car_blocks_mut().cars[0].steering_sensitivity = brake_value(race, 0);
    {
        let lead = &mut race.car_blocks_mut().cars[0];
        lead.pace_placed = false;
        lead.pace_cars = [0, 0];
    }
    let behind = cars.wrapping_sub(race.shared.tables().start_place);
    race.car_blocks_mut().cars[0].mode2_behind = behind;
    text(w(6), false);
    number(behind, false);
    text(w(7), false);
    for car in 0..cars {
        number(race.shared.tables().arcade_car_kinds[car as usize], false);
    }
    newline();
    Ok(())
}

/// What `race::set_up_cars` writes into both players' blocks first (field, value).
const PLAYER_RESETS: [(Field, u32); 6] = [
    (Field::Float(|c| &mut c.top_speed), 0),
    (Field::Word(|c| &mut c.split_gaps[0]), u32::MAX),
    (Field::Word(|c| &mut c.split_gaps[2]), u32::MAX),
    (Field::Word(|c| &mut c.split_gaps[1]), u32::MAX),
    (Field::Word(|c| &mut c.split_gaps[4]), u32::MAX),
    (Field::Word(|c| &mut c.split_gaps[3]), u32::MAX),
];

/// Race init's "cars": logs "gamemode" and `run_kind`; sets both players' `top_speed` to 0 and
/// `split_gaps` to -1; then by the mode: 2 the numbers, the times, the arcade set-up; 1, 3, 0 (with the numbers first), 4 their set-ups; others
/// nothing.
pub fn set_up_cars(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    net_race: &rc2k_core::net::net_race::NetRaceSlot,
    base_metres: u32,
) -> Result<(), Refused> {
    text(c"gamemode", false);
    number(race.shared.vars().run_kind, true);
    // Logic in `rc2k_core::race::cars::cars_steps`.
    use rc2k_core::race::cars::{CarsStep, cars_steps};
    for n in 0..2 {
        for (field, v) in PLAYER_RESETS {
            field.set(&mut *race.shared.race_car_mut(n as usize)?, v);
        }
    }
    let run_kind = race.shared.vars().run_kind;
    for &step in cars_steps(run_kind) {
        match step {
            CarsStep::Numbers => read_stage_car_numbers(race, base_metres)?,
            CarsStep::Times => set_car_times(race, scene)?,
            CarsStep::SetUp(0) => set_up_mode_0_cars(race, net_race)?,
            CarsStep::SetUp(1) => set_up_mode_1_cars(race)?,
            CarsStep::SetUp(2) => set_up_mode_2_cars(race)?,
            CarsStep::SetUp(3) => set_up_race_cars(race)?,
            CarsStep::SetUp(_) => set_up_mode_4_cars(race)?,
        }
    }
    Ok(())
}

// ---- the arcade's opponents ----

const SEED_WORD: &std::ffi::CStr = c"seed";
/// "p1", "power", "p2", "power", "p3", "power", "p4", "power", and the same for the fifth and
/// sixth car a race of more than three different opponents has.
const OPPONENT_WORDS: [&std::ffi::CStr; 12] = [
    c"p1", c"power", c"p2", c"power", c"p3", c"power", c"p4", c"power", c"p5", c"power", c"p6",
    c"power",
];
const SETUP_ARCADE_WORD: &std::ffi::CStr = c"SETUPARCADECARS";

/// The kinds a draw (0 .. 0x21) can give that `choose_arcade_opponents` takes: usable
/// (`kind_unusable` clear) and within 5 places (`index_of_kind`) of the first car's.
pub fn opponent_kinds(shared: &RaceShared, first: u32) -> Result<Vec<u32>, BadInput> {
    use crate::race::race_shell::{index_of_kind, kind_unusable};
    {
        let first_place = index_of_kind(shared, first)?;
        let mut kinds = Vec::new();
        for k in 0..0x22u32 {
            if !kind_unusable(k).0
                && rc2k_core::race::cars::opponent_distance(index_of_kind(shared, k)?, first_place)
                    .1
                && k != first
            {
                kinds.push(k);
            }
        }
        Ok(kinds)
    }
}

/// With `run_kind` 2, logs the first car's kind's place (`index_of_kind`) ("seed", "p1", "power");
/// then, from the noise seed (`noise_seed`, then `math::next_random`), draws kinds (x 0x22 >> 32)
/// until one is usable, within 5 places of the first's and not taken: the second, third and fourth
/// cars' (`RaceVars.race_car_kinds[1]`, `60`, `64`), each logged with its place; with more
/// different opponents in force (`race::opponents`), the cars after them the same way. With
/// another choice than the original's in force the cars are drawn from the level's own seed
/// (`race::opponents::seed`) among the cars listed for the race (`race::opponents::drawn`), and no
/// random number is taken. Returns how many cars were drawn: as many as are in force while there are
/// that many to draw. Refuses, before anything, a first kind with fewer than three cars to draw.
fn choose_arcade_opponents(shared: &RaceShared) -> Result<u32, Refused> {
    use crate::race::race_shell::{index_of_kind, kind_unusable};
    use rc2k_core::race::opponents::{Which, kinds_drawn};
    let first: u32 = shared.vars().race_car_kinds[0];
    let rules = crate::race::opponents::in_force();
    let original = rules.which == Which::Original;
    let candidates = if original {
        opponent_kinds(shared, first)?.len()
    } else {
        crate::race::opponents::listed_count(first)
    };
    let Some(count) = kinds_drawn(rules.kinds, candidates) else {
        return Err(BadInput("fewer than three opponents can be drawn").into());
    };
    let first_place = index_of_kind(shared, first)?;
    text(SEED_WORD, false);
    let seed = if original {
        shared.tables().noise_seed
    } else {
        crate::race::opponents::seed()
    };
    number(seed, true);
    text(OPPONENT_WORDS[0], false);
    number(first, false);
    text(OPPONENT_WORDS[1], false);
    number(first_place, true);
    shared.run_mut().noise_state = shared.tables().noise_seed;
    let log = |n: usize, kind: u32, place: u32| {
        text(OPPONENT_WORDS[2 * n + 2], false);
        number(kind, false);
        text(OPPONENT_WORDS[2 * n + 3], false);
        number(place, true);
    };
    if let Some(drawn) = crate::race::opponents::drawn(first, seed, count)? {
        if drawn.len() != count as usize {
            return Err(BadInput("fewer cars drawn for the opponents than the race has").into());
        }
        for (n, kind) in drawn.into_iter().enumerate() {
            shared.vars_mut().race_car_kinds[n + 1] = kind;
            log(n, kind, index_of_kind(shared, kind)?);
        }
        return Ok(count);
    }
    let mut taken = vec![first];
    for n in 0..count as usize {
        let (kind, place) = loop {
            let random = if n == 0 {
                crate::scene::next_noise::next_noise(shared)
            } else {
                shared.random.next_random()
            };
            // Logic in `rc2k_core::race::cars::{drawn_kind, opponent_distance}`.
            let kind = rc2k_core::race::cars::drawn_kind(random);
            if kind_unusable(kind).0 {
                continue;
            }
            let place = index_of_kind(shared, kind)?;
            let (_, close) = rc2k_core::race::cars::opponent_distance(place, first_place);
            if !close || taken.contains(&kind) {
                continue;
            }
            break (kind, place);
        };
        taken.push(kind);
        shared.vars_mut().race_car_kinds[n + 1] = kind;
        log(n, kind, place);
    }
    Ok(count)
}

/// With `run_kind` 2, logs "SETUPARCADECARS", runs `choose_arcade_opponents` (the log indented
/// round it) and sets `race_cars` to the player's car and the opponents' different cars (4 with
/// the original's three), which `race::opponents` then has in force; then sets each block's
/// `car_kind` (`race_car_kinds` and the seven after).
pub fn set_up_arcade_cars(race: &Race) -> Result<(), Refused> {
    let shared = &race.shared;
    if shared.vars().run_kind == 2 {
        text(SETUP_ARCADE_WORD, true);
        let indent = &crate::logfile::write_line::state::INDENT;
        indent.fetch_add(3, std::sync::atomic::Ordering::Relaxed);
        let kinds = choose_arcade_opponents(shared)?;
        indent.fetch_sub(3, std::sync::atomic::Ordering::Relaxed);
        crate::race::opponents::set_drawn(kinds);
        shared.view_mut().race_cars = kinds + 1;
    }
    for n in 0..8 {
        race.car_blocks_mut().cars[n].car_kind = shared.vars().race_car_kinds[n];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offset_of(field: Field) -> usize {
        crate::physics::car_offsets_1999::offset_changed_by(|car| match field {
            Field::Word(field) => *field(car) = 1,
            Field::Flag(field) => *field(car) = true,
            Field::Driver(field) => *field(car) = DriverKind::Player,
            Field::Gearbox(field) => *field(car) = GearboxKind::SemiAutomatic,
            Field::Float(field) => *field(car) = f32::from_bits(1),
        })
    }

    /// Every selector sits where the core's old table of byte offsets had it.
    #[test]
    fn cleared_and_resets_sit_at_their_old_offsets() {
        let cleared: [usize; 22] = [
            0xFA8, 0xAC, 0x88, 0xA8, 0xA4, 0xA0, 0x29C, 0x98, 0x2AC, 0x2B0, 0x2A4, 0x2A8, 0x2B4,
            0x2A0, 0x428, 0x40C, 0x410, 0x414, 0x418, 0x41C, 0x420, 0x424,
        ];
        for (field, old) in CLEARED.iter().zip(cleared) {
            assert_eq!(offset_of(*field), old);
        }
        let resets: [(usize, u32); 6] = [
            (0x5FC, 0),
            (0xA0C, u32::MAX),
            (0xA14, u32::MAX),
            (0xA10, u32::MAX),
            (0xA1C, u32::MAX),
            (0xA18, u32::MAX),
        ];
        for ((field, v), (old, old_v)) in PLAYER_RESETS.iter().zip(resets) {
            assert_eq!((offset_of(*field), *v), (old, old_v));
        }
    }

    #[test]
    fn block_reset() {
        let w = reset_block(2, 3, 7);
        assert_eq!(w.len(), 25);
        assert_eq!((offset_of(w[0].0), w[0].1), (0x25C, 1));
        assert_eq!((offset_of(w[23].0), w[23].1), (0x38, 1));
        assert_eq!((offset_of(w[24].0), w[24].1), (0x8C, 700));
        assert_eq!(reset_block(3, 3, 0)[0].1, 0);
    }

    /// In a network race every car keeps the tyres of its set-up, whatever the machine's last race
    /// left as the first two players' choices.
    #[test]
    fn a_network_race_takes_no_tyres_from_the_last_race() {
        let _lock = crate::test_support::test_lock();
        let race = crate::test_support::own::race();
        race.shared.vars_mut().car_tyres[..2].copy_from_slice(&[4, 1]);
        for (car, tyre) in race.car_blocks_mut().cars.iter_mut().zip([Some(2), None]) {
            car.tyre_kind = tyre;
        }
        keep_set_up_tyres(race);
        set_player_car_kinds(race);
        let blocks = race.car_blocks_mut();
        assert_eq!([0, 1].map(|n| blocks.cars[n].tyre_kind), [Some(2), None]);
    }
}
