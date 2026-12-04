//! Copies an acquired device's reading into its record: the three axes by the record's kind (x,
//! y, and a third from a negative y or the pad's other axes, made positive) go into `axes` and
//! the 32 buttons into `buttons` as bits. A pad that cannot be read is refused. Record layout:
//! `input/devices.rs`.

use crate::errors::{BadInput, Refused};
use crate::input::store::Device;
use crate::input::types::InputDevice;
use rc2k_core::input::devices::DeviceKind;
use rc2k_core::input::joystick::poll_axes;
use rc2k_core::input::joystick::{SELECT_SECOND, SELECT_THIRD, SELECT_X, SELECT_Y};

/// The record's byte at one of the four places of the axis codes (`axis_code` and `axis_pick`).
fn selector(record: &InputDevice, place: u32) -> u8 {
    match place {
        SELECT_SECOND => record.axis_code_byte(2),
        SELECT_THIRD => record.axis_code_byte(3),
        SELECT_Y => record.axis_pick_byte(0),
        SELECT_X => record.axis_pick_byte(1),
        _ => unreachable!("the core asks for the four places of the axis codes"),
    }
}

/// The device `device` polled (see the header).
pub(super) fn poll_device(device: &mut Device) -> Result<(), Refused> {
    let record = &mut *device.record;
    let state = match &record.device {
        Some(pad) if record.acquired => pad.read().map_err(BadInput::from)?,
        _ => return Ok(()),
    };
    let [x, y, z] = poll_axes(
        record.kind.is_none_or(DeviceKind::reads_two_axes),
        |place| selector(record, place),
        |n| state.axis_word(n),
    );
    record.axes = [x, y, z];
    record.buttons = state.buttons;
    Ok(())
}
