//! The input's game objects as Rust types (`Controller`, `ForceEffect`, `InputDevice`) and
//! DirectInput's that the game fills (`DIJOYSTATE` and the property and listing records); the
//! DirectInput ones keep their layouts, checked at compile time.

use crate::input::guids::EffectGuid;
use rc2k_core::input::devices::DeviceKind;
use rc2k_core::input::effects::EFFECTS;
use rc2k_core::input::force::{EffectKind, Listed};
use rc2k_core::input::profile::ACTIONS;
use std::mem::{offset_of, size_of};

pub type Guid = [u8; 16];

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
    /// The device's instance GUID.
    pub instance: Guid,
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
/// is (its kind, the GUID it wants) is its place among the six (`EFFECT_KINDS`), not a field.
#[derive(Clone, Copy)]
pub struct ForceEffect {
    /// Whether the device listed one of its kind (`input::effect_found`).
    pub found: bool,
    /// What the device listed.
    pub listed: Listed,
    /// Its DirectInput object, once made.
    pub object: Option<u32>,
    /// The parameters DirectInput is given (`effect_objects::parameters_of`): the duration, the
    /// gain, the envelope's fade time when it has an envelope (its other figures are 0) and the
    /// type-specific parameters, as many as the kind has.
    pub duration: u32,
    pub gain: u32,
    pub envelope_fade: Option<u32>,
    pub type_specific: [u32; 6],
}

impl ForceEffect {
    pub const NEW: Self = Self {
        found: false,
        listed: Listed {
            guid: [0; 16],
            eff_type: 0,
            static_params: 0,
            dynamic_params: 0,
        },
        object: None,
        duration: 0,
        gain: 0,
        envelope_fade: None,
        type_specific: [0; 6],
    };

    /// The dword a poll shifted by the record's first 0x50 bytes finds where the device kind is
    /// meant to be: the last dword of the listed GUID.
    pub fn shifted_kind(&self) -> u32 {
        u32::from_le_bytes([
            self.listed.guid[12],
            self.listed.guid[13],
            self.listed.guid[14],
            self.listed.guid[15],
        ])
    }
}

/// The six effects of a record, in order: the kind wanted and the GUID wanted.
pub(super) const EFFECT_KINDS: [(EffectKind, EffectGuid); EFFECTS] = [
    (EffectKind::Condition, EffectGuid::Spring),
    (EffectKind::Periodic, EffectGuid::Sine),
    (EffectKind::Periodic, EffectGuid::Sine),
    (EffectKind::Constant, EffectGuid::ConstantForce),
    (EffectKind::Condition, EffectGuid::Damper),
    (EffectKind::Constant, EffectGuid::ConstantForce),
];

/// A player's input device, one of four (`input/devices.rs`): what the input thread keeps of it.
/// What the game's thread reads or leaves for it is in the device's `DeviceLink`.
#[derive(Clone, Copy)]
pub struct InputDevice {
    /// The controller's number in the controllers' table.
    pub controller: u32,
    /// Its `IDirectInputDevice2A`.
    pub device: Option<u32>,
    /// How its axes are used: `None` until it is acquired.
    pub kind: Option<DeviceKind>,
    /// The force feedback's strength (0 .. 100).
    pub strength: u32,
    pub dead_zone: u32,
    pub end_zone: u32,
    /// Which state dwords the axes are, a byte each (the first, second and
    /// third).
    pub axis_code: u32,
    /// The axes for the ranges and dead zones, a byte each.
    pub axis_pick: u32,
    pub sensitivity: u32,
    /// Whether it is acquired.
    pub acquired: bool,
    /// The three axes, copied from the device's state at each poll.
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
    /// the dead and end zones at 10, the axes in the state's fifth, third and second dwords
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
            effects: [ForceEffect::NEW; EFFECTS],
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

    /// The first 20 dwords of the record as the original lays it out: where a failed poll finds
    /// the device's state (a slip kept as is: zeros were meant). The record's fields up to the
    /// first effect's GUID, the first effect's number, kind, GUID handle and found flag in
    /// their places; `effects_on` is the link's (it is not the input thread's alone).
    pub fn first_dwords(&self, effects_on: bool) -> [u32; 20] {
        let (kind, wanted) = EFFECT_KINDS[0];
        let first = &self.effects[0];
        let guid = first.listed.guid;
        [
            self.controller,
            self.device.unwrap_or(0),
            self.kind.map_or(0, DeviceKind::code),
            self.strength,
            self.dead_zone,
            self.end_zone,
            self.axis_code,
            self.axis_pick,
            self.sensitivity,
            u32::from(self.acquired),
            u32::from(effects_on),
            self.axes[0],
            self.axes[1],
            self.axes[2],
            self.buttons,
            0,
            kind.code(),
            wanted.handle(),
            u32::from(first.found),
            u32::from_le_bytes([guid[0], guid[1], guid[2], guid[3]]),
        ]
    }
}

/// DirectInput's `DIJOYSTATE`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct DiJoyState {
    pub axes: [i32; 6],
    pub sliders: [i32; 2],
    pub hats: [u32; 4],
    pub buttons: [u8; 32],
}

impl DiJoyState {
    /// The state as the device state's dwords.
    pub fn dwords(&self) -> [u32; 20] {
        let mut out = [0u32; 20];
        let head = self
            .axes
            .iter()
            .map(|&v| v as u32)
            .chain(self.sliders.iter().map(|&v| v as u32))
            .chain(self.hats);
        for (place, v) in out.iter_mut().zip(head) {
            *place = v;
        }
        for (place, b) in out[12..].iter_mut().zip(self.buttons.as_chunks::<4>().0) {
            *place = u32::from_le_bytes(*b);
        }
        out
    }
}

const _: () = assert!(size_of::<DiJoyState>() == 0x50);

/// DirectInput's `DIDEVCAPS`.
#[repr(C)]
pub(super) struct DiDevCaps {
    pub size: u32,
    pub flags: u32,
    pub dev_type: u32,
    pub axes: u32,
    pub buttons: u32,
    pub hats: u32,
    pub ff_sample_period: u32,
    pub ff_min_time_resolution: u32,
    pub firmware_revision: u32,
    pub hardware_revision: u32,
    pub ff_driver_version: u32,
}

/// DirectInput's `DIPROPHEADER`: the property's size, the header's, the object, how it
/// is named (0 the device, 1 by byte offset).
#[repr(C)]
pub(super) struct DiPropHeader {
    pub size: u32,
    pub header_size: u32,
    pub object: u32,
    pub how: u32,
}

/// DirectInput's `DIPROPDWORD`.
#[repr(C)]
pub(super) struct DiPropDword {
    pub header: DiPropHeader,
    pub data: u32,
}

/// DirectInput's `DIPROPRANGE`.
#[repr(C)]
pub(super) struct DiPropRange {
    pub header: DiPropHeader,
    pub min: i32,
    pub max: i32,
}

/// DirectInput's `DIDEVICEINSTANCEA` (`EnumDevices`' callback's).
#[repr(C)]
pub struct DiDeviceInstance {
    pub size: u32,
    pub instance: Guid,
    pub product: Guid,
    pub dev_type: u32,
    pub instance_name: [u8; 260],
    pub product_name: [u8; 260],
    pub ff_driver: Guid,
    pub usage_page: u16,
    pub usage: u16,
}

/// DirectInput's `DIEFFECTINFOA` (`EnumEffects`' callback's).
#[repr(C)]
pub struct DiEffectInfo {
    pub size: u32,
    pub guid: Guid,
    pub eff_type: u32,
    pub static_params: u32,
    pub dynamic_params: u32,
    pub name: [u8; 260],
}

const _: () = assert!(size_of::<DiDevCaps>() == 0x2C);
const _: () = assert!(size_of::<DiPropDword>() == 0x14);
const _: () = assert!(size_of::<DiPropRange>() == 0x18);
const _: () = assert!(size_of::<DiDeviceInstance>() == 0x244);
const _: () = assert!(offset_of!(DiDeviceInstance, instance_name) == 0x28);
const _: () = assert!(size_of::<DiEffectInfo>() == 0x124);

#[cfg(test)]
mod tests {
    use super::*;

    /// A failed poll reads the record's first 0x50 bytes as the device's state: the fields in
    /// the original's places, then the first effect's number, kind, GUID handle and found flag.
    #[test]
    fn the_record_starts_as_the_game_lays_it_out() {
        let mut record = InputDevice::new(3);
        let mut expected = [0u32; 20];
        expected[..9].copy_from_slice(&[3, 0, 0, 75, 10, 10, 0x0201_1000, 1, 2]);
        expected[16] = 4;
        expected[17] = 0xCD00_0007;
        assert_eq!(record.first_dwords(false), expected);
        record.device = Some(5);
        record.kind = Some(DeviceKind::Separate);
        record.acquired = true;
        record.axes = [7, 8, 9];
        record.buttons = 0x81;
        record.effects[0].found = true;
        record.effects[0].listed.guid[..4].copy_from_slice(&[1, 2, 0, 0]);
        let dwords = record.first_dwords(true);
        assert_eq!(dwords[1..3], [5, 3]);
        assert_eq!(dwords[9..15], [1, 1, 7, 8, 9, 0x81]);
        assert_eq!((dwords[18], dwords[19]), (1, 0x0201));
    }

    /// The effects' kinds and GUIDs by their places: the steering and damping conditions, the
    /// two periodic ones, the two constant forces.
    #[test]
    fn the_six_effects_are_what_the_game_wants() {
        let kinds = EFFECT_KINDS.map(|(kind, _)| kind.code());
        assert_eq!(kinds, [4, 3, 3, 1, 4, 1]);
    }

    /// The wheel's pad kind a record reads from its last GUID dword.
    #[test]
    fn the_shifted_kind_is_the_guids_last_dword() {
        let mut effect = ForceEffect::NEW;
        effect.listed.guid[12..].copy_from_slice(&[2, 0, 0, 0]);
        assert_eq!(effect.shifted_kind(), 2);
    }
}
