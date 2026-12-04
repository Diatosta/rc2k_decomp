//! A force-feedback effect's object on the pad (`PadEffect`, an effect's `object`; the effects
//! are a device record's six), asked by the effects' four small functions, each doing nothing
//! when the effect has no object:
//! - `release_effect`: stopped, given back, no object;
//! - `start_effect`: handed over again, then started;
//! - `set_effect_parameters`: the type-specific parameters set, and the effect started again
//!   when asked;
//! - `stop_effect`: stopped.

use crate::input::pad::Effect;
use crate::input::types::{EFFECT_SPECS, ForceEffect};
use rc2k_core::input::force::{DIRECTION, FULL_GAIN, type_specific};

/// The type-specific parameters of effect `number`: as many as its family has.
fn type_specific_of(effect: &ForceEffect, number: usize) -> Vec<i32> {
    let count = type_specific(EFFECT_SPECS[number].family).len();
    effect.type_specific[..count]
        .iter()
        .map(|&v| v as i32)
        .collect()
}

/// What the pad is given to make effect `number` of: its shape, the duration, the gain (at most
/// full), the direction (always the one of `DIRECTION`), the envelope when it has one (only its
/// fade time is not 0) and the type-specific parameters its family has.
pub(super) fn parameters_of(effect: &ForceEffect, number: usize) -> Effect {
    Effect {
        kind: EFFECT_SPECS[number].shape,
        duration: effect.duration,
        gain: effect.gain.min(FULL_GAIN),
        direction: DIRECTION as i32,
        envelope: effect.envelope_fade.map(|fade| [0, 0, 0, fade]),
        params: type_specific_of(effect, number),
    }
}

/// Gives the effect's object back.
pub(super) fn release_effect(effect: &mut ForceEffect) {
    if let Some(mut object) = effect.object.take() {
        object.stop();
    }
}

/// Hands the effect over and starts it.
pub(super) fn start_effect(effect: &mut ForceEffect) {
    if let Some(object) = &mut effect.object {
        object.download();
        object.start();
    }
}

/// Sets the type-specific parameters of effect `number`, starting it again when `start`.
pub(super) fn set_effect_parameters(effect: &mut ForceEffect, number: usize, start: bool) {
    let params = type_specific_of(effect, number);
    if let Some(object) = &mut effect.object {
        object.set_type_specific(params, start);
    }
}

/// Stops the effect.
pub fn stop_effect(effect: &mut ForceEffect) {
    if let Some(object) = &mut effect.object {
        object.stop();
    }
}
