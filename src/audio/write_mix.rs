//! Clips the work buffer into the primary buffer's two parts, by the sound mode's format (see
//! `audio/mixer.rs`). Refuses sixteen bits with a right sample that clips (the clamp there
//! would loop for ever).

use crate::audio::mixer::*;
use crate::audio::own::AudioOwn;
use crate::errors::Refused;
use crate::platform::sound::Buffer;
use rc2k_core::audio::buffers::Ring;

pub(super) fn write_mix_to_primary(
    state: &AudioOwn,
    primary: Buffer,
    ring: Ring,
) -> Result<(), Refused> {
    write_mix(state, state.facts.sound_mode.get(), primary, ring)
}
