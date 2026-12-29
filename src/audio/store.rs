//! The audio variables both the game's thread and the audio thread touch (`AudioShared`): the
//! sound mode and volumes, the two stream players, the audio options the advanced page edits, the
//! settings read from the file, `tune_turn`. The rest (the voices, the mixer's channels and
//! cursors, sample file and buffers, the device objects and ids, the voice lists) is the audio
//! thread's own, `audio::own::AudioOwn`. The sample records are in `audio::sample_records`.
//!
//! The stream players are records in a locked slot, copied out and in; the audio options are a
//! plain record in `Shared`; the scalars of `AudioShared` are atomic cells with relaxed loads and
//! stores. The commands the game sends the audio thread wait in a locked queue (`sound::queue`).

use crate::audio::stream::AudioStream;
use crate::memory::session::Flag;
use crate::memory::shared_record::SharedRecord;
use rc2k_core::audio::modes::{AudioChoices, AudioOptions, SoundMode};
use rc2k_core::audio::voices::{Dirty, MixerChannel, Voice, VoiceKind, VoiceState};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// A sound mode shared between threads: an atomic word read and written whole (the options file
/// holds it as a number: `bits`).
pub struct ModeCell(AtomicU32);

impl ModeCell {
    pub const fn new(mode: SoundMode) -> Self {
        Self(AtomicU32::new(mode.bits()))
    }

    pub fn get(&self) -> SoundMode {
        SoundMode::from_bits(self.0.load(Relaxed))
    }

    pub fn set(&self, mode: SoundMode) {
        self.0.store(mode.bits(), Relaxed);
    }

    /// The mode's number, as the options file holds it.
    pub fn bits(&self) -> u32 {
        self.0.load(Relaxed)
    }

    /// The mode from the options file's number.
    pub fn set_bits(&self, bits: u32) {
        self.0.store(bits, Relaxed);
    }
}

/// The audio settings: set by the game's thread (the settings file, the command line, the menus,
/// the saved options) and read by the audio thread at its start and each turn.
pub struct AudioSettings {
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
    pub menu_sound_mode: ModeCell,
    /// The mode for the races (saved in `var\ral.dat`).
    ///
    /// Threads: the game thread sets and reads it (settings, saves, race sound set-up); the
    /// audio thread reads it at start.
    pub race_sound_mode: ModeCell,
    /// The mixing rate in Hz (`audiobasefreq`, 0xAC44 = 44100).
    ///
    /// Threads: the game thread sets it (settings); the audio thread reads it at start and in
    /// the device set-up.
    pub mix_rate: AtomicU32,
    /// The master volume, 0 ..= 0x40 (saved in `var\ral.dat`).
    ///
    /// Threads: the game thread sets it (menus, race, saves); the audio thread reads it for the
    /// master volume command.
    pub master_volume: AtomicU32,
    /// The work buffer's KB (`wavheapsize`).
    ///
    /// Threads: the game thread sets it (settings); the audio thread reads it when it starts.
    pub sample_buffer_kb: AtomicU32,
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
    pub tune_turn: AtomicU32,
}

/// What the audio thread says of itself, for the game's thread (the debug page, the remote driver,
/// the sounds' choice of a way).
pub struct AudioFacts {
    /// The mode's bits (`rc2k_core::audio::modes`: own buffers, the game's mixer ..) the thread
    /// works in.
    ///
    /// Threads: the audio thread sets it and reads it everywhere in the sound code; the game
    /// thread reads it (sounds, debug pages).
    pub sound_mode: ModeCell,
    /// The voices made so far.
    ///
    /// Threads: the audio thread; the game thread reads it for the debug page.
    pub voice_count: AtomicU32,
    /// The channels held by voices.
    ///
    /// Threads: the audio thread sets it; the debug page and the remote driver read it.
    pub channels_used: AtomicU32,
}

/// The audio variables both the game's thread and the audio thread touch.
pub struct AudioShared {
    pub settings: AudioSettings,
    pub facts: AudioFacts,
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
    pub audio_options: SharedRecord<AudioOptions>,
}

/// A stream player's record: the audio thread plays it, the game thread reads whether it plays and
/// its volume.
pub type StreamSlot = SharedRecord<AudioStream>;

/// A voice not in use: free (sound -2), 44100 Hz, scale 0x40.
pub(super) const VOICE_FREE: Voice = Voice {
    way: None,
    loaded: false,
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
    kind: VoiceKind::Overlapping,
    state: VoiceState::Free,
    dirty: Dirty::NONE,
    channel: 0x0,
    next: 0x0,
    volume_factor: 0x40,
    volume: 0x40,
    pan: 0x0,
    pan_sign: 0x0,
    frequency: 0xac44,
};
/// A mixer channel not in use (a 1.0 as the first of `gap_20`).
pub(super) const CHANNEL_IDLE: MixerChannel = MixerChannel {
    used: false,
    gap_4: [0x0, 0x0],
    voice: 0x0,
    format: 0x0,
    data: 0x0,
    length: 0x0,
    kind: VoiceKind::Overlapping,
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
                no_audio: Flag::new(false),
                menu_sound_mode: ModeCell::new(SoundMode::NONE),
                race_sound_mode: ModeCell::new(SoundMode::NONE),
                mix_rate: AtomicU32::new(0xac44),
                master_volume: AtomicU32::new(0x41),
                sample_buffer_kb: AtomicU32::new(0x400),
                no_music: Flag::new(false),
                sounds_held_back: Flag::new(false),
                tune_turn: AtomicU32::new(0),
            },
            facts: AudioFacts {
                sound_mode: ModeCell::new(SoundMode::NONE),
                voice_count: AtomicU32::new(0),
                channels_used: AtomicU32::new(0),
            },
            sound_stream: StreamSlot::new(AudioStream {
                playing: false,
                volume: 0x40,
                buffer: None,
                file: None,
                play_cursor: 0x0,
                write_at: 0x0,
                format: 0x0,
                bytes: 0x10000,
                step: 0x8000,
                tail: 0x8000,
                left: 0,
            }),
            music_stream: StreamSlot::new(AudioStream {
                playing: false,
                volume: 0x40,
                buffer: None,
                file: None,
                play_cursor: 0x0,
                write_at: 0x0,
                format: 0x0,
                bytes: 0x10000,
                step: 0x8000,
                tail: 0x8000,
                left: 0,
            }),
            audio_options: SharedRecord::new(AudioOptions {
                kept: false,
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
