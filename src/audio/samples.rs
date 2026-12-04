//! Loading a sound's sample. `audio::read_sample` reads a file into the work buffer (the setting
//! times 0x400 bytes, else 0x400) and leaves what it found in `SampleFile`. A voice is then filled
//! from it, or from the voice it shares data with; the data is prepared in place for the sound
//! mode's quality and copied to the samples' memory. The bytes are Rust's (`audio::sample_data`):
//! `SampleFile::data` and a voice's `data` are ids there. The format word: 0x10 eight bits, 0x20
//! sixteen; 0x100 mono, 0x200 stereo; the low four bits how many times the data was halved (the
//! frequency is shifted right by them).

use crate::audio::own::{AudioOwn, AudioThread};
use crate::audio::voices::*;
use crate::errors::Refused;
use crate::memory::session::Plain;
use rc2k_core::audio::modes::{OWN_BUFFERS, SoundMode};
use rc2k_core::audio::samples::Parsed;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SampleFile {
    /// The data's id (`audio::sample_data`).
    pub data: u32,
    pub length: u32,
    pub format: u32,
    pub channels: u32,
    pub rate: u32,
    pub bits: u32,
    pub frame_bytes: u32,
    pub frames: u32,
}

crate::memory::cells::plain_record!(SampleFile = 0x20);
const _: () = assert!(std::mem::size_of::<SampleFile>() == 0x20);

/// What reading a sample file came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleRead {
    /// A sample the mixer can play.
    Found,
    /// The file could not be read (missing, or not readable).
    FileUnreadable,
    /// The file holds nothing the mixer can play.
    NotASample,
}

/// Reads and parses a sample file into `buffer`. The data's id goes in `out`.
pub(super) fn read_sample(
    state: &AudioOwn,
    path: &[u8],
    buffer: crate::audio::sample_data::Buffer,
    size: u32,
    out: &Plain<SampleFile>,
) -> Result<SampleRead, Refused> {
    let data = &state.sample_data;
    let mut file = out.get();
    let f = &mut file;
    let answer = (|| {
        f.channels = 1;
        f.rate = 0x5622;
        f.bits = 16;
        let read = data.with_buffer(buffer, |b| {
            let into = b.get_mut(..size as usize).ok_or(crate::errors::BadInput(
                "a sample buffer smaller than its size",
            ))?;
            crate::files::read_file::read_file_into(path, into, 0)
        })?;
        if !read.ok {
            return Ok(SampleRead::FileUnreadable);
        }
        let mut core = rc2k_core::audio::samples::SampleFile {
            data: data.offset(f.data).unwrap_or(0),
            length: f.length,
            format: f.format,
            channels: f.channels,
            rate: f.rate,
            bits: f.bits,
            frame_bytes: f.frame_bytes,
            frames: f.frames,
        };
        let found = data.with_buffer(buffer, |file| {
            rc2k_core::audio::samples::parse(
                &&*file,
                read.bytes_read.unwrap_or(0),
                &mut core,
                &rc2k_core::audio::samples::BITS_BY_FLAG,
                &rc2k_core::audio::samples::CHANNELS_BY_FLAG,
            )
        });
        let found = found?;
        *f = SampleFile {
            data: data.in_buffer(buffer, core.data),
            length: core.length,
            format: core.format,
            channels: core.channels,
            rate: core.rate,
            bits: core.bits,
            frame_bytes: core.frame_bytes,
            frames: core.frames,
        };
        Ok(match found {
            Parsed::Usable => SampleRead::Found,
            Parsed::Unusable => SampleRead::NotASample,
        })
    })();
    out.set(file);
    answer
}

/// The game's: the work buffer and the sample file.
pub(super) fn read_sample_into_work(state: &AudioOwn, path: &[u8]) -> Result<SampleRead, Refused> {
    read_sample(
        state,
        path,
        crate::audio::sample_data::Buffer::Work,
        state.vars().sample_buffer_size,
        &state.sample_file,
    )
}

/// The voice of `count` from `voices` whose `data_key` is the record's (0: none).
pub(super) fn find_shared_voice(audio: &AudioThread, record: &SampleRecord, count: u32) -> u32 {
    rc2k_core::audio::voices::find_shared(
        &mut GamePool::new(audio),
        count,
        crate::audio::voices::voice_id,
        record.data_key,
    )
    .unwrap_or(0)
}

/// `audio::fill_voice`: the voice `at` for the record (`record` its sample record), from the sample
/// file or, with `shared`, from that voice.
pub fn fill_voice(
    audio: &AudioThread,
    at: u32,
    record: SampleRecord,
    shared: u32,
    file: &SampleFile,
    sound_mode: SoundMode,
) -> Result<(), Refused> {
    let from_file = rc2k_core::audio::voices::FileSample {
        data: file.data,
        length: file.length,
        format: file.format,
        frames: file.frames,
        rate: file.rate,
    };
    rc2k_core::audio::voices::fill_voice(
        &mut GamePool::new(audio),
        at,
        &record,
        shared,
        &from_file,
        sound_mode.contains(OWN_BUFFERS),
        |level| crate::audio::sample_records::volume_level(audio, level),
    )?;
    Ok(())
}

/// `audio::sample_mode`: the mode a voice's sample is prepared for.
pub fn sample_mode(mode: SoundMode, record: Option<&SampleRecord>) -> u32 {
    rc2k_core::audio::samples::sample_mode(mode, record.map(|r| (r.number, r.group)))
}

/// `audio::prepare_sample`: the voice's data, in place, scaled by `scale` / 64, halved until its
/// shift is the mode's, and made eight bits if the mode asks.
pub fn prepare_sample(state: &AudioOwn, v: &mut Voice, mode: u32) -> Result<(), Refused> {
    if v.data == 0 || v.length == 0 || v.data_key == 0 {
        return Ok(());
    }
    let mut shape = rc2k_core::audio::samples::Shape {
        length: v.length,
        format: v.format,
        frames: v.frames,
        scale: v.scale,
        own_frequency: v.own_frequency,
    };
    // The data's `length` bytes worked on in place (the loops stay inside them).
    state.sample_data.with_data(v.data, |bytes| {
        let mut data = bytes
            .get_mut(..v.length as usize)
            .ok_or(crate::errors::BadInput("a sample longer than its memory"))?;
        rc2k_core::audio::samples::prepare(&mut shape, mode, &mut data)
            .map_err(crate::errors::BadInput::from)
    })??;
    v.length = shape.length;
    v.format = shape.format;
    v.frames = shape.frames;
    Ok(())
}
