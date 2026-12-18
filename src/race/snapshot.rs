//! The race as a program may see it (`rc2k_core::race::snapshot`): the figures of each car's block
//! and of the drawing's state the HUD itself shows, taken on the game's thread. Read-only; it
//! changes nothing in the race.

use crate::errors::BadInput;
use crate::physics::car_store::Car;
use crate::physics::reset_car_grades::gauge_bits;
use crate::race::owner::Race;
use rc2k_core::hud::drivers::{Seat, Seats, seats};
use rc2k_core::race::cars::DriverKind;
use rc2k_core::race::snapshot::{
    BLOCK_SPLITS, CarSnapshot, RaceSnapshot, RawCar, RawEngine, ViewSnapshot, Weather,
};
use rc2k_core::words::optional_from_word;
use rc2k_program::limits::{DAMAGE_GAUGES, MAX_HUD_CARS, MAX_PACE_NOTES};

/// The game's strings, for the words of a car's message.
type Strings = crate::strings::append_string_by_id::StringOwners<'static>;

/// The run kind of the arcade mode, whose place is the car's own count of cars passed.
const ARCADE_RUN_KIND: u32 = 2;

/// The engine of `car` as its block and its kind's record have it; `shown` is the engine speed the
/// HUD shows.
fn raw_engine(race: &Race, car: &Car, shown: f32) -> RawEngine {
    let record = rc2k_core::physics::car_specs::record_of(car.car_kind) as usize;
    let spec = &race.physics.car_specs().cars[record];
    RawEngine {
        shown,
        idle: race.shared.physics_tables().idle_engine_speed,
        top: car.engine_speed_limit,
        shift_up_share: spec.shift_points[0],
        gears: rc2k_core::physics::car_specs::gear_count(spec.gear_count),
        kind: car.car_kind,
    }
}

/// The start lights `car` shows: the count lit while the countdown runs, none before it, after
/// the start and after a false start (`race::frame_draw::panel::countdown_lights`).
fn start_lights(car: &Car) -> Option<u32> {
    if car.false_start_count != 0 {
        return None;
    }
    let since = car
        .run_ticks
        .wrapping_sub(crate::race::overlay_store::COUNTDOWN_START);
    rc2k_core::race::start::lights(since).and_then(|lights| lights.lit)
}

/// The words of the message the game shows `car`'s driver now (the view's notice strip), in the
/// game's language; none while it shows none.
fn message(car: &Car, strings: Option<Strings>) -> Option<String> {
    let strings = strings?;
    if car.view_covered || !car.notice_shown || car.notice_last == 0 {
        return None;
    }
    let mut text = Vec::new();
    crate::strings::append_string_by_id::push_string(strings, &mut text, car.notice_last).ok()?;
    // The game's strings are Latin-1 bytes.
    let words: String = text
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| char::from(b))
        .filter(|c| !c.is_control())
        .collect();
    (!words.trim().is_empty()).then(|| words.trim().to_owned())
}

/// The figures of block `block`'s car, as the HUD reads them.
fn raw_car(
    race: &Race,
    block: usize,
    seat: Seat,
    strings: Option<Strings>,
) -> Result<RawCar, BadInput> {
    let blocks = race.car_blocks();
    let car: &Car = blocks
        .cars
        .get(block)
        .ok_or(BadInput("a car block past the blocks"))?;
    let parts = race.car_parts();
    let part = parts
        .cars
        .get(block)
        .ok_or(BadInput("a car's drawing state past the blocks"))?;
    let place = if race.shared.vars().run_kind == ARCADE_RUN_KIND {
        car.mode2_place
    } else {
        car.two_car_place
    };
    let words = gauge_bits(car);
    let gauge_bits: [u32; DAMAGE_GAUGES] = std::array::from_fn(|k| words[k]);
    let shown = part.shown_engine_speed;
    // The rivals of the progress bar's caps: the one ahead with minus the car's second gap, the
    // one behind with its third (`race::frame_draw::panel::panel_half`), in thousandths.
    let rival = |number: u32, gap: u32| optional_from_word(number).map(|n| (n, gap as i32));
    let marks =
        rc2k_core::race::frame::view_marks(car.car_event_position, car.car_event_count, |k| {
            car.car_event_codes.get(k as usize).copied().unwrap_or(0)
        })
        .marks;
    Ok(RawCar {
        slot: block as u8,
        seat,
        place,
        checkpoint: car.checkpoint,
        speed_digits: car.engine_sound_speed_int,
        dial: rc2k_core::race::panel::shown_whole(shown) as u32,
        gear: car.gear,
        steering: car.steering as i32,
        throttle: car.throttle,
        brake: car.brake,
        stage_time: car.stage_time as i32,
        splits_passed: car.splits_passed,
        split_times: std::array::from_fn::<u32, BLOCK_SPLITS, _>(|k| car.split_times[k]),
        gauges: gauge_bits,
        engine: raw_engine(race, car, shown),
        ahead: rival(car.split_gaps[3], car.split_gaps[1].wrapping_neg()),
        behind: rival(car.split_gaps[4], car.split_gaps[2]),
        marks: std::array::from_fn::<u32, MAX_PACE_NOTES, _>(|k| marks[k]),
        start_lights: start_lights(car),
        message: message(car, strings),
    })
}

/// The weather the effects run now.
pub(crate) fn weather(effects: &crate::effects::owner::Effects) -> Result<Weather, BadInput> {
    let marks = effects.settings()?;
    Ok(Weather::of_effects(marks.rain_drops, marks.snow_flakes))
}

/// The cars of the race, by block number, each with who drives it and the colour the HUD marks
/// it in: every car that has a block, at most `MAX_HUD_CARS`.
pub(crate) fn blocks_in_race(race: &Race) -> Result<Vec<(usize, Seat)>, BadInput> {
    let count = (race.shared.view().race_cars as usize).clamp(1, MAX_HUD_CARS);
    let mut blocks = Vec::new();
    let mut kinds = Vec::new();
    for n in 0..count {
        let block = {
            let work = race.shared.work();
            if work.has_car_block(n) {
                Some(work.block_number(n)?)
            } else {
                None
            }
        };
        kinds.push(match block {
            Some(_) => race.shared.race_car(n)?.driver_kind,
            None => DriverKind::Empty,
        });
        blocks.push(block);
    }
    let race_seats = Seats {
        network_players: race.frame.panel.borrow().network_cars as usize,
        local_car: race.shared.view().local_car as usize,
    };
    Ok(blocks
        .into_iter()
        .zip(seats(&kinds, race_seats))
        .filter_map(|(block, seat)| Some((block?, seat?)))
        .collect())
}

/// The race as player `player`'s view has it; `strings` are the game's texts, for the words of
/// the cars' messages (without them a car has no message). Refused: a view that shows no car of the race, or
/// figures a block never holds.
pub(crate) fn take(
    race: &Race,
    effects: &crate::effects::owner::Effects,
    player: usize,
    strings: Option<Strings>,
) -> Result<RaceSnapshot, BadInput> {
    let viewed = race.shared.view().view_number(player)?;
    let cars = blocks_in_race(race)?
        .into_iter()
        .map(|(block, seat)| {
            let raw = raw_car(race, block, seat, strings)?;
            CarSnapshot::from_raw(&raw)
                .map_err(|_| BadInput("a car's figures the snapshot cannot hold"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (camera, options) = {
        let blocks = race.car_blocks();
        let car = blocks
            .cars
            .get(viewed)
            .ok_or(BadInput("a view's car block past the blocks"))?;
        (car.camera_view, car.option_bits)
    };
    let view = ViewSnapshot {
        player: player as u8,
        car: viewed as u8,
        camera: u8::try_from(camera).unwrap_or(u8::MAX),
        weather: weather(effects)?,
        metric: rc2k_core::hud::pieces::has(options, rc2k_core::hud::pieces::METRIC_UNITS),
    };
    RaceSnapshot::new(view, cars).map_err(|_| BadInput("a view that shows no car of the race"))
}

/// Compares the snapshot of the first and second views with what the HUD's panel holds (the
/// speed digits, the dial, the gear, the place, the stage time), logging every difference. The
/// panel is filled by `race::frame_draw::panel_values_plain`, which calls this when
/// `RC2K_SNAPSHOT_CHECK` is set; with it unset nothing is read.
pub(crate) fn check_against_panel(race: &Race) {
    static CHECK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*CHECK.get_or_init(|| std::env::var_os("RC2K_SNAPSHOT_CHECK").is_some()) {
        return;
    }
    let panel = *race.frame.panel.borrow();
    for (view, shown) in [
        (
            0usize,
            [
                panel.view_a.whole,
                panel.view_a.speed,
                panel.view_a.gear,
                panel.view_a.place.unwrap_or(u32::MAX),
                panel.view_a.time,
            ],
        ),
        (
            1,
            [
                panel.view_b.whole,
                panel.view_b.speed,
                panel.view_b.gear,
                panel.view_b.place.unwrap_or(u32::MAX),
                panel.view_b.time,
            ],
        ),
    ] {
        let Ok(block) = race.shared.view().view_number(view) else {
            continue;
        };
        // Who drives does not count here: any seat will do for the figures.
        let seat = Seat {
            driver: rc2k_program::hud::Driver::Computer,
            marker: None,
        };
        let car = raw_car(race, block, seat, None).map(|raw| CarSnapshot::from_raw(&raw));
        let car = match car {
            Ok(Ok(car)) => car,
            Ok(Err(e)) => {
                crate::program_log::log(&format!("snapshot: view {view}: {e}"));
                continue;
            }
            Err(e) => {
                crate::program_log::log(&format!("snapshot: view {view}: {}", e.0));
                continue;
            }
        };
        let [whole, speed, gear, place, time] = shown;
        // The panel's time is the block's time in thousandths; the snapshot has none before the
        // start.
        let time = u32::try_from(time as i32).unwrap_or(0);
        let held = [
            ("dial", car.rpm, whole),
            ("speed", car.speed, speed),
            ("gear", car.gear as i32 as u32, gear),
            ("place", u32::from(car.position), place),
            ("time", car.stage_ms, time),
        ];
        for (what, mine, theirs) in held {
            // In the arcade mode the first view's place and time are the mode's own: not compared.
            // With one player the panel's place is the car's first split gap, a time, not a place.
            let players = race.shared.view().players;
            let own_figures = what == "place" && players < 2
                || race.shared.vars().run_kind == ARCADE_RUN_KIND
                    && view == 0
                    && matches!(what, "place" | "time");
            if mine != theirs && !own_figures {
                crate::program_log::log(&format!(
                    "snapshot: view {view} {what}: snapshot {mine}, panel {theirs}"
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::car_grades::GRADES;
    use rc2k_core::race::snapshot::{GAUGES, gauge_value};

    /// The name, among the snapshot's gauges, of each value the HUD grades (`GRADES`' order).
    const GRADED: [&str; 34] = [
        "engine_heat",
        "brake_heat_front",
        "engine",
        "exhaust",
        "turbo",
        "cooling",
        "clutch",
        "differential",
        "gearbox",
        "body",
        "electrics",
        "steering",
        "brakes",
        "suspension",
        "lights",
        "light_fl",
        "light_fr",
        "light_rl",
        "light_rr",
        "light_spots",
        "light_brake",
        "wheel_hit_fl",
        "wheel_hit_fr",
        "wheel_hit_rl",
        "wheel_hit_rr",
        "tyres",
        "gear_reverse",
        "gear_1",
        "gear_2",
        "gear_3",
        "gear_4",
        "gear_5",
        "gear_6",
        "gear_7",
    ];

    /// Every value the base HUD grades into its damage levels is the snapshot gauge the table
    /// names, and the snapshot's whole number grades the same (the thresholds are whole numbers).
    #[test]
    fn the_gauges_are_the_values_the_hud_grades() {
        let mut car = Car::new();
        let place = |k: usize| {
            GAUGES
                .iter()
                .position(|g| g.name == GRADED[k])
                .unwrap_or_else(|| panic!("no gauge {}", GRADED[k]))
        };
        for k in 0..GRADES.len() {
            crate::physics::reset_car_grades::gauge_words(&mut car)[place(k)]
                .set_bits((10.0 + 2.0 * k as f32 + 0.3).to_bits());
        }
        let read = gauge_bits(&car);
        assert_eq!(read.len(), GAUGES.len());
        for (k, (value, level, thresholds)) in GRADES.iter().enumerate() {
            let at = place(k);
            assert_eq!(read[at], value(&car).to_bits(), "{}", GRADED[k]);
            let whole = gauge_value(read[at]);
            assert_eq!(whole, 10 + 2 * k as u32, "{}", GRADED[k]);
            // The level the base game would give the value, from the whole number.
            let (graded, _) = rc2k_core::race::cars::grade(whole as f32, thresholds);
            let (exact, _) = rc2k_core::race::cars::grade(value(&car), thresholds);
            assert_eq!(graded, exact, "{}", GRADED[k]);
            let _ = level;
        }
    }
}
