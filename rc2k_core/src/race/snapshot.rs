//! What a HUD piece or an event may see of a race, per car: a snapshot of figures taken from the
//! race's state (the program reads the state and gives the numbers here, `RawCar`; nothing here
//! reads a race).
//!
//! The snapshot is versioned (`VERSION`) and read-only. The numbers are the ones the game's own
//! HUD shows: the place (two or more players), the speed digits and the dial's value, the gear, the stage time and the
//! splits. A part of it is handed to a program only when the program asked for it
//! (`rc2k_program::hud::INPUT_*`, `CarSnapshot::state`).

use rc2k_program::hud::{
    CarState, INPUT_COURSE, INPUT_DAMAGE, INPUT_POSITION, INPUT_SPEED, INPUT_TIMES,
};
use rc2k_program::limits::{DAMAGE_GAUGES, MAX_COURSE_PLACES, MAX_HUD_CARS, MAX_SPLITS, WHEELS};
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
}

impl CarSnapshot {
    /// The snapshot of a car's figures. Refused: a count, a gear or a place the game's own never
    /// holds.
    pub fn from_raw(raw: &RawCar) -> Result<CarSnapshot, Unreadable> {
        let bad = |what: String| Err(Unreadable(what));
        let passed = raw.splits_passed as usize;
        // A course a program built times more places than a block keeps times for: the car's times
        // are the first `BLOCK_SPLITS` of them, and the course's own record (`INPUT_COURSE`) has the rest.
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
        })
    }

    /// What a program that asked for `inputs` (`rc2k_program::hud::INPUT_*`) is told of the car.
    pub fn state(&self, inputs: u32) -> CarState {
        let speed = inputs & INPUT_SPEED != 0;
        let times = inputs & INPUT_TIMES != 0;
        let position = inputs & INPUT_POSITION != 0;
        CarState {
            slot: self.slot,
            position: if position { self.position } else { 0 },
            lap: if position { self.lap } else { 0 },
            checkpoint: if position || inputs & INPUT_COURSE != 0 {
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
            damage: if inputs & INPUT_DAMAGE != 0 {
                self.damage.to_vec()
            } else {
                Vec::new()
            },
        }
    }

    /// The wear of the four tyres, 0 to 100.
    pub fn tyre_wear(&self) -> [u8; WHEELS] {
        std::array::from_fn(|k| self.damage[TYRE_GAUGES.start + k].min(100) as u8)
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

    /// The cars a program that asked for `inputs` is told of.
    pub fn states(&self, inputs: u32) -> Vec<CarState> {
        self.cars.iter().map(|c| c.state(inputs)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::hud::INPUT_ALL;

    fn raw() -> RawCar {
        RawCar {
            slot: 2,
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
        let all = car.state(INPUT_ALL);
        assert_eq!(all.damage.len(), 51);
        assert_eq!(all.splits, car.splits);
        assert_eq!((all.speed, all.rpm, all.gear), (98.0, 6100.0, 4));
        assert_eq!((all.position, all.checkpoint), (3, 40));
        let none = car.state(0);
        assert_eq!(none.slot, 2);
        assert!(none.damage.is_empty() && none.splits.is_empty());
        assert_eq!(
            (none.speed, none.gear, none.position, none.stage_ms),
            (0.0, 0, 0, 0)
        );
        let damage = car.state(INPUT_DAMAGE);
        assert_eq!(damage.damage.len(), 51);
        assert_eq!(damage.speed, 0.0);
        let times = car.state(INPUT_TIMES);
        assert_eq!((times.stage_ms, times.splits.len()), (61_500, 2));
    }

    #[test]
    fn a_race_snapshot_holds_the_viewed_car() {
        let view = ViewSnapshot {
            player: 0,
            car: 2,
            camera: 1,
            weather: Weather::of_effects(0, 12),
        };
        assert_eq!(view.weather, Weather::Snow);
        assert_eq!(Weather::of_effects(5, 12), Weather::Rain);
        assert_eq!(Weather::of_effects(0, 0), Weather::Clear);
        let car = CarSnapshot::from_raw(&raw()).unwrap();
        let race = RaceSnapshot::new(view, vec![car.clone()]).unwrap();
        assert_eq!(race.viewed(), &car);
        assert_eq!(race.states(0).len(), 1);
        assert!(RaceSnapshot::new(ViewSnapshot { car: 5, ..view }, vec![car.clone()]).is_err());
        assert!(RaceSnapshot::new(view, vec![car; 9]).is_err());
    }
}
