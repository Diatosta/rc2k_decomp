//! Makes one of a device record's six force-feedback effects: the object it had is given back;
//! its parameters are set by its kind (`EFFECT_KINDS`) at their default values; its change
//! function is called with the set-up change; and with an effect found for it its
//! object is made (`CreateEffect`; the result is not looked at).

use crate::errors::Refused;
use crate::input::types::{EFFECT_KINDS, ForceEffect, InputDevice};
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
    if e.object.is_some() {
        crate::input::effect_objects::release_effect(e);
    }
    fill_parameters(e, EFFECT_KINDS[n].0);
    // The effect's function with the set-up change.
    crate::input::effect_changes::effect_change(n, record, Change::SetUp, n as u32, 0)?;
    if record.effects[n].found {
        // The GUID and the parameters, as DirectInput takes them; the object as `CreateEffect`
        // leaves it.
        let e = &record.effects[n];
        let made = crate::input::di_objects::create_effect(
            record.device.unwrap_or(0),
            &e.listed.guid,
            Some(&crate::input::effect_objects::parameters_of(e, n)),
        );
        crate::input::di_objects::store_handle(&mut record.effects[n].object, made);
    }
    Ok(())
}
