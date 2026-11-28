//! The DirectInput identifiers the input module names (the joystick device's interface and the
//! force-feedback effects). The effects' kinds and GUIDs are `types::EFFECT_KINDS`.

use crate::memory::session::with_runs;

/// The DirectInput GUIDs, constants nothing writes.
pub struct InputGuids {
    /// `IID_IDirectInputDevice2A`: the joystick device's interface (`input::acquire_device`,
    /// `joystick_found`).
    pub device2: [u8; 16],
    pub constant_force: [u8; 16],
    pub sine: [u8; 16],
    pub spring: [u8; 16],
    pub damper: [u8; 16],
}

impl InputGuids {
    pub const fn new() -> Self {
        InputGuids {
            device2: with_runs::<16>(&[(0, b"\x82\xe6DY.\xc9\xcf\x11\xbf\xc7DEST")]),
            constant_force: with_runs::<16>(&[(
                0,
                b" \x1cT\x133\x8e\xd0\x11\x9a\xd0\x00\xa0\xc9\xa0n5",
            )]),
            sine: with_runs::<16>(&[(0, b"#\x1cT\x133\x8e\xd0\x11\x9a\xd0\x00\xa0\xc9\xa0n5")]),
            spring: with_runs::<16>(&[(0, b"'\x1cT\x133\x8e\xd0\x11\x9a\xd0\x00\xa0\xc9\xa0n5")]),
            damper: with_runs::<16>(&[(0, b"(\x1cT\x133\x8e\xd0\x11\x9a\xd0\x00\xa0\xc9\xa0n5")]),
        }
    }
}

/// The handle a force-feedback effect's GUID has in the original's device records: this tag
/// and the effect's number among DirectInput's eleven (constant force 0 .. friction 10).
const GUID_TAG: u32 = 0xCD00_0000;

/// The force-feedback effect GUIDs the effects ask for (`GUID_ConstantForce` and so on), with
/// their numbers among the eleven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EffectGuid {
    ConstantForce = 0,
    Sine = 3,
    Spring = 7,
    Damper = 8,
}

impl EffectGuid {
    /// The handle the original's device records hold for it (a failed poll's slip reads it).
    pub const fn handle(self) -> u32 {
        GUID_TAG | self as u32
    }

    /// The GUID, read from the field that holds it.
    pub fn guid(self, guids: &InputGuids) -> [u8; 16] {
        match self {
            EffectGuid::ConstantForce => guids.constant_force,
            EffectGuid::Sine => guids.sine,
            EffectGuid::Spring => guids.spring,
            EffectGuid::Damper => guids.damper,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The handles are the original's: the tag and the effect's number among the eleven.
    #[test]
    fn the_handles_are_the_originals() {
        assert_eq!(EffectGuid::Spring.handle(), 0xCD00_0007);
        assert_eq!(EffectGuid::Damper.handle(), 0xCD00_0008);
        assert_eq!(EffectGuid::ConstantForce.handle(), 0xCD00_0000);
        assert_eq!(EffectGuid::Sine.handle(), 0xCD00_0003);
    }
}
