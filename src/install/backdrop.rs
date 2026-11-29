//! The installer's backdrop alone: three frames of it as a page opens and closes. Each frame
//! locks the surface (nothing more if that fails), copies the backdrop picture to it, unlocks it
//! and shows it; `screens::run_frame` runs it as the frame callback.

use crate::errors::Refused;
use crate::gfx::with_locked_surface::draw_locked;
use crate::install::installer::{copy_picture, run_frame};
use crate::shell::frame::show_frame_now;

/// Draws and shows one frame of the backdrop; true when the lock or the show failed.
fn backdrop_frame(o: crate::owners::Owners<'static>) -> Result<bool, Refused> {
    let (gfx, system) = (o.gfx, o.system);
    if draw_locked(gfx, system, || copy_picture(gfx, system))?.is_none() {
        return Ok(true);
    }
    Ok(!show_frame_now(o))
}

pub(super) fn show_backdrop(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    for _ in 0..3 {
        run_frame(o, Some(&|| backdrop_frame(o)))?;
    }
    Ok(())
}
