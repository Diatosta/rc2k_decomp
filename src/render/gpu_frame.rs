//! Whether a GPU backend runs and whether it holds the frame, and what the 2D recorder
//! (`gfx::draw2d::quads`) is told of it: the renderer's one place that speaks to the recorder.

use crate::gfx::draw2d::quads;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Whether a GPU backend has started: what started, not what was asked for.
static STARTED: AtomicBool = AtomicBool::new(false);

/// Whether the GPU holds the frame: the 3D of a race or of a menu on the GPU backend.
static HOLDS_FRAME: AtomicBool = AtomicBool::new(false);

/// Whether a GPU backend is running.
pub(super) fn started() -> bool {
    STARTED.load(Relaxed)
}

/// Whether the GPU holds the frame now (the canvas is then only what the game wrote since the
/// last flush).
pub(super) fn holds_frame() -> bool {
    HOLDS_FRAME.load(Relaxed)
}

/// Sets whether the GPU holds the frame; the earlier answer.
pub(super) fn set_holds_frame(holds: bool) -> bool {
    let was = HOLDS_FRAME.swap(holds, Relaxed);
    tell_recorder();
    was
}

/// A GPU backend has started or stopped: the quads noted so far go onto the canvas and the
/// recorder's atlas is given up.
pub(super) fn set_started(started: bool) {
    super::hires::set_taken(started);
    if started {
        quads::gpu_changed();
        STARTED.store(true, Relaxed);
    } else {
        STARTED.store(false, Relaxed);
        quads::gpu_changed();
    }
    tell_recorder();
}

/// The recorder's quads dropped undrawn: something drawn over the whole frame follows.
pub(super) fn drop_noted_2d() {
    quads::discard_pending();
}

/// The quads noted so far drawn onto the canvas, before the rasteriser draws over it.
pub(super) fn draw_noted_2d_on_canvas() {
    quads::before_canvas_write();
}

/// The recorder is told whether its glyphs may be noted as quads for a GPU backend.
fn tell_recorder() {
    quads::set_gpu_holds_frame(started() && holds_frame());
}
