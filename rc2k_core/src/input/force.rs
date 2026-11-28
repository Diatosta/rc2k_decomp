//! A device's force-feedback effects as the game sets them.
//!
//! A device record has six effects, each of a family (constant, ramp, periodic, condition); their
//! parameters are filled the same for all six.

/// What an effect does: the families of effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    Constant,
    Ramp,
    Periodic,
    Condition,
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
    fn parameters() {
        assert_eq!(type_specific(EffectKind::Periodic), &[10000, 0, 0, 50000]);
        assert_eq!(type_specific(EffectKind::Condition).len(), 6);
    }
}
