//! The six effects of the device asked to
//! start (`input::set_effect` with the start change, effects 0 .. 5).
//!
//! See `input/effects.rs`.

use crate::errors::Refused;
use crate::input::store::{DeviceLink, ForceFeedback};
use rc2k_core::input::effects::{Change, EFFECTS};

/// The six effects of the device with the link `link` told `what` (the loop of both
/// functions).
pub(super) fn all_six(
    feedback: &ForceFeedback,
    link: &DeviceLink,
    what: Change,
) -> Result<(), Refused> {
    for effect in 0..EFFECTS {
        crate::input::set_effect::set_effect(feedback, link, effect, what, 0, 0)?;
    }
    Ok(())
}

/// The device's effects started.
pub(super) fn start_device_effects(
    feedback: &ForceFeedback,
    link: &DeviceLink,
) -> Result<(), Refused> {
    all_six(feedback, link, Change::Start)
}
