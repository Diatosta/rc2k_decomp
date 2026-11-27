//! The audio thread's own variables: what only the audio thread touches (its mixer, voice lists,
//! device objects, sample work buffers and set-up state), plain cells in a record the thread's
//! loop owns (`audio::thread::audio_thread` makes it, a test makes its own), so that the game's
//! thread cannot reach it. What both threads touch is `store::AudioShared`: settings and menus
//! written by the game thread and read by the audio thread, results written by the audio thread
//! and read by the game thread, and the set-up values read from the settings file before the audio
//! thread starts (that order is not enforced). `AudioOwn` reaches the shared part as a reference
//! and derefs to it.

use std::cell::{Ref, RefCell, RefMut};

use crate::audio::mixer::MIX_BUFFER_LEN;
use crate::audio::owner::Audio;
use crate::audio::sample_data::SampleData;
use crate::audio::samples::SampleFile;
use crate::audio::store::{AudioShared, CHANNEL_IDLE};
use crate::memory::plain_buffer::PlainBuffer;
use crate::memory::session::Plain;
use crate::memory::{MemoryList, PlainList};
use crate::platform::sound::{Buffer, Device};
use rc2k_core::audio::commands::SoundList;
use rc2k_core::audio::samples::WaveFormat;
use rc2k_core::audio::voices::MixerChannel;

/// The audio thread's plain values (what `AudioOwn` keeps besides its stores).
pub struct OwnValues {
    /// The clock reading of the audio thread's last turn.
    pub audio_turn_tick: rc2k_core::system::time::Millis,
    /// The mode the sound device was opened with.
    pub opened_sound_mode: u32,
    /// The primary buffer's volume (hundredths of a decibel) kept when it was made, to put back
    /// when it is given up.
    pub primary_volume_kept: Option<i32>,
    /// {format flag, bits} twice: 0x10 eight bits, 0x20 sixteen.
    pub sample_bits_flags: [u32; 4],
    /// {format flag, channels} twice: 0x100 mono, 0x200 stereo.
    pub sample_channel_flags: [u32; 4],
    /// The first voice on the playing list (an address; 0: none).
    pub playing_voices: u32,
    /// The first voice on the stopping list.
    pub stopping_voices: u32,
    /// The mixer's channels (8 at start).
    pub channel_count: u32,
    /// The mixer's rate (the primary buffer's).
    pub mix_rate: u32,
    /// The primary buffer's bytes.
    pub primary_size: u32,
    /// The most a turn mixes, 40 ms of bytes.
    pub mix_most: u32,
    /// Bytes to frames (a shift).
    pub mix_shift: u32,
    /// The primary buffer's play cursor.
    pub play_cursor: u32,
    /// The mixer's write place.
    pub write_cursor: u32,
    /// The work buffer for reading samples (an address).
    pub sample_buffer: u32,
    /// Its bytes.
    pub sample_buffer_size: u32,
    /// 0x40, the volume factor a sample record's `volume_factor` points at.
    pub unit_volume_factor: u32,
    /// The tune played when the music stops.
    pub next_tune: u32,
    /// Whether the 0xC00 bytes a stream's file head is read into are taken yet.
    pub stream_header_taken: bool,
    /// The sound device, while it is open.
    pub device: Option<Device>,
    /// The primary buffer, while there is one.
    pub primary_buffer: Option<Buffer>,
    /// 65 volumes, -10000 .. 0 (hundredths of a decibel).
    pub volume_table: [i32; 65],
}

/// The variables only the audio thread touches (`AudioThread`'s, made by the thread's own loop).
pub struct AudioOwn {
    /// The shared part, which `AudioOwn` reaches as a reference (and derefs to).
    shared: &'static AudioShared,
    /// The samples' memory (a `MemoryList`).
    pub sample_memory: PlainList,
    /// The mixer's channels.
    pub channels: [Plain<MixerChannel>; 16],
    /// The work buffer's memory (a `MemoryList`).
    pub sample_buffer_memory: PlainList,
    /// What the last sample file read held.
    pub sample_file: Plain<SampleFile>,
    /// The sound list loaded (command 3), none after it is freed.
    pub sound_list_loaded: Plain<Option<SoundList>>,
    /// `;3files\music\00.wav`, the tune's two digits are put at byte 14.
    pub music_path: PlainBuffer<24>,
    /// The header's memory (a `MemoryList`).
    pub stream_header_memory: PlainList,
    /// The wave format the primary buffer was last given.
    pub wave_format: Plain<WaveFormat>,
    /// The sounds' sample bytes: the work buffer, the stream's header and the kept samples.
    pub sample_data: SampleData,
    /// The mixing buffer: a turn's left and right dwords, from `mix_channels` to `write_mix`.
    pub mix: std::sync::Mutex<[i32; MIX_BUFFER_LEN as usize / 4]>,
    /// The channel lists `mix_channels` builds each turn, kept between turns.
    pub mix_scratch: std::sync::Mutex<crate::audio::mixer::MixScratch>,
    /// The values only the audio thread reads and writes, each borrow lasting one statement.
    pub values: RefCell<OwnValues>,
}

impl AudioOwn {
    pub fn new(shared: &'static AudioShared) -> Self {
        AudioOwn {
            shared,
            sample_memory: PlainList::new(MemoryList {
                head: 0x0,
                total: 0x0,
                cursor: 0x0,
                remaining: 0x0,
            }),
            channels: [const { Plain::new(CHANNEL_IDLE) }; 16],
            sample_buffer_memory: PlainList::new(MemoryList {
                head: 0x0,
                total: 0x0,
                cursor: 0x0,
                remaining: 0x0,
            }),
            sample_file: Plain::new(SampleFile {
                data: 0x0,
                length: 0x0,
                format: 0x0,
                channels: 0x0,
                rate: 0x0,
                bits: 0x0,
                frame_bytes: 0x0,
                frames: 0x0,
            }),
            sound_list_loaded: Plain::new(None),
            music_path: PlainBuffer::new([
                0x3b, 0x33, 0x66, 0x69, 0x6c, 0x65, 0x73, 0x5c, 0x6d, 0x75, 0x73, 0x69, 0x63, 0x5c,
                0x30, 0x30, 0x2e, 0x77, 0x61, 0x76, 0, 0, 0, 0,
            ]),
            stream_header_memory: PlainList::new(MemoryList {
                head: 0x0,
                total: 0x0,
                cursor: 0x0,
                remaining: 0x0,
            }),
            wave_format: Plain::new(WaveFormat::default()),
            sample_data: SampleData::new(),
            mix: std::sync::Mutex::new([0; MIX_BUFFER_LEN as usize / 4]),
            mix_scratch: std::sync::Mutex::new(crate::audio::mixer::MixScratch::default()),
            values: RefCell::new(OwnValues {
                audio_turn_tick: rc2k_core::system::time::Millis::new(0),
                opened_sound_mode: 0,
                primary_volume_kept: None,
                sample_bits_flags: [0x10, 0x8, 0x20, 0x10],
                sample_channel_flags: [0x100, 0x1, 0x200, 0x2],
                playing_voices: 0,
                stopping_voices: 0,
                channel_count: 0x8,
                mix_rate: 0,
                primary_size: 0x2000,
                mix_most: 0x1000,
                mix_shift: 0,
                play_cursor: 0,
                write_cursor: 0,
                sample_buffer: 0,
                sample_buffer_size: 0,
                unit_volume_factor: 0x40,
                next_tune: 0,
                stream_header_taken: false,
                device: None,
                primary_buffer: None,
                volume_table: [
                    -10000, -3612, -3010, -2658, -2408, -2214, -2056, -1922, -1806, -1704, -1612,
                    -1530, -1454, -1384, -1320, -1260, -1204, -1151, -1102, -1055, -1010, -968,
                    -926, -889, -852, -816, -782, -750, -718, -688, -658, -630, -602, -575, -549,
                    -524, -500, -476, -453, -430, -408, -387, -366, -345, -325, -306, -288, -268,
                    -250, -232, -214, -197, -180, -164, -148, -132, -116, -101, -86, -71, -56, -42,
                    -28, -14, 0,
                ],
            }),
        }
    }
}

impl AudioOwn {
    /// The plain values, to read: no write borrow may be held.
    pub fn vars(&self) -> Ref<'_, OwnValues> {
        self.values.borrow()
    }

    /// The plain values, to write: no other borrow may be held.
    pub fn vars_mut(&self) -> RefMut<'_, OwnValues> {
        self.values.borrow_mut()
    }
}

impl std::ops::Deref for AudioOwn {
    type Target = AudioShared;

    fn deref(&self) -> &AudioShared {
        self.shared
    }
}

/// What the audio thread works with: its own variables (`state`, which derefs to the shared ones)
/// and the rest of the audio owner (the commands, the sample records and names, the levels), which
/// `AudioThread` derefs to. Made by the thread's loop (`audio::thread`).
pub struct AudioThread {
    pub state: AudioOwn,
    owner: &'static Audio,
}

impl AudioThread {
    pub fn new(owner: &'static Audio) -> Self {
        AudioThread {
            state: AudioOwn::new(&owner.state),
            owner,
        }
    }
}

impl std::ops::Deref for AudioThread {
    type Target = Audio;

    fn deref(&self) -> &Audio {
        self.owner
    }
}
