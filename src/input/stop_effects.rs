//! The devices' effects asked to stop. See `input/effects.rs`.

use crate::errors::Refused;
use crate::input::owner::Input;

/// All the devices' effects stopped.
pub fn stop_effects(input: &Input) -> Result<(), Refused> {
    for slot in input.devices.slots() {
        crate::input::stop_device_effects::stop_device_effects(&input.force_feedback, &slot.link)?;
    }
    Ok(())
}
