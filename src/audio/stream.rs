//! The music stream: a WAV file played through a looping sound buffer that is refilled from
//! the file each turn. Two players share the code (the sound stream, command 9, and the music
//! stream, command 0xB). `audio::start_stream` reads the file's head, opens the file at its data,
//! makes a buffer of `bytes` and plays it looping, with the write place `step` ahead of the play
//! cursor. `audio::feed_stream` writes into the buffer what the play cursor has moved over since
//! the last turn (at most `step`), read from the file; after the file's end, silence, `tail`
//! bytes of it, then the player stops.

use crate::audio::buffer_play::LogFailure;
use crate::audio::own::AudioOwn;
use crate::audio::samples::SampleRead;
use crate::errors::{BadInput, Refused};
use crate::platform::sound;
use rc2k_core::audio::streams::{Started, WHOLE_FILE};

pub const HEADER_LEN: u32 = 0xC00;

/// The stream player over the game's files.
pub type AudioStream = rc2k_core::audio::streams::AudioStream<crate::files::handle::FileId>;

fn volume_of(state: &AudioOwn, index: u32) -> Result<i32, Refused> {
    Ok(rc2k_core::audio::levels::stream_volume(index, |n| {
        crate::audio::buffer_settings::volumes(state, n)
    })?)
}

/// What `fill_stream_part` did: `None`, nothing (no place or no bytes); else the bytes read and
/// whether the rest was filled with silence.
pub type Filled = Option<(u32, bool)>;

/// `into`'s bytes (a locked part's) filled from the file's data; what is not there becomes silence (0, or
/// 0x80 for eight bits), and a read that found nothing uses up `tail` (the player stops when it
/// goes below 0). An empty `into` is no part.
fn fill_stream_part(s: &mut AudioStream, into: &mut [u8]) -> Filled {
    if into.is_empty() {
        return None;
    }
    let wanted = s.take(into.len() as u32) as usize;
    let read = s.file.map_or(0, |file| {
        crate::files::handle::read_slice(file, &mut into[..wanted]).0
    });
    let Some(quiet) = s.after_read(into.len() as u32, read) else {
        return Some((read, false));
    };
    into[read as usize..].fill(quiet);
    Some((read, true))
}

/// The bytes of a part `fill_stream_part` wrote.
fn written(filled: Filled, bytes: usize) -> usize {
    match filled {
        None => 0,
        Some((read, false)) => read as usize,
        Some((_, true)) => bytes,
    }
}

/// Not playing; the buffer stopped and released; the file closed.
pub fn stop_stream(s: &mut AudioStream) -> Result<(), Refused> {
    let (buffer, file) = s.stop();
    if let Some(b) = buffer {
        sound::stop(b).log_failure("stopping a stream's buffer");
        sound::release(b);
    }
    if let Some(f) = file {
        crate::files::handle::close(f);
    }
    Ok(())
}

/// The player's buffer (a player asked to act on its buffer has one).
fn buffer_of(s: &AudioStream) -> Result<sound::Buffer, Refused> {
    s.buffer
        .ok_or_else(|| BadInput("a stream without its buffer").into())
}

/// The player's volume given to its buffer.
pub(super) fn set_stream_volume(state: &AudioOwn, s: &AudioStream) -> Result<(), Refused> {
    let b = buffer_of(s)?;
    let v = volume_of(state, s.volume)?;
    sound::set_volume(b, v).log_failure("setting a stream's volume");
    Ok(())
}

/// The file whose name `path` reads (when it gets there) opened and played. Whether the player
/// stopped instead.
pub fn start_stream(
    state: &AudioOwn,
    s: &mut AudioStream,
    path: impl FnOnce() -> Result<Vec<u8>, crate::errors::BadInput>,
) -> Result<Started, Refused> {
    use crate::audio::describe_wave_format::{sound_format, wave_format};
    // Checked before anything is done: the volume it sets.
    let volume = volume_of(state, s.volume)?;
    let failed = |s: &mut AudioStream| stop_stream(s).map(|()| Started::NotStarted);
    if state.vars().device.is_none() {
        return failed(s);
    }
    // The header's buffer: Rust's (`audio::sample_data`), taken once and counted as the game's
    // block was.
    use crate::audio::sample_data::Buffer;
    let data = &state.sample_data;
    if !state.vars().stream_header_taken {
        data.take(Buffer::Header, HEADER_LEN);
        crate::memory::count_owned(&state.stream_header_memory, HEADER_LEN);
        state.vars_mut().stream_header_taken = true;
    }
    data.with_buffer(Buffer::Header, |b| b[..HEADER_LEN as usize].fill(0));
    let path_text = path()?;
    if crate::audio::samples::read_sample(
        state,
        &path_text,
        Buffer::Header,
        HEADER_LEN,
        &state.sample_file,
    )? != SampleRead::Found
    {
        return failed(s);
    }
    let Some(h) = crate::files::handle::open_by_mode(&path_text, 0)? else {
        return failed(s);
    };
    s.file = Some(h);
    let f = state.sample_file.get();
    let data_at = data.offset(f.data)?;
    crate::files::handle::seek(h, data_at as i32, 0);
    let format = wave_format(f.format, f.rate)?;
    let buffer = sound::create_buffer(s.bytes, sound_format(&format));
    s.buffer = Some(buffer);
    sound::set_volume(buffer, volume).log_failure("setting a stream's volume");
    let length = data.with_buffer(Buffer::Header, |b| {
        rc2k_core::audio::samples::stream_data_length(&b[..HEADER_LEN as usize], data_at)
    });
    s.start_ring(f.format, length.unwrap_or(WHOLE_FILE));
    let played = sound::play(buffer, true);
    played.log_failure("playing a stream");
    if played.is_err() {
        return failed(s);
    }
    s.playing = true;
    Ok(Started::Playing)
}

/// The bytes the play cursor moved over refilled, written into the buffer. Whether the player
/// stopped instead.
pub fn feed_stream(s: &mut AudioStream) -> Result<Started, Refused> {
    let failed = |s: &mut AudioStream| stop_stream(s).map(|()| Started::NotStarted);
    let Some(b) = s.buffer else {
        return failed(s);
    };
    let Ok(cursor) = sound::play_cursor(b) else {
        return failed(s);
    };
    let Some(moved) = s.moved(cursor) else {
        return Ok(Started::Playing);
    };
    let Ok(ring) = sound::ring(b, s.write_at, moved) else {
        return failed(s);
    };
    s.advance(moved);
    // The parts read outside the buffer's lock, then copied in as far as they were written (a short
    // read without silence leaves the rest as it was).
    let mut first = vec![0; ring.first as usize];
    let mut second = vec![0; ring.second as usize];
    let first_written = written(fill_stream_part(s, &mut first), first.len());
    let second_written = written(fill_stream_part(s, &mut second), second.len());
    let copied = sound::write(b, ring, |a, c| {
        a[..first_written].copy_from_slice(&first[..first_written]);
        c[..second_written].copy_from_slice(&second[..second_written]);
    });
    if copied.is_err() {
        return failed(s);
    }
    Ok(Started::Playing)
}
