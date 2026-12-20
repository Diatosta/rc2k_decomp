//! What a HUD piece or an event may see of a race, per car: a snapshot of figures taken from the
//! race's state (the program reads the state and gives the numbers here, `RawCar`; nothing here
//! reads a race).
//!
//! The snapshot is versioned (`VERSION`) and read-only. The numbers are the ones the game's own
//! HUD shows: the place (two or more players), the speed digits and the dial's value, the gear, the stage time and the
//! splits. A part of it is handed to a program only when the program asked for it
//! (`rc2k_program::hud::HudInput`, `CarSnapshot::state`).

use crate::hud::drivers::Seat;
use crate::programs::hud::replace::Replaceable;
use rc2k_program::hud::{CarState, Engine, HudInput, HudInputs, Rival, TyreChange};
use rc2k_program::limits::{
    DAMAGE_GAUGES, MAX_COURSE_PLACES, MAX_HUD_CARS, MAX_HUD_MESSAGE_CHARS, MAX_PACE_NOTES,
    MAX_SPLITS, WHEELS,
};
use std::fmt;

/// The version of the snapshot's figures.
pub const VERSION: u16 = 1;
/// The splits a car's block keeps.
pub const BLOCK_SPLITS: usize = 16;
/// A stage time and a split are in hundredths of a second in the car's block.
const MS_PER_TICK: u32 = 10;
/// The steering's full lock in the car's block, either way.
const STEERING_FULL: f32 = 0x2000_0000 as f32;
/// The pedals' full travel in the car's block.
const PEDAL_FULL: f32 = 256.0;

/// The part of a car a damage gauge is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The block's failure flag (1 when a drive train gauge is at the top).
    Failure,
    Brakes,
    Engine,
    Exhaust,
    Turbo,
    Cooling,
    Clutch,
    Differential,
    /// One gear (reverse, neutral, 1 to 7).
    Gear,
    Gearbox,
    /// A wheel's hit damage.
    WheelHit,
    BodyHit,
    Body,
    Electrics,
    /// A light (front left and right, rear left and right, spots, brake light).
    Light,
    Lights,
    Steering,
    /// A wheel's suspension.
    Suspension,
    Tyre,
}

/// A wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wheel {
    FrontLeft,
    FrontRight,
    RearLeft,
    RearRight,
}

impl Wheel {
    pub const ALL: [Wheel; WHEELS] = [
        Wheel::FrontLeft,
        Wheel::FrontRight,
        Wheel::RearLeft,
        Wheel::RearRight,
    ];
}

/// What a gauge is: its name, its part and, for a wheel's gauge, the wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gauge {
    pub name: &'static str,
    pub part: Part,
    pub wheel: Option<Wheel>,
}

const fn gauge(name: &'static str, part: Part) -> Gauge {
    Gauge {
        name,
        part,
        wheel: None,
    }
}

const fn at(name: &'static str, part: Part, wheel: Wheel) -> Gauge {
    Gauge {
        name,
        part,
        wheel: Some(wheel),
    }
}

/// The 51 gauges in the order a car's block holds them (`Snapshot::damage`).
pub const GAUGES: [Gauge; DAMAGE_GAUGES] = [
    gauge("failed", Part::Failure),
    gauge("brake_fade", Part::Brakes),
    gauge("damper_wear_front", Part::Suspension),
    gauge("damper_wear_rear", Part::Suspension),
    gauge("brake_heat_front", Part::Brakes),
    gauge("brake_heat_rear", Part::Brakes),
    gauge("engine_heat", Part::Engine),
    gauge("engine", Part::Engine),
    gauge("exhaust", Part::Exhaust),
    gauge("turbo", Part::Turbo),
    gauge("cooling", Part::Cooling),
    gauge("clutch", Part::Clutch),
    gauge("differential", Part::Differential),
    gauge("gear_reverse", Part::Gear),
    gauge("gear_neutral", Part::Gear),
    gauge("gear_1", Part::Gear),
    gauge("gear_2", Part::Gear),
    gauge("gear_3", Part::Gear),
    gauge("gear_4", Part::Gear),
    gauge("gear_5", Part::Gear),
    gauge("gear_6", Part::Gear),
    gauge("gear_7", Part::Gear),
    gauge("gearbox", Part::Gearbox),
    at("wheel_hit_fl", Part::WheelHit, Wheel::FrontLeft),
    at("wheel_hit_fr", Part::WheelHit, Wheel::FrontRight),
    at("wheel_hit_rl", Part::WheelHit, Wheel::RearLeft),
    at("wheel_hit_rr", Part::WheelHit, Wheel::RearRight),
    gauge("body_hit", Part::BodyHit),
    gauge("body", Part::Body),
    gauge("electrics", Part::Electrics),
    at("light_fl", Part::Light, Wheel::FrontLeft),
    at("light_fr", Part::Light, Wheel::FrontRight),
    at("light_rl", Part::Light, Wheel::RearLeft),
    at("light_rr", Part::Light, Wheel::RearRight),
    gauge("light_spots", Part::Light),
    gauge("light_brake", Part::Light),
    gauge("lights", Part::Lights),
    gauge("steering", Part::Steering),
    at("suspension_fl", Part::Suspension, Wheel::FrontLeft),
    at("suspension_fr", Part::Suspension, Wheel::FrontRight),
    at("suspension_rl", Part::Suspension, Wheel::RearLeft),
    at("suspension_rr", Part::Suspension, Wheel::RearRight),
    gauge("suspension", Part::Suspension),
    gauge("brake_wear_front", Part::Brakes),
    gauge("brake_wear_rear", Part::Brakes),
    gauge("brakes", Part::Brakes),
    at("tyre_fl", Part::Tyre, Wheel::FrontLeft),
    at("tyre_fr", Part::Tyre, Wheel::FrontRight),
    at("tyre_rl", Part::Tyre, Wheel::RearLeft),
    at("tyre_rr", Part::Tyre, Wheel::RearRight),
    gauge("tyres", Part::Tyre),
];

/// The place of the four tyres' wear among the gauges.
pub const TYRE_GAUGES: std::ops::Range<usize> = 46..50;

/// The weather of the stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Weather {
    Clear = 0,
    Rain = 1,
    Snow = 2,
}

impl Weather {
    /// The weather the effects run: rain when there are drops, else snow when there are flakes.
    pub fn of_effects(rain_drops: u32, snow_flakes: u32) -> Weather {
        if rain_drops != 0 {
            Weather::Rain
        } else if snow_flakes != 0 {
            Weather::Snow
        } else {
            Weather::Clear
        }
    }
}

/// A gauge's value as a whole number: the block's float rounded, none below 0.
pub fn gauge_value(bits: u32) -> u32 {
    let value = f32::from_bits(bits);
    if value.is_nan() || value <= 0.0 {
        0
    } else {
        // A float past the range saturates.
        value.round() as u32
    }
}

/// The figures of a car's block the snapshot is made from, as the block holds them.
#[derive(Clone, Debug, PartialEq)]
pub struct RawCar {
    /// The race's number of the car.
    pub slot: u8,
    /// Who drives it, and the colour the HUD marks it in (`hud::drivers`).
    pub seat: Seat,
    /// The car's place in the race.
    pub place: u32,
    pub checkpoint: u32,
    /// The speed digits' value.
    pub speed_digits: u32,
    /// The dial's value.
    pub dial: u32,
    pub gear: i32,
    pub steering: i32,
    pub throttle: u32,
    pub brake: u32,
    /// The stage time in hundredths of a second (negative before the start).
    pub stage_time: i32,
    pub splits_passed: u32,
    pub split_times: [u32; BLOCK_SPLITS],
    /// The 51 gauges' bits.
    pub gauges: [u32; DAMAGE_GAUGES],
    /// The engine as the car's kind has it.
    pub engine: RawEngine,
    /// The rival ahead at the last timed place and the gap to it in thousandths of a second, as
    /// the progress bar's right cap shows them; and the rival behind (the left cap).
    pub ahead: Option<(u32, i32)>,
    pub behind: Option<(u32, i32)>,
    /// The pace notes called for the car, as the panel's marks hold them (each the sign's
    /// number plus one; 0 is no note).
    pub marks: [u32; MAX_PACE_NOTES],
    /// The start lights lit, while the countdown shows them.
    pub start_lights: Option<u32>,
    /// The message shown to the car's driver.
    pub message: Option<String>,
    /// The notice of a paused race the car shows.
    pub pause: Option<String>,
    /// The question to retire the car shows.
    pub quit_question: Option<String>,
    /// The roadside tyre change the car is under.
    pub tyre_change: Option<TyreChange>,
}

/// The figures of a car's engine, as its block and its kind's record hold them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawEngine {
    /// The engine speed the HUD shows (not below idle), in revolutions a minute.
    pub shown: f32,
    /// The idle speed.
    pub idle: f32,
    /// The top speed, at which the power is cut.
    pub top: f32,
    /// The share of the top speed at which the automatic gearbox changes up.
    pub shift_up_share: f32,
    /// The count of forward gears, as the kind's record has it.
    pub gears: u32,
    /// The car's kind: its number among the cars in force.
    pub kind: u32,
}

/// The fewest and the most forward gears a car has.
const GEARS: std::ops::RangeInclusive<u32> = 3..=7;
/// The lowest top speed an engine has.
const LEAST_TOP_RPM: f32 = 1000.0;
/// The signs a pace note is one of.
const NOTE_SIGNS: u32 = 16;
/// The lights the countdown has.
const MOST_START_LIGHTS: u32 = 5;
/// The highest number the progress bar's caps label a rival with.
const MOST_RIVAL_NUMBER: u32 = 22;

impl RawEngine {
    /// The engine as a program is told of it, in gear `gear`: every figure a finite number, the
    /// red line between the idle and the top.
    fn told(&self, gear: i8) -> Engine {
        let finite = |v: f32, least: f32| if v.is_finite() { v.max(least) } else { least };
        let max_rpm = finite(self.top, LEAST_TOP_RPM);
        let idle_rpm = finite(self.idle, 0.0).min(max_rpm);
        let share = if self.shift_up_share.is_finite() {
            self.shift_up_share.clamp(0.0, 1.0)
        } else {
            1.0
        };
        Engine {
            rpm: finite(self.shown, idle_rpm),
            gear,
            idle_rpm,
            red_line_rpm: (max_rpm * share).clamp(idle_rpm, max_rpm),
            max_rpm,
            gears: self.gears.clamp(*GEARS.start(), *GEARS.end()) as u8,
            car: u8::try_from(self.kind).unwrap_or(u8::MAX),
        }
    }
}

/// Why a block's figures are not a snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable(pub String);

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A car as the race has it now.
#[derive(Clone, Debug, PartialEq)]
pub struct CarSnapshot {
    pub slot: u8,
    /// Who drives it, and the colour the HUD marks it in.
    pub seat: Seat,
    /// 1 for the first, 0 when the race has none to give.
    pub position: u8,
    /// A stage has no laps: 0.
    pub lap: u16,
    pub checkpoint: u16,
    /// The speed digits the HUD shows.
    pub speed: u32,
    /// The dial's value the HUD shows.
    pub rpm: u32,
    /// -1 reverse, 0 neutral, 1 to 7.
    pub gear: i8,
    /// -1 (full left) to 1.
    pub steering: f32,
    /// 0 to 1.
    pub throttle: f32,
    /// 0 to 1.
    pub brake: f32,
    /// The stage time, 0 before the start.
    pub stage_ms: u32,
    /// Penalties are in the stage time; the game keeps none apart.
    pub penalty_ms: u32,
    pub splits: Vec<u32>,
    /// The 51 gauges, whole numbers (`GAUGES` names them).
    pub damage: [u32; DAMAGE_GAUGES],
    pub engine: Engine,
    /// The rivals at the last timed place, with the gaps in milliseconds.
    pub ahead: Option<Rival>,
    pub behind: Option<Rival>,
    /// The pace notes called, the nearest first: each a sign's number (0 to 15).
    pub notes: Vec<u8>,
    pub start_lights: Option<u8>,
    pub message: Option<String>,
    pub pause: Option<String>,
    pub quit_question: Option<String>,
    pub tyre_change: Option<TyreChange>,
}

impl CarSnapshot {
    /// The snapshot of a car's figures. Refused: a count, a gear or a place the game's own never
    /// holds.
    pub fn from_raw(raw: &RawCar) -> Result<CarSnapshot, Unreadable> {
        let bad = |what: String| Err(Unreadable(what));
        let passed = raw.splits_passed as usize;
        // A course a program built times more places than a block keeps times for: the car's times
        // are the first `BLOCK_SPLITS` of them, and the course's own record (`HudInput::Course`) has the rest.
        if passed > MAX_COURSE_PLACES {
            return bad(format!(
                "car {} has passed {passed} splits; a course has at most {MAX_COURSE_PLACES} places",
                raw.slot
            ));
        }
        let Ok(gear @ -1..=7) = i8::try_from(raw.gear) else {
            return bad(format!("car {} is in gear {}", raw.slot, raw.gear));
        };
        // The block holds a place only in a race of several cars; elsewhere it is no place.
        let position = u8::try_from(raw.place)
            .ok()
            .filter(|p| (1..=MAX_HUD_CARS as u8).contains(p))
            .unwrap_or(0);
        let ms = |ticks: u32| ticks.saturating_mul(MS_PER_TICK);
        Ok(CarSnapshot {
            slot: raw.slot,
            seat: raw.seat,
            position,
            lap: 0,
            checkpoint: u16::try_from(raw.checkpoint).unwrap_or(u16::MAX),
            speed: raw.speed_digits,
            rpm: raw.dial,
            gear,
            steering: (raw.steering as f32 / STEERING_FULL).clamp(-1.0, 1.0),
            throttle: (raw.throttle as f32 / PEDAL_FULL).min(1.0),
            brake: (raw.brake as f32 / PEDAL_FULL).min(1.0),
            stage_ms: ms(u32::try_from(raw.stage_time).unwrap_or(0)),
            penalty_ms: 0,
            splits: raw.split_times[..passed.min(BLOCK_SPLITS).min(MAX_SPLITS)]
                .iter()
                .map(|&t| ms(t))
                .collect(),
            damage: raw.gauges.map(gauge_value),
            engine: raw.engine.told(gear),
            ahead: raw.ahead.map(rival),
            behind: raw.behind.map(rival),
            notes: raw
                .marks
                .iter()
                .take_while(|&&mark| mark != 0)
                .map(|&mark| ((mark - 1) % NOTE_SIGNS) as u8)
                .collect(),
            start_lights: raw.start_lights.map(|lit| lit.min(MOST_START_LIGHTS) as u8),
            message: raw.message.as_deref().map(held),
            pause: raw.pause.as_deref().map(held),
            quit_question: raw.quit_question.as_deref().map(held),
            tyre_change: raw.tyre_change.map(|change| TyreChange {
                progress: if change.progress.is_finite() {
                    change.progress.clamp(0.0, 1.0)
                } else {
                    0.0
                },
                ..change
            }),
        })
    }

    /// What a program that asked for `inputs` is told of the car.
    pub fn state(&self, inputs: HudInputs) -> CarState {
        let speed = inputs.has(HudInput::Speed);
        let times = inputs.has(HudInput::Times);
        let position = inputs.has(HudInput::Position);
        CarState {
            slot: self.slot,
            driver: self.seat.driver,
            marker_color: self.seat.marker,
            position: if position { self.position } else { 0 },
            lap: if position { self.lap } else { 0 },
            checkpoint: if position || inputs.has(HudInput::Course) {
                self.checkpoint
            } else {
                0
            },
            speed: if speed { self.speed as f32 } else { 0.0 },
            rpm: if speed { self.rpm as f32 } else { 0.0 },
            gear: if speed { self.gear } else { 0 },
            steering: if speed { self.steering } else { 0.0 },
            throttle: if speed { self.throttle } else { 0.0 },
            brake: if speed { self.brake } else { 0.0 },
            stage_ms: if times { self.stage_ms } else { 0 },
            penalty_ms: if times { self.penalty_ms } else { 0 },
            splits: if times {
                self.splits.clone()
            } else {
                Vec::new()
            },
            ahead: if times { self.ahead } else { None },
            behind: if times { self.behind } else { None },
            damage: if inputs.has(HudInput::Damage) {
                self.damage.to_vec()
            } else {
                Vec::new()
            },
            engine: inputs.has(HudInput::Engine).then_some(self.engine),
            notes: if inputs.has(HudInput::PaceNotes) {
                self.notes.clone()
            } else {
                Vec::new()
            },
            start_lights: if inputs.has(HudInput::StartLights) {
                self.start_lights
            } else {
                None
            },
            message: if inputs.has(HudInput::Messages) {
                self.message.clone()
            } else {
                None
            },
            pause: if inputs.has(HudInput::Pause) {
                self.pause.clone()
            } else {
                None
            },
            quit_question: if inputs.has(HudInput::QuitQuestion) {
                self.quit_question.clone()
            } else {
                None
            },
            tyre_change: if inputs.has(HudInput::TyreChange) {
                self.tyre_change
            } else {
                None
            },
        }
    }

    /// The wear of the four tyres, 0 to 100.
    pub fn tyre_wear(&self) -> [u8; WHEELS] {
        std::array::from_fn(|k| self.damage[TYRE_GAUGES.start + k].min(100) as u8)
    }
}

/// A text as a program is told of it: held to the length a record has room for.
fn held(text: &str) -> String {
    text.chars().take(MAX_HUD_MESSAGE_CHARS).collect()
}

/// A rival as a program is told of it: the cap's label number and the gap in milliseconds.
fn rival((number, gap_ms): (u32, i32)) -> Rival {
    Rival {
        number: number.min(MOST_RIVAL_NUMBER) as u8,
        gap_ms,
    }
}

/// What the view shows of the race.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewSnapshot {
    /// The player's number (0 to 3).
    pub player: u8,
    /// The car the view shows.
    pub car: u8,
    pub camera: u8,
    pub weather: Weather,
    /// Whether the viewed car's speed figures are kilometres an hour (else miles).
    pub metric: bool,
}

/// A race as one player's view has it: the view and each car there is, the viewed car among them.
#[derive(Clone, Debug, PartialEq)]
pub struct RaceSnapshot {
    pub version: u16,
    pub view: ViewSnapshot,
    /// At most `MAX_HUD_CARS`, by slot.
    pub cars: Vec<CarSnapshot>,
}

impl RaceSnapshot {
    /// The snapshot of `cars`. Refused: more cars than a HUD call is told of, the viewed car
    /// among none.
    pub fn new(view: ViewSnapshot, cars: Vec<CarSnapshot>) -> Result<RaceSnapshot, Unreadable> {
        if cars.len() > MAX_HUD_CARS {
            return Err(Unreadable(format!(
                "{} cars, more than the {MAX_HUD_CARS} a HUD call is told of",
                cars.len()
            )));
        }
        if !cars.iter().any(|c| c.slot == view.car) {
            return Err(Unreadable(format!(
                "the view shows car {}, which is not in the race",
                view.car
            )));
        }
        Ok(RaceSnapshot {
            version: VERSION,
            view,
            cars,
        })
    }

    /// The car the view shows.
    pub fn viewed(&self) -> &CarSnapshot {
        self.cars
            .iter()
            .find(|c| c.slot == self.view.car)
            .expect("checked when made")
    }

    /// Whether the moment of the game's piece `piece` is on in this view: the view's car shows
    /// the pause notice, asks whether to retire, or is under a tyre change. A piece of the game's
    /// with no moment of its own is always on.
    pub fn is_up(&self, piece: Replaceable) -> bool {
        let car = self.viewed();
        match piece {
            Replaceable::Pause => car.pause.is_some(),
            Replaceable::QuitQuestion => car.quit_question.is_some(),
            Replaceable::TyreChange => car.tyre_change.is_some(),
            _ => true,
        }
    }

    /// The cars a program that asked for `inputs` is told of.
    pub fn states(&self, inputs: HudInputs) -> Vec<CarState> {
        self.cars.iter().map(|c| c.state(inputs)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> RawCar {
        RawCar {
            slot: 2,
            seat: Seat {
                driver: rc2k_program::hud::Driver::Player(0),
                marker: Some([255, 255, 255, 255]),
            },
            place: 3,
            checkpoint: 40,
            speed_digits: 98,
            dial: 6100,
            gear: 4,
            steering: 0x1000_0000,
            throttle: 0x100,
            brake: 0x40,
            stage_time: 6150,
            splits_passed: 2,
            split_times: std::array::from_fn(|k| 1000 * (k as u32 + 1)),
            gauges: std::array::from_fn(|k| (k as f32 * 2.0 + 0.4).to_bits()),
            engine: RawEngine {
                shown: 6100.0,
                idle: 900.0,
                top: 8500.0,
                shift_up_share: 0.9,
                gears: 6,
                kind: 4,
            },
            ahead: Some((3, -1250)),
            behind: None,
            marks: [4, 13, 0, 0],
            start_lights: Some(2),
            message: Some("GO!".to_owned()),
            pause: None,
            quit_question: None,
            tyre_change: None,
        }
    }

    #[test]
    fn the_gauges_are_the_blocks_fifty_one() {
        assert_eq!(GAUGES.len(), 51);
        let mut names: Vec<&str> = GAUGES.iter().map(|g| g.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 51);
        for k in TYRE_GAUGES {
            assert_eq!(GAUGES[k].part, Part::Tyre);
            assert!(GAUGES[k].wheel.is_some());
        }
        assert_eq!(GAUGES[50].name, "tyres");
        assert_eq!(GAUGES[22].name, "gearbox");
    }

    /// The places a program is told to read (`rc2k_program::hud::gauge`) are the named gauges.
    #[test]
    fn the_places_programs_read_are_the_named_gauges() {
        use rc2k_program::hud::gauge as g;
        let named = |at: usize, name: &str| assert_eq!(GAUGES[at].name, name, "place {at}");
        named(g::ENGINE_HEAT, "engine_heat");
        named(g::ENGINE, "engine");
        named(g::EXHAUST, "exhaust");
        named(g::TURBO, "turbo");
        named(g::COOLING, "cooling");
        named(g::CLUTCH, "clutch");
        named(g::DIFFERENTIAL, "differential");
        named(g::GEARBOX, "gearbox");
        named(g::BODY, "body");
        named(g::ELECTRICS, "electrics");
        named(g::LIGHTS, "lights");
        named(g::STEERING, "steering");
        named(g::BRAKES, "brakes");
        for (k, wheel) in [
            Wheel::FrontLeft,
            Wheel::FrontRight,
            Wheel::RearLeft,
            Wheel::RearRight,
        ]
        .into_iter()
        .enumerate()
        {
            for (first, part) in [
                (g::WHEEL_HIT, Part::WheelHit),
                (g::LIGHT, Part::Light),
                (g::SUSPENSION, Part::Suspension),
                (g::TYRE, Part::Tyre),
            ] {
                assert_eq!(GAUGES[first + k].part, part);
                assert_eq!(GAUGES[first + k].wheel, Some(wheel));
            }
        }
    }

    #[test]
    fn a_blocks_figures_become_the_huds_numbers() {
        let car = CarSnapshot::from_raw(&raw()).unwrap();
        assert_eq!((car.slot, car.position, car.gear), (2, 3, 4));
        assert_eq!((car.speed, car.rpm, car.checkpoint), (98, 6100, 40));
        assert_eq!(car.steering, 0.5);
        assert_eq!((car.throttle, car.brake), (1.0, 0.25));
        assert_eq!(car.stage_ms, 61_500);
        assert_eq!(car.splits, vec![10_000, 20_000]);
        assert_eq!(car.damage[0], 0);
        assert_eq!(car.damage[7], 14);
        assert_eq!(car.damage[50], 100);
        assert_eq!(car.tyre_wear(), [92, 94, 96, 98]);
    }

    #[test]
    fn an_engine_is_told_in_figures_that_make_a_dial() {
        let car = CarSnapshot::from_raw(&raw()).unwrap();
        let e = car.engine;
        assert_eq!((e.rpm, e.gear, e.gears, e.car), (6100.0, 4, 6, 4));
        assert_eq!((e.idle_rpm, e.max_rpm), (900.0, 8500.0));
        assert!((e.red_line_rpm - 7650.0).abs() < 0.01);
        // Figures a record never holds still make a dial: a top, a red line under it, gears.
        let odd = RawEngine {
            shown: f32::NAN,
            idle: -5.0,
            top: 0.0,
            shift_up_share: f32::INFINITY,
            gears: 99,
            kind: 300,
        }
        .told(0);
        assert_eq!((odd.max_rpm, odd.idle_rpm, odd.rpm), (1000.0, 0.0, 0.0));
        assert_eq!((odd.red_line_rpm, odd.gears, odd.car), (1000.0, 7, 255));
        let low = RawEngine {
            shift_up_share: 0.01,
            ..raw().engine
        }
        .told(1);
        assert_eq!(low.red_line_rpm, low.idle_rpm);
    }

    #[test]
    fn notes_lights_and_messages_are_held_to_what_a_program_reads() {
        let car = CarSnapshot::from_raw(&RawCar {
            marks: [16, 17, 1, 9],
            start_lights: Some(40),
            message: Some("x".repeat(500)),
            ahead: Some((900, 5)),
            ..raw()
        })
        .unwrap();
        assert_eq!(car.notes, [15, 0, 0, 8]);
        assert_eq!(car.start_lights, Some(5));
        assert_eq!(car.message.unwrap().chars().count(), MAX_HUD_MESSAGE_CHARS);
        assert_eq!(car.ahead.unwrap().number, 22);
    }

    #[test]
    fn a_gauge_is_a_whole_non_negative_number() {
        for (value, whole) in [
            (0.4f32, 0),
            (0.5, 1),
            (99.6, 100),
            (-3.0, 0),
            (f32::NAN, 0),
            (f32::INFINITY, u32::MAX),
        ] {
            assert_eq!(gauge_value(value.to_bits()), whole, "{value}");
        }
    }

    #[test]
    fn before_the_start_the_time_is_nothing() {
        let car = CarSnapshot::from_raw(&RawCar {
            stage_time: -300,
            splits_passed: 0,
            ..raw()
        })
        .unwrap();
        assert_eq!((car.stage_ms, car.splits.len()), (0, 0));
    }

    #[test]
    fn a_place_outside_the_race_is_none_and_odd_figures_are_refused() {
        let none = CarSnapshot::from_raw(&RawCar {
            place: u32::MAX,
            ..raw()
        })
        .unwrap();
        assert_eq!(none.position, 0);
        for bad in [
            RawCar {
                splits_passed: 257,
                ..raw()
            },
            RawCar { gear: 8, ..raw() },
            RawCar { gear: -2, ..raw() },
        ] {
            assert!(CarSnapshot::from_raw(&bad).is_err());
        }
    }

    #[test]
    fn a_program_is_told_only_what_it_asked_for() {
        let car = CarSnapshot::from_raw(&raw()).unwrap();
        let all = car.state(HudInputs::ALL);
        assert_eq!(all.engine, Some(car.engine));
        assert_eq!(all.notes, [3, 12]);
        assert_eq!(
            (all.start_lights, all.message.as_deref()),
            (Some(2), Some("GO!"))
        );
        assert_eq!(all.ahead.map(|r| (r.number, r.gap_ms)), Some((3, -1250)));
        assert_eq!(all.damage.len(), 51);
        assert_eq!(all.splits, car.splits);
        assert_eq!((all.speed, all.rpm, all.gear), (98.0, 6100.0, 4));
        assert_eq!((all.position, all.checkpoint), (3, 40));
        let none = car.state(HudInputs::NONE);
        // Who drives and the marker's colour are always told.
        assert_eq!(
            none,
            CarState {
                driver: car.seat.driver,
                marker_color: car.seat.marker,
                ..CarState::new(2)
            }
        );
        assert_eq!(none.driver, rc2k_program::hud::Driver::Player(0));
        assert_eq!(none.slot, 2);
        assert!(none.damage.is_empty() && none.splits.is_empty());
        assert_eq!(
            (none.speed, none.gear, none.position, none.stage_ms),
            (0.0, 0, 0, 0)
        );
        let damage = car.state(HudInputs::of(&[HudInput::Damage]));
        assert_eq!(damage.damage.len(), 51);
        assert_eq!(damage.speed, 0.0);
        let times = car.state(HudInputs::of(&[HudInput::Times]));
        assert!(times.ahead.is_some() && times.engine.is_none());
        let engine = car.state(HudInputs::of(&[HudInput::Engine]));
        assert_eq!(engine.engine.map(|e| e.max_rpm), Some(8500.0));
        assert_eq!((engine.rpm, engine.gear), (0.0, 0));
        assert_eq!((times.stage_ms, times.splits.len()), (61_500, 2));
    }

    #[test]
    fn the_notices_and_the_tyre_change_are_told_to_the_piece_that_asked() {
        use rc2k_program::hud::TyreStage;
        let car = CarSnapshot::from_raw(&RawCar {
            message: None,
            pause: Some("PAUSED".to_owned()),
            quit_question: Some("y".repeat(500)),
            tyre_change: Some(TyreChange {
                wheel: Some(1),
                progress: f32::NAN,
                stage: TyreStage::Turning,
                time_ms: 0,
            }),
            ..raw()
        })
        .unwrap();
        let only = |input| car.state(HudInputs::of(&[input]));
        let pause = only(HudInput::Pause);
        assert_eq!(pause.pause.as_deref(), Some("PAUSED"));
        assert!(pause.quit_question.is_none() && pause.tyre_change.is_none());
        let quit = only(HudInput::QuitQuestion);
        assert_eq!(
            quit.quit_question.map(|q| q.chars().count()),
            Some(MAX_HUD_MESSAGE_CHARS)
        );
        assert!(quit.pause.is_none());
        // A turn that is no number is a wheel upright.
        let tyre = only(HudInput::TyreChange);
        assert_eq!(tyre.tyre_change.map(|t| t.progress), Some(0.0));
        assert!(tyre.pause.is_none());
        assert_eq!(car.state(HudInputs::NONE).tyre_change, None);
        assert!(only(HudInput::Messages).message.is_none());
    }

    #[test]
    fn a_pieces_moment_is_on_while_the_view_shows_it() {
        use rc2k_program::hud::TyreStage;
        let view = ViewSnapshot {
            player: 0,
            car: 2,
            camera: 1,
            weather: Weather::Clear,
            metric: false,
        };
        let race = |raw: RawCar| {
            RaceSnapshot::new(view, vec![CarSnapshot::from_raw(&raw).unwrap()]).unwrap()
        };
        let plain = race(raw());
        let paused = race(RawCar {
            pause: Some("PAUSED".to_owned()),
            ..raw()
        });
        let changing = race(RawCar {
            tyre_change: Some(TyreChange {
                wheel: None,
                progress: 1.0,
                stage: TyreStage::Done,
                time_ms: 1200,
            }),
            ..raw()
        });
        assert!(!plain.is_up(Replaceable::Pause) && paused.is_up(Replaceable::Pause));
        assert!(!plain.is_up(Replaceable::QuitQuestion));
        assert!(!paused.is_up(Replaceable::TyreChange) && changing.is_up(Replaceable::TyreChange));
        // The pieces of the dash are always on.
        assert!(plain.is_up(Replaceable::Gear) && plain.is_up(Replaceable::OverviewMap));
    }

    #[test]
    fn a_race_snapshot_holds_the_viewed_car() {
        let view = ViewSnapshot {
            player: 0,
            car: 2,
            camera: 1,
            weather: Weather::of_effects(0, 12),
            metric: false,
        };
        assert_eq!(view.weather, Weather::Snow);
        assert_eq!(Weather::of_effects(5, 12), Weather::Rain);
        assert_eq!(Weather::of_effects(0, 0), Weather::Clear);
        let car = CarSnapshot::from_raw(&raw()).unwrap();
        let race = RaceSnapshot::new(view, vec![car.clone()]).unwrap();
        assert_eq!(race.viewed(), &car);
        assert_eq!(race.states(HudInputs::NONE).len(), 1);
        assert!(RaceSnapshot::new(ViewSnapshot { car: 5, ..view }, vec![car.clone()]).is_err());
        assert!(RaceSnapshot::new(view, vec![car; 9]).is_err());
    }
}
