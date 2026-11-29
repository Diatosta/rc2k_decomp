//! `sound::play_sound`: sends the audio thread a sound to play (command 1).
//!
//! Nothing while sounds are held back (`AudioSettings.sounds_held_back` is set;
//! `sound::hold_sounds_back` sets it, `sound::let_sounds_play` clears it). The command carries the
//! sound's volume, its pan between left and right and its rate; a sound has no place of its own to
//! send.

use crate::audio::owner::Audio;
use crate::sound::queue::send_command_in;
use rc2k_core::audio::commands::{Command, Start};

/// `sound` at `volume` and `rate`, panned by `pan`.
pub fn play_sound_in(audio: &Audio, sound: u32, volume: u32, rate: u32, pan: u32) {
    if audio.state.settings.sounds_held_back.is_set() {
        return;
    }
    send_command_in(
        audio,
        Command::Start(Start::from_words(sound, volume, pan, rate)),
    );
}
