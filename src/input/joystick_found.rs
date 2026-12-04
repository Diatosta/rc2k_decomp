//! A joystick found plugged in: with fewer than 16 controllers the pad is opened and looked at,
//! and the next controller entry filled: axes, buttons, attached and force-feedback flags
//! (force feedback only when `no_force_feedback` is 0), instance and its name as "(n) name" in
//! lower case. Any failure leaves the entry and the count. With 16 the listing stops (false),
//! else it goes on (true). A joystick plugged in when the table is full takes the place of an
//! entry whose joystick is no longer plugged in.

use crate::errors::BadInput;
use crate::input::owner::Input;
use crate::input::pad::{DeviceInfo, InstanceId, Pad};
use crate::input::shared::CONTROLLERS;
use crate::input::types::{CONTROLLER_NAME_LEN, Controller};

/// Looks the joystick over and gives the entry for it, number `slot` of the table: `None` when
/// its pad cannot be opened. `old` is the entry the joystick takes the place of.
fn look_over(
    input: &Input,
    info: &DeviceInfo,
    slot: u32,
    old: Controller,
) -> Result<Option<Controller>, BadInput> {
    let Ok(pad) = Pad::open(&info.instance) else {
        return Ok(None);
    };
    use rc2k_core::input::joystick::{NAME_ROOM, name_prefix};
    let mut text = name_prefix(slot);
    // room 0x19 is never refused
    if let Ok(printable) =
        crate::strings::copy_printable::printable_lowered(info.name.as_bytes(), NAME_ROOM)
    {
        text.extend(printable);
    }
    if text.len() > CONTROLLER_NAME_LEN {
        return Err(BadInput("a controller's name"));
    }
    let mut name = [0u8; CONTROLLER_NAME_LEN];
    name[..text.len()].copy_from_slice(&text);
    let f = rc2k_core::input::joystick::found(
        pad.axis_count(),
        pad.button_count(),
        pad.has_force_feedback(),
        input.devices.joystick.get().no_force_feedback,
    );
    Ok(Some(Controller {
        axes: f.axes,
        buttons: f.buttons,
        attached: f.attached,
        // Not written when the configuration turned force feedback off.
        force_feedback: f.force_feedback.unwrap_or(old.force_feedback),
        instance: info.instance,
        name,
    }))
}

/// The joystick looked over into entry `slot`: whether it was listed (false: it could not be
/// opened, and the entry is as it was).
fn list_into(input: &Input, info: &DeviceInfo, slot: u32) -> Result<bool, BadInput> {
    let old = input
        .devices
        .controller(slot as usize)
        .ok_or(BadInput("a controller entry past the table"))?;
    let Some(entry) = look_over(input, info, slot, old)? else {
        return Ok(false);
    };
    input.devices.list_controller(slot as usize, entry);
    Ok(true)
}

/// The joystick listed in the next place of the table; whether the listing goes on (false: the
/// table is full).
pub fn joystick_found(input: &Input, info: &DeviceInfo) -> Result<bool, BadInput> {
    let count = input.devices.controller_count();
    if count >= CONTROLLERS {
        return Ok(false);
    }
    list_into(input, info, count)?;
    Ok(true)
}

/// With the table full, the joystick listed in the place of the first entry whose joystick is
/// not among the `attached` instances (it was unplugged): its entry is written anew, and the
/// players who chose the old one keep the choice for when it comes back (`input::device_ids`).
/// Whether the listing goes on: true when such an entry was found, else false as a full table
/// stops it.
pub fn replace_unplugged(
    input: &Input,
    info: &DeviceInfo,
    attached: &[InstanceId],
) -> Result<bool, BadInput> {
    let Some(slot) = input
        .devices
        .listed_controllers()
        .iter()
        .position(|entry| !attached.contains(&entry.instance))
    else {
        return Ok(false);
    };
    if list_into(input, info, slot as u32)? {
        crate::program_log::log(&format!(
            "input: a controller took the place of an unplugged one (number {})",
            slot + 1
        ));
    }
    Ok(true)
}
