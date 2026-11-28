//! The first input device's record is given a controller and its settings, and the input thread
//! is asked to give the device back and acquire it again (`DeviceCommand::Reacquire`, device 0): `controller` the
//! given controller, `sensitivity` the given sensitivity, `kind` the one it gives (the combined
//! kind for 0), `axis_code` the given axes' code, `strength` 0, `dead_zone` and `end_zone` the
//! given zones. Not DirectInput itself: the request is the input thread's to act on. Refuses
//! (before anything) a sensitivity past 3.

use crate::errors::BadInput;
use rc2k_core::input::devices::DeviceCommand;

/// See the header.
pub fn request_device_setup(
    controller: u32,
    sensitivity: u32,
    axis_code: u32,
    dead_zone: u32,
    end_zone: u32,
    input: &crate::input::owner::Input,
) -> Result<(), BadInput> {
    let s = rc2k_core::input::joystick::device_setup(
        controller,
        sensitivity,
        axis_code,
        dead_zone,
        end_zone,
    )?;
    {
        let mut record = input.devices.slot(0)?.record();
        record.controller = s.controller;
        record.sensitivity = s.sensitivity;
        record.kind = Some(s.kind);
        record.axis_code = s.axis_code;
        record.strength = s.strength;
        record.dead_zone = s.dead_zone;
        record.end_zone = s.end_zone;
    }
    input
        .devices
        .commands
        .post(DeviceCommand::Reacquire { device: 0 });
    Ok(())
}
