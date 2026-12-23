//! A device's four readings (steering, brake, throttle, the bits) in the race, from the
//! controller as SDL reads it through the player's profile for it (`input::profiles`,
//! `rc2k_core::input::profile::readings`) and the keys the player bound: a key or a digital
//! binding gives all of a reading, setting bit 0x1000 (steering), 0x4000 (throttle) or 0x2000
//! (brake); an axis binding gives its value. Eight buttons become bits 1 .. 0x80 and the hat
//! the top two bytes of the bits. A device not being read keeps its readings, one that is not
//! there reads as its keys.

use crate::errors::Refused;
use crate::input::devices::key_table;
use crate::input::owner::Input;
use crate::input::pad::Pad;
use crate::input::store::DeviceSlot;
use rc2k_core::input::devices::Readings;
use rc2k_core::input::profile::Keys;

/// The device `slot` (number `number`) read (see the header). The poll that copies the
/// device's state into the record, for the pages that show it, comes first.
pub(super) fn read_device(input: &Input, number: usize, slot: &DeviceSlot) -> Result<(), Refused> {
    let devices = &input.devices;
    let mut device = slot.lock();
    crate::input::poll_device::poll_device(&mut device)?;
    let record = &device.record;
    if !record.reading {
        return Ok(());
    }
    // None for a player on the keyboard: the keys alone.
    let profile = crate::input::profiles::race_profile(input, number);
    let table = key_table(devices);
    let mut keys = Keys::default();
    for (down, &key) in keys.0.iter_mut().zip(record.keys.iter()) {
        *down = table[key as usize] & 0x80 != 0;
    }
    let raw = record.device.as_ref().and_then(Pad::profile_reading);
    input.note_in_use(
        number,
        record.device.is_some(),
        raw.as_ref(),
        keys.0.contains(&true),
    );
    // The controller's profile says whether its hat and buttons are a shifter's.
    let shifter = profile.as_ref().is_some_and(|p| p.shifter);
    let r = rc2k_core::input::profile::readings(profile.as_ref(), raw.as_ref(), &keys, shifter);
    // With the H shifter, a gate asks for its gear and the lever out of the gates leaves the gear
    // up / down bindings working (each controller's gate state kept between readings).
    let bits = if shifter {
        static GATES: std::sync::Mutex<Vec<rc2k_core::input::profile::ShifterGate>> =
            std::sync::Mutex::new(Vec::new());
        let mut gates = GATES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if gates.len() <= number {
            gates.resize(number + 1, Default::default());
        }
        gates[number].next(r.bits)
    } else {
        r.bits
    };
    device.link.set_readings(Readings {
        steering: r.steering,
        brake: r.brake,
        throttle: r.throttle,
        bits,
    });
    Ok(())
}
