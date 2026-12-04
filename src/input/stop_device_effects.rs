//! The six effects of the device asked to
//! stop (`input::set_effect` with the stop change, effects 0 .. 5).
//!
//! See `input/effects.rs` and `start_device_effects` (the same loop with start).

use crate::errors::Refused;
use crate::input::start_device_effects::all_six;
use crate::input::store::{DeviceLink, ForceFeedback};
use rc2k_core::input::effects::Change;

/// The device's effects stopped.
pub(super) fn stop_device_effects(
    feedback: &ForceFeedback,
    link: &DeviceLink,
) -> Result<(), Refused> {
    all_six(feedback, link, Change::Stop)
}
