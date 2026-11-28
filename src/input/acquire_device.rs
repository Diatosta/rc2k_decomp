//! Acquires a device record's controller: applies the configured kind, axes, zones and
//! strength, creates the DirectInput device, sets its data format, cooperative level, axis
//! ranges, dead zones and saturation, starts force feedback when the controller has it,
//! then acquires it and clears its readings.
//!
//! Only a listed, attached controller is acquired; a record that already has a device is a
//! fatal error. The dead-zone loop writes the axis into the range's object field, so the x axis
//! gets the zone (twice for kinds up to 2); this slip is kept as is.

use crate::errors::{BadInput, FatalError, Refused};
use crate::input::devices::Deferred;
use crate::input::di_harness::{entry_of, fatal};
use crate::input::owner::Input;
use crate::input::store::{Device, Devices};
use crate::input::types::{DiPropDword as W, DiPropHeader, DiPropRange as R, InputDevice as D};
use crate::system::owner::System;
use rc2k_core::input::acquire::{
    Acquire, HAS_DEVICE, acquire, axis_offset, dead_zone_value, saturation,
};
use rc2k_core::input::devices::DeviceKind;
use std::mem::size_of;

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

/// The axis at offset (the record's axis pick `n` & 7) x 4.
fn axis(record: &D, n: usize) -> u32 {
    axis_offset(record.axis_pick_byte(n))
}

/// The ranges, dead zones and saturation.
fn properties(record: &D) {
    use crate::input::di_objects::{Property, set_property};
    let device = record.device.unwrap_or(0);
    let header = |object: u32, how: u32| DiPropHeader {
        size: 0,
        header_size: size_of::<DiPropHeader>() as u32,
        object,
        how,
    };
    let range = |object: u32, how: u32, min: i32, max: i32| R {
        header: DiPropHeader {
            size: size_of::<R>() as u32,
            ..header(object, how)
        },
        min,
        max,
    };
    let dword = |how: u32, data: u32| W {
        header: DiPropHeader {
            size: size_of::<W>() as u32,
            ..header(0, how)
        },
        data,
    };
    set_property(device, Property::Range(&range(0, 0, -256, 0)));
    set_property(
        device,
        Property::Range(&range(axis(record, 1), 1, -256, 0x100)),
    );
    let two_axes = record.kind.is_none_or(DeviceKind::reads_two_axes);
    if two_axes {
        set_property(
            device,
            Property::Range(&range(axis(record, 0), 1, -256, 0x100)),
        );
    }
    set_property(device, Property::DeadZone(&dword(0, 0)));
    // (sic) the dead zone's object stays 0: the range's object was meant
    let dead_zone = dword(1, dead_zone_value(record.dead_zone));
    set_property(device, Property::DeadZone(&dead_zone));
    if two_axes {
        set_property(device, Property::DeadZone(&dead_zone));
    }
    if let Some(data) = saturation(record.dead_zone, record.end_zone) {
        set_property(device, Property::Saturation(&dword(0, data)));
    }
}

/// See the header.
pub(super) fn acquire_device(
    input: &Input,
    system: &System,
    device: &mut Device,
) -> Result<(), Refused> {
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
    let direct_input = input.devices.direct_input().unwrap_or(0);
    let made = crate::input::di_objects::create_device(direct_input, &instance);
    if crate::input::di_objects::store_handle(&mut device.record.device, made) != 0 {
        return Err(NO_OBJECT.into());
    }
    let object = device.record.device.unwrap_or(0);
    let made = crate::input::di_objects::query_interface(object, &input.guids.device2);
    let mut second = None;
    if crate::input::di_objects::store_handle(&mut second, made) != 0 {
        return Err(fatal(0x8023_8318).into());
    }
    crate::input::di_objects::release(object);
    device.record.device = second;
    let object = second.unwrap_or(0);
    if crate::input::di_objects::set_data_format(object) != 0 {
        return Err(fatal(0x8023_8312).into());
    }
    if crate::input::di_objects::set_cooperative_level(object, system.session.host.window.get(), 5)
        != 0
    {
        return Err(fatal(0x8023_8313).into());
    }
    properties(&device.record);
    if entry_of(&input.devices, &device.record)?.force_feedback {
        crate::input::begin_force::begin_force(input, device)?;
    }
    crate::input::di_objects::acquire(object);
    crate::input::clear_device_readings::clear_device_readings(device);
    device.record.acquired = true;
    Ok(())
}
