//! The insides of the game's cars: which groups of a car's faces are its driver and its steering
//! wheel, and where the wheel is.
//!
//! The game turns the wheel and the driver's arms a little as the car steers. Each is a group of
//! faces of its own, so the driver can be left out and the wheel turned as a real one (`WheelTurn`):
//! as far as the player's own wheel is (`input::profile::Profile::wheel_angle`), or, for a car
//! driven by anything else, as far as the car steers (`steered_angle`), eased (`EasedAngle`).

use crate::math::portable;
use std::sync::Arc;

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
#[derive(Clone, Debug, PartialEq)]
pub struct WheelTurn {
    hub: Hub,
    sin: f32,
    cos: f32,
    /// The places of the wheel's points in the points' memory, in order.
    points: Arc<[u32]>,
}

impl WheelTurn {
    /// The wheel of `points` turned by `angle` radians, to the right positive.
    pub fn new(hub: Hub, angle: f32, points: Arc<[u32]>) -> WheelTurn {
        WheelTurn {
            points,
            hub,
            sin: portable::sinf(angle),
            cos: portable::cosf(angle),
        }
    }

    /// The places of the wheel's points in the points' memory, in order.
    pub fn places(&self) -> &[u32] {
        &self.points
    }

    /// A point of the wheel (whole units, as the model has it) where the turned wheel has it.
    pub fn turned(&self, point: [u32; 3]) -> [u32; 3] {
        let from: [f32; 3] = std::array::from_fn(|k| point[k] as i32 as f32 - self.hub.at[k]);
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
        std::array::from_fn(|k| {
            let turned = flat[k] * self.cos + aside[k] * self.sin + off * axis[k];
            (self.hub.at[k] + turned).round() as i32 as u32
        })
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
    fn the_wheel_turns_round_its_hub() {
        let hub = cabin_of(0).unwrap().hub(0);
        let quarter = WheelTurn::new(hub, std::f32::consts::FRAC_PI_2, [12, 24].into());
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
        assert_eq!(quarter.places(), [12, 24]);
        let straight = WheelTurn::new(hub, 0.0, [24].into());
        let still = straight.turned(right);
        assert!((0..3).all(|k| (still[k] as i32 - right[k] as i32).abs() <= 1));
    }
}
