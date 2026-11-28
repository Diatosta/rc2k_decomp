//! DirectInput's `EnumEffects` callback: each of the
//! device record's six effects whose kind is the found
//! effect's type (`DIEFFECTINFOA`'s `eff_type`, its low byte) takes it, unless it already has
//! one that is the GUID it wants (`EFFECT_KINDS`): `found`, and what the info lists. So each
//! effect ends with its wanted GUID when the device has it, else with the last of its type
//! listed. Always goes on (returns 1).

use crate::errors::BadInput;
use crate::input::guids::InputGuids;
use crate::input::types::{DiEffectInfo, EFFECT_KINDS, InputDevice};

/// `effect_found` as DirectInput calls it: what Rust callers hand `EnumEffects`, the
/// device record the effects are listed for.
pub fn callback(guids: &InputGuids, info: &DiEffectInfo, record: &mut InputDevice) -> u32 {
    match effect_found(guids, info, record) {
        Ok(go_on) => go_on,
        Err(e) => {
            crate::input::devices::refused_here("input::effect_found", e);
            0
        }
    }
}

pub(super) fn effect_found(
    guids: &InputGuids,
    info: &DiEffectInfo,
    record: &mut InputDevice,
) -> Result<u32, BadInput> {
    use rc2k_core::input::force::{Found, Listed, take_listed};
    let listed = Listed {
        guid: info.guid,
        eff_type: info.eff_type,
        static_params: info.static_params,
        dynamic_params: info.dynamic_params,
    };
    for (e, (kind, wanted_guid)) in record.effects.iter_mut().zip(EFFECT_KINDS) {
        let mut f = Found {
            found: e.found,
            listed: e.listed,
        };
        // The wanted GUID is read only where the core asks for it.
        let taken = take_listed(kind, &mut f, &listed, || wanted_guid.guid(guids));
        if !taken {
            continue;
        }
        e.found = f.found;
        e.listed = f.listed;
    }
    Ok(1)
}
