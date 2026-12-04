//! The devices' effects asked to start. See `input/effects.rs`.

use crate::errors::Refused;
use crate::input::owner::Input;

/// All the devices' effects started.
pub(super) fn start_effects(input: &Input) -> Result<(), Refused> {
    for slot in input.devices.slots() {
        crate::input::start_device_effects::start_device_effects(
            &input.force_feedback,
            &slot.link,
        )?;
    }
    Ok(())
}
