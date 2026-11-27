//! The primary buffer's volume: nothing without a primary buffer; else `SetVolume`
//! with the volume table at the volume, held to 0x40 (unsigned).

use crate::audio::buffer_play::LogFailure;
use crate::audio::own::AudioOwn;

pub(super) fn set_master_volume(state: &AudioOwn, volume: u32) {
    let Some(buffer) = state.vars().primary_buffer else {
        return;
    };
    let level = rc2k_core::audio::levels::master_volume(volume, |n| {
        crate::audio::buffer_settings::volumes(state, n)
    });
    crate::platform::sound::set_volume(buffer, level).log_failure("setting the master volume");
}
