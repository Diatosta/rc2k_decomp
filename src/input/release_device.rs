//! A device given back: with a pad, it is unacquired, its effects ended (`input::end_force`)
//! when its controller's entry (`controllers`) has force feedback, and the pad dropped; then
//! `acquired` and the link's `effects_on` off and its readings cleared
//! (`input::clear_device_readings`).
//!
//! Refuses (before anything) a controller number past 16 with a pad.

use crate::errors::Refused;
use crate::input::clear_device_readings::clear_device_readings;
use crate::input::shared::entry_of;
use crate::input::store::{Device, Devices};

/// The device `device` given back.
pub(super) fn release_device(devices: &Devices, device: &mut Device) -> Result<(), Refused> {
    if device.record.device.is_some() {
        let effects = entry_of(devices, &device.record)?.force_feedback;
        if let Some(pad) = &mut device.record.device {
            pad.unacquire();
        }
        if effects {
            crate::input::end_force::end_force(devices, &mut device.record)?;
        }
        device.record.device = None;
    }
    device.record.acquired = false;
    device.link.set_effects_on(false);
    clear_device_readings(device);
    Ok(())
}
