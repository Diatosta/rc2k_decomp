//! Makes a voice's sound buffer: nothing unless voices have buffers of their own. A voice that
//! shares data gets a duplicate of the other's buffer; if that fails, or for any other voice, the
//! wave format is described and the buffer created. Then the volume, pan and frequency are set.
//! Refuses what the settings refuse, checked first.

use crate::audio::buffer_settings::{set_buffer_frequency, set_buffer_pan, set_buffer_volume};
use crate::audio::describe_wave_format::{sound_format, wave_format};
use crate::audio::own::AudioOwn;
use crate::audio::voices::*;
use crate::errors::{BadInput, Refused};
use rc2k_core::audio::modes::OWN_BUFFERS;

/// The buffer of voice `at` made, in a mode where voices have buffers of their own and there is a
/// sound device.
pub fn make_buffer(state: &AudioOwn, at: u32) -> Result<(), Refused> {
    if state.facts.sound_mode.get() & OWN_BUFFERS == 0 || state.vars().device.is_none() {
        return Ok(());
    }
    update_voice(state, at, |v| -> Result<(), Refused> {
        // What the settings would refuse, before anything is made.
        let level = (v.volume as i32).wrapping_mul(v.volume_factor as i32) >> 6;
        if !(0..=0x40).contains(&level) || !(-0x40..=0x40).contains(&v.pan) {
            return Err(BadInput("a volume or pan past the volume table").into());
        }
        let shared = match v.source {
            0 => None,
            source => crate::audio::buffer_play::buffer(&voice_of(state, source))
                .ok()
                .and_then(|b| crate::platform::sound::duplicate_buffer(b).ok()),
        };
        v.buffer = Some(match shared {
            Some(copy) => copy,
            None => {
                // A voice whose source gave no buffer has a buffer of its own.
                v.source = 0;
                let format = wave_format(state, v.format, v.frequency)?;
                crate::platform::sound::create_buffer(v.length, sound_format(&format))
            }
        });
        set_buffer_volume(state, v)?;
        set_buffer_pan(state, v)?;
        set_buffer_frequency(v)?;
        Ok(())
    })
}
