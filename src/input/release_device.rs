//! A device given back: with a DirectInput device,
//! `Unacquire`, its effects stopped (`input::end_force`) when its controller's entry
//! (`controllers`) has force feedback, `Release`, no device; then `acquired`
//! and the link's `effects_on` off and its readings cleared (`input::clear_device_readings`).
//!
//! Refuses (before anything) a controller number past 16 with a device.

use crate::errors::Refused;
use crate::input::clear_device_readings::clear_device_readings;
use crate::input::di_harness::entry_of;
use crate::input::store::{Device, Devices};

/// The device `device` given back.
pub(super) fn release_device(devices: &Devices, device: &mut Device) -> Result<(), Refused> {
    if let Some(object) = device.record.device {
        let effects = entry_of(devices, &device.record)?.force_feedback;
        crate::input::di_objects::unacquire(object);
        if effects {
            crate::input::end_force::end_force(devices, &mut device.record)?;
        }
        crate::input::di_objects::release(object);
        device.record.device = None;
    }
    device.record.acquired = false;
    device.link.set_effects_on(false);
    clear_device_readings(device);
    Ok(())
}
