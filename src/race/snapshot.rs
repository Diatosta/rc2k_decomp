//! The race as a program may see it (`rc2k_core::race::snapshot`): the figures of each car's block
//! and of the drawing's state the HUD itself shows, taken on the game's thread. Read-only; it
//! changes nothing in the race.

#![allow(
    dead_code,
    reason = "the HUD's hook that takes a snapshot is a later lane's"
)]

use crate::errors::BadInput;
use crate::memory::session::Cell32;
use crate::physics::car_store::Car;
use crate::physics::reset_car_grades::gauges;
use crate::race::owner::Race;
use rc2k_core::race::snapshot::{
    BLOCK_SPLITS, CarSnapshot, RaceSnapshot, RawCar, ViewSnapshot, Weather,
};
use rc2k_program::limits::{DAMAGE_GAUGES, MAX_HUD_CARS};

/// The run kind of the arcade mode, whose place is the car's own count of cars passed.
const ARCADE_RUN_KIND: u32 = 2;

/// The figures of block `block`'s car, as the HUD reads them.
fn raw_car(race: &Race, block: usize) -> Result<RawCar, BadInput> {
    let car: &Car = race
        .car_blocks()
        .cars
        .get(block)
        .ok_or(BadInput("a car block past the blocks"))?;
    let part = race
        .car_parts()
        .cars
        .get(block)
        .ok_or(BadInput("a car's drawing state past the blocks"))?;
    let place = if race.shared.vars.get().run_kind.get() == ARCADE_RUN_KIND {
        car.mode2_place.get()
    } else {
        car.two_car_place.get()
    };
    let words = gauges(car);
    let gauge_bits: [u32; DAMAGE_GAUGES] = std::array::from_fn(|k| words[k].bits());
    Ok(RawCar {
        slot: block as u8,
        place,
        checkpoint: car.checkpoint.get(),
        speed_digits: car.engine_sound_speed_int.get(),
        dial: rc2k_core::race::panel::shown_whole(part.shown_engine_speed.get()) as u32,
        gear: car.gear.get(),
        steering: car.steering.get() as i32,
        throttle: car.throttle.get(),
        brake: car.brake.get(),
        stage_time: car.stage_time.get() as i32,
        splits_passed: car.splits_passed.get(),
        split_times: std::array::from_fn::<u32, BLOCK_SPLITS, _>(|k| car.split_times[k].get()),
        gauges: gauge_bits,
    })
}

/// The weather the effects run now.
pub(crate) fn weather(effects: &crate::effects::owner::Effects) -> Result<Weather, BadInput> {
    let marks = effects.settings()?;
    Ok(Weather::of_effects(
        marks.rain_drops.get(),
        marks.snow_flakes.get(),
    ))
}

/// The cars of the race, by block number: every car that has a block, at most `MAX_HUD_CARS`.
fn blocks_in_race(race: &Race) -> Result<Vec<usize>, BadInput> {
    let work = race.shared.work.get();
    let count = (race.shared.view.get().race_cars.get() as usize).max(1);
    let mut blocks = Vec::new();
    for n in 0..count.min(MAX_HUD_CARS) {
        if work.has_car_block(n) {
            blocks.push(work.block_number(n)?);
        }
    }
    Ok(blocks)
}

/// The race as player `player`'s view has it. Refused: a view that shows no car of the race, or
/// figures a block never holds.
pub(crate) fn take(
    race: &Race,
    effects: &crate::effects::owner::Effects,
    player: usize,
) -> Result<RaceSnapshot, BadInput> {
    let viewed = race.shared.view.get().view_number(player)?;
    let cars = blocks_in_race(race)?
        .into_iter()
        .map(|block| {
            let raw = raw_car(race, block)?;
            CarSnapshot::from_raw(&raw)
                .map_err(|_| BadInput("a car's figures the snapshot cannot hold"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let camera = race
        .car_blocks()
        .cars
        .get(viewed)
        .ok_or(BadInput("a view's car block past the blocks"))?
        .camera_view
        .get();
    let view = ViewSnapshot {
        player: player as u8,
        car: viewed as u8,
        camera: u8::try_from(camera).unwrap_or(u8::MAX),
        weather: weather(effects)?,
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
                panel.view_a.place,
                panel.view_a.time,
            ],
        ),
        (
            1,
            [
                panel.view_b.whole,
                panel.view_b.speed,
                panel.view_b.gear,
                panel.view_b.place,
                panel.view_b.time,
            ],
        ),
    ] {
        let Ok(block) = race.shared.view.get().view_number(view) else {
            continue;
        };
        let car = raw_car(race, block).map(|raw| CarSnapshot::from_raw(&raw));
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
            let players = race.shared.view.get().players.get();
            let own_figures = what == "place" && players < 2
                || race.shared.vars.get().run_kind.get() == ARCADE_RUN_KIND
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
        let car = Car::new();
        for (k, (value, _, _)) in GRADES.iter().enumerate() {
            value(&car).set(10.0 + 2.0 * k as f32 + 0.3);
        }
        let words = gauges(&car);
        let read: Vec<u32> = words.iter().map(Cell32::bits).collect();
        assert_eq!(read.len(), GAUGES.len());
        for (k, (value, level, thresholds)) in GRADES.iter().enumerate() {
            let at = GAUGES
                .iter()
                .position(|g| g.name == GRADED[k])
                .unwrap_or_else(|| panic!("no gauge {}", GRADED[k]));
            assert_eq!(read[at], value(&car).bits(), "{}", GRADED[k]);
            let whole = gauge_value(read[at]);
            assert_eq!(whole, 10 + 2 * k as u32, "{}", GRADED[k]);
            // The level the base game would give the value, from the whole number.
            let (graded, _) = rc2k_core::race::cars::grade(whole as f32, thresholds);
            let (exact, _) = rc2k_core::race::cars::grade(value(&car).get(), thresholds);
            assert_eq!(graded, exact, "{}", GRADED[k]);
            let _ = level;
        }
    }
}
