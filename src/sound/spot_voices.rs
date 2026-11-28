//! The shared spots' voices: `SpotVoices.voices[0][0]`, 0x48 voices of 0x50 bytes, which
//! `sound::spot_sounds` keeps in step with the spots the race frame shares each frame (0x14 bytes
//! each: an id, the place, the kind 1 .. 0x15; `race::share_sound_spots`).
//!
//! A voice's fields are named in `rc2k_core::sound::spot_voices::Voice`.

use rc2k_core::sound::spot_voices::Voice;

pub(super) const VOICE_COUNT: u32 = 0x48;
pub const MOST_SPOTS: u32 = 36;
pub const MOST_KIND: u32 = 0x15;

/// A copy of the voices, for the core's rules to work on.
pub(super) fn load_voices(sound: &crate::sound::owner::Sound) -> [Voice; VOICE_COUNT as usize] {
    *sound.race.spot_voices.get().voices.borrow()
}

/// The voices stored back.
pub(super) fn store_voices(
    sound: &crate::sound::owner::Sound,
    voices: &[Voice; VOICE_COUNT as usize],
) {
    *sound.race.spot_voices.get().voices.borrow_mut() = *voices;
}

/// The scratch dword (1000.0, then the last distance x 1000) when a distance was worked out.
pub(super) fn store_scratch(
    trail: &rc2k_core::sound::spot_voices::Trail,
    system: &crate::system::owner::System,
) {
    if let Some(d) = trail.last_distance {
        system.machine().scratch.set(d);
    }
}
