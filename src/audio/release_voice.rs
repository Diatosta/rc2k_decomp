//! Releases a voice's buffer and makes the voice empty: the buffer is stopped and released, and the
//! voice's fields reset (own frequency 44100, scale and volume factor 0x40, the rest 0).

use crate::audio::own::AudioOwn;
use crate::audio::voices::*;
use crate::platform::sound as ds;

pub fn release_voice(state: &AudioOwn, at: u32) {
    update_voice(state, at, |v| {
        if v.buffer != 0 {
            ds::stop(v.buffer);
            ds::release(v.buffer);
            v.buffer = 0;
        }
        rc2k_core::audio::voices::empty(v);
    });
}
