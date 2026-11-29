//! A voice's sound buffer: the decisions taken around its calls. The calls themselves stay the
//! platform's.

use super::modes::{MIXER, SoundMode};
use super::voices::{Voice, VoiceKind};
use std::num::NonZeroU32;
use std::ops::Range;

/// A sound buffer of the platform's sound output, by its handle: made and released by the
/// platform (`platform::sound`), held by a voice or a stream while it has one. (A voice is a
/// plain record shared between threads: an `Option<Buffer>` takes any four bytes, 0 for none.)
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Buffer(NonZeroU32);

impl Buffer {
    /// The handle with `number`; only the sound output makes buffers, and so handles.
    pub const fn new(number: NonZeroU32) -> Self {
        Buffer(number)
    }

    /// The handle's number.
    pub const fn number(self) -> NonZeroU32 {
        self.0
    }
}

/// Whether `audio::play_buffer` plays the voice's buffer over and over (a voice of the looping
/// kind).
pub fn plays_looping(v: &Voice) -> bool {
    v.kind == VoiceKind::Looping
}

/// `audio::fill_buffer`: only a voice with a buffer of its own (none shared) is filled.
pub fn fills(v: &Voice) -> bool {
    v.buffer.is_some() && v.source == 0
}

/// Bytes round a ring buffer: from `start` to the buffer's end (`first`), then, when they go past
/// it, on from the buffer's start (`second`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ring {
    pub start: u32,
    pub first: u32,
    pub second: u32,
}

impl Ring {
    /// `bytes` (at most the buffer's `size`) from `offset` (taken round the buffer).
    pub fn of(size: u32, offset: u32, bytes: u32) -> Self {
        let size = size.max(1);
        let bytes = bytes.min(size);
        let start = offset % size;
        let first = bytes.min(size - start);
        Ring {
            start,
            first,
            second: bytes - first,
        }
    }

    /// The bytes of a voice's sample data a whole buffer from its start takes into each part:
    /// the first part's, then the second's (on from where the first ended) when there is one.
    pub fn data_ranges(&self) -> (Range<u32>, Option<Range<u32>>) {
        (
            0..self.first,
            (self.second != 0).then_some(self.first..self.first + self.second),
        )
    }
}

/// `audio::keep_sample`: only a voice with data, a length and a `data_key` has its data
/// copied to the samples' memory.
pub fn keeps_sample(v: &Voice) -> bool {
    v.data != 0 && v.length != 0 && v.data_key != 0
}

/// `audio::close_primary_mixer`: the primary buffer made again only in the mixer's mode
/// with a sound device (`device_open` asked only in that mode).
pub fn remakes_primary(mode: SoundMode, device_open: impl FnOnce() -> bool) -> bool {
    mode.contains(MIXER) && device_open()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::modes::OWN_BUFFERS;
    use crate::audio::voices::VoiceState;

    #[test]
    fn leaves() {
        let mut v = Voice::default();
        assert_eq!((plays_looping(&v), fills(&v)), (false, false));
        v.kind = VoiceKind::Looping;
        v.state = VoiceState::Sounding;
        v.buffer = Some(Buffer::new(NonZeroU32::new(5).unwrap()));
        assert_eq!((plays_looping(&v), fills(&v)), (true, true));
        v.source = 3;
        assert!(!fills(&v) && !keeps_sample(&v));
        assert!(!remakes_primary(OWN_BUFFERS, || unreachable!()));
        assert!(remakes_primary(MIXER, || true) && !remakes_primary(MIXER, || false));
    }

    #[test]
    fn a_ring_goes_round_the_buffer() {
        let ring = |size, offset, bytes| Ring::of(size, offset, bytes);
        // Inside the buffer.
        assert_eq!(
            ring(400, 100, 50),
            Ring {
                start: 100,
                first: 50,
                second: 0
            }
        );
        // Past the end: on from the start.
        assert_eq!(
            ring(400, 300, 200),
            Ring {
                start: 300,
                first: 100,
                second: 100
            }
        );
        // An offset past the buffer goes round; more bytes than the buffer are cut to it.
        assert_eq!(
            ring(400, 1000, 900),
            Ring {
                start: 200,
                first: 200,
                second: 200
            }
        );
        assert_eq!(
            ring(0, 5, 5),
            Ring {
                start: 0,
                first: 1,
                second: 0
            }
        );
        assert_eq!(Ring::of(400, 0, 400).data_ranges(), (0..400, None));
        assert_eq!(
            Ring::of(400, 300, 200).data_ranges(),
            (0..100, Some(100..200))
        );
    }
}
