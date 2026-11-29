//! Makes one of a device record's six force-feedback effects: the object it had is given back;
//! its parameters are set by its family (`EFFECT_SPECS`) at their default values; its change
//! function is called with the set-up change; and when it is still wanted its object is made
//! on the record's pad.

use crate::errors::{BadInput, Refused};
use crate::input::types::{EFFECT_SPECS, ForceEffect, InputDevice};
use rc2k_core::input::effects::Change;
use rc2k_core::input::force::{self as k, EffectKind};

/// The effect's parameters, for a kind.
fn fill_parameters(e: &mut ForceEffect, kind: EffectKind) {
    e.duration = k::FOR_EVER;
    e.gain = k::FULL_GAIN;
    // an envelope of its size, all 0, not linked
    e.envelope_fade = None;
    for (value, &v) in e.type_specific.iter_mut().zip(k::type_specific(kind)) {
        *value = v;
    }
}

/// The device `record`'s effect `n` made (see the header).
pub(super) fn make_effect(record: &mut InputDevice, n: usize) -> Result<(), Refused> {
    let e = &mut record.effects[n];
    crate::input::effect_objects::release_effect(e);
    fill_parameters(e, EFFECT_SPECS[n].family);
    // The effect's function with the set-up change.
    crate::input::effect_changes::effect_change(n, record, Change::SetUp, n as u32, 0)?;
    if record.effects[n].wanted {
        let pad = record
            .device
            .as_mut()
            .ok_or(BadInput("an effect to make on a record with no pad"))?;
        let effect = crate::input::effect_objects::parameters_of(&record.effects[n], n);
        record.effects[n].object = Some(pad.make_effect(effect).map_err(BadInput::from)?);
    }
    Ok(())
}
