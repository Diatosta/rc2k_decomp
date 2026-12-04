//! A device's force feedback set up, when its controller has it: the self-centring or the gain
//! (strength x 100) set, the six effects wanted (when the pad has force feedback) and made. The
//! controller's number is not checked.

use crate::errors::{BadInput, Refused};
use crate::input::owner::Input;
use crate::input::shared::entry_of;
use crate::input::store::Device;
use rc2k_core::input::acquire::gain;

const USING_TEXT: &std::ffi::CStr = c"INP: using force feedback";

/// See the header.
pub fn begin_force(input: &Input, device: &mut Device) -> Result<(), Refused> {
    if !entry_of(&input.devices, &device.record)?.force_feedback {
        return Ok(());
    }
    crate::logfile::log_write::log_nul(&USING_TEXT, true, 2);
    let record = &mut *device.record;
    let pad = record
        .device
        .as_mut()
        .ok_or(BadInput("force feedback for a record with no pad"))?;
    let Some(gain) = gain(record.strength) else {
        pad.set_centring(true);
        return Ok(());
    };
    pad.set_centring(false);
    pad.set_gain(gain);
    if pad.has_force_feedback() {
        for effect in &mut record.effects {
            effect.wanted = true;
        }
    }
    for n in 0..record.effects.len() {
        crate::input::make_effect::make_effect(record, n)?;
    }
    device.link.set_effects_on(true);
    Ok(())
}
