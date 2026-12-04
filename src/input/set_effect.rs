//! A request for one of a device's six force-feedback effects: with the device's effects on,
//! and for a "set" only while the race runs, the change with its two numbers (`request`) into
//! the effect's waiting change in the device's link, where the input thread takes it
//! (`input::device_effects`). See `input/effects.rs`. Refuses (before anything) an effect past
//! 5.

use crate::errors::Refused;
use crate::input::store::{DeviceLink, ForceFeedback};
use rc2k_core::input::effects::Change;

/// Effect `effect` (0 .. 5) of the device with the link `link` told `what` (start, set,
/// stop) with the numbers `a` and `b`; "set" only while the race runs (`race_on`).
pub(super) fn set_effect(
    feedback: &ForceFeedback,
    link: &DeviceLink,
    effect: usize,
    what: Change,
    a: u32,
    b: u32,
) -> Result<(), Refused> {
    use rc2k_core::input::effects::{request, wanted};
    if wanted(link.effects_on(), feedback.race_on(), effect, what)? {
        link.request(effect, request(what, a, b))?;
    }
    Ok(())
}
