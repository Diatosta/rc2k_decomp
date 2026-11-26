//! The screen's surface locked for the duration of a closure: the one way the front end draws on
//! it, so every path out (an early `?` included) unlocks it.

use crate::errors::Refused;

/// The screen's surface while it is locked: unlocks it when dropped (drop it before showing
/// the frame), unless the lock was already held by the caller's caller.
pub struct LockedSurface<'a> {
    gfx: &'a crate::gfx::owner::Gfx,
    /// Whether this guard took the lock (and so gives it back).
    owns_lock: bool,
}

impl Drop for LockedSurface<'_> {
    fn drop(&mut self) {
        if self.owns_lock {
            crate::shell::screen::unlock_surface(self.gfx);
        }
    }
}

/// Locks the surface: `None` when it could not be locked.
pub fn lock<'a>(
    gfx: &'a crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Option<LockedSurface<'a>> {
    (crate::shell::screen::lock_surface(gfx, system) >= 1).then_some(LockedSurface {
        gfx,
        owns_lock: true,
    })
}

/// The surface locked for drawing that may run inside a frame whose caller already holds the
/// lock: that lock is kept (and left in place on drop); otherwise the surface is locked here and
/// unlocked on drop. `None` when it could not be locked.
pub fn lock_or_join<'a>(
    gfx: &'a crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Option<LockedSurface<'a>> {
    if gfx.locked.surface.get() == 1 {
        return Some(LockedSurface {
            gfx,
            owns_lock: false,
        });
    }
    lock(gfx, system)
}

/// Runs `draw` with the surface locked here and unlocked again before this returns, on every
/// path; `Ok(None)` when it could not be locked (`draw` is not run).
pub fn draw_locked<T>(
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
    draw: impl FnOnce() -> Result<T, Refused>,
) -> Result<Option<T>, Refused> {
    with_locked_surface(lock(gfx, system), draw)
}

/// Runs `draw` with the surface locked (`locked`, from `lock` or `lock_or_join`) and unlocks it afterwards.
/// `Ok(None)` when the surface could not be locked (`draw` is not run); otherwise what `draw`
/// returned.
fn with_locked_surface<T>(
    locked: Option<LockedSurface<'_>>,
    draw: impl FnOnce() -> Result<T, Refused>,
) -> Result<Option<T>, Refused> {
    let Some(_locked) = locked else {
        return Ok(None);
    };
    draw().map(Some)
}
