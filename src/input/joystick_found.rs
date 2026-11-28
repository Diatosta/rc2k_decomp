//! DirectInput's `EnumDevices` callback: with fewer than 16 controllers the found joystick is
//! looked at through a device made for it and the next controller entry filled: axes, buttons,
//! attached and force-feedback flags (force feedback only when `no_force_feedback` is 0),
//! instance GUID and its name as "(n) name" in lower case. Any failure leaves the entry and the
//! count. Both objects are given back in the end. With 16 the listing stops (returns 0), else it
//! goes on (1). A joystick plugged in when the table is full takes the place of an entry whose
//! joystick is no longer plugged in.

use crate::errors::BadInput;
use crate::input::di_harness::{CAPS_LEN, CONTROLLERS};
use crate::input::owner::Input;
use crate::input::types::{CONTROLLER_NAME_LEN, Controller, DiDeviceInstance, Guid};
use crate::system::owner::System;

/// The objects made to look a joystick over, given back when they go.
#[derive(Default)]
struct Looking {
    device: Option<u32>,
    second: Option<u32>,
}

impl Drop for Looking {
    fn drop(&mut self) {
        for object in [self.second.take(), self.device.take()]
            .into_iter()
            .flatten()
        {
            crate::input::di_objects::release(object);
        }
    }
}

/// Looks the joystick over and gives the entry for it, number `slot` of the table: `None` at
/// the first failure. `old` is the entry the joystick takes the place of.
fn look_over(
    input: &Input,
    system: &System,
    instance: &DiDeviceInstance,
    slot: u32,
    old: Controller,
    looking: &mut Looking,
) -> Result<Option<Controller>, BadInput> {
    use crate::input::di_objects as di;
    let direct_input = input.devices.direct_input().unwrap_or(0);
    let made = di::create_device(direct_input, &instance.instance);
    if di::store_handle(&mut looking.device, made) != 0 {
        return Ok(None);
    }
    let device = looking.device.unwrap_or(0);
    let made = di::query_interface(device, &input.guids.device2);
    if di::store_handle(&mut looking.second, made) != 0 {
        return Ok(None);
    }
    let device2 = looking.second.unwrap_or(0);
    if di::set_data_format(device2) != 0 {
        return Ok(None);
    }
    if di::set_cooperative_level(device2, system.session.host.window.get(), 5) != 0 {
        return Ok(None);
    }
    let Ok(caps) = di::get_capabilities(device2, CAPS_LEN as u32) else {
        return Ok(None);
    };
    use rc2k_core::input::joystick::{NAME_ROOM, name_prefix};
    let mut text = name_prefix(slot);
    // room 0x19 is never refused
    if let Ok(printable) =
        crate::strings::copy_printable::printable_lowered(&instance.instance_name, NAME_ROOM)
    {
        text.extend(printable);
    }
    if text.len() > CONTROLLER_NAME_LEN {
        return Err(BadInput("a controller's name"));
    }
    let mut name = [0u8; CONTROLLER_NAME_LEN];
    name[..text.len()].copy_from_slice(&text);
    let f = rc2k_core::input::joystick::found(
        caps.flags,
        caps.axes,
        caps.buttons,
        input.devices.no_force_feedback.is_set(),
    );
    Ok(Some(Controller {
        axes: f.axes,
        buttons: f.buttons,
        attached: f.attached,
        // Not written when the configuration turned force feedback off.
        force_feedback: f.force_feedback.unwrap_or(old.force_feedback),
        instance: instance.instance,
        name,
    }))
}

/// What `EnumDevices` is told of a listing that ended in `result`: the refusal reported and the
/// listing stopped.
fn go_on_or_stop(name: &str, result: Result<u32, BadInput>) -> u32 {
    match result {
        Ok(go_on) => go_on,
        Err(e) => {
            crate::input::devices::refused_here(name, e);
            0
        }
    }
}

/// `joystick_found` as DirectInput calls it: what Rust callers hand `EnumDevices`.
pub fn callback(input: &Input, system: &System, instance: &DiDeviceInstance) -> u32 {
    go_on_or_stop(
        "input::joystick_found",
        joystick_found(input, system, instance),
    )
}

/// `replace_unplugged` as `EnumDevices` is handed it.
pub fn replacing_callback(
    input: &Input,
    system: &System,
    instance: &DiDeviceInstance,
    attached: &[Guid],
) -> u32 {
    go_on_or_stop(
        "input::replace_unplugged",
        replace_unplugged(input, system, instance, attached),
    )
}

/// The joystick looked over into entry `slot` and the objects made for it given back: whether
/// it was listed (false: it could not be opened, and the entry is as it was).
fn list_into(
    input: &Input,
    system: &System,
    instance: &DiDeviceInstance,
    slot: u32,
) -> Result<bool, BadInput> {
    let old = input
        .devices
        .controller(slot as usize)
        .ok_or(BadInput("a controller entry past the table"))?;
    let mut looking = Looking::default();
    let Some(entry) = look_over(input, system, instance, slot, old, &mut looking)? else {
        return Ok(false);
    };
    input.devices.list_controller(slot as usize, entry);
    Ok(true)
}

pub fn joystick_found(
    input: &Input,
    system: &System,
    instance: &DiDeviceInstance,
) -> Result<u32, BadInput> {
    let count = input.devices.controller_count();
    if count >= CONTROLLERS {
        return Ok(0);
    }
    list_into(input, system, instance, count)?;
    Ok(1)
}

/// With the table full, the joystick listed in the place of the first entry whose joystick is
/// not among the `attached` instances (it was unplugged): its entry is written anew, and the
/// players who chose the old one keep the choice for when it comes back (`input::device_ids`).
/// Goes on (1) when one was found, else stops (0) as a full table does.
pub fn replace_unplugged(
    input: &Input,
    system: &System,
    instance: &DiDeviceInstance,
    attached: &[Guid],
) -> Result<u32, BadInput> {
    let Some(slot) = input
        .devices
        .listed_controllers()
        .iter()
        .position(|entry| !attached.contains(&entry.instance))
    else {
        return Ok(0);
    };
    if list_into(input, system, instance, slot as u32)? {
        crate::program_log::log(&format!(
            "input: a controller took the place of an unplugged one (number {})",
            slot + 1
        ));
    }
    Ok(1)
}
