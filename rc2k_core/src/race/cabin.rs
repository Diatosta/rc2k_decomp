//! The insides of the game's cars: which groups of a car's faces are its driver and its steering
//! wheel, and where the wheel is.
//!
//! The game turns the wheel and the driver's arms a little as the car steers. Each is a group of
//! faces of its own, so the driver can be left out and the wheel turned as a real one (`WheelTurn`):
//! as far as the player's own wheel is (`input::profile::Profile::wheel_angle`), or, for a car
//! driven by anything else, as far as the car steers (`steered_angle`), eased (`EasedAngle`).
//!
//! A car with a model of its own may have the same parts (`car_cabin`). With its driver seen, its wheel
//! turns as little as the game's cars' (`held_angle`) and the arms follow it (`ArmBend`).

use crate::math::portable;

/// The units of a car's points in a metre.
pub const UNITS_IN_METRE: f32 = 65536.0;

/// How far the wheel of a car that no real wheel steers turns, lock to lock, in degrees: as far as a
/// driver turns it without moving the hands on the rim. A gamepad or a key goes from lock to lock in a
/// moment, so a real car's two or three turns would only be a blur.
pub const NATURAL_LOCK_DEGREES: f32 = 270.0;

/// A car's steering at full lock, in the game's angles.
const FULL_STEERING: f32 = 536_870_912.0;

/// The angle (radians, to the right positive) of the wheel of a car that steers by `steering`.
pub fn steered_angle(steering: i32) -> f32 {
    (steering as f32 / FULL_STEERING).clamp(-1.0, 1.0) * NATURAL_LOCK_DEGREES.to_radians() / 2.0
}

/// How far the game turns the wheel of a car whose driver is seen, from the middle to full lock, in
/// radians: the hands stay where they hold it.
pub const HELD_LOCK: f32 = 0.8;

/// The angle (radians, to the right positive) of the wheel in a driver's hands, of a car that steers by
/// `steering`.
pub fn held_angle(steering: i32) -> f32 {
    (steering as f32 / FULL_STEERING).clamp(-1.0, 1.0) * HELD_LOCK
}

/// How soon an eased angle follows (milliseconds): two of the input's readings, whose steps are then
/// not seen.
const EASING_MS: f32 = 40.0;

/// After this long (milliseconds) without a frame the angle is taken as it is: another race, a view
/// come back to.
const EASED_WITHIN_MS: u32 = 500;

/// An angle that follows the one asked for smoothly: the car's steering goes in steps, and a key
/// from one side to the other.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EasedAngle {
    /// The angle shown last and when (milliseconds).
    last: Option<(f32, u32)>,
}

impl EasedAngle {
    pub const NEW: EasedAngle = EasedAngle { last: None };

    /// The angle to show at `now`, on the way to `wanted`.
    pub fn towards(&mut self, wanted: f32, now: u32) -> f32 {
        let shown = match self.last {
            Some((from, then)) if now.wrapping_sub(then) <= EASED_WITHIN_MS => {
                let gone = now.wrapping_sub(then) as f32;
                wanted + (from - wanted) * portable::powf(std::f32::consts::E, -gone / EASING_MS)
            }
            _ => wanted,
        };
        self.last = Some((shown, now));
        shown
    }

    /// The angle last shown, if any was.
    pub fn shown(&self) -> Option<f32> {
        self.last.map(|(angle, _)| angle)
    }

    /// `angle` shown at `now` as it is.
    pub fn at(&mut self, angle: f32, now: u32) -> f32 {
        self.last = Some((angle, now));
        angle
    }
}

/// A car's inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cabin {
    /// The steering wheel's group: the rim, the spokes and the middle.
    pub wheel: u32,
    /// The driver's groups, as a mask: the body, the two arms with the hands, the head.
    pub driver: u32,
    /// The wheel's hub in the car: to the right, up, ahead (millimetres).
    hub: [i16; 3],
    /// How far the wheel looks up: the upward part of its axis towards the driver, a unit long, in
    /// thousandths.
    up: i16,
}

const fn of(wheel: u32, driver: &[u32], hub: [i16; 3], up: i16) -> Option<Cabin> {
    let mut mask = 0;
    let mut n = 0;
    while n < driver.len() {
        mask |= 1 << driver[n];
        n += 1;
    }
    Some(Cabin {
        wheel,
        driver: mask,
        hub,
        up,
    })
}

/// The game's cars 0 to 33; none for the ones without an inside. The last one's driver and
/// co-driver are one group, so both go.
const CABINS: [Option<Cabin>; 34] = [
    of(19, &[20, 24, 25, 28], [-372, 805, 227], 288),
    of(19, &[17, 24, 25, 28], [-338, 784, 451], 152),
    of(12, &[15, 26, 27, 28], [-376, 715, 319], 288),
    of(18, &[17, 25, 26, 27], [-349, 733, 362], 288),
    of(19, &[21, 27, 28, 31], [-373, 789, 316], 288),
    of(19, &[16, 24, 25, 28], [-327, 819, 402], 221),
    of(14, &[17, 25, 26, 27], [-330, 770, 357], 305),
    of(16, &[18, 27, 28, 31], [-372, 816, 289], 288),
    of(4, &[7, 24, 25, 27], [-375, 771, 225], 288),
    of(21, &[22, 25, 26, 27], [-372, 754, 230], 288),
    of(16, &[18, 24, 25, 26], [372, 841, 289], 288),
    of(14, &[17, 25, 26, 27], [-330, 770, 357], 305),
    of(19, &[22, 25, 26, 27], [350, 840, 367], 306),
    of(28, &[21, 17, 18, 8], [-302, 761, 487], 305),
    of(19, &[22, 24, 25, 26], [-345, 812, 335], 305),
    of(21, &[26, 24, 25, 27], [-351, 798, 345], 305),
    of(17, &[19, 25, 26, 28], [-353, 811, 344], 152),
    of(14, &[19, 17, 18, 28], [-350, 730, 326], 288),
    of(10, &[15, 13, 14, 27], [-364, 872, 414], 288),
    of(11, &[16, 14, 15, 26], [-345, 845, 357], 305),
    of(17, &[22, 20, 21, 23], [-351, 781, 341], 305),
    of(22, &[27, 25, 26, 28], [-328, 760, 330], 305),
    of(16, &[18, 27, 28, 31], [370, 816, 289], 288),
    of(14, &[19, 17, 18, 20], [-351, 653, 292], 305),
    of(21, &[18, 26, 27, 28], [-372, 804, 284], 288),
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    of(19, &[20, 24, 25], [-351, 858, 317], 288),
];

/// The inside of the game's car `model`; `None` for one without, and for a car a mod gives a model
/// of its own (its parts have other numbers, and no driver of the game's).
pub fn cabin_of(model: u32) -> Option<Cabin> {
    CABINS.get(model as usize).copied().flatten()
}

/// The wheel in the axes of a car's points: to the car's right, up and ahead, in the game's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hub {
    pub at: [f32; 3],
    /// The way to the driver, a unit long.
    pub towards_driver: [f32; 3],
}

impl Cabin {
    /// The wheel among the car's points, which are `ground_drop` lower than its file has them.
    pub fn hub(&self, ground_drop: u32) -> Hub {
        let [right, up, ahead] = self.hub.map(|mm| f32::from(mm) / 1000.0 * UNITS_IN_METRE);
        let rise = f32::from(self.up) / 1000.0;
        Hub {
            at: [right, up - ground_drop as f32, ahead],
            towards_driver: [0.0, rise, -(1.0 - rise * rise).sqrt()],
        }
    }
}

/// The wheel turned round its hub.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelTurn {
    hub: Hub,
    angle: f32,
    sin: f32,
    cos: f32,
}

impl WheelTurn {
    /// The wheel turned by `angle` radians, to the right positive.
    pub fn new(hub: Hub, angle: f32) -> WheelTurn {
        WheelTurn {
            hub,
            angle,
            sin: portable::sinf(angle),
            cos: portable::cosf(angle),
        }
    }

    /// The way `from` turned about the wheel's axis by the angle of `sin` and `cos`.
    fn way(&self, from: [f32; 3], sin: f32, cos: f32) -> [f32; 3] {
        let axis = self.hub.towards_driver;
        let off: f32 = (0..3).map(|k| from[k] * axis[k]).sum();
        let flat: [f32; 3] = std::array::from_fn(|k| from[k] - off * axis[k]);
        // The axes are left-handed (right, up, ahead), so the usual product turns clockwise for who
        // looks along the axis from its end: the driver.
        let aside = [
            axis[1] * flat[2] - axis[2] * flat[1],
            axis[2] * flat[0] - axis[0] * flat[2],
            axis[0] * flat[1] - axis[1] * flat[0],
        ];
        std::array::from_fn(|k| flat[k] * cos + aside[k] * sin + off * axis[k])
    }

    fn place(&self, at: [f32; 3]) -> [f32; 3] {
        let from = std::array::from_fn(|k| at[k] - self.hub.at[k]);
        let turned = self.way(from, self.sin, self.cos);
        std::array::from_fn(|k| self.hub.at[k] + turned[k])
    }

    /// A point of the wheel (whole units, as the model has it) where the turned wheel has it.
    pub fn turned(&self, point: [u32; 3]) -> [u32; 3] {
        whole(self.place(point.map(signed)))
    }
}

fn signed(unit: u32) -> f32 {
    unit as i32 as f32
}

fn whole(at: [f32; 3]) -> [u32; 3] {
    at.map(|v| v.round() as i32 as u32)
}

/// How much of an arm, from the middle of its hand back, is the hand (metres): it holds the rim and turns
/// with it as one piece.
const HAND_M: f32 = 0.09;

/// An arm as the model has it, in the units and the axes of the car's points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmReach {
    shoulder: [f32; 3],
    /// Where the hand begins.
    wrist: [f32; 3],
    /// The way from the shoulder to the wrist.
    way: [f32; 3],
}

impl ArmReach {
    /// The arm from its shoulder to the middle of its hand, which are farther apart than a hand is long.
    pub fn new(shoulder: [f32; 3], hand: [f32; 3]) -> ArmReach {
        let whole: [f32; 3] = std::array::from_fn(|k| hand[k] - shoulder[k]);
        let long = whole.iter().map(|v| v * v).sum::<f32>().sqrt();
        let way = whole.map(|v| v * (1.0 - HAND_M * UNITS_IN_METRE / long));
        ArmReach {
            shoulder,
            wrist: std::array::from_fn(|k| shoulder[k] + way[k]),
            way,
        }
    }
}

/// An arm whose hand holds the turned wheel. What lies behind the shoulder stays and the hand turns with
/// the wheel; between them a slice across the arm goes with the hand by as much as it is near it, and is
/// turned, not squashed, so the arm keeps its thickness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmBend {
    arm: ArmReach,
    wheel: WheelTurn,
    /// How far the wrist has gone.
    gone: [f32; 3],
}

impl ArmBend {
    pub fn new(arm: ArmReach, wheel: WheelTurn) -> ArmBend {
        let to = wheel.place(arm.wrist);
        ArmBend {
            arm,
            wheel,
            gone: std::array::from_fn(|k| to[k] - arm.wrist[k]),
        }
    }

    /// A point of the arm (whole units, as the model has it) where the bent arm has it.
    pub fn bent(&self, point: [u32; 3]) -> [u32; 3] {
        let ArmReach { shoulder, way, .. } = self.arm;
        let from: [f32; 3] = std::array::from_fn(|k| signed(point[k]) - shoulder[k]);
        let (along, long) = (0..3).fold((0.0, 0.0), |(along, long), k| {
            (along + from[k] * way[k], long + way[k] * way[k])
        });
        // How far along the arm the point's slice is: 0 at the shoulder, 1 from the wrist on.
        let share = (along / long).min(1.0);
        if share <= 0.0 {
            return point;
        }
        // The slices turn little near the shoulder and near the wrist, so neither has a crease.
        let angle = self.wheel.angle * share * share * (3.0 - 2.0 * share);
        let across = std::array::from_fn(|k| from[k] - share * way[k]);
        let across = self
            .wheel
            .way(across, portable::sinf(angle), portable::cosf(angle));
        whole(std::array::from_fn(|k| {
            shoulder[k] + share * (way[k] + self.gone[k]) + across[k]
        }))
    }
}

/// How the points of a part of the cabin are moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PartMove {
    Wheel(WheelTurn),
    Arm(ArmBend),
}

impl PartMove {
    pub fn moved(&self, point: [u32; 3]) -> [u32; 3] {
        match self {
            PartMove::Wheel(turn) => turn.turned(point),
            PartMove::Arm(bend) => bend.bent(point),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_driver_is_not_the_wheel() {
        let cabins: Vec<Cabin> = (0..40).filter_map(cabin_of).collect();
        assert_eq!(cabins.len(), 26);
        for cabin in cabins {
            assert_eq!(cabin.driver >> cabin.wheel & 1, 0);
            assert!((3..=4).contains(&cabin.driver.count_ones()));
            let axis = cabin.hub(0).towards_driver;
            assert!((axis.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-5);
            assert!(axis[2] < -0.9 && axis[1] > 0.1);
        }
        assert_eq!(cabin_of(27), None);
        assert_eq!(cabin_of(34), None);
    }

    #[test]
    fn a_car_steers_its_wheel_to_the_natural_lock() {
        let half = NATURAL_LOCK_DEGREES / 2.0;
        assert_eq!(steered_angle(0), 0.0);
        assert!((steered_angle(0x2000_0000).to_degrees() - half).abs() < 1e-3);
        assert!((steered_angle(-0x1000_0000).to_degrees() + half / 2.0).abs() < 1e-3);
        // A car pulled aside by its damage steers past the lock; its wheel does not.
        assert_eq!(steered_angle(i32::MIN), -steered_angle(0x2000_0000));
    }

    /// A car that can be seen from inside has its driver and its wheel here.
    #[test]
    fn every_car_with_inside_views_has_its_cabin() {
        for (model, row) in crate::race::car_data::KIND_ROWS.iter().enumerate() {
            assert!(
                row.has_views == 0 || cabin_of(model as u32).is_some(),
                "car {model}"
            );
        }
    }

    #[test]
    fn an_eased_angle_arrives_whatever_the_frames() {
        let run = |step: u32| {
            let mut eased = EasedAngle::NEW;
            assert_eq!(eased.towards(0.0, 1000), 0.0);
            let mut angle = 0.0;
            for now in (1000..=1120).step_by(step as usize).skip(1) {
                let next = eased.towards(1.0, now);
                assert!(next > angle && next < 1.0);
                angle = next;
            }
            angle
        };
        assert!((run(4) - run(20)).abs() < 1e-3);
        assert!(run(4) > 0.9);
        // The same moment again (a still frame) moves nothing; a long gap is not eased over.
        let mut eased = EasedAngle::NEW;
        eased.at(0.5, 100);
        assert_eq!(eased.towards(1.0, 100), 0.5);
        assert_eq!(eased.towards(1.0, 100 + EASED_WITHIN_MS + 1), 1.0);
    }

    #[test]
    fn a_wheel_in_a_drivers_hands_turns_as_the_games() {
        assert_eq!(held_angle(0x2000_0000), HELD_LOCK);
        assert_eq!(held_angle(-0x1000_0000), -HELD_LOCK / 2.0);
        assert_eq!(held_angle(i32::MIN), -HELD_LOCK);
    }

    /// An arm of a made-up car, bent at its elbow: its shoulder, its hand on the rim, and the wheel.
    fn arm() -> ([f32; 3], [f32; 3], Hub) {
        let hub = Hub {
            at: [0.35, 0.25, 0.2].map(|v| v * UNITS_IN_METRE),
            towards_driver: [0.0, 0.28, -0.96],
        };
        let [shoulder, hand] = [[0.15, 0.35, -0.35], [0.17, 0.25, 0.2]]
            .map(|p: [f32; 3]| p.map(|v| v * UNITS_IN_METRE));
        (shoulder, hand, hub)
    }

    fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
    }

    #[test]
    fn a_hand_stays_on_the_rim_and_the_shoulder_where_it_is() {
        let (shoulder, hand, hub) = arm();
        for step in -20..=20 {
            let turn = WheelTurn::new(hub, HELD_LOCK * step as f32 / 20.0);
            let bend = ArmBend::new(ArmReach::new(shoulder, hand), turn);
            // The hand and the fingers round the rim go with it, to the rounding of a point.
            for off in [[0.0; 3], [900.0, 1500.0, 1200.0], [-700.0, 2000.0, -300.0]] {
                let point = whole(std::array::from_fn(|k| hand[k] + off[k]));
                let (held, rim) = (bend.bent(point).map(signed), turn.turned(point).map(signed));
                assert!(distance(held, rim) < 2.0, "{held:?} {rim:?}");
            }
            // The shoulder, a point of its seam and one behind it stay.
            for off in [[0.0, 0.0, 0.0], [3000.0, 0.0, -400.0], [0.0, 0.0, -5000.0]] {
                let point = whole(std::array::from_fn(|k| shoulder[k] + off[k]));
                let stays = distance(bend.bent(point).map(signed), point.map(signed));
                assert!(stays < 40.0, "{stays}");
            }
        }
    }

    #[test]
    fn an_arm_goes_with_its_hand_the_more_the_nearer_and_keeps_its_thickness() {
        let (shoulder, hand, hub) = arm();
        let reach = ArmReach::new(shoulder, hand);
        for angle in [-HELD_LOCK, HELD_LOCK / 3.0, HELD_LOCK] {
            let bend = ArmBend::new(reach, WheelTurn::new(hub, angle));
            let mut gone = 0.0;
            let mut before = None;
            for step in 0..=100 {
                let share = step as f32 / 100.0;
                let at: [f32; 3] = std::array::from_fn(|k| shoulder[k] + share * reach.way[k]);
                let to = bend.bent(whole(at)).map(signed);
                let far = distance(to, at);
                assert!(far + 2.0 >= gone, "{far} after {gone}");
                gone = far;
                // Nothing tears: the next slice is as near as it was, but for the arm's stretch.
                if let Some(last) = before {
                    assert!(distance(to, last) < distance(reach.wrist, shoulder) / 100.0 * 1.4);
                }
                before = Some(to);
                // The skin stays as far from the arm's middle.
                let across = [2500.0, 1500.0, 0.0];
                let up: f32 = (0..3).map(|k| across[k] * reach.way[k]).sum::<f32>()
                    / reach.way.iter().map(|v| v * v).sum::<f32>();
                let skin = std::array::from_fn(|k| at[k] + across[k] - up * reach.way[k]);
                let moved = bend.bent(whole(skin)).map(signed);
                assert!((distance(moved, to) - distance(skin, at)).abs() < 40.0);
            }
            assert!(gone > 0.1 * UNITS_IN_METRE * angle.abs());
        }
    }

    #[test]
    fn the_wheel_turns_round_its_hub() {
        let hub = cabin_of(0).unwrap().hub(0);
        let quarter = WheelTurn::new(hub, std::f32::consts::FRAC_PI_2);
        let place = |right: f32, up_along: f32| -> [u32; 3] {
            // Up along the wheel's face.
            let [_, y, z] = hub.towards_driver;
            let from = [right, -z * up_along, y * up_along].map(|v| v * UNITS_IN_METRE);
            std::array::from_fn(|k| (hub.at[k] + from[k]).round() as i32 as u32)
        };
        // To the right: its top goes to its right.
        let top = quarter.turned(place(0.0, 0.19));
        let right = place(0.19, 0.0);
        for k in 0..3 {
            assert!((top[k] as i32 - right[k] as i32).abs() <= 2);
        }
        let straight = WheelTurn::new(hub, 0.0);
        let still = straight.turned(right);
        assert!((0..3).all(|k| (still[k] as i32 - right[k] as i32).abs() <= 1));
    }
}
