//! Command 4: gives back every sound's voices and buffers and the samples' memory, and resets the
//! channels and lists. Refuses more than `VOICES` voices in use.

use crate::audio::own::AudioThread;
use crate::audio::voices::{SAMPLES, VOICES};
use crate::errors::{BadInput, Refused};
use std::sync::atomic::Ordering::Relaxed;

pub(super) fn free_voices(audio: &AudioThread) -> Result<(), Refused> {
    let count = audio.state.facts.voice_count.load(Relaxed);
    if count > VOICES {
        return Err(BadInput("more than `VOICES` voices").into());
    }
    if count != 0 {
        for n in 0..count as usize {
            crate::audio::release_voice::release_voice(
                &audio.state,
                crate::audio::voices::voice_id(n as u32),
            );
        }
        audio.state.facts.voice_count.store(0, Relaxed);
    }
    for n in 0..SAMPLES as usize {
        audio.sample_records.set_first_voice(n, 0);
        audio.sample_records.set_first_voice_facts(n, None);
    }
    crate::audio::clear_channels::clear_channels(audio);
    audio.state.facts.channels_used.store(0, Relaxed);
    audio.state.vars_mut().playing_voices = 0;
    audio.state.vars_mut().stopping_voices = 0;
    crate::memory::free_list::free_list(&audio.state.sample_memory)?;
    // The kept samples with it (and every data id: no voice is left).
    audio.state.sample_data.forget_all();
    Ok(())
}
