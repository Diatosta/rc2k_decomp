//! Clips the work buffer into the primary buffer's two locked parts, by the sound mode's format
//! (see `audio/mixer.rs`). Refuses sixteen bits with a right sample that clips (the clamp there
//! would loop for ever).

use crate::audio::mixer::*;
use crate::audio::own::AudioOwn;
use crate::errors::Refused;

pub(super) fn write_mix_to_primary(state: &AudioOwn) -> Result<(), Refused> {
    let parts = state.vars().locked_parts;
    write_mix(
        state,
        state.sound_mode.get(),
        state.vars().primary_buffer,
        parts,
    )
}
