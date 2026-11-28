//! `scene::unlock_frame`: the back surface unlocked (`gfx::unlock_surface`).

/// The back surface unlocked. Returns whether it was locked.
pub fn unlock_frame(gfx: &crate::gfx::owner::Gfx) -> bool {
    crate::shell::screen::unlock_surface(gfx)
}
