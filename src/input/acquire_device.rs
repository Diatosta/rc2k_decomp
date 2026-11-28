//! Acquires a device record's controller: applies the configured kind, axes, zones and
//! strength, opens its pad, sets its axis ranges, dead zones and saturation, starts force
//! feedback when the controller has it, then acquires it and clears its readings.
//!
//! Only a listed, attached controller is acquired; a record that already has a pad is a fatal
//! error. The dead zones are written to the x axis, not to the axes picked (twice for kinds up
//! to 2); this slip is kept as is.

use crate::errors::{BadInput, FatalError, Refused};
use crate::input::devices::Deferred;
use crate::input::owner::Input;
use crate::input::pad::{AxisSelection, Pad};
use crate::input::shared::{entry_of, fatal};
use crate::input::store::{Device, Devices};
use crate::input::types::InputDevice as D;
use rc2k_core::input::acquire::{
    Acquire, HAS_DEVICE, acquire, axis_picked, dead_zone_value, saturation,
};
use rc2k_core::input::devices::DeviceKind;

const JOY_TEXT: &std::ffi::CStr = c"JOY:";
const AXMODE: &std::ffi::CStr = c"axmode=";
const AXCODE: &std::ffi::CStr = c"axcode=";
const DZ: &std::ffi::CStr = c"dz=";
const FF: &std::ffi::CStr = c"ff=";

const NO_OBJECT: FatalError = FatalError {
    code: 0x8023_8311,
    message: "Cannot create joystick object - check directx installation",
};

fn log_text(rva: &std::ffi::CStr) {
    crate::logfile::log_write::log_nul(&rva, false, 2);
}

fn log_int(v: u32, newline: bool) {
    crate::logfile::log_int::log_int(v as i32, newline, 2);
}

/// The settings from the configuration, and the log's line.
fn settings(devices: &Devices, record: &mut D) -> Result<(), BadInput> {
    use rc2k_core::input::acquire::{Config, Settings, settings};
    let config = Config {
        kind: devices.joy_mode.get(),
        axis_code: devices.joy_code.get(),
        dead_zone: devices.joy_dead_zone.get(),
        end_zone: devices.joy_end_zone.get(),
        axis_pick: devices.alt_axes_code.get(),
        strength: devices.ff_gain.get(),
    };
    let late = Deferred::default();
    let s = settings(
        Settings {
            kind: record.kind,
            axis_code: record.axis_code,
            strength: record.strength,
            dead_zone: record.dead_zone,
            end_zone: record.end_zone,
            axis_pick: record.axis_pick,
        },
        || late.get(entry_of(devices, record).map(|c| c.axes)),
        &config,
    );
    late.finish()?;
    record.kind = s.kind;
    record.axis_code = s.axis_code;
    record.strength = s.strength;
    record.dead_zone = s.dead_zone;
    record.end_zone = s.end_zone;
    record.axis_pick = s.axis_pick;
    let entry = entry_of(devices, record)?;
    log_text(JOY_TEXT);
    log_int(record.controller, false);
    log_int(entry.axes, false);
    log_int(entry.buttons, false);
    log_text(AXMODE);
    log_int(record.kind.map_or(0, DeviceKind::code), false);
    log_text(AXCODE);
    crate::logfile::log_hex8::log_hex8(record.axis_code, false, 2);
    log_text(DZ);
    log_int(record.dead_zone, false);
    log_int(record.end_zone, false);
    log_text(FF);
    log_int(u32::from(entry.force_feedback), false);
    log_int(record.strength, true);
    Ok(())
}

/// The axis the record's axis pick `n` names.
fn axis(record: &D, n: usize) -> AxisSelection {
    AxisSelection::One(axis_picked(record.axis_pick_byte(n)))
}

/// The pad's ranges, dead zones and saturation.
fn properties(pad: &mut Pad, record: &D) {
    pad.set_range(AxisSelection::All, -256, 0);
    pad.set_range(axis(record, 1), -256, 0x100);
    let two_axes = record.kind.is_none_or(DeviceKind::reads_two_axes);
    if two_axes {
        pad.set_range(axis(record, 0), -256, 0x100);
    }
    pad.set_dead_zone(AxisSelection::All, 0);
    // (sic) the zone goes to the x axis: the axes picked were meant
    let dead_zone = dead_zone_value(record.dead_zone);
    pad.set_dead_zone(AxisSelection::One(0), dead_zone);
    if two_axes {
        pad.set_dead_zone(AxisSelection::One(0), dead_zone);
    }
    if let Some(data) = saturation(record.dead_zone, record.end_zone) {
        pad.set_saturation(AxisSelection::All, data);
    }
}

/// See the header.
pub(super) fn acquire_device(input: &Input, device: &mut Device) -> Result<(), Refused> {
    let late = Deferred::default();
    let step = acquire(
        device.record.controller,
        input.devices.controller_count(),
        || late.get(entry_of(&input.devices, &device.record).map(|c| c.attached)),
        || device.record.device.is_some(),
    );
    late.finish()?;
    match step {
        Acquire::Nothing => return Ok(()),
        Acquire::HasDevice => return Err(fatal(HAS_DEVICE).into()),
        Acquire::Acquire => {}
    }
    settings(&input.devices, &mut device.record)?;
    let instance = entry_of(&input.devices, &device.record)?.instance;
    let Ok(mut pad) = Pad::open(&instance) else {
        return Err(NO_OBJECT.into());
    };
    properties(&mut pad, &device.record);
    device.record.device = Some(pad);
    if entry_of(&input.devices, &device.record)?.force_feedback {
        crate::input::begin_force::begin_force(input, device)?;
    }
    if let Some(pad) = &mut device.record.device {
        pad.acquire();
    }
    crate::input::clear_device_readings::clear_device_readings(device);
    device.record.acquired = true;
    Ok(())
}
