//! The steering wheel and the driver's arms of a car with a model of its own (`[model.cabin]`): where
//! the wheel turns and where each arm is held, for the faces of the groups `steering_wheel`, `driver`,
//! `driver_arm_left` and `driver_arm_right` (`car_model::Role`).
//!
//! ```toml
//! [model.cabin]                  # metres: x sideways, y above the ground, z forward
//! steering_wheel = { hub = [0.35, 0.95, 0.18], axis = [0.0, 0.29, -0.96] }   # the axis towards the driver
//! driver_arm_left = { shoulder = [0.17, 1.0, -0.35], hand = [0.17, 0.97, 0.18] }
//! driver_arm_right = { shoulder = [0.53, 1.0, -0.35], hand = [0.53, 0.97, 0.18] }
//! ```
//!
//! Each is optional, but an arm needs a wheel to hold. Only a car with the section, be it an empty one,
//! has these parts: without it faces of their groups are drawn as any others.

use super::cabin::{ArmReach, Hub, UNITS_IN_METRE};
use super::car_model::{Role, finite_in, millimetres};
use serde::Deserialize;

/// How far from the car's middle a place may be, in metres.
const FARTHEST_M: f64 = 5.0;
/// The parts of one in which an axis is kept.
const AXIS_PARTS: f64 = 10_000.0;
/// The least a wheel looks back, towards the driver: a lorry's lies nearly flat.
const LEAST_BACK: f64 = 0.1;
/// How long an arm may be, from the shoulder to the hand, in metres.
const ARM_M: std::ops::RangeInclusive<f64> = 0.15..=1.5;
/// How far from the wheel's faces its hub may lie, in metres.
const HUB_SLACK_M: f64 = 0.1;
/// How far a hand may be from the wheel's rim, in metres: a gloved fist round it.
const GRIP_SLACK_M: f64 = 0.1;
/// How far from an arm's faces its shoulder and its hand may lie, in metres.
const ARM_SLACK_M: f64 = 0.2;

/// The two arms, in the order of `Cabin::arms`.
pub const ARMS: [Role; 2] = [Role::DriverArmLeft, Role::DriverArmRight];

/// The section as it is read.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawCabin {
    steering_wheel: Option<RawWheel>,
    driver_arm_left: Option<RawArm>,
    driver_arm_right: Option<RawArm>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWheel {
    hub: [f64; 3],
    axis: [f64; 3],
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawArm {
    shoulder: [f64; 3],
    hand: [f64; 3],
}

/// The places are in millimetres: to the right, above the ground, ahead of the car's middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct CabinSpec {
    pub steering_wheel: Option<WheelSpec>,
    /// The left and the right arm.
    pub arms: [Option<ArmSpec>; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WheelSpec {
    pub hub_mm: [i32; 3],
    /// The way to the driver, a unit long, in parts of `AXIS_PARTS`.
    axis: [i32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ArmSpec {
    pub shoulder_mm: [i32; 3],
    /// The middle of the hand, on the rim.
    pub hand_mm: [i32; 3],
}

fn length(v: [f64; 3]) -> f64 {
    v.iter().map(|v| v * v).sum::<f64>().sqrt()
}

fn between(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|k| b[k] - a[k])
}

fn metres(mm: [i32; 3]) -> [f64; 3] {
    mm.map(|mm| f64::from(mm) / 1000.0)
}

fn told([x, y, z]: [f64; 3]) -> String {
    format!("({x:.2}, {y:.2}, {z:.2})")
}

/// A place checked, in millimetres.
fn place(name: &str, at: [f64; 3]) -> Result<[i32; 3], String> {
    for v in at {
        finite_in(name, v, -FARTHEST_M, FARTHEST_M)?;
    }
    Ok(at.map(millimetres))
}

impl WheelSpec {
    fn from_raw(raw: RawWheel) -> Result<WheelSpec, String> {
        let name = "model.cabin.steering_wheel";
        let hub_mm = place(&format!("{name}.hub"), raw.hub)?;
        for v in raw.axis {
            finite_in(&format!("{name}.axis"), v, -1.0, 1.0)?;
        }
        let long = length(raw.axis);
        if long < 0.5 {
            return Err(format!("{name}.axis: {} is no direction", told(raw.axis)));
        }
        let axis = raw.axis.map(|v| v / long);
        if -axis[2] < LEAST_BACK {
            return Err(format!(
                "{name}.axis: {} does not point back, to the driver (its last number is below 0 for a wheel the driver looks at)",
                told(raw.axis)
            ));
        }
        Ok(WheelSpec {
            hub_mm,
            axis: axis.map(|v| (v * AXIS_PARTS).round() as i32),
        })
    }

    fn towards_driver(&self) -> [f64; 3] {
        self.axis.map(|v| f64::from(v) / AXIS_PARTS)
    }

    /// The wheel among the car's points, which are `ground_drop` lower than its file has them.
    pub fn hub(&self, ground_drop: u32) -> Hub {
        Hub {
            at: units(self.hub_mm, ground_drop),
            towards_driver: self.towards_driver().map(|v| v as f32),
        }
    }

    /// How far a place is from the wheel's axis, and from the plane it turns in.
    fn off(&self, at: [f64; 3]) -> (f64, f64) {
        let from = between(metres(self.hub_mm), at);
        let axis = self.towards_driver();
        let along: f64 = (0..3).map(|k| from[k] * axis[k]).sum();
        let flat = std::array::from_fn(|k| from[k] - along * axis[k]);
        (length(flat), along.abs())
    }
}

impl ArmSpec {
    fn from_raw(role: Role, raw: RawArm) -> Result<ArmSpec, String> {
        let name = format!("model.cabin.{}", role.name());
        let arm = ArmSpec {
            shoulder_mm: place(&format!("{name}.shoulder"), raw.shoulder)?,
            hand_mm: place(&format!("{name}.hand"), raw.hand)?,
        };
        let long = length(between(raw.shoulder, raw.hand));
        if !ARM_M.contains(&long) {
            return Err(format!(
                "{name}: the hand is {long:.2} m from the shoulder ({} to {} m)",
                ARM_M.start(),
                ARM_M.end()
            ));
        }
        Ok(arm)
    }

    /// The arm among the car's points, which are `ground_drop` lower than its file has them.
    pub fn reach(&self, ground_drop: u32) -> ArmReach {
        ArmReach::new(
            units(self.shoulder_mm, ground_drop),
            units(self.hand_mm, ground_drop),
        )
    }
}

/// A place in the units and the axes of a car's points.
fn units(mm: [i32; 3], ground_drop: u32) -> [f32; 3] {
    let mut at = mm.map(|mm| mm as f32 / 1000.0 * UNITS_IN_METRE);
    at[1] -= ground_drop as f32;
    at
}

impl CabinSpec {
    pub(super) fn from_raw(raw: RawCabin) -> Result<CabinSpec, String> {
        let arm =
            |role, raw: Option<RawArm>| raw.map(|raw| ArmSpec::from_raw(role, raw)).transpose();
        let cabin = CabinSpec {
            steering_wheel: raw.steering_wheel.map(WheelSpec::from_raw).transpose()?,
            arms: [
                arm(ARMS[0], raw.driver_arm_left)?,
                arm(ARMS[1], raw.driver_arm_right)?,
            ],
        };
        if cabin.steering_wheel.is_none()
            && let Some((role, _)) = cabin.given_arms().next()
        {
            return Err(format!(
                "model.cabin.{}: an arm holds a steering_wheel, and the car has none",
                role.name()
            ));
        }
        Ok(cabin)
    }

    /// The arms the car has, by their parts.
    pub fn given_arms(&self) -> impl Iterator<Item = (Role, ArmSpec)> {
        ARMS.into_iter()
            .zip(self.arms)
            .filter_map(|(role, arm)| Some((role, arm?)))
    }

    /// The section against the body's faces: `corners` gives the places of the corners of a part's
    /// faces (metres, as the section has them). The first reason they do not go together.
    pub(super) fn check(&self, corners: impl Fn(Role) -> Vec<[f64; 3]>) -> Result<(), String> {
        let figures = [
            (Role::SteeringWheel, self.steering_wheel.is_some()),
            (ARMS[0], self.arms[0].is_some()),
            (ARMS[1], self.arms[1].is_some()),
        ];
        for (role, given) in figures {
            let (name, group) = (role.name(), role.group());
            match (given, corners(role).is_empty()) {
                (true, true) => {
                    return Err(format!(
                        "model.cabin has a {name}, and the body no face of group {group} ({name})"
                    ));
                }
                (false, false) => {
                    return Err(format!(
                        "the body has faces of group {group} ({name}), and model.cabin does not say where the {name} is"
                    ));
                }
                _ => {}
            }
        }
        let Some(wheel) = self.steering_wheel else {
            return Ok(());
        };
        let rim = corners(Role::SteeringWheel);
        near(metres(wheel.hub_mm), &rim, HUB_SLACK_M)
            .map_err(|off| format!("the steering_wheel's hub is {off:.2} m outside its faces"))?;
        let radius = rim.iter().map(|&p| wheel.off(p).0).fold(0.0, f64::max);
        for (role, arm) in self.given_arms() {
            let (name, faces) = (role.name(), corners(role));
            let (out, beside) = wheel.off(metres(arm.hand_mm));
            let past = out - radius;
            let off = (past * past + beside * beside).sqrt();
            if off > GRIP_SLACK_M {
                return Err(format!(
                    "the {name}'s hand is {off:.2} m from the steering_wheel's rim (at most {GRIP_SLACK_M} m)"
                ));
            }
            for (end, mm) in [("shoulder", arm.shoulder_mm), ("hand", arm.hand_mm)] {
                near(metres(mm), &faces, ARM_SLACK_M)
                    .map_err(|off| format!("the {name}'s {end} is {off:.2} m outside its faces"))?;
            }
        }
        Ok(())
    }
}

/// Whether a place is within `slack` of the box round `points`; how far outside the box it is when not.
fn near(at: [f64; 3], points: &[[f64; 3]], slack: f64) -> Result<(), f64> {
    let outside = std::array::from_fn(|k| {
        let low = points.iter().map(|p| p[k]).fold(f64::MAX, f64::min);
        let high = points.iter().map(|p| p[k]).fold(f64::MIN, f64::max);
        (low - at[k]).max(at[k] - high).max(0.0)
    });
    let off = length(outside);
    if off <= slack { Ok(()) } else { Err(off) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHEEL: &str = "steering_wheel = { hub = [0.35, 0.95, 0.2], axis = [0.0, 0.3, -0.95] }\n";
    const ARM: &str =
        "driver_arm_left = { shoulder = [0.2, 1.0, -0.3], hand = [0.17, 0.95, 0.2] }\n";

    fn cabin(text: &str) -> Result<CabinSpec, String> {
        CabinSpec::from_raw(toml::from_str(text).map_err(|e| e.to_string())?)
    }

    /// The faces' corners of a car whose wheel is a ring round `WHEEL`'s hub and whose left arm is `ARM`'s.
    fn corners(role: Role) -> Vec<[f64; 3]> {
        match role {
            Role::SteeringWheel => (0..12)
                .map(|n| {
                    let turn = f64::from(n) * std::f64::consts::TAU / 12.0;
                    let (up, right) = crate::math::portable::sin_cos(turn);
                    [0.35 + 0.18 * right, 0.95 + 0.17 * up, 0.2 + 0.054 * up]
                })
                .collect(),
            Role::DriverArmLeft => vec![[0.24, 1.05, -0.32], [0.14, 0.9, 0.22]],
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_wheel_and_the_arms_that_hold_it_are_read() {
        assert_eq!(cabin(""), Ok(CabinSpec::default()));
        let both = cabin(&format!("{WHEEL}{ARM}")).unwrap();
        let wheel = both.steering_wheel.unwrap();
        assert_eq!(wheel.hub_mm, [350, 950, 200]);
        assert_eq!(both.given_arms().count(), 1);
        assert_eq!(both.check(corners), Ok(()));
        // The axis is made a unit long; the points lie lower than the file's.
        let hub = wheel.hub(0x8000);
        assert!((hub.towards_driver.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-3);
        assert!((hub.at[1] - 0.45 * UNITS_IN_METRE).abs() < 1.0);
    }

    #[test]
    fn a_wrong_figure_is_refused_with_its_name() {
        for (text, told) in [
            (ARM.to_owned(), "has none"),
            (WHEEL.replace("-0.95", "0.95"), "does not point back"),
            (
                WHEEL.replace("[0.0, 0.3, -0.95]", "[0.0, 0.0, 0.0]"),
                "no direction",
            ),
            (WHEEL.replace("0.2]", "9.0]"), "steering_wheel.hub"),
            (
                format!("{WHEEL}{}", ARM.replace("-0.3]", "0.2]")),
                "from the shoulder",
            ),
            (WHEEL.replace("steering_wheel", "handlebar"), "handlebar"),
        ] {
            let why = cabin(&text).unwrap_err();
            assert!(why.contains(told), "{why}");
        }
    }

    #[test]
    fn figures_that_do_not_fit_the_faces_are_refused_with_the_part() {
        let both = format!("{WHEEL}{ARM}");
        let why = |text: &str| cabin(text).unwrap().check(corners).unwrap_err();
        assert!(why(WHEEL).contains("group 21 (driver_arm_left)"));
        let none = cabin(&both).unwrap().check(|_| Vec::new()).unwrap_err();
        assert!(
            none.contains("no face of group 19 (steering_wheel)"),
            "{none}"
        );
        assert!(why(&both.replace("0.2], axis", "0.6], axis")).contains("hub is"));
        assert!(why(&both.replace("[0.17, 0.95, 0.2]", "[0.17, 0.95, 0.0]")).contains("rim"));
        assert!(why(&both.replace("[0.2, 1.0, -0.3]", "[0.2, 1.0, -0.8]")).contains("shoulder is"));
    }
}
