//! A picture behind the scene: the stage editor's reference picture drawn behind the stage's faces.
//! The editor asks for it (`ask`) with the picture and where it lies; the frame, once its view is
//! known, has it worked out for that view (`rc2k_core::stage_edit::backdrop`), packed in the
//! screen's pixel format and put on the screen the way the loading picture is: the GPU keeps it as
//! the frame's background, drawn under everything the frame draws, else the pixels are written to
//! the surface. The faces are drawn over it; the sky is not drawn while it is up (the sky would hide it
//! wherever no face is).

use crate::errors::{BadInput, Refused};
use rc2k_core::stage_edit::backdrop::{Mips, compose};
use rc2k_core::stage_edit::references::Reference;
use rc2k_core::stage_edit::view::Projection;
use std::sync::{Arc, Mutex};

/// The colour of the screen where the picture is not (black, as the screen's clear).
const BASE: [u8; 3] = [0, 0, 0];

/// What the editor asks to be behind the scene.
#[derive(Clone)]
pub struct Request {
    pub reference: Reference,
    pub mips: Arc<Mips>,
    /// Names the picture's pixels: the same number is the same picture.
    pub picture: u64,
}

/// What the last frame made, kept for the next frame that wants the same.
struct Made {
    projection: Projection,
    reference: Reference,
    picture: u64,
    size: [u32; 2],
    generation: u64,
    pixels: Arc<Vec<u8>>,
}

static REQUEST: Mutex<Option<Request>> = Mutex::new(None);
static MADE: Mutex<Option<Made>> = Mutex::new(None);
static GENERATIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 40);

/// What is to be behind the scene from the next frame on (none: nothing).
pub fn ask(request: Option<Request>) {
    if request.is_none() {
        *MADE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }
    *REQUEST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = request;
}

/// Whether a picture is asked to be behind the scene: the sky is then not drawn, as it would hide
/// the picture wherever no face is.
pub fn wanted() -> bool {
    REQUEST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some()
}

/// The picture put on the screen for `projection` (the view the frame drew), when one was asked
/// for.
pub fn show(
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
    projection: Projection,
) -> Result<(), Refused> {
    let Some(request) = REQUEST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
    else {
        return Ok(());
    };
    let screen = system.session.screen.copied();
    if screen.bits != 32 || screen.width == 0 || screen.height == 0 {
        return Err(BadInput("a picture behind the scene needs a 32-bit screen").into());
    }
    let size = [screen.width, screen.height];
    let (generation, pixels) = {
        let mut made = MADE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let same = made.as_ref().filter(|m| {
            m.projection == projection
                && m.reference == request.reference
                && m.picture == request.picture
                && m.size == size
        });
        match same {
            Some(m) => (m.generation, Arc::clone(&m.pixels)),
            None => {
                let rgba = compose(
                    &projection,
                    &request.reference,
                    &request.mips,
                    screen.width as usize,
                    screen.height as usize,
                    BASE,
                );
                let format = crate::gfx::pixel_format::surface_format(system);
                let mut packed = vec![0u8; rgba.len()];
                rc2k_core::gfx::pixels::pack_row(
                    &rgba,
                    &mut packed,
                    rgba.len() / 4,
                    &format,
                    false,
                )
                .map_err(|_| BadInput("the backdrop's pixels do not fit the screen"))?;
                let generation = GENERATIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let pixels = Arc::new(packed);
                *made = Some(Made {
                    projection,
                    reference: request.reference.clone(),
                    picture: request.picture,
                    size,
                    generation,
                    pixels: Arc::clone(&pixels),
                });
                (generation, pixels)
            }
        }
    };
    put_on_screen(gfx, &screen, generation, &pixels);
    Ok(())
}

/// The screen's pixels `pixels` (rows without gaps): the GPU's background when it can, else
/// written to the surface.
fn put_on_screen(
    gfx: &crate::gfx::owner::Gfx,
    screen: &rc2k_base::memory::session::Screen,
    generation: u64,
    pixels: &Arc<Vec<u8>>,
) {
    let surface = &gfx.drawing.draw_surface;
    let (width, height) = (screen.width as usize, screen.height as usize);
    // A frame drawn onto a picture of its own (not the screen) has no backdrop.
    if surface.pixels.get() != crate::gfx::locked_pixels::SCREEN
        || gfx.drawing.on_picture.get().is_some()
    {
        return;
    }
    let by_background = surface.row_gap.get() == 0
        && crate::draw_calls::fans::noted::screen(screen).is_some_and(|target| {
            target.width == width
                && target.height == height
                && crate::render::background::defer_pixels(&target, generation, pixels)
        });
    if by_background {
        return;
    }
    let out = crate::gfx::locked_pixels::Place::start(surface.pixels.get());
    let row_len = width * 4;
    let stride = row_len as u32 + surface.row_gap.get();
    for (n, row) in pixels.chunks_exact(row_len).enumerate() {
        out.must_write_bytes_at((n as u32).wrapping_mul(stride), row, "the surface");
    }
}
