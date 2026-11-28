//! A force-feedback effect's DirectInput object (`IDirectInputEffect`, an effect's `object`;
//! the effects are a device record's six), asked by the game's
//! four small functions, each doing nothing when the effect has no object:
//! - `input::release_effect`: `Stop`, `Release`, no object;
//! - `input::start_effect`: `Download`, `Start` (one iteration, no flags);
//! - `input::set_effect_parameters`: `SetParameters` with the effect's
//!   parameters and the flags;
//! - `input::stop_effect`: `Stop`.

use crate::input::di_objects::EffectParameters;
use crate::input::types::{EFFECT_KINDS, ForceEffect};
use rc2k_core::input::force::{DIRECTION, type_specific};

/// What the DirectInput stand-in takes from effect `number`'s parameters: the direction (always
/// the one of `DIRECTION`), the envelope when it has one (only its fade time is not 0) and the
/// type-specific parameters its kind has.
pub(super) fn parameters_of(effect: &ForceEffect, number: usize) -> EffectParameters {
    let count = type_specific(EFFECT_KINDS[number].0).len();
    EffectParameters {
        duration: effect.duration,
        gain: effect.gain,
        direction: Some(DIRECTION as i32),
        envelope: effect.envelope_fade.map(|fade| [0, 0, 0, fade]),
        type_specific: Some(
            effect.type_specific[..count]
                .iter()
                .map(|&v| v as i32)
                .collect(),
        ),
    }
}

/// Gives the effect's DirectInput object back.
pub(super) fn release_effect(effect: &mut ForceEffect) {
    if let Some(object) = effect.object.take() {
        crate::input::di_objects::stop(object);
        crate::input::di_objects::release(object);
    }
}

/// Downloads and starts the effect.
pub(super) fn start_effect(effect: &ForceEffect) {
    if let Some(object) = effect.object {
        crate::input::di_objects::download(object);
        crate::input::di_objects::start(object, 1, 0);
    }
}

/// Sets the parameters of effect `number` with `flags`.
pub(super) fn set_effect_parameters(effect: &ForceEffect, number: usize, flags: u32) {
    if let Some(object) = effect.object {
        crate::input::di_objects::set_parameters(object, &parameters_of(effect, number), flags);
    }
}

/// Stops the effect.
pub fn stop_effect(effect: &ForceEffect) {
    if let Some(object) = effect.object {
        crate::input::di_objects::stop(object);
    }
}
