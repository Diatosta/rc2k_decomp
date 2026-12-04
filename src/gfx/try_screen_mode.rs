//! Whether the given screen mode works: the mode's entry looked up in the mode table (by its bits
//! but the third byte's low nibble; 0 fails), the mode set (`gfx::set_screen_mode`), and with the
//! mode flags' bit 0x100000 a trial of the textures (`gfx::allocate_textures` for 0x40 x 0x40
//! textures, then `gfx::release_all_textures`). Meanwhile the reports are off, put back after. Its three calls (set the mode, allocate, release: the
//! platform's) are direct.

use crate::errors::Refused;
use crate::gfx::owner::Gfx;
use rc2k_core::gfx::screen_modes::DRAWS_3D;

/// Tries `mode`: whether it works.
pub(super) fn try_screen_mode(
    gfx: &Gfx,
    system: &crate::system::owner::System,
    draw_calls: &crate::draw_calls::owner::DrawCalls,
    mode: u32,
) -> Result<bool, Refused> {
    let display = &gfx.display;
    gfx.reports.silenced(|| -> Result<bool, Refused> {
        use rc2k_core::gfx::screen_modes::{Lookup, look_up};
        let modes = display.modes.borrow();
        let found = look_up(
            modes.entries(crate::gfx::modes::Modes::TABLE_AT, modes.count),
            mode,
        );
        drop(modes);
        match found {
            Lookup::NoBits | Lookup::Missing => return Ok(false),
            Lookup::Found(_) => {}
        }
        if !crate::shell::screen::set_mode_now(mode, gfx, system) {
            return Ok(false);
        }
        if display.mode.mode_flags.get() & DRAWS_3D == 0 {
            return Ok(true);
        }
        crate::draw_calls::texture_store::allocate::allocate_textures_now(
            0x40, 0x40, 1, 2, 0, gfx, draw_calls,
        )?;
        crate::draw_calls::texture_store::allocate::release_all_textures(gfx);
        Ok(true)
    })
}
