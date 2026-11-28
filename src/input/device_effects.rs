//! A device's force-feedback effects told their
//! changes: with its effects on, a DirectInput device and its controller's
//! entry (`controllers`) with force feedback, each of its six `effects` that has an object
//! and a change waiting (taken): its change function called with the change, its two values
//! (each signed), the device and the effect.
//!
//! Refuses (before anything) a controller number past the table's 16.

use crate::errors::Refused;
use crate::input::di_harness::entry_of;
use crate::input::store::{DeviceSlot, Devices};

/// The pending changes of the device `slot`'s effects.
pub(super) fn device_effects(devices: &Devices, slot: &DeviceSlot) -> Result<(), Refused> {
    let mut device = slot.lock();
    if !device.link.effects_on() || device.record.device.is_none() {
        return Ok(());
    }
    if !entry_of(devices, &device.record)?.force_feedback {
        return Ok(());
    }
    for number in 0..device.record.effects.len() {
        if device.record.effects[number].object.is_none() {
            continue;
        }
        let change = device.link.take_pending(number);
        if change == 0 {
            continue;
        }
        let (what, a, b) = rc2k_core::input::effects::change(change);
        if let Some(what) = what {
            crate::input::effect_changes::effect_change(
                number,
                &mut device.record,
                what,
                a as u32,
                b as u32,
            )?;
        }
    }
    Ok(())
}
