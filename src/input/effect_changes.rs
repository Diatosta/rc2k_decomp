//! The six force-feedback effects' change functions, which `input::device_effects` calls with a
//! change waiting: the change `what` (set up, start, values, stop), `a` and `b` its two signed
//! values, the device's record and the effect's number. Each effect type sets its parameters (a
//! value v is `(v x 10000, as a signed dword) >> 8`) and flags as the code below says; other
//! changes do nothing. The calls on the pad go through `effect_objects`. Refuses (before
//! anything) for effect 1 a row past the table's 14 and a blend of 0 (it divides by it).

use crate::errors::{BadInput, Refused};
use crate::input::store::EFFECT_ROWS;
use crate::input::types::InputDevice;
use rc2k_core::input::effects::Change;

/// The change `what` (with `a`, `b`) of effect `number` of the device `record`.
pub(super) fn effect_change(
    number: usize,
    record: &mut InputDevice,
    what: Change,
    a: u32,
    b: u32,
) -> Result<(), Refused> {
    use crate::input::effect_objects::{set_effect_parameters, start_effect, stop_effect};
    use rc2k_core::input::effect_changes::{Call, Field, plan};
    let p = plan(
        number,
        what,
        a,
        b,
        || record.sensitivity,
        // the core asks only for a row inside the table
        |n| EFFECT_ROWS[n as usize],
    )
    .map_err(BadInput::from)?;
    let e = record
        .effects
        .get_mut(number)
        .ok_or(BadInput("an effect past the six"))?;
    for (f, v) in p.stores {
        match f {
            Field::Duration => e.duration = v,
            Field::Envelope => e.envelope_fade = Some(v),
            Field::Specific(n) => {
                *e.type_specific
                    .get_mut(n as usize)
                    .ok_or(BadInput("a type-specific parameter past the six"))? = v;
            }
            Field::NotWanted => e.wanted = false,
        }
    }
    match p.call {
        Some(Call::Start) => start_effect(e),
        Some(Call::Set { start }) => set_effect_parameters(e, number, start),
        Some(Call::Stop) => stop_effect(e),
        None => {}
    }
    Ok(())
}
