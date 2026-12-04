//! Unless the configuration turned them off, lists the pads plugged in into the controllers'
//! table (with `input::joystick_found`). Called at the input thread's start;
//! `list_new_joysticks` adds those plugged in later.

use crate::errors::BadInput;
use crate::input::owner::Input;
use crate::input::pad::plugged_in;
use crate::input::shared::CONTROLLERS;

pub(super) fn list_joysticks(input: &Input) -> Result<(), BadInput> {
    if input.devices.joystick.get().no_joysticks {
        return Ok(());
    }
    for info in plugged_in() {
        if !crate::input::joystick_found::joystick_found(input, &info)? {
            break;
        }
    }
    input
        .devices_listed
        .store(true, std::sync::atomic::Ordering::Release);
    Ok(())
}

/// The joysticks plugged in since the listing added to the controllers' table (the input
/// thread calls this when SDL reports a change): each joystick whose instance is not in the
/// table yet, so a pad plugged in after the start can be chosen on the controller pages and
/// driven with. A pad unplugged and plugged back keeps its place (`platform::input`), so its
/// entry, and the players who chose it, stay as they were; with the table full, a pad plugged
/// in takes the place of an entry whose pad is unplugged.
pub(super) fn list_new_joysticks(input: &Input) -> Result<(), BadInput> {
    if input.devices.joystick.get().no_joysticks {
        return Ok(());
    }
    let before = input.devices.controller_count();
    // The joysticks plugged in now: an entry of the table that is not one of them is unplugged.
    let plugged = plugged_in();
    let attached: Vec<_> = plugged.iter().map(|info| info.instance).collect();
    for info in &plugged {
        let count = input.devices.controller_count() as usize;
        let listed = input
            .devices
            .listed_controllers()
            .iter()
            .any(|c| c.instance == info.instance);
        let go_on = if listed {
            true
        } else if count < CONTROLLERS as usize {
            crate::input::joystick_found::joystick_found(input, info)?
        } else {
            crate::input::joystick_found::replace_unplugged(input, info, &attached)?
        };
        if !go_on {
            break;
        }
    }
    let after = input.devices.controller_count();
    // Plugged in or out: the players' controllers worked out again (`input::device_ids`).
    input
        .devices_listed
        .store(true, std::sync::atomic::Ordering::Release);
    if after != before {
        crate::program_log::log(&format!(
            "input: {} controller(s) plugged in, {after} listed",
            after - before
        ));
    }
    Ok(())
}
