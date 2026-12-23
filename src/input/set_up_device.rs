//! A device's record made from a player's controls
//! (player 1's or player 2's settings): `reading` off and the keys of the bindings 0; with a
//! controller chosen (the car's `controller` n, not 0): `controller` n - 1, `strength`,
//! `dead_zone` from `centre_dead_zone_pct`, `end_zone` from `end_zone_pct`, `axis_code` from
//! `axis_codes`, `sensitivity` from `sensitivity_level` and `kind` the one it gives, and the
//! controller acquired (`input::acquire_device`);
//! then the twelve bindings' keys (bytes of `keys`), in the order of `BINDINGS`; and the
//! profile the device reads through: the profile of the player whose controls the car took
//! (`Input::race_players`) for the controller (`input::profiles`), none for the keyboard.

use crate::errors::Refused;
use crate::input::store::Device;
use crate::race::state_store::PlayerControls;
use rc2k_core::input::devices::DeviceKind;
#[cfg(test)]
use std::mem::offset_of;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

// The controls run from the car's `controller` (the first word) to the key bytes: the word 0x20
// is a gap no binding reads, 0x48 (`UNSET_BINDING`) the word the copies from the player's
// record pass over.
#[cfg(test)]
const _: () = assert!(
    offset_of!(PlayerControls, bindings) + 4 * 11 - offset_of!(PlayerControls, controller) == 0x50
);
#[cfg(test)]
const _: () =
    assert!(offset_of!(PlayerControls, keys) - offset_of!(PlayerControls, controller) == 0x54);

/// The device `device` (number `number`) set up from the controls of `car`, from its
/// `controller` on (see the header).
pub fn set_up_device(
    input: &crate::input::owner::Input,
    number: usize,
    device: &mut Device,
    car: &PlayerControls,
) -> Result<(), Refused> {
    // The controls' words by their byte distance from `controller` (a quarter of it the index).
    let words: [&AtomicU32; 21] = [
        &car.controller,
        &car.gearing,
        &car.sensitivity_level,
        &car.axis_codes,
        &car.controller_mode,
        &car.end_zone_pct,
        &car.centre_dead_zone_pct,
        &car.strength,
        &car.padding_after_strength,
        &car.bindings[0],
        &car.bindings[1],
        &car.bindings[2],
        &car.bindings[3],
        &car.bindings[4],
        &car.bindings[5],
        &car.bindings[6],
        &car.bindings[7],
        &car.bindings[8],
        &car.bindings[9],
        &car.bindings[10],
        &car.bindings[11],
    ];
    input.forget_in_use(number);
    // The reading flag and the bindings.
    device.record.reading = false;
    device.record.keys = [0; rc2k_core::input::profile::ACTIONS];
    let word = |from: usize| words[from / 4].load(Relaxed);
    let n = word(0);
    if n != 0 {
        let level = word(8);
        // Refused before the record is touched.
        let kind = DeviceKind::from_level(level).map_err(crate::errors::BadInput::from)?;
        let record = &mut *device.record;
        record.controller = n - 1;
        record.strength = word(0x1C);
        record.dead_zone = word(0x18);
        record.end_zone = word(0x14);
        record.axis_code = word(0xC);
        record.sensitivity = level;
        record.kind = Some(kind);
        crate::input::acquire_device::acquire_device(input, device)?;
    }
    for (slot, (key, _)) in device
        .record
        .keys
        .iter_mut()
        .zip(rc2k_core::input::devices::DEVICE_BINDINGS)
    {
        *slot = car.keys.get(key - 0x54);
    }
    let profile = (n != 0 && device.record.acquired)
        .then(|| {
            let player = crate::input::profiles::race_player(input, number);
            crate::input::profiles::with_profile(input, player, n, |p| p.clone())
        })
        .flatten();
    crate::input::profiles::set_race_profile(input, number, profile);
    Ok(())
}
