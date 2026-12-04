//! Probes the sound device at the audio thread's start and chooses the two sound modes:
//! the device opened; unless that fails, the primary made and the way opened and closed again.
//! Not opened: both modes 0. Unless both modes are
//! kept, both are the menus' mode. Then `audio::choose_modes`, "AUD: Using modes" logged and the
//! device closed.

use crate::audio::own::AudioThread;
use crate::errors::Refused;
use rc2k_core::audio::modes::SoundMode;

const USING_MODES_TEXT: &std::ffi::CStr = c"AUD: Using modes";

/// Whether the probe left a race mode to play in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Started {
    Sound,
    /// No race mode: the audio thread has nothing to do.
    NoSound,
}

pub fn start(
    audio: &AudioThread,
    system: &'static crate::system::owner::System,
) -> Result<Started, Refused> {
    use crate::audio::sound_device as sd;
    use rc2k_core::audio::device::modes_kept;
    use rc2k_core::audio::modes::MENU_MODE;
    audio.state.facts.sound_mode.set(MENU_MODE);
    let mut to_log = false;
    if sd::open_sound(&audio.state, system)?.is_none() {
        audio.state.settings.menu_sound_mode.set(SoundMode::NONE);
        audio.state.settings.race_sound_mode.set(SoundMode::NONE);
        to_log = true;
    } else {
        crate::audio::primary::make_primary(audio)?;
        crate::audio::mixer_set_up::open_way(audio, audio.state.facts.sound_mode.get())?;
        crate::audio::mixer_set_up::close_way(audio, audio.state.facts.sound_mode.get())?;
        sd::release_primary(&audio.state);
    }
    if !to_log {
        if !modes_kept(audio.state.settings.race_sound_mode.get(), || {
            audio.state.settings.menu_sound_mode.get()
        }) {
            audio.state.settings.menu_sound_mode.set(MENU_MODE);
            audio.state.settings.race_sound_mode.set(MENU_MODE);
        }
        crate::audio::choose_modes::in_game(audio, &mut crate::audio::choose_modes::real_log)?;
    }
    sd::log_text(USING_MODES_TEXT, false);
    sd::log_hex(audio.state.settings.menu_sound_mode.get().bits(), false);
    sd::log_hex(audio.state.settings.race_sound_mode.get().bits(), true);
    sd::close_sound(&audio.state);
    audio.state.facts.sound_mode.set(SoundMode::NONE);
    Ok(if audio.state.settings.race_sound_mode.get().is_some() {
        Started::Sound
    } else {
        Started::NoSound
    })
}
