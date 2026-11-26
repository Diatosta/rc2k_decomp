//! DirectInput's `EnumDevices` callback: with fewer than 16 controllers the found joystick is
//! looked at through a device made for it and the next controller entry (0x50 bytes) filled:
//! capabilities' flags, device type, axes, buttons, hats, attached and force-feedback flags
//! (force feedback only when `no_force_feedback` is 0), instance GUID and its name as "(n) name"
//! in lower case. Any failure leaves the entry and the count. Both objects are given back in the
//! end. With 16 the listing stops (returns 0), else it goes on (1). A joystick plugged in when
//! the table is full takes the place of an entry whose joystick is no longer plugged in.

use crate::errors::BadInput;
use crate::input::di_harness::{CAPS_LEN, CONTROLLERS};
use crate::input::owner::Input;
use crate::input::types::{Controller, DiDeviceInstance, Guid};
use crate::system::owner::System;

/// Looks the joystick over and fills the entry `entry`, number `slot` of the table: false at the
/// first failure.
fn look_over(
    input: &Input,
    system: &System,
    instance: &DiDeviceInstance,
    slot: u32,
    entry: &Controller,
) -> Result<bool, BadInput> {
    use crate::input::di_objects as di;
    let direct_input = input.devices.direct_input.get();
    let made = di::create_device(direct_input, &instance.instance);
    if di::store(&input.devices.new_joystick, made) != 0 {
        return Ok(false);
    }
    let device = input.devices.new_joystick.get();
    let made = di::query_interface(device, &input.guids.device2);
    if di::store(&input.devices.new_joystick2, made) != 0 {
        return Ok(false);
    }
    let device2 = input.devices.new_joystick2.get();
    if di::set_data_format(device2) != 0 {
        return Ok(false);
    }
    if di::set_cooperative_level(device2, system.session.host.window.get(), 5) != 0 {
        return Ok(false);
    }
    let Ok(caps) = di::get_capabilities(device2, CAPS_LEN as u32) else {
        return Ok(false);
    };
    // The one write that can be refused comes first: from here on nothing fails, so a device
    // that cannot be looked over leaves its entry as it was.
    use rc2k_core::input::joystick::{NAME_ROOM, name_prefix};
    let mut name = name_prefix(slot);
    // room 0x19 is never refused
    if let Ok(printable) =
        crate::strings::copy_printable::printable_lowered(&instance.instance_name, NAME_ROOM)
    {
        name.extend(printable);
    }
    entry.name.write_at(0, &name, "a controller's name")?;
    di::enum_objects(
        device2,
        |object| crate::input::axis_found::callback(&input.guids, object, entry),
        0,
    );
    entry.dev_type.set(instance.dev_type);
    entry.instance.write(&instance.instance);
    let f = rc2k_core::input::joystick::found(
        caps.flags,
        caps.axes,
        caps.buttons,
        caps.hats,
        input.devices.no_force_feedback.get(),
    );
    entry.caps_flags.set(f.caps_flags);
    entry.axes.set(f.axes);
    entry.buttons.set(f.buttons);
    entry.hats.set(f.hats);
    entry.attached.set(f.attached);
    if let Some(force) = f.force_feedback {
        entry.force_feedback.set(force);
    }
    Ok(true)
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
    let entry = &input.devices.controllers[slot as usize];
    let listed = look_over(input, system, instance, slot, entry)?;
    for cell in [&input.devices.new_joystick2, &input.devices.new_joystick] {
        let object = cell.get();
        if object != 0 {
            crate::input::di_objects::release(object);
            cell.set(0);
        }
    }
    Ok(listed)
}

pub fn joystick_found(
    input: &Input,
    system: &System,
    instance: &DiDeviceInstance,
) -> Result<u32, BadInput> {
    let count = input.devices.controller_count.get();
    if count >= CONTROLLERS {
        return Ok(0);
    }
    if list_into(input, system, instance, count)? {
        input.devices.controller_count.set(count.wrapping_add(1));
    }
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
    let count = input.devices.controller_count.get() as usize;
    let Some(slot) = input.devices.controllers[..count]
        .iter()
        .position(|entry| !attached.contains(&entry.instance.read()))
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
