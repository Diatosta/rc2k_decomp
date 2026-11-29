//! An input device's four readings, with `Devices.nonlinear_steering` set the
//! first squared / 256 with its sign kept.
//!
//! Refuses a device past 7 or a null one.

use crate::errors::{BadInput, Refused};
use rc2k_core::drive::controls::device_curve;

pub fn device_axes(device: u32, input: &crate::input::owner::Input) -> Result<[u32; 4], Refused> {
    if device > 7 {
        return Err(BadInput("a device past 7").into());
    }
    let readings = input.devices.slot(device as usize)?.link.readings();
    let [first_reading, second_reading, mut steering] =
        [readings.steering, readings.brake, readings.throttle];
    let bits = readings.bits;
    if input.devices.joystick.get().nonlinear_steering {
        steering = device_curve(steering);
    }
    Ok([steering, bits, first_reading, second_reading])
}
