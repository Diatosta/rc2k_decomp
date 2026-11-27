//! The audio thread's own variables: what only the audio thread touches (its mixer, voice lists,
//! device objects, sample work buffers and set-up state), plain cells in a record the thread's
//! loop owns (`audio::thread::audio_thread` makes it, a test makes its own), so that the game's
//! thread cannot reach it. What both threads touch is `store::AudioShared`: settings and menus
//! written by the game thread and read by the audio thread, results written by the audio thread
//! and read by the game thread, and the set-up values read from the settings file before the audio
//! thread starts (that order is not enforced). `AudioOwn` reaches the shared part as a reference
//! and derefs to it.

use std::cell::{Ref, RefCell, RefMut};

use crate::audio::describe_wave_format::WaveFormat;
use crate::audio::make_buffer::BufferDescription;
use crate::audio::mixer::MIX_BUFFER_LEN;
use crate::audio::owner::Audio;
use crate::audio::sample_data::SampleData;
use crate::audio::samples::SampleFile;
use crate::audio::store::{AudioShared, CHANNEL_IDLE};
use crate::memory::plain_buffer::PlainBuffer;
use crate::memory::session::Plain;
use crate::memory::{MemoryList, PlainList};
use rc2k_core::audio::commands::SoundList;
use rc2k_core::audio::voices::MixerChannel;

/// The audio thread's plain values (what `AudioOwn` keeps besides its stores).
pub struct OwnValues {
    /// The clock reading of the audio thread's last turn.
    pub audio_turn_tick: rc2k_core::system::time::Millis,
    /// The mode DirectSound was opened with.
    pub opened_sound_mode: u32,
    /// 1 when 3D settings are waiting for the listener's commit.
    pub commit_3d: u32,
    /// The primary buffer's volume kept at start (1: none).
    pub primary_volume_kept: u32,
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
    /// The 0xC00 bytes a stream's file head is read into (an address; 0: not taken yet).
    pub stream_header: u32,
    /// The IDirectSound object (an address; 0: none).
    pub direct_sound: u32,
    /// The primary buffer.
    pub primary_buffer: u32,
    /// The 3D listener.
    pub sound_listener: u32,
    /// What `Lock` gives: two pointers and their sizes.
    pub locked_parts: [u32; 4],
    /// 65 volumes, -10000 .. 0 (signed).
    pub volume_table: [u32; 65],
    /// The voice manager's IKsPropertySet.
    pub voice_manager: u32,
    /// EAX's IKsPropertySet.
    pub eax_properties: u32,
    /// The room asked for (6 at start).
    pub eax_room: u32,
    /// The room set (6 at start).
    pub eax_room_set: u32,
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
    /// The 3D listener's interface id.
    pub iid_listener: PlainBuffer<16>,
    /// The 3D buffer's interface id.
    pub iid_sound_3d_buffer: PlainBuffer<16>,
    /// The property set's interface id.
    pub iid_property_set: PlainBuffer<16>,
    /// The primary buffer's `DSBCAPS` (its size in bytes in the third dword).
    pub primary_caps: PlainBuffer<20>,
    /// The `DSBUFFERDESC` a buffer is made with.
    pub buffer_description: Plain<BufferDescription>,
    /// The `WAVEFORMATEX` a buffer is made with.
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
            iid_listener: PlainBuffer::new([
                0x84, 0xfa, 0x9a, 0x27, 0x81, 0x49, 0xce, 0x11, 0xa5, 0x21, 0, 0x20, 0xaf, 0xb,
                0xe5, 0x60,
            ]),
            iid_sound_3d_buffer: PlainBuffer::new([
                0x86, 0xfa, 0x9a, 0x27, 0x81, 0x49, 0xce, 0x11, 0xa5, 0x21, 0, 0x20, 0xaf, 0xb,
                0xe5, 0x60,
            ]),
            iid_property_set: PlainBuffer::new([
                0x30, 0xac, 0xef, 0x31, 0x5c, 0x51, 0xd0, 0x11, 0xa9, 0xaa, 0, 0xaa, 0, 0x61, 0xbe,
                0x93,
            ]),
            primary_caps: PlainBuffer::new([0; 20]),
            buffer_description: Plain::new(BufferDescription {
                size: 0x0,
                flags: 0x0,
                bytes: 0x0,
                reserved: 0x0,
                format: 0x0,
            }),
            wave_format: Plain::new(WaveFormat {
                tag: 0x0,
                channels: 0x0,
                samples_per_second: 0x0,
                bytes_per_second: 0x0,
                block_align: 0x0,
                bits: 0x0,
                extra: 0x0,
            }),
            sample_data: SampleData::new(),
            mix: std::sync::Mutex::new([0; MIX_BUFFER_LEN as usize / 4]),
            mix_scratch: std::sync::Mutex::new(crate::audio::mixer::MixScratch::default()),
            values: RefCell::new(OwnValues {
                audio_turn_tick: rc2k_core::system::time::Millis::new(0),
                opened_sound_mode: 0,
                commit_3d: 0,
                primary_volume_kept: 0x1,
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
                stream_header: 0,
                direct_sound: 0,
                primary_buffer: 0,
                sound_listener: 0,
                locked_parts: [0; 4],
                volume_table: [
                    0xffffd8f0, 0xfffff1e4, 0xfffff43e, 0xfffff59e, 0xfffff698, 0xfffff75a,
                    0xfffff7f8, 0xfffff87e, 0xfffff8f2, 0xfffff958, 0xfffff9b4, 0xfffffa06,
                    0xfffffa52, 0xfffffa98, 0xfffffad8, 0xfffffb14, 0xfffffb4c, 0xfffffb81,
                    0xfffffbb2, 0xfffffbe1, 0xfffffc0e, 0xfffffc38, 0xfffffc62, 0xfffffc87,
                    0xfffffcac, 0xfffffcd0, 0xfffffcf2, 0xfffffd12, 0xfffffd32, 0xfffffd50,
                    0xfffffd6e, 0xfffffd8a, 0xfffffda6, 0xfffffdc1, 0xfffffddb, 0xfffffdf4,
                    0xfffffe0c, 0xfffffe24, 0xfffffe3b, 0xfffffe52, 0xfffffe68, 0xfffffe7d,
                    0xfffffe92, 0xfffffea7, 0xfffffebb, 0xfffffece, 0xfffffee0, 0xfffffef4,
                    0xffffff06, 0xffffff18, 0xffffff2a, 0xffffff3b, 0xffffff4c, 0xffffff5c,
                    0xffffff6c, 0xffffff7c, 0xffffff8c, 0xffffff9b, 0xffffffaa, 0xffffffb9,
                    0xffffffc8, 0xffffffd6, 0xffffffe4, 0xfffffff2, 0x0,
                ],
                voice_manager: 0,
                eax_properties: 0,
                eax_room: 0x6,
                eax_room_set: 0x6,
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
