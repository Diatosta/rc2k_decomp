//! The menu's background kept on the GPU. `gfx::copy_picture_to_surface` notes which picture
//! buffer (and which state of it) is the background instead of copying it onto the canvas; the
//! GPU backend draws it under the canvas at the frame's first flush and uploads it only when the
//! picture buffer has changed, so the canvas holds the foreground alone. A background covers the
//! whole screen: whatever was drawn before it in the frame (noted quads, canvas pixels) is
//! dropped, and the background is again the first thing under what follows.

use super::Target;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// A background waiting for the next flush.
pub enum Pending {
    /// Picture buffer `handle` as it is at change counter `generation` (`gfx::picture::
    /// generation`).
    Buffer { handle: u32, generation: u64 },
    /// Pixels kept as they were when the background was noted: a picture buffer that changed
    /// before the flush.
    Copy(Vec<u8>),
    /// The loading picture rescaled to the screen (`gfx::rescale_to_surface`): the pixels are
    /// shared with the rescale's result, and `generation` names that result, so the GPU uploads
    /// them only when a new rescale has made other pixels.
    Rescaled {
        generation: u64,
        pixels: std::sync::Arc<Vec<u8>>,
    },
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

/// What a GPU's retained background texture holds, so that the next frame's background that is
/// the same is not uploaded again.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// A picture buffer at a change counter.
    Buffer { handle: u32, generation: u64 },
    /// The loading picture's rescale, by its generation.
    Rescaled { generation: u64 },
}

/// A background's pixels: the screen's rows, shared with where they came from when that is
/// not a picture buffer (which may change).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pixels: std::sync::Arc<Vec<u8>>,
    /// The screen's rows, `bytes` of the pixels.
    bytes: usize,
}

impl Picture {
    const SMALLER_THAN_THE_SCREEN: &'static str =
        "the background's picture is smaller than the screen";

    /// `pixels`' first `bytes`, when it has that many.
    pub(super) fn of(pixels: std::sync::Arc<Vec<u8>>, bytes: usize) -> Result<Picture, String> {
        if pixels.len() < bytes {
            return Err(Self::SMALLER_THAN_THE_SCREEN.into());
        }
        Ok(Picture { pixels, bytes })
    }

    /// The screen's rows.
    pub fn rows(&self) -> &[u8] {
        &self.pixels[..self.bytes]
    }
}

/// What `bring_up` did with a background.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Brought {
    /// The texture did not hold the picture: it is to be sent.
    pub uploaded: bool,
    /// The picture, when it is to be sent or the caller asked to keep it.
    pub picture: Option<Picture>,
}

/// Brings the noted background `pending` up to a retained texture of `bytes` bytes (the
/// screen's rows) that holds `held`: when it does not already hold the same picture, the
/// picture is handed back to send and `held` becomes it. With `keep`, the picture is handed
/// back whether or not it is to be sent.
pub(super) fn bring_up(
    pending: Pending,
    held: &mut Option<Held>,
    bytes: usize,
    buffers: &crate::gfx::picture::PictureBuffers,
    keep: bool,
) -> Result<Brought, String> {
    let (now, uploaded, picture) = match pending {
        Pending::Buffer { handle, generation } => {
            let now = Held::Buffer { handle, generation };
            let uploaded = *held != Some(now);
            let picture = (uploaded || keep)
                .then(|| {
                    let rows = crate::gfx::picture::with_buffer_unchanged(buffers, handle, |b| {
                        b.get(..bytes).map(<[u8]>::to_vec)
                    })
                    .map_err(|e| e.0.to_string())?
                    .ok_or(Picture::SMALLER_THAN_THE_SCREEN)?;
                    Picture::of(std::sync::Arc::new(rows), bytes)
                })
                .transpose()?;
            (Some(now), uploaded, picture)
        }
        Pending::Copy(picture) => (
            None,
            true,
            Some(Picture::of(std::sync::Arc::new(picture), bytes)?),
        ),
        Pending::Rescaled { generation, pixels } => {
            let now = Held::Rescaled { generation };
            let uploaded = *held != Some(now);
            let picture = (uploaded || keep)
                .then(|| Picture::of(pixels, bytes))
                .transpose()?;
            (Some(now), uploaded, picture)
        }
    };
    if uploaded {
        *held = now;
    }
    Ok(Brought { uploaded, picture })
}

/// The noted background, taken and brought up as `bring_up` does (the picture buffers are the
/// game's); `None` when none was noted.
pub(super) fn bring_up_noted(
    held: &mut Option<Held>,
    bytes: usize,
    keep: bool,
) -> Result<Option<Brought>, String> {
    let Some(pending) = take() else {
        return Ok(None);
    };
    let buffers = crate::draw_calls::handles::handles().pictures;
    bring_up(pending, held, bytes, buffers, keep).map(Some)
}

/// Whether a background was noted since the last frame's end check (`recorded_this_frame`).
static RECORDED: AtomicBool = AtomicBool::new(false);

/// Notes picture buffer `handle` as the frame's background, for the GPU to draw under the canvas.
/// False when the caller must copy it onto the canvas as before: no GPU backend, a canvas that is
/// not 32-bit rows of exactly the screen's width, or a buffer too small for it.
pub fn defer(buffers: &crate::gfx::picture::PictureBuffers, target: &Target, handle: u32) -> bool {
    use crate::gfx::picture;
    defer_with(target, || {
        let (Some(generation), Ok(len)) = (
            picture::generation(buffers, handle),
            picture::with_buffer_unchanged(buffers, handle, <[u8]>::len),
        ) else {
            return None;
        };
        (len >= target.width * target.height * 4).then_some(Pending::Buffer { handle, generation })
    })
}

/// Notes `pixels` (the screen's rows, `height` of them, 32-bit and without gaps) as the frame's
/// background, as `defer` does for a picture buffer: the loading picture, drawn once rescaled.
/// `generation` is the rescale's number (`gfx::rescale_to_surface::Rescaled::generation`): the
/// same number means the same pixels.
pub fn defer_pixels(target: &Target, generation: u64, pixels: &std::sync::Arc<Vec<u8>>) -> bool {
    defer_with(target, || {
        (pixels.len() >= target.width * target.height * 4).then(|| Pending::Rescaled {
            generation,
            pixels: std::sync::Arc::clone(pixels),
        })
    })
}

/// Notes the background `source` gives, when the GPU can keep it for `target`.
fn defer_with(target: &Target, source: impl FnOnce() -> Option<Pending>) -> bool {
    if !super::gpu_frame::started() || target.bits != 32 || target.pitch != target.width * 4 {
        return false;
    }
    let Some(held) = crate::gfx::locked_pixels::bytes_of(target.pixels) else {
        return false;
    };
    let Some(written) = held.any_row_written(target.pitch) else {
        return false;
    };
    let Some(background) = source() else {
        return false;
    };
    // What the frame drew before is under the picture: quads noted so far are dropped, and the
    // canvas, which holds either the last frame's picture (which the GPU does not need) or
    // foreground drawn this frame, is blanked: the frame is the GPU's from here, with a canvas
    // that has written nothing yet.
    let holds = super::gpu_frame::holds_frame();
    if holds {
        super::gpu_frame::drop_noted_2d();
    }
    if written || !holds {
        target.with_canvas(super::canvas_rows::mark_unwritten);
        held.take_written_rows(target.pitch);
    }
    super::gpu_frame::set_holds_frame(true);
    *PENDING.lock().unwrap() = Some(background);
    RECORDED.store(true, Relaxed);
    true
}

/// The noted background, taken: the flush draws it now.
pub fn take() -> Option<Pending> {
    PENDING.lock().unwrap().take()
}

/// The noted background dropped (the canvas is written over it, or the GPU is given up).
#[cfg_attr(
    handheld,
    allow(dead_code, reason = "the handheld's GPU is never given up")
)]
pub fn clear() {
    *PENDING.lock().unwrap() = None;
}

/// Whether a background was noted since the last call: a menu frame with one stays on the GPU
/// even with no 3D in it.
pub(super) fn recorded_this_frame() -> bool {
    RECORDED.swap(false, Relaxed)
}

/// Picture buffer `handle` is about to change (or go): a noted background that names it takes
/// the bytes first (`bytes` as they are now).
pub fn before_change(handle: u32, bytes: &[u8]) {
    let mut pending = PENDING.lock().unwrap();
    if matches!(*pending, Some(Pending::Buffer { handle: noted, .. }) if noted == handle) {
        *pending = Some(Pending::Copy(bytes.to_vec()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `bring_up`, asking for the picture only when it is to be sent.
    fn bring_up_sent(
        pending: Pending,
        held: &mut Option<Held>,
        bytes: usize,
        buffers: &crate::gfx::picture::PictureBuffers,
    ) -> Result<Brought, String> {
        bring_up(pending, held, bytes, buffers, false)
    }

    /// The bytes of a brought-up picture, `None` when none came.
    fn rows_of(brought: &Brought) -> Option<Vec<u8>> {
        brought.picture.as_ref().map(|p| p.rows().to_vec())
    }

    #[test]
    fn a_background_is_uploaded_only_when_the_texture_does_not_hold_it() {
        use crate::gfx::picture;
        let _lock = crate::test_support::test_lock();
        let figures = crate::memory::figures();
        let memory = crate::memory::PlainList::empty();
        let buffers = &picture::PictureBuffers::new();
        let n = picture::take(buffers, picture::Buffer::Key, &memory, 0x100).unwrap();
        picture::write_bytes(buffers, n, 0, &[7]).unwrap();
        let mut held = None;
        let buffer = |generation| Pending::Buffer {
            handle: n,
            generation,
        };
        let first = picture::generation(buffers, n).unwrap();
        let brought = bring_up_sent(buffer(first), &mut held, 8, buffers).unwrap();
        assert!(brought.uploaded);
        assert_eq!(rows_of(&brought), Some(vec![7, 0, 0, 0, 0, 0, 0, 0]));
        let brought = bring_up_sent(buffer(first), &mut held, 8, buffers).unwrap();
        assert_eq!(
            (brought.uploaded, brought.picture),
            (false, None),
            "the same picture is not sent again"
        );
        // Kept for a check: handed back though the texture holds it.
        let brought = bring_up(buffer(first), &mut held, 8, buffers, true).unwrap();
        assert!(!brought.uploaded);
        assert_eq!(rows_of(&brought), Some(vec![7, 0, 0, 0, 0, 0, 0, 0]));
        picture::write_bytes(buffers, n, 1, &[8]).unwrap();
        let second = picture::generation(buffers, n).unwrap();
        let brought = bring_up_sent(buffer(second), &mut held, 8, buffers).unwrap();
        assert!(brought.uploaded);
        assert_eq!(rows_of(&brought).unwrap()[..2], [7, 8]);
        // A picture smaller than the screen is refused, and the texture still holds the last.
        let third = Pending::Copy(vec![1; 4]);
        assert!(bring_up_sent(third, &mut held, 8, buffers).is_err());
        assert!(
            held == Some(Held::Buffer {
                handle: n,
                generation: second
            })
        );
        // A copy is always sent, and is no picture buffer's state.
        let copy = Pending::Copy(vec![5; 9]);
        let brought = bring_up_sent(copy, &mut held, 8, buffers).unwrap();
        assert_eq!(
            (rows_of(&brought), held.is_none()),
            (Some(vec![5; 8]), true)
        );
        // A rescale by its generation, the pixels shared.
        let pixels = std::sync::Arc::new(vec![3u8; 8]);
        let rescaled = |generation| Pending::Rescaled {
            generation,
            pixels: std::sync::Arc::clone(&pixels),
        };
        let brought = bring_up_sent(rescaled(4), &mut held, 8, buffers).unwrap();
        assert!(brought.uploaded);
        assert_eq!(rows_of(&brought), Some(vec![3; 8]));
        let brought = bring_up_sent(rescaled(4), &mut held, 8, buffers).unwrap();
        assert!(!brought.uploaded);
        let brought = bring_up_sent(rescaled(5), &mut held, 8, buffers).unwrap();
        assert!(brought.uploaded);
        picture::give_back(buffers, picture::Buffer::Key);
        crate::memory::with_figures(|f| *f = figures);
    }

    #[test]
    fn a_background_takes_a_copy_before_its_buffer_changes() {
        // The noted background is one for the program: tests that change picture buffers take the
        // same lock.
        let _lock = crate::test_support::test_lock();
        clear();
        *PENDING.lock().unwrap() = Some(Pending::Buffer {
            handle: 2,
            generation: 7,
        });
        before_change(3, &[9]);
        assert!(matches!(
            take(),
            Some(Pending::Buffer {
                handle: 2,
                generation: 7
            })
        ));
        *PENDING.lock().unwrap() = Some(Pending::Buffer {
            handle: 2,
            generation: 7,
        });
        before_change(2, &[1, 2]);
        assert!(matches!(take(), Some(Pending::Copy(bytes)) if bytes == [1, 2]));
        assert!(take().is_none());
    }

    #[test]
    fn a_rescaled_background_shares_its_pixels_and_keeps_its_generation() {
        // The noted background is one for the program: tests that change picture buffers take the
        // same lock.
        let _lock = crate::test_support::test_lock();
        clear();
        let pixels = std::sync::Arc::new(vec![3u8; 4]);
        *PENDING.lock().unwrap() = Some(Pending::Rescaled {
            generation: 5,
            pixels: std::sync::Arc::clone(&pixels),
        });
        // A buffer's change does not touch it.
        before_change(2, &[1, 2]);
        assert!(matches!(
            take(),
            Some(Pending::Rescaled { generation: 5, pixels: shared })
                if std::sync::Arc::ptr_eq(&shared, &pixels)
        ));
    }
}
