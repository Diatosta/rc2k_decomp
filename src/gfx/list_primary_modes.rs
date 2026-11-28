//! Lists the primary card's screen modes into the modes' table and marks them for Direct3D.
//! DirectDraw is made for the card ("VID: Open ddraw"; failing is a fatal error), its display modes
//! are enumerated with the primary card's bit (0x1000), which puts the modes in the table,
//! `gfx::mark_3d_modes` runs for the same kind (the one card always draws in 3D), then
//! DirectDraw is closed. DirectDraw is the platform's: the modes are every size
//! the game knows at 32 bits a pixel (`standalone_modes`), and the opening and closing do nothing.

use crate::errors::{BadInput, Refused};
use crate::gfx::mark_3d_modes::mark_3d_modes;
use crate::gfx::owner::Display;

pub const PRIMARY: u32 = 0x1000;
pub fn list_primary_modes(
    display: &Display,
    system: &crate::system::owner::System,
    draw_calls: &crate::draw_calls::owner::DrawCalls,
) -> Result<(), Refused> {
    standalone_modes(display, PRIMARY)?;
    mark_3d_modes(display, system, draw_calls, PRIMARY)?;
    Ok(())
}

const TABLE_ROOM: u32 = 0x20;

/// The standalone program's enumeration of display modes for card `card` (0x1000 the primary):
/// Every screen size the game knows at 32 bits a pixel (its window takes any), entered as
/// `gfx::mode_callback` enters a mode: the card's, the kind's and the size's bits, once each, while
/// the table has room.
pub(super) fn standalone_modes(display: &Display, card: u32) -> Result<(), BadInput> {
    let mut modes = display.modes.borrow_mut();
    // The 32-bit pixel kind alone (the second of the two): the screen is never 16 bits.
    let kind_bit: u32 = modes.pixel_kinds[2];
    for size in 0..8usize {
        let size_bit: u32 = modes.sizes[2 * size];
        let mode = card | kind_bit | size_bit;
        let count: u32 = modes.count;
        if count > TABLE_ROOM {
            return Err(BadInput("more screen modes than the table has room for"));
        }
        if (0..count as usize).any(|n| modes.table[2 * n] & mode == mode) {
            continue;
        }
        if count >= TABLE_ROOM {
            return Ok(());
        }
        modes.table[2 * count as usize] = mode;
        modes.count = count + 1;
    }
    Ok(())
}
