//! The program's sound output: buffers of samples mixed by a small software mixer in SDL's audio
//! callback, on one SDL3 audio stream.
//!
//! The audio code works on buffers held by a `Buffer` handle: the primary one (where the game's
//! own mixer writes in the Dolby mode) and secondary ones (a voice's, a stream's), with duplicates
//! sharing their data. Every playing buffer is mixed: its data (8 or 16 bits, mono or stereo) at
//! its frequency, with its volume and pan, into 44100 Hz 16-bit stereo; the primary buffer too,
//! so the music (a secondary buffer) is heard in the Dolby mode as well (fixed bug: "No music in
//! races with the Dolby mode, and the Dolby mode's quieter, harsher effects"). The primary buffer's
//! volume is the whole output's. The secondary buffers play at `SECONDARY_GAIN`: the game's own
//! mixer leaves 12 dB of headroom, which would put the effects of the Dolby mode 12 dB below the
//! other modes'; the gain makes every mode, and the music beside the Dolby mode's effects, sound
//! alike. A buffer is placed between the speakers by its pan alone (plain stereo). A secondary
//! buffer is heard only while the window is in front (or the sound page's "sound when not in
//! front" is on).

use rc2k_core::audio::buffers::Ring;
use rc2k_core::math::portable;
use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};

pub use rc2k_core::audio::buffers::Buffer;

const OUT_RATE: u32 = 44100;

/// The most a volume slider holds (full volume).
pub const FULL_VOLUME: u32 = 0x40;

/// Whether the game's sounds go on while its window is not in front (the sound page's "sound when
/// not in front"; off, a secondary buffer goes quiet then).
pub static SOUND_IN_BACKGROUND: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The films' volume, 0 ..= `FULL_VOLUME` (the volume page's "film volume").
pub static FILM_VOLUME: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(FULL_VOLUME);

/// Why a sound call failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundError {
    /// SDL's audio cannot be started, or there is no playback device.
    NoDriver,
    /// The handle is of a buffer that is released (or never was).
    NoSuchBuffer,
    /// A format only the primary buffer takes, asked of a secondary one.
    NotThePrimaryBuffer,
    /// A format the output does not play.
    UnsupportedFormat,
    /// Bytes outside the buffer.
    OutsideBuffer,
}

impl std::fmt::Display for SoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SoundError::NoDriver => "no sound driver or device",
            SoundError::NoSuchBuffer => "no such buffer",
            SoundError::NotThePrimaryBuffer => "not the primary buffer",
            SoundError::UnsupportedFormat => "unsupported format",
            SoundError::OutsideBuffer => "bytes outside the buffer",
        })
    }
}

impl std::error::Error for SoundError {}

/// A sample format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub channels: u32,
    pub bits: u32,
    pub rate: u32,
}

impl Format {
    fn block(&self) -> u32 {
        (self.channels * self.bits / 8).max(1)
    }
}

/// The sound output opened: its device (SDL's playback stream) is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Device(());

/// What tells whether the game's window is in front.
type WindowInFront = Box<dyn Fn() -> bool + Send + Sync>;

/// A buffer's bytes, shared by a buffer and its duplicates; written through `write`.
type SoundData = Mutex<Vec<u8>>;

/// A buffer's bytes, a poisoned lock taken as it is.
fn bytes_of(data: &SoundData) -> std::sync::MutexGuard<'_, Vec<u8>> {
    data.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct Voice {
    data: Arc<SoundData>,
    bytes: u32,
    primary: bool,
    format: Format,
    /// 0: the format's.
    frequency: u32,
    /// In frames, with the fraction the stepping leaves.
    position: f64,
    playing: bool,
    looping: bool,
    /// Hundredths of a decibel, 0 the loudest.
    volume: i32,
    pan: i32,
}

/// The buffers by handle number, in that order: the mix adds the playing buffers in it, so the
/// same sounds mix to the same samples every run.
struct State {
    buffers: BTreeMap<u32, Voice>,
    next: u32,
    primary: Option<u32>,
    /// Set when the device is opened.
    window_in_front: Option<WindowInFront>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    // Taken even after a panic held it: the audio callback must not panic on it again.
    let mut s = STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    f(s.get_or_insert_with(|| State {
        buffers: BTreeMap::new(),
        next: 1,
        primary: None,
        window_in_front: None,
    }))
}

fn add(s: &mut State, voice: Voice) -> Buffer {
    let number = s.next;
    s.next += 1;
    s.buffers.insert(number, voice);
    Buffer::new(NonZeroU32::new(number).expect("handle numbers start at 1"))
}

fn buffer(s: &mut State, id: Buffer) -> Result<&mut Voice, SoundError> {
    s.buffers
        .get_mut(&id.number().get())
        .ok_or(SoundError::NoSuchBuffer)
}

/// The buffer `id` changed by `f`.
fn with_buffer(id: Buffer, f: impl FnOnce(&mut Voice)) -> Result<(), SoundError> {
    with(|s| {
        f(buffer(s, id)?);
        Ok(())
    })
}

/// A primary buffer's size for a format: a quarter of a second, whole frames.
fn primary_bytes(f: &Format) -> u32 {
    (f.rate * f.block() / 4) / f.block() * f.block()
}

/// A buffer of `bytes` in `format`, silent.
fn silent_voice(primary: bool, bytes: u32, format: Format) -> Voice {
    // A primary buffer's memory is the largest it can be, its formats changing.
    let room = if primary { 48000 * 4 } else { bytes as usize };
    Voice {
        data: Arc::new(Mutex::new(vec![silence(format); room.max(4)])),
        bytes,
        primary,
        format,
        frequency: 0,
        position: 0.0,
        playing: false,
        looping: false,
        volume: 0,
        pan: 0,
    }
}

/// The byte of silence in a format: the 8-bit one's 0x80 read as 16-bit is -32640, a jump to
/// near full scale (clicks at the opening).
fn silence(format: Format) -> u8 {
    if format.bits == 8 { 0x80 } else { 0 }
}

/// A primary buffer's format before the game sets one.
const PRIMARY_START_FORMAT: Format = Format {
    channels: 2,
    bits: 8,
    rate: 22050,
};

// ---- buffers ----

/// The primary buffer, a quarter second of 8-bit stereo at 22050 until its format is set.
pub fn create_primary_buffer() -> Buffer {
    with(|s| {
        let bytes = primary_bytes(&PRIMARY_START_FORMAT);
        let id = add(s, silent_voice(true, bytes, PRIMARY_START_FORMAT));
        s.primary = Some(id.number().get());
        id
    })
}

/// A secondary buffer `bytes` long in `format`.
pub fn create_buffer(bytes: u32, format: Format) -> Buffer {
    with(|s| add(s, silent_voice(false, bytes, format)))
}

/// A buffer sharing the source's data, stopped at its start.
pub fn duplicate_buffer(source: Buffer) -> Result<Buffer, SoundError> {
    with(|s| {
        let b = buffer(s, source)?;
        let copy = Voice {
            data: Arc::clone(&b.data),
            position: 0.0,
            playing: false,
            looping: false,
            ..*b
        };
        Ok(add(s, copy))
    })
}

/// The buffer gone (a handle of none is no error).
pub fn release(id: Buffer) {
    with(|s| {
        let number = id.number().get();
        if s.buffers.remove(&number).is_some() && s.primary == Some(number) {
            s.primary = None;
        }
    });
}

/// The buffer's length in bytes.
pub fn length(id: Buffer) -> Result<u32, SoundError> {
    with(|s| buffer(s, id).map(|b| b.bytes))
}

/// Where the buffer plays, in bytes from its start.
pub fn play_cursor(id: Buffer) -> Result<u32, SoundError> {
    with(|s| {
        let b = buffer(s, id)?;
        Ok((b.position as u32 * b.format.block()) % b.bytes.max(1))
    })
}

/// The buffer's volume, in hundredths of a decibel.
pub fn volume(id: Buffer) -> Result<i32, SoundError> {
    with(|s| buffer(s, id).map(|b| b.volume))
}

/// Whether the buffer plays (a buffer that is not there does not).
pub fn is_playing(id: Buffer) -> bool {
    with(|s| buffer(s, id).is_ok_and(|b| b.playing))
}

/// The two parts of `bytes` from `offset` round the buffer: the part to its end, and (when the
/// bytes go past it) the part from its start.
pub fn ring(id: Buffer, offset: u32, bytes: u32) -> Result<Ring, SoundError> {
    Ok(Ring::of(length(id)?, offset, bytes))
}

/// `f` on the bytes of `ring`'s two parts (the second empty for none), written into the buffer
/// itself. A ring that is not the buffer's is an error.
pub fn write<R>(
    id: Buffer,
    ring: Ring,
    f: impl FnOnce(&mut [u8], &mut [u8]) -> R,
) -> Result<R, SoundError> {
    with(|s| {
        let b = buffer(s, id)?;
        let mut data = bytes_of(&b.data);
        // The second part is the buffer's start, before the first.
        let (head, tail) = data
            .split_at_mut_checked(ring.start as usize)
            .ok_or(SoundError::OutsideBuffer)?;
        let first = tail
            .get_mut(..ring.first as usize)
            .ok_or(SoundError::OutsideBuffer)?;
        let second = head
            .get_mut(..ring.second as usize)
            .ok_or(SoundError::OutsideBuffer)?;
        Ok(f(first, second))
    })
}

/// Starts the buffer, once through or over and over (the primary buffer always loops).
pub fn play(id: Buffer, looping: bool) -> Result<(), SoundError> {
    with_buffer(id, |b| {
        b.playing = true;
        b.looping = looping || b.primary;
    })
}

/// Moves the play cursor to `at` bytes from the start.
pub fn set_play_cursor(id: Buffer, at: u32) -> Result<(), SoundError> {
    with_buffer(id, |b| b.position = (at / b.format.block()) as f64)
}

/// The primary buffer's format; its bytes silence in the new format.
pub fn set_format(id: Buffer, f: Format) -> Result<(), SoundError> {
    if f.rate == 0 || f.rate > 48000 || !matches!(f.bits, 8 | 16) || !matches!(f.channels, 1 | 2) {
        return Err(SoundError::UnsupportedFormat);
    }
    with(|s| {
        let b = buffer(s, id)?;
        if !b.primary {
            return Err(SoundError::NotThePrimaryBuffer);
        }
        bytes_of(&b.data).fill(silence(f));
        b.format = f;
        b.bytes = primary_bytes(&f);
        b.position = 0.0;
        crate::program_log::log(&format!(
            "platform_sound: the primary buffer's format: {} Hz, {} bits, {} channels",
            f.rate, f.bits, f.channels
        ));
        Ok(())
    })
}

/// The buffer's volume, in hundredths of a decibel (0 the loudest).
pub fn set_volume(id: Buffer, centibels: i32) -> Result<(), SoundError> {
    with_buffer(id, |b| b.volume = centibels)
}

/// The buffer's pan, in hundredths of a decibel: below 0 the right side is quieter, above 0 the
/// left.
pub fn set_pan(id: Buffer, centibels: i32) -> Result<(), SoundError> {
    with_buffer(id, |b| b.pan = centibels)
}

/// The buffer's playing rate (0: its format's).
pub fn set_frequency(id: Buffer, frequency: u32) -> Result<(), SoundError> {
    with_buffer(id, |b| b.frequency = frequency)
}

/// Stops the buffer where it is.
pub fn stop(id: Buffer) -> Result<(), SoundError> {
    with_buffer(id, |b| b.playing = false)
}

// ---- the mixer ----

/// Hundredths of a decibel to a gain.
fn gain(centibels: i32) -> f32 {
    portable::powf(10.0, centibels.clamp(-10000, 0) as f32 / 2000.0)
}

/// The secondary buffers' gain: a quarter (-12 dB), the level the game's own mixer gives
/// its channels at full volume (`volume * volume_factor` at most 0x1000, `>> 14`).
const SECONDARY_GAIN: f32 = 0.25;

/// One buffer added into `out` (stereo frames at `OUT_RATE`), its position moved on.
fn mix_into(b: &mut Voice, master: f32, out: &mut [f32]) {
    let f = b.format;
    let block = f.block() as usize;
    let frames = (b.bytes as usize / block).max(1);
    let rate = if b.frequency != 0 {
        b.frequency
    } else {
        f.rate
    };
    let step = rate as f64 / OUT_RATE as f64;
    let g = gain(b.volume) * master;
    let (left, right) = if b.pan < 0 {
        (g, g * gain(b.pan))
    } else {
        (g * gain(-b.pan), g)
    };
    let data = bytes_of(&b.data);
    let data: &[u8] = &data;
    let sample = |at: usize| -> f32 {
        if f.bits == 8 {
            (data[at] as f32 - 128.0) / 128.0
        } else {
            i16::from_le_bytes([data[at], data[at + 1]]) as f32 / 32768.0
        }
    };
    let bytes = (f.bits / 8) as usize;
    for frame in out.as_chunks_mut::<2>().0.iter_mut() {
        let mut at = b.position as usize;
        if at >= frames {
            if !b.looping {
                b.playing = false;
                b.position = 0.0;
                return;
            }
            b.position -= frames as f64 * (b.position / frames as f64).floor();
            at = b.position as usize;
        }
        // Linear between this frame and the next (the first again when looping, this
        // one at the end), as DirectSound's resampling.
        let next = if at + 1 < frames {
            at + 1
        } else if b.looping {
            0
        } else {
            at
        };
        let t = (b.position - at as f64) as f32;
        let both = |n: usize| {
            let first = n * block;
            let l = sample(first);
            let r = if f.channels == 2 {
                sample(first + bytes)
            } else {
                l
            };
            (l, r)
        };
        let ((l0, r0), (l1, r1)) = (both(at), both(next));
        frame[0] += (l0 + (l1 - l0) * t) * left;
        frame[1] += (r0 + (r1 - r0) * t) * right;
        b.position += step;
    }
}

/// Whether the audio callback has panicked: it gives silence from then on.
static FEED_PANICKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the device's callback plays silence because the sound is taken another way: the
/// audio thread mixes for a hash check (`set_silent_device`, first), or a render to a video takes
/// the sound frame by frame (second).
static SILENT_FOR_MIX_CHECK: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static SILENT_FOR_VIDEO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The device's callback plays silence while the audio thread mixes for the mix-hash check.
#[cfg(feature = "remote")]
pub fn set_silent_for_mix_check(silent: bool) {
    SILENT_FOR_MIX_CHECK.store(silent, std::sync::atomic::Ordering::Relaxed);
}

/// The device's callback plays silence while a render to a video takes the sound frame by frame.
pub fn set_silent_for_video(silent: bool) {
    SILENT_FOR_VIDEO.store(silent, std::sync::atomic::Ordering::Relaxed);
}

/// SDL's audio callback: the playing buffers mixed into what the stream wants (none when it
/// wants less than a frame).
fn feed(wanted: i32) -> Option<Vec<i16>> {
    use std::sync::atomic::Ordering::Relaxed;
    let frames = (wanted.max(0) / 4) as usize;
    if frames == 0 {
        return None;
    }
    // The mix-hash check mixes on the audio thread instead, and a render to a video takes its
    // sound frame by frame.
    if SILENT_FOR_MIX_CHECK.load(Relaxed) || SILENT_FOR_VIDEO.load(Relaxed) {
        return Some(vec![0i16; frames * 2]);
    }
    // A panic must not unwind into SDL (it would end the program, unreported).
    let mixed = if FEED_PANICKED.load(Relaxed) {
        None
    } else {
        std::panic::catch_unwind(|| mixed_frames(frames)).ok()
    };
    Some(mixed.unwrap_or_else(|| {
        if !FEED_PANICKED.swap(true, Relaxed) {
            crate::program_log::log(
                "platform_sound: the audio callback panicked: silence from now on",
            );
        }
        vec![0i16; frames * 2]
    }))
}

/// The playing buffers mixed into `frames` stereo frames for the device.
pub fn mixed_frames(frames: usize) -> Vec<i16> {
    use std::sync::atomic::Ordering::Relaxed;
    let mut out = vec![0f32; frames * 2];
    // While the window is not in front a secondary buffer plays on unheard (it goes quiet and
    // comes back with the focus).
    let mut unheard = Vec::new();
    with(|s| {
        // Before the device exists nothing plays; the window is then taken as in front.
        let focused = s.window_in_front.as_ref().is_none_or(|in_front| in_front())
            || SOUND_IN_BACKGROUND.load(Relaxed);
        let master = s
            .primary
            .and_then(|p| s.buffers.get(&p))
            .map_or(1.0, |b| gain(b.volume));
        for b in s.buffers.values_mut() {
            if b.playing {
                // The primary buffer's own volume is the master's; its data is not
                // scaled twice (nor given the secondary buffers' headroom, which the game's
                // mixer has written into it already).
                let m = if b.primary {
                    1.0
                } else {
                    master * SECONDARY_GAIN
                };
                if focused {
                    mix_into(b, m, &mut out);
                } else {
                    unheard.clear();
                    unheard.resize(out.len(), 0f32);
                    mix_into(b, m, &mut unheard);
                }
            }
        }
    });
    let pcm: Vec<i16> = out
        .iter()
        .map(|x| (x * 32767.0).clamp(-32768.0, 32767.0) as i16)
        .collect();
    crate::ffi::process::note_sound_peak(&pcm);
    pcm
}

static OPENED: Mutex<bool> = Mutex::new(false);

/// The sound output opened: SDL's audio the first time. `window_in_front` tells whether the
/// game's window is in front (a secondary buffer is heard only then).
pub fn open_device(
    window_in_front: impl Fn() -> bool + Send + Sync + 'static,
) -> Result<Device, SoundError> {
    with(|s| s.window_in_front = Some(Box::new(window_in_front)));
    let mut opened = OPENED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !*opened {
        match crate::ffi::sdl::start_audio_output(OUT_RATE, feed) {
            Ok(()) => {}
            Err(crate::ffi::sdl::AudioError::Init) => {
                crate::program_log::log("platform_sound: SDL audio cannot be started");
                return Err(SoundError::NoDriver);
            }
            Err(crate::ffi::sdl::AudioError::NoDevice) => {
                crate::program_log::log("platform_sound: no SDL audio device");
                return Err(SoundError::NoDriver);
            }
        }
        *opened = true;
    }
    Ok(Device(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_wrap_round_and_go_when_released() {
        let format = Format {
            channels: 2,
            bits: 16,
            rate: 22050,
        };
        let b = create_buffer(400, format);
        assert_eq!(length(b), Ok(400));
        // A write past the end goes round to the start.
        assert_eq!(set_play_cursor(b, 0), Ok(()));
        let ring = ring(b, 300, 200).unwrap();
        assert_eq!((ring.first, ring.second), (100, 100));
        assert_eq!(ring.start, 300);
        assert_eq!(play(b, true), Ok(()));
        assert!(is_playing(b));
        assert_eq!(stop(b), Ok(()));
        assert!(!is_playing(b));
        // A duplicate shares the data and goes on after the buffer it came from is released.
        let copy = duplicate_buffer(b).unwrap();
        assert_eq!(
            write(copy, ring, |first, second| (first.len(), second.len())),
            Ok((100, 100))
        );
        release(b);
        assert!(!is_playing(b));
        assert_eq!(duplicate_buffer(b).err(), Some(SoundError::NoSuchBuffer));
        assert_eq!(length(copy), Ok(400));
        release(copy);
        assert_eq!(length(copy), Err(SoundError::NoSuchBuffer));
    }

    #[test]
    fn only_the_primary_buffer_takes_a_format() {
        let format = Format {
            channels: 2,
            bits: 16,
            rate: 22050,
        };
        let secondary = create_buffer(400, format);
        assert_eq!(
            set_format(secondary, format),
            Err(SoundError::NotThePrimaryBuffer)
        );
        let primary = create_primary_buffer();
        assert_eq!(
            set_format(primary, Format { rate: 0, ..format }),
            Err(SoundError::UnsupportedFormat)
        );
        assert_eq!(set_format(primary, format), Ok(()));
        assert_eq!(length(primary), Ok(22048));
        release(primary);
        release(secondary);
    }

    const FROZEN_FRAMES: usize = 119262;
    const FROZEN_HASH: u64 = 7_208_301_624_166_046_625;

    /// Serialises the tests that play buffers: the mixer pulls every playing buffer there is.
    static PLAYING: Mutex<()> = Mutex::new(());

    use rc2k_core::checksum::{FNV1A_START, fnv1a_continue as fnv};

    /// A buffer of `bytes` filled with a fixed pseudo-random pattern (`seed`), made as the game
    /// does: created, written, the primary one given its format.
    fn filled(id: Buffer, seed: u32) -> Buffer {
        let bytes = length(id).unwrap();
        let ring = ring(id, 0, bytes).unwrap();
        write(id, ring, |first, _| {
            let mut x = seed;
            for byte in first.iter_mut() {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *byte = (x >> 24) as u8;
            }
        })
        .unwrap();
        id
    }

    fn filled_buffer(bytes: u32, format: Format, seed: u32) -> Buffer {
        filled(create_buffer(bytes, format), seed)
    }

    /// The buffers playing now, set going again by `resume`; the window taken as `in_front`.
    /// Other tests may leave buffers playing in the one global state: they are paused for the
    /// length of a test that mixes.
    fn pause_the_others(in_front: impl Fn() -> bool + Send + Sync + 'static) -> Vec<u32> {
        with(|s| {
            s.window_in_front = Some(Box::new(in_front));
            let mut paused = Vec::new();
            for (id, b) in &mut s.buffers {
                if b.playing {
                    b.playing = false;
                    paused.push(*id);
                }
            }
            paused
        })
    }

    fn resume(paused: Vec<u32>) {
        with(|s| {
            for id in paused {
                if let Some(b) = s.buffers.get_mut(&id) {
                    b.playing = true;
                }
            }
        });
    }

    /// Pulls the device mix in an odd schedule from six buffers (looped, resampled, a mono one,
    /// panned, one ending part-way through a pull, one stopped, the primary one with its volume
    /// as the master), of which `only` (or all) play. Returns the samples of each pull.
    fn pulled(only: Option<usize>) -> Vec<Vec<i16>> {
        let stereo16 = Format {
            channels: 2,
            bits: 16,
            rate: 22050,
        };
        let mono8 = Format {
            channels: 1,
            bits: 8,
            rate: 11025,
        };
        let mono16 = Format {
            channels: 1,
            bits: 16,
            rate: 8000,
        };
        let looped = filled_buffer(4000, stereo16, 1);
        set_volume(looped, -600).unwrap();
        let resampled = filled_buffer(300, mono8, 2);
        set_frequency(resampled, 33075).unwrap();
        set_pan(resampled, -1500).unwrap();
        set_volume(resampled, -200).unwrap();
        let plain = filled_buffer(1600, mono16, 3);
        let panned = filled_buffer(2000, stereo16, 4);
        set_pan(panned, 2500).unwrap();
        set_play_cursor(panned, 400).unwrap();
        let stopped = filled_buffer(800, stereo16, 5);
        let primary = create_primary_buffer();
        set_format(primary, stereo16).unwrap();
        filled(primary, 6);
        set_volume(primary, -300).unwrap();
        let all = [looped, resampled, plain, panned, stopped, primary];
        for (n, id) in all.into_iter().enumerate() {
            // The stopped one is played and stopped again; the others play looping or once.
            play(id, matches!(n, 0 | 2 | 4)).unwrap();
            if n == 4 || only.is_some_and(|only| only != n) {
                stop(id).unwrap();
            }
        }
        let out = [1usize, 7, 64, 1023, 333, 4096, 5, 2000, 12345, 3]
            .map(mixed_frames)
            .to_vec();
        for id in all {
            release(id);
        }
        out
    }

    /// Guards the sound the player hears. Each of six buffers (looped, resampled, a mono one,
    /// panned, ending part-way through a pull, stopped, the primary one as master volume) played
    /// alone and pulled in an odd schedule gives the frozen samples; all six together give the
    /// sum of the six, to within the rounding of the order they are added in (the buffers are
    /// added in the order of their handles, which differs from run to run of the test, so only the
    /// single-buffer samples are frozen exactly).
    #[test]
    fn the_device_mix_of_playing_buffers_is_frozen() {
        let _held = PLAYING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let foreign = pause_the_others(|| true);
        let solo: Vec<Vec<Vec<i16>>> = (0..6).map(|n| pulled(Some(n))).collect();
        let together = pulled(None);
        resume(foreign);
        let mut hash = FNV1A_START;
        let mut frames = 0;
        for run in &solo {
            for pull in run {
                frames += pull.len() / 2;
                let bytes: Vec<u8> = pull.iter().flat_map(|s| s.to_le_bytes()).collect();
                hash = fnv(hash, &bytes);
            }
        }
        assert_eq!((frames, hash), (FROZEN_FRAMES, FROZEN_HASH));
        // The mix of all of them is what the six give alone (every sample off a clip's edge).
        let mut compared = 0;
        for (n, pull) in together.iter().enumerate() {
            for (at, &mixed) in pull.iter().enumerate() {
                let sum: i32 = solo.iter().map(|run| i32::from(run[n][at])).sum();
                if sum.abs() < 30000 {
                    assert!((i32::from(mixed) - sum).abs() <= 6, "pull {n} sample {at}");
                    compared += 1;
                }
            }
        }
        assert!(compared > 30000, "{compared} samples compared");
    }

    /// A secondary buffer is heard only while the window is in front.
    #[test]
    fn a_secondary_buffer_is_silent_while_the_window_is_not_in_front() {
        static IN_FRONT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let _held = PLAYING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let format = Format {
            channels: 2,
            bits: 16,
            rate: 22050,
        };
        let foreign = pause_the_others(|| IN_FRONT.load(std::sync::atomic::Ordering::Relaxed));
        let heard = |in_front: bool| {
            IN_FRONT.store(in_front, std::sync::atomic::Ordering::Relaxed);
            let id = filled_buffer(4000, format, 7);
            play(id, true).unwrap();
            let pcm = mixed_frames(64);
            stop(id).unwrap();
            release(id);
            pcm.iter().any(|&sample| sample != 0)
        };
        assert!(!heard(false), "window behind");
        assert!(heard(true), "window in front");
        resume(foreign);
    }
}
