//! Probes the sound device at the audio thread's start and chooses the two sound modes:
//! DirectSound opened and its caps read; unless that fails or the caps say emulated, the primary
//! made and the way opened and closed again. Not opened: both modes 0. Unless both modes are
//! kept, both are the menus' mode. Then `audio::choose_modes`, "AUD: Using modes" logged and the
//! device closed.

use crate::audio::own::AudioThread;
use crate::errors::Refused;

const USING_MODES_TEXT: &std::ffi::CStr = c"AUD: Using modes";

/// False when there is no race mode.
pub fn start(
    audio: &AudioThread,
    system: &'static crate::system::owner::System,
) -> Result<bool, Refused> {
    use crate::audio::sound_device as sd;
    use rc2k_core::audio::device::{CAPS_EMULATED, modes_kept};
    use rc2k_core::audio::modes::MENU_MODE;
    audio.state.sound_mode.set(MENU_MODE);
    let mut to_log = false;
    if !sd::open_sound_with_direct_sound(&audio.state, system, 0)? {
        audio.state.menu_sound_mode.set(0);
        audio.state.race_sound_mode.set(0);
        to_log = true;
    } else {
        sd::read_caps(&audio.state)?;
        if audio.state.sound_caps.get().flags & CAPS_EMULATED == 0 {
            crate::audio::primary::make_primary(audio)?;
            crate::audio::mixer_set_up::open_way(audio, system, audio.state.sound_mode.get())?;
            crate::audio::mixer_set_up::close_way(audio, system, audio.state.sound_mode.get())?;
            sd::release_primary(&audio.state);
        }
    }
    if !to_log {
        if !modes_kept(audio.state.race_sound_mode.get(), || {
            audio.state.menu_sound_mode.get()
        }) {
            audio.state.menu_sound_mode.set(MENU_MODE);
            audio.state.race_sound_mode.set(MENU_MODE);
        }
        crate::audio::choose_modes::in_game(audio, &mut crate::audio::choose_modes::real_log)?;
    }
    sd::log_text(USING_MODES_TEXT, false);
    sd::log_hex(audio.state.menu_sound_mode.get(), false);
    sd::log_hex(audio.state.race_sound_mode.get(), true);
    sd::close_sound(&audio.state, system)?;
    audio.state.sound_mode.set(0);
    Ok(audio.state.race_sound_mode.get() >= 1)
}
