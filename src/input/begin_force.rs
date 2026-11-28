//! A device's force feedback set up, when its controller has it: the self-centring or the gain
//! (strength x 100) set, the device's effects listed and the six made. Each failure is a fatal
//! error. The controller's number is not checked.

use crate::errors::Refused;
use crate::input::di_harness::entry_of;
use crate::input::di_objects::{Property, set_property};

use crate::input::di_harness::fatal;
use crate::input::owner::Input;
use crate::input::store::Device;
use crate::input::types::{DiPropDword, DiPropHeader};
use rc2k_core::input::acquire::gain;
use std::mem::size_of;

const USING_TEXT: &std::ffi::CStr = c"INP: using force feedback";

/// The `DIPROPDWORD` for the whole device with `data`.
pub(super) fn dword_property(data: u32) -> DiPropDword {
    DiPropDword {
        header: DiPropHeader {
            size: size_of::<DiPropDword>() as u32,
            header_size: size_of::<DiPropHeader>() as u32,
            object: 0,
            how: 0,
        },
        data,
    }
}

/// See the header.
pub fn begin_force(input: &Input, device: &mut Device) -> Result<(), Refused> {
    if !entry_of(&input.devices, &device.record)?.force_feedback {
        return Ok(());
    }
    crate::logfile::log_write::log_nul(&USING_TEXT, true, 2);
    let record = &mut *device.record;
    let object = record.device.unwrap_or(0);
    let Some(gain) = gain(record.strength) else {
        set_property(object, Property::AutoCenter(&dword_property(1)));
        return Ok(());
    };
    if set_property(object, Property::AutoCenter(&dword_property(0))) != 0 {
        return Err(fatal(0x8023_8421).into());
    }
    if set_property(object, Property::FfGain(&dword_property(gain))) != 0 {
        return Err(fatal(0x8023_8422).into());
    }
    crate::input::di_objects::enum_effects(
        object,
        |info| crate::input::effect_found::callback(&input.guids, info, record),
        0,
    );
    for n in 0..record.effects.len() {
        crate::input::make_effect::make_effect(record, n)?;
    }
    device.link.set_effects_on(true);
    Ok(())
}
