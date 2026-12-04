//! The game's mixer set up, and the two ways chosen by the mode: `audio::set_up_primary_mixer`,
//! `audio::open_way`, `audio::close_way`, `audio::close_primary_mixer`.

use crate::audio::own::AudioThread;
use crate::errors::Refused;
use rc2k_core::audio::modes::{MIXER, SoundMode};

/// Nothing outside the mixer's mode. Else the primary buffer is released and made again with the
/// mode's format (failing that eight bits, failing that mono too), and the mixing rate, the
/// most a turn mixes (40 ms), the shift and the cursors are set; the channels are cleared. A
/// failure closes the mixer.
pub fn set_up_primary_mixer(audio: &AudioThread) -> Result<(), Refused> {
    if !audio.state.facts.sound_mode.get().contains(MIXER) {
        return Ok(());
    }
    crate::audio::sound_device::release_primary(&audio.state);
    let Some(primary) = crate::audio::primary::make_primary(audio)? else {
        return close_primary_mixer(audio);
    };
    use crate::audio::primary::FormatSet;
    use rc2k_core::audio::device::{mixer_figures, mixer_formats};
    let mut chosen = None;
    for mode in mixer_formats(audio.state.facts.sound_mode.get()) {
        if crate::audio::sound_device::set_primary_format(&audio.state, mode)? == FormatSet::Set {
            chosen = Some(mode);
            break;
        }
    }
    let Some(mode) = chosen else {
        return close_primary_mixer(audio);
    };
    audio.state.facts.sound_mode.set(mode);
    let wave = audio.state.wave_format.get();
    let rate = wave.samples_per_second;
    let (most, shift) = mixer_figures(rate, u32::from(wave.block_align));
    let Ok(size) = crate::platform::sound::length(primary) else {
        return close_primary_mixer(audio);
    };
    {
        let mut vars = audio.state.vars_mut();
        vars.mix_rate = rate;
        vars.mix_most = most;
        vars.mix_shift = shift;
        vars.play_cursor = 0;
        vars.write_cursor = most;
        vars.primary_size = size;
    }
    crate::audio::clear_channels::clear_channels(audio);
    Ok(())
}

/// The voices' own buffers: `clear_channels`; the mixer: `set_up_primary_mixer`; neither: nothing.
pub fn open_way(audio: &AudioThread, mode: SoundMode) -> Result<(), Refused> {
    use rc2k_core::audio::device::{Way, way};
    match way(mode) {
        Some(Way::OwnBuffers) => crate::audio::clear_channels::clear_channels(audio),
        Some(Way::Mixer) => set_up_primary_mixer(audio)?,
        None => {}
    }
    Ok(())
}

/// As `open_way`, with `close_primary_mixer` for the mixer.
pub fn close_way(audio: &AudioThread, mode: SoundMode) -> Result<(), Refused> {
    use rc2k_core::audio::device::{Way, way};
    match way(mode) {
        Some(Way::OwnBuffers) => crate::audio::clear_channels::clear_channels(audio),
        Some(Way::Mixer) => close_primary_mixer(audio)?,
        None => {}
    }
    Ok(())
}

/// The channels cleared; in the mixer's mode with a sound device: `release_primary` and
/// `make_primary`.
pub fn close_primary_mixer(audio: &AudioThread) -> Result<(), Refused> {
    let state = &audio.state;
    crate::audio::clear_channels::clear_channels(audio);
    if !rc2k_core::audio::buffers::remakes_primary(state.facts.sound_mode.get(), || {
        state.vars().device.is_some()
    }) {
        return Ok(());
    }
    crate::audio::sound_device::release_primary(state);
    crate::audio::primary::make_primary(audio)?;
    Ok(())
}
