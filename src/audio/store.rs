//! The audio variables both the game's thread and the audio thread touch (`AudioShared`): the
//! sound mode and volumes, the voices, the two stream players, the quality modes and the audio
//! options the advanced page edits, the settings read from the file, `tune_turn`. The rest (the mixer's channels and cursors, sample file and
//! buffers, the device objects and ids, the voice lists) is the audio thread's own,
//! `audio::own::AudioOwn`. The sample records are in `audio::sample_records`.
//!
//! The records the core works on (`Voice`, `MixerChannel`, `AudioStream`, `MemoryList`,
//! `AudioOptions`, `SampleFile`) are plain structs held in `Shared`, copied out and in or borrowed
//! whole; the scalars of `AudioShared` are atomic cells with relaxed loads and stores. Gaps (bytes
//! the code never names) are kept as `_gap_XXXX` buffers. The commands the game sends the audio
//! thread wait in a locked queue (`sound::queue`).

use crate::memory::session::{Dword, Flag, Shared};
use rc2k_core::audio::modes::{AudioChoices, AudioOptions};
use rc2k_core::audio::streams::AudioStream;
use rc2k_core::audio::voices::{MixerChannel, VOICES, Voice};
use std::sync::Mutex;

/// The audio settings: set by the game's thread (the settings file, the command line, the menus,
/// the saved options) and read by the audio thread at its start and each turn.
pub struct AudioSettings {
    /// The sound mode of each quality (0x212, 0x222, 0x221, 0x220), the advanced page's first
    /// choice picks one.
    ///
    /// Threads: the mode choice (`choose_modes`) reads it, on the audio thread at start and
    /// from the advanced page.
    pub quality_modes: [Dword; 4],
    /// No sound (the `noaudio` / `nosound` settings and `-a`; the audio thread sets it when it
    /// ends).
    ///
    /// Threads: the game thread sets it (settings, command line, start-up checks); the audio
    /// thread reads it and sets it when it ends; the command queue reads it.
    pub no_audio: Flag,
    /// The mode for the menus (saved in `var\ral.dat`).
    ///
    /// Threads: the game thread sets it (settings, saves); the audio thread reads it at start
    /// and per turn.
    pub menu_sound_mode: Dword,
    /// The mode for the races (saved in `var\ral.dat`).
    ///
    /// Threads: the game thread sets and reads it (settings, saves, race sound set-up); the
    /// audio thread reads it at start.
    pub race_sound_mode: Dword,
    /// The mixing rate in Hz (`audiobasefreq`, 0xAC44 = 44100).
    ///
    /// Threads: the game thread sets it (settings); the audio thread reads it at start and in
    /// the device set-up.
    pub mix_rate: Dword,
    /// The master volume, 0 ..= 0x40 (saved in `var\ral.dat`).
    ///
    /// Threads: the game thread sets it (menus, race, saves); the audio thread reads it for the
    /// master volume command.
    pub master_volume: Dword,
    /// The work buffer's KB (`wavheapsize`).
    ///
    /// Threads: the game thread sets it (settings); the audio thread reads it when it starts.
    pub sample_buffer_kb: Dword,
    /// No music (`nomusic`).
    ///
    /// Threads: the game thread sets it (settings); the audio thread reads it in the stream
    /// commands.
    pub no_music: Flag,
    /// Sounds held back: the game's thread plays none while it is set.
    ///
    /// Threads: the game thread.
    pub sounds_held_back: Flag,
    /// Which of tunes 10 .. 15 the next tune 0xA is (0 .. 5), kept in `var\ral.dat`; the audio
    /// thread's music command steps it, the game's thread loads and saves it.
    pub tune_turn: Dword,
}

/// What the audio thread says of itself, for the game's thread (the debug page, the remote driver,
/// the sounds' choice of a way).
pub struct AudioFacts {
    /// The mode's bits (`rc2k_core::audio::modes`: own buffers, the game's mixer ..) the thread
    /// works in.
    ///
    /// Threads: the audio thread sets it and reads it everywhere in the sound code; the game
    /// thread reads it (sounds, debug pages).
    pub sound_mode: Dword,
    /// The voices made so far.
    ///
    /// Threads: the audio thread; the game thread reads it for the debug page.
    pub voice_count: Dword,
    /// The channels held by voices.
    ///
    /// Threads: the audio thread sets it; the debug page and the remote driver read it.
    pub channels_used: Dword,
}

/// The audio variables both the game's thread and the audio thread touch.
pub struct AudioShared {
    pub settings: AudioSettings,
    pub facts: AudioFacts,
    /// The pool of voices (`audio::voices::Voice`).
    ///
    /// Threads: the audio thread (mixing, commands); the game thread reaches them only through
    /// the commands it queues.
    pub voices: [Shared<Voice>; VOICES as usize],
    /// The sound stream's player (command 9).
    ///
    /// Threads: the audio thread plays it; the game thread reads whether it plays.
    pub sound_stream: StreamSlot,
    /// The music's player (command 0xB).
    ///
    /// Threads: the audio thread plays it; the game thread reads and sets its volume.
    pub music_stream: StreamSlot,
    /// The advanced page's choices.
    ///
    /// Threads: the game thread edits it (menus, settings page); the audio thread reads it when
    /// it chooses modes.
    pub audio_options: Shared<AudioOptions>,
}

/// A stream player's record, shared by the audio thread (which plays it) and the game thread (which
/// reads whether it plays and its volume): copied out and in whole, each under the lock for the
/// copy only.
pub struct StreamSlot(Mutex<AudioStream>);

impl StreamSlot {
    pub const fn new(stream: AudioStream) -> Self {
        Self(Mutex::new(stream))
    }

    fn locked(&self) -> std::sync::MutexGuard<'_, AudioStream> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A copy of the record.
    pub fn get(&self) -> AudioStream {
        *self.locked()
    }

    pub fn set(&self, stream: AudioStream) {
        *self.locked() = stream;
    }

    /// The record changed by `change`, under the lock.
    pub fn update(&self, change: impl FnOnce(&mut AudioStream)) {
        change(&mut self.locked());
    }
}

/// A voice as the image holds all of them: free (sound -2), 44100 Hz, scale 0x40.
const VOICE_FREE: Voice = Voice {
    flags: 0x0,
    sound: 0xfffffffe,
    buffer: None,
    data_key: 0x0,
    source: 0x0,
    next_copy: 0x0,
    data: 0x0,
    length: 0x0,
    own_frequency: 0xac44,
    format: 0x0,
    frames: 0x0,
    scale: 0x40,
    priority: 0x0,
    kind: 0x0,
    state: 0x0,
    dirty: 0x0,
    channel: 0x0,
    next: 0x0,
    volume_factor: 0x40,
    volume: 0x40,
    pan: 0x0,
    pan_sign: 0x0,
    frequency: 0xac44,
};
/// A mixer channel as the image holds all of them (a 1.0 as the first of `gap_20`).
pub(super) const CHANNEL_IDLE: MixerChannel = MixerChannel {
    used: 0x0,
    gap_4: [0x0, 0x0],
    voice: 0x0,
    format: 0x0,
    data: 0x0,
    length: 0x0,
    kind: 0x0,
    gap_20: [0x3f800000, 0x0, 0x0],
    position: 0x0,
    position_fraction: 0x0,
    step: 0x0,
    step_fraction: 0x0,
    left: 0x0,
    right: 0x0,
    padding_after_right: [0x0, 0x0, 0x0, 0x0, 0x0],
};

impl AudioShared {
    pub const fn new() -> Self {
        AudioShared {
            settings: AudioSettings {
                quality_modes: [
                    Dword::new(0x212),
                    Dword::new(0x222),
                    Dword::new(0x221),
                    Dword::new(0x220),
                ],
                no_audio: Flag::new(false),
                menu_sound_mode: Dword::new(0),
                race_sound_mode: Dword::new(0),
                mix_rate: Dword::new(0xac44),
                master_volume: Dword::new(0x41),
                sample_buffer_kb: Dword::new(0x400),
                no_music: Flag::new(false),
                sounds_held_back: Flag::new(false),
                tune_turn: Dword::new(0),
            },
            facts: AudioFacts {
                sound_mode: Dword::new(0),
                voice_count: Dword::new(0),
                channels_used: Dword::new(0),
            },
            voices: [const { Shared::new(VOICE_FREE) }; VOICES as usize],
            sound_stream: StreamSlot::new(AudioStream {
                playing: false,
                volume: 0x40,
                buffer: None,
                open: false,
                file: 0x0,
                play_cursor: 0x0,
                write_at: 0x0,
                format: 0x0,
                bytes: 0x10000,
                step: 0x8000,
                tail: 0x8000,
            }),
            music_stream: StreamSlot::new(AudioStream {
                playing: false,
                volume: 0x40,
                buffer: None,
                open: false,
                file: 0x0,
                play_cursor: 0x0,
                write_at: 0x0,
                format: 0x0,
                bytes: 0x10000,
                step: 0x8000,
                tail: 0x8000,
            }),
            audio_options: Shared::new(AudioOptions {
                kept: 0,
                choice: AudioChoices {
                    quality: 2,
                    channels: 0,
                    dolby: 0,
                },
                applied: AudioChoices {
                    quality: 2,
                    channels: 0,
                    dolby: 0,
                },
            }),
        }
    }
}
