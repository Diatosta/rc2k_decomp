//! A device's force feedback ended, when its controller has it: the self-centring turned on,
//! the six effects' objects given back and each effect no longer wanted. The record's
//! `effects_on` is left: `input::release_device` clears it. The controller's number is not
//! checked.

use crate::errors::BadInput;
use crate::input::shared::entry_of;
use crate::input::store::Devices;
use crate::input::types::InputDevice;

/// See the header.
pub(super) fn end_force(devices: &Devices, record: &mut InputDevice) -> Result<(), BadInput> {
    if !entry_of(devices, record)?.force_feedback {
        return Ok(());
    }
    record
        .device
        .as_mut()
        .ok_or(BadInput("force feedback to end on a record with no pad"))?
        .set_centring(true);
    for e in &mut record.effects {
        crate::input::effect_objects::release_effect(e);
        e.wanted = false;
    }
    Ok(())
}
