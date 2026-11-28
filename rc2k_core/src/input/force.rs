//! A device's force-feedback effects as DirectInput is told of them.
//!
//! A device record has six effects, each of a kind (constant, ramp, periodic, condition) and
//! maybe a wanted GUID. While DirectInput lists the device's effects, each takes the last listed
//! of its kind unless it already found the one it wants; its parameters are then filled the same
//! for all six.

pub type Guid = [u8; 16];

/// What an effect does: DirectInput's families of effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    Constant,
    Ramp,
    Periodic,
    Condition,
}

impl EffectKind {
    /// The family's number in a listed effect's type (its low byte).
    pub fn code(self) -> u32 {
        match self {
            Self::Constant => 1,
            Self::Ramp => 2,
            Self::Periodic => 3,
            Self::Condition => 4,
        }
    }
}

/// What `EnumEffects` tells of one of the device's effects (`DIEFFECTINFOA`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub guid: Guid,
    pub eff_type: u32,
    pub static_params: u32,
    pub dynamic_params: u32,
}

/// What an effect has found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Whether the device listed one of the effect's kind.
    pub found: bool,
    pub listed: Listed,
}

/// One effect of kind `kind` takes `listed` unless what it found is the GUID it wants
/// (`wanted`, asked only then). Taken: found and the listed effect's GUID, type and
/// parameters.
pub fn take_listed(
    kind: EffectKind,
    f: &mut Found,
    listed: &Listed,
    wanted: impl Fn() -> Guid,
) -> bool {
    if listed.eff_type & 0xFF != kind.code() {
        return false;
    }
    if f.found && f.listed.guid == wanted() {
        return false;
    }
    *f = Found {
        found: true,
        listed: *listed,
    };
    true
}

/// The effects' duration (for ever), full gain and direction.
pub const FOR_EVER: u32 = u32::MAX;
pub const FULL_GAIN: u32 = 10000;
pub const AXES_COUNT: u32 = 1;
pub const DIRECTION: u32 = 0;

/// The type-specific parameters by kind: a constant force of 10000; a ramp from 10000 to
/// 10000; a periodic one (magnitude 10000, offset 0, phase 0, period 50000); a condition
/// (offset 0, both coefficients and saturations 10000, dead band 0).
pub fn type_specific(kind: EffectKind) -> &'static [u32] {
    match kind {
        EffectKind::Constant => &[10000],
        EffectKind::Ramp => &[10000, 10000],
        EffectKind::Periodic => &[10000, 0, 0, 50000],
        EffectKind::Condition => &[0, 10000, 10000, 10000, 10000, 0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing() {
        let one = Listed {
            guid: [1; 16],
            eff_type: 0x203,
            static_params: 5,
            dynamic_params: 6,
        };
        let two = Listed {
            guid: [2; 16],
            ..one
        };
        let mut f = Found::default();
        let periodic = EffectKind::Periodic;
        assert!(!take_listed(
            EffectKind::Constant,
            &mut f,
            &one,
            || unreachable!()
        ));
        assert!(take_listed(periodic, &mut f, &one, || unreachable!()));
        assert_eq!(f.listed, one);
        // wanting the first: kept; else the last listed
        assert!(!take_listed(periodic, &mut f, &two, || [1; 16]));
        assert!(take_listed(periodic, &mut f, &two, || [9; 16]));
        assert_eq!((f.found, f.listed.guid), (true, [2; 16]));
    }

    #[test]
    fn parameters() {
        assert_eq!(type_specific(EffectKind::Periodic), &[10000, 0, 0, 50000]);
        assert_eq!(type_specific(EffectKind::Condition).len(), 6);
    }
}
