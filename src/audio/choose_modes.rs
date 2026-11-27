//! Chooses the two sound modes (menu and race) from the advanced audio screen's options. The first
//! call fills the options from the race mode (the quality: the first of three quality modes whose
//! low byte the mode has, else 3); later calls apply the choices (quality, channels, Dolby), then
//! build the race mode. "AUD: New modes" and both modes are logged. Refuses a quality past the
//! quality modes.

use crate::audio::owner::Audio;
use crate::audio::store::AudioShared;
use crate::errors::Refused;

const NEW_MODES_TEXT: &std::ffi::CStr = c"AUD: New modes";

/// The sound modes of the four qualities.
fn quality_modes(state: &AudioShared) -> [u32; 4] {
    state
        .settings
        .quality_modes
        .each_ref()
        .map(crate::memory::session::Dword::get)
}

/// The log calls: the text, the menu mode (hex8), the race mode (hex8 with a line's end).
pub type Log<'a> = &'a mut dyn FnMut(rc2k_core::audio::modes::Logged);

/// On the game's variables, logging with `log`.
pub fn in_game(audio: &Audio, log: Log) -> Result<(), Refused> {
    let state = &audio.state;
    let mut o = state.audio_options.get();
    let (mut race, mut menu) = (
        state.settings.race_sound_mode.get(),
        state.settings.menu_sound_mode.get(),
    );
    let done = rc2k_core::audio::modes::choose_modes(
        &mut o,
        &mut race,
        &mut menu,
        &quality_modes(state),
        log,
    );
    state.audio_options.set(o);
    state.settings.race_sound_mode.set(race);
    state.settings.menu_sound_mode.set(menu);
    Ok(done?)
}

pub fn real_log(l: rc2k_core::audio::modes::Logged) {
    use crate::audio::sound_device::{log_hex, log_text};
    use rc2k_core::audio::modes::Logged;
    match l {
        Logged::NewModes => log_text(NEW_MODES_TEXT, false),
        Logged::Menu(m) => log_hex(m, false),
        Logged::Race(m) => log_hex(m, true),
    }
}
