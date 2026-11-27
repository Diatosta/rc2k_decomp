//! Makes a voice's DirectSound buffer: nothing (success) unless voices have buffers of their own.
//! A voice that shares data gets a duplicate of the other's buffer; if that fails, or for any
//! other voice, the wave format is described and the buffer created (frequency, pan and volume
//! controls, in software, static for the voice's flags bit 0). Then the volume, pan and frequency
//! are set. Refuses what the settings refuse, checked first.

use crate::audio::buffer_settings::{set_buffer_frequency, set_buffer_pan, set_buffer_volume};
use crate::audio::describe_wave_format::describe_wave_format;
use crate::audio::own::AudioOwn;
use crate::audio::voices::*;
use crate::errors::{BadInput, Refused};
use rc2k_core::audio::modes::OWN_BUFFERS;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BufferDescription {
    pub size: u32,
    pub flags: u32,
    pub bytes: u32,
    pub reserved: u32,
    /// Not used: the format goes to the platform as a value.
    pub format: u32,
}

crate::memory::cells::plain_record!(BufferDescription = 0x14);
/// True when it worked.
pub fn make_buffer(state: &AudioOwn, at: u32) -> Result<bool, Refused> {
    let mode = state.sound_mode.get();
    if mode & OWN_BUFFERS == 0 {
        return Ok(true);
    }
    let ds = state.vars().direct_sound;
    if ds == 0 {
        return Ok(false);
    }
    update_voice(state, at, |v| -> Result<bool, Refused> {
        // What the settings would refuse, before anything is made.
        let level = (v.volume as i32).wrapping_mul(v.volume_factor as i32) >> 6;
        if !(0..=0x40).contains(&level) || !(-0x40..=0x40).contains(&v.pan) {
            return Err(BadInput("a volume or pan past the volume table").into());
        }
        let mut made = false;
        if v.source != 0 {
            match crate::platform::sound::duplicate_sound_buffer(voice_of(state, v.source).buffer) {
                Ok(b) => {
                    v.buffer = b;
                    made = true;
                }
                Err(_) => v.source = 0,
            }
        }
        if !made {
            describe_wave_format(state, v.format, v.frequency)?;
            let flags = rc2k_core::audio::voices::buffer_flags(v.flags);
            state.buffer_description.set(BufferDescription {
                size: 0x14,
                flags,
                bytes: v.length,
                reserved: 0,
                format: 0,
            });
            v.buffer = crate::platform::sound::create_sound_buffer(
                flags,
                v.length,
                Some(crate::audio::describe_wave_format::platform_format(state)),
            );
        }
        set_buffer_volume(state, v)?;
        set_buffer_pan(state, v)?;
        set_buffer_frequency(v)?;
        Ok(true)
    })
}
