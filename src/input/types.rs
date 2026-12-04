//! The input's game objects as Rust types: a listed pad (`Controller`), one of a device record's
//! six force-feedback effects (`ForceEffect`), and the record itself (`InputDevice`).

use crate::input::pad::{EffectShape, InstanceId, Pad, PadEffect};
use rc2k_core::input::devices::DeviceKind;
use rc2k_core::input::effects::EFFECTS;
use rc2k_core::input::force::EffectKind;
use rc2k_core::input::profile::ACTIONS;

/// The most controllers listed.
pub const CONTROLLERS: usize = rc2k_core::input::joystick::CONTROLLERS as usize;

/// Room for a controller's name, "(n) name", ended by a NUL.
pub const CONTROLLER_NAME_LEN: usize = 32;

/// A listed joystick, one of 16 (`input::joystick_found`).
#[derive(Clone, Copy)]
pub struct Controller {
    /// How many axes it has.
    pub axes: u32,
    /// How many buttons it has.
    pub buttons: u32,
    pub attached: bool,
    pub force_feedback: bool,
    /// The pad's instance.
    pub instance: InstanceId,
    /// "(n) name".
    pub name: [u8; CONTROLLER_NAME_LEN],
}

impl Controller {
    /// An entry nothing has listed.
    pub const UNLISTED: Self = Self {
        axes: 0,
        buttons: 0,
        attached: false,
        force_feedback: false,
        instance: [0; 16],
        name: [0; CONTROLLER_NAME_LEN],
    };
}

/// One of a device record's six force-feedback effects (`input::make_effect`). What the effect
/// is (its family and shape) is its place among the six (`EFFECT_SPECS`), not a field.
pub struct ForceEffect {
    /// Whether the effect is to be made: the pad has force feedback (`input::begin_force`), and
    /// the effect's set-up has not given it up (`input::effect_changes`).
    pub wanted: bool,
    /// The effect on the pad, once made.
    pub object: Option<PadEffect>,
    /// The parameters the pad is given (`effect_objects::parameters_of`): the duration, the
    /// gain, the envelope's fade time when it has an envelope (its other figures are 0) and the
    /// type-specific parameters, as many as the kind has.
    pub duration: u32,
    pub gain: u32,
    pub envelope_fade: Option<u32>,
    pub type_specific: [u32; 6],
}

impl ForceEffect {
    pub const NEW: Self = Self {
        wanted: false,
        object: None,
        duration: 0,
        gain: 0,
        envelope_fade: None,
        type_specific: [0; 6],
    };
}

/// What one of a record's six effects is: its family (which parameters it has) and the shape the
/// pad plays it as.
pub(super) struct EffectSpec {
    pub family: EffectKind,
    pub shape: EffectShape,
}

/// The six effects of a record, in order: the steering and damping conditions, the two periodic
/// ones, the two constant forces.
pub(super) const EFFECT_SPECS: [EffectSpec; EFFECTS] = [
    EffectSpec {
        family: EffectKind::Condition,
        shape: EffectShape::Spring,
    },
    EffectSpec {
        family: EffectKind::Periodic,
        shape: EffectShape::Sine,
    },
    EffectSpec {
        family: EffectKind::Periodic,
        shape: EffectShape::Sine,
    },
    EffectSpec {
        family: EffectKind::Constant,
        shape: EffectShape::Constant,
    },
    EffectSpec {
        family: EffectKind::Condition,
        shape: EffectShape::Damper,
    },
    EffectSpec {
        family: EffectKind::Constant,
        shape: EffectShape::Constant,
    },
];

/// A player's input device, one of four (`input/devices.rs`): what the input thread keeps of it.
/// What the game's thread reads or leaves for it is in the device's `DeviceLink`.
pub struct InputDevice {
    /// The controller's number in the controllers' table.
    pub controller: u32,
    /// Its pad, once opened.
    pub device: Option<Pad>,
    /// How its axes are used: `None` until it is acquired.
    pub kind: Option<DeviceKind>,
    /// The force feedback's strength (0 .. 100).
    pub strength: u32,
    pub dead_zone: u32,
    pub end_zone: u32,
    /// Which of the pad's axes the record's axes are, a byte each (the first, second and
    /// third).
    pub axis_code: u32,
    /// The axes for the ranges and dead zones, a byte each.
    pub axis_pick: u32,
    pub sensitivity: u32,
    /// Whether it is acquired.
    pub acquired: bool,
    /// The three axes, copied from the pad's reading at each poll.
    pub axes: [u32; 3],
    /// Its buttons (bits).
    pub buttons: u32,
    /// The six effects.
    pub effects: [ForceEffect; EFFECTS],
    /// Whether it is read.
    pub reading: bool,
    /// The keys the twelve bindings read: steering left and right, throttle, brake, then eight
    /// buttons.
    pub keys: [u8; ACTIONS],
}

impl InputDevice {
    /// The record of device `controller` as the game starts it: the force feedback at 75 with
    /// the dead and end zones at 10, the axes the pad's fifth, third and second
    /// (`axis_code` 0x02011000), the second axis pick, sensitivity 2.
    pub const fn new(controller: u32) -> Self {
        Self {
            controller,
            device: None,
            kind: None,
            strength: 75,
            dead_zone: 10,
            end_zone: 10,
            axis_code: 0x0201_1000,
            axis_pick: 1,
            sensitivity: 2,
            acquired: false,
            axes: [0; 3],
            buttons: 0,
            effects: [const { ForceEffect::NEW }; EFFECTS],
            reading: false,
            keys: [0; ACTIONS],
        }
    }

    /// Byte `n` of `axis_code`.
    pub(super) fn axis_code_byte(&self, n: usize) -> u8 {
        self.axis_code.to_le_bytes()[n]
    }

    /// Byte `n` of `axis_pick`.
    pub(super) fn axis_pick_byte(&self, n: usize) -> u8 {
        self.axis_pick.to_le_bytes()[n]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record starts as the game sets it up: no pad, nothing acquired, the force feedback at
    /// 75 and no effect made.
    #[test]
    fn a_record_starts_unacquired() {
        let record = InputDevice::new(3);
        assert_eq!(record.controller, 3);
        assert!(record.device.is_none() && !record.acquired && !record.reading);
        assert_eq!(
            (record.strength, record.dead_zone, record.end_zone),
            (75, 10, 10)
        );
        assert_eq!(
            (record.axis_code, record.axis_pick, record.sensitivity),
            (0x0201_1000, 1, 2)
        );
        assert!(
            record
                .effects
                .iter()
                .all(|e| !e.wanted && e.object.is_none())
        );
    }

    /// The effects' families by their places: the steering and damping conditions, the two
    /// periodic ones, the two constant forces.
    #[test]
    fn the_six_effects_are_what_the_game_wants() {
        let families = EFFECT_SPECS.map(|spec| spec.family);
        assert_eq!(
            families,
            [
                EffectKind::Condition,
                EffectKind::Periodic,
                EffectKind::Periodic,
                EffectKind::Constant,
                EffectKind::Condition,
                EffectKind::Constant,
            ]
        );
        assert_eq!(EFFECT_SPECS[0].shape, EffectShape::Spring);
        assert_eq!(EFFECT_SPECS[4].shape, EffectShape::Damper);
    }
}
