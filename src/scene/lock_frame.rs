//! `scene::lock_frame`: the back surface locked (`gfx::lock_surface`).

use crate::gfx::owner::Gfx;

/// The back surface locked. Returns whether it is locked after the lock (otherwise the frame is
/// lost).
pub fn lock_frame(gfx: &Gfx, system: &crate::system::owner::System) -> bool {
    crate::shell::screen::lock_surface(gfx, system)
}
