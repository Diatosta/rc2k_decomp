//! The primary buffer made: `audio::make_primary` and its parts `volume_index`,
//! `set_primary_format`.

use crate::audio::own::AudioOwn;
use crate::errors::Refused;
use crate::platform::sound::{self, Buffer, SoundError};
use rc2k_core::audio::modes::SoundMode;
use std::sync::atomic::Ordering::Relaxed;

/// The first index of the volume table whose volume is at least `volume` (signed), or 0x40.
pub fn volume_index(state: &AudioOwn, volume: i32) -> u32 {
    let table: [i32; 0x40] = std::array::from_fn(|n| state.vars().volume_table[n]);
    rc2k_core::audio::samples::volume_index(volume, &table)
}

/// How setting the primary buffer's format went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FormatSet {
    Set,
    /// The sound output did not take it (or there is no primary buffer).
    Rejected(SoundError),
}

/// The wave format of the mode and `rate` (kept as `wave_format`), set on the primary buffer.
pub(super) fn set_primary_format(
    state: &AudioOwn,
    mode: SoundMode,
    rate: u32,
) -> Result<FormatSet, Refused> {
    let Some(primary) = state.vars().primary_buffer else {
        return Ok(FormatSet::Rejected(SoundError::NoSuchBuffer));
    };
    let format = crate::audio::describe_wave_format::wave_format(mode.bits(), rate)?;
    state.wave_format.set(format);
    Ok(
        match sound::set_format(
            primary,
            crate::audio::describe_wave_format::sound_format(&format),
        ) {
            Ok(()) => FormatSet::Set,
            Err(e) => FormatSet::Rejected(e),
        },
    )
}

/// With a sound device: the primary buffer is created, its volume kept; the format set; a master
/// volume past 0x40 becomes `volume_index` of the kept one; it is shown and set. The buffer, or
/// none for no sound device.
pub fn make_primary(audio: &crate::audio::own::AudioThread) -> Result<Option<Buffer>, Refused> {
    let state = &audio.state;
    if state.vars().device.is_none() {
        return Ok(None);
    }
    use rc2k_core::audio::device::master_volume;
    let primary = sound::create_primary_buffer();
    state.vars_mut().primary_buffer = Some(primary);
    state.vars_mut().primary_volume_kept = sound::volume(primary).ok();
    crate::audio::sound_device::set_primary_format(state, state.facts.sound_mode.get())?;
    let (volume, stored) = master_volume(state.settings.master_volume.load(Relaxed), || {
        // (A volume that was not kept is the loudest.)
        volume_index(state, state.vars().primary_volume_kept.unwrap_or(0))
    });
    if stored {
        state.settings.master_volume.store(volume, Relaxed);
    }
    audio.levels.general_volume.store(volume, Relaxed);
    crate::audio::set_master_volume::set_master_volume(state, volume);
    Ok(Some(primary))
}
