//! With screenshots on, the screen saved as a picture file: the surface is locked for the write
//! unless the caller holds the lock already (a failed lock ends it), and unlocked again after it
//! if it was locked here, on every path.

use crate::errors::Refused;

pub fn take_screenshot(
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<(), Refused> {
    if gfx.shots.on.get() == 0 {
        return Ok(());
    }
    let Some(_locked) = crate::gfx::with_locked_surface::lock_or_join(gfx, system) else {
        return Ok(());
    };
    crate::gfx::write_screen_pcx::write_screen_pcx(None, true, gfx, system)?;
    Ok(())
}

/// `take_screenshot` when `key` is the screenshot key (a page's or list's key that no other
/// meaning took).
pub fn take_screenshot_if_key(key: u8, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    if key == rc2k_core::input::frame::SCREENSHOT_KEY {
        take_screenshot(o.gfx, o.system)?;
    }
    Ok(())
}
