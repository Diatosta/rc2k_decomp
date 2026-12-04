//! `sound::stream_playing`: whether the sound stream (`AudioShared.sound_stream`) plays.

use crate::audio::owner::Audio;

pub fn stream_playing(audio: &Audio) -> bool {
    audio.state.sound_stream.get().playing
}
