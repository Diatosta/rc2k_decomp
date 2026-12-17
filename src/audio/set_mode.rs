//! Command 5: the sound mode changed (menus <-> a race). "SAM:" and the mode are logged; streams
//! stopped, voices freed, the way closed, the primary released; the channels: 8 (0x10 in the
//! mixer mode); the sound device reopened, the primary made (either failing: opened mode 0, "SAM: FAIL"),
//! the way opened, a second's sleep, the primary played; "SAM: OK". Either way the window is
//! restored last.

use crate::audio::own::AudioThread;
use crate::errors::Refused;
use rc2k_core::audio::modes::SoundMode;

const SAM_TEXT: &std::ffi::CStr = c"SAM:";
const OK_TEXT: &std::ffi::CStr = c"SAM: OK";
const FAIL_TEXT: &std::ffi::CStr = c"SAM: FAIL";

pub fn set_mode(
    audio: &AudioThread,
    system: &'static crate::system::owner::System,
    mode: SoundMode,
) -> Result<(), Refused> {
    use crate::audio::mixer_set_up::{close_way, open_way};
    use crate::audio::sound_device as sd;
    sd::log_text(SAM_TEXT, false);
    sd::log_hex(mode.bits(), true);
    // Fixed: the streams are always stopped here ("Changing the sound mode leaves the music
    // playing", `wiki/playing/Fixed-bugs.md`).
    crate::audio::stop_streams::stop_streams(audio)?;
    crate::audio::free_voices::free_voices(audio)?;
    close_way(audio, audio.state.facts.sound_mode.get())?;
    sd::release_primary(&audio.state);
    audio.state.facts.sound_mode.set(mode);
    audio.state.vars_mut().channel_count = rc2k_core::audio::modes::channels(mode);
    sd::reopen_sound(&audio.state, system)?;
    let ok = crate::audio::primary::make_primary(audio)?.is_some();
    if ok {
        open_way(audio, audio.state.facts.sound_mode.get())?;
        // No pause before playing (the sound card of 1999 needed a second's wait on every start
        // and every change of the sound mode).
        crate::audio::thread_parts::play_primary(&audio.state);
        audio.state.vars_mut().opened_sound_mode = audio.state.facts.sound_mode.get();
        sd::log_text(OK_TEXT, true);
    } else {
        audio.state.vars_mut().opened_sound_mode = SoundMode::NONE;
        sd::log_text(FAIL_TEXT, true);
    }
    crate::system::restore_window::restore_window();
    Ok(())
}
