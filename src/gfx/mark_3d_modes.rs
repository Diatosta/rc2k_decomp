//! The screen modes Direct3D can draw in, marked in the modes' table. Nothing unless
//! `machine.has_fpu` (set by `system::detect_processor`) is 1. First Direct3D's devices are looked at
//! ("D3D: detect card"): the depth formats are `DEVICE_PIXEL_KINDS`, and
//! failure says none fit (the platform's version is below). Then over the modes' table
//! (`modes.count` entries of 8 bytes: flags, a word of extra flags): the next entry with all of the
//! card kind's bits (`system::find_entry_with_bits`), from there the next with any of the depth
//! bits (`system::find_entry_with_any_bit`); that one gets 0x100000 and, with the extra flags not 0,
//! 0x200000 and the extra flags in its second dword; one entry on (`system::next_entry`, its failure
//! not looked at), again, until a search finds nothing. The device is the program's own
//! renderer: it draws in both pixel kinds with a depth buffer of 16 or 32 bits and has every
//! capability the game asks about, so one always fits. Refuses (before anything) more than 0x20 entries,
//! the table's room.

use crate::draw_calls::owner::DrawCalls;
use crate::errors::{BadInput, Refused};
use crate::gfx::owner::Display;
use crate::system::owner::System;
use std::sync::atomic::Ordering::Relaxed;

pub use rc2k_core::gfx::screen_modes::MODES_ROOM;

/// The pixel kinds the device draws in, 16 bits (0x200) and 32 (0x800): both the depth formats a
/// mode needs one of and the extra flags a marked mode carries.
const DEVICE_PIXEL_KINDS: u32 = 0xA00;

/// Marks the modes listed for card `kind` (see the header).
pub fn mark_3d_modes(
    display: &Display,
    system: &System,
    draw_calls: &DrawCalls,
    kind: u32,
) -> Result<(), Refused> {
    if system.session.host.has_fpu.load(Relaxed) != 1 {
        return Ok(());
    }
    let count: u32 = display.modes.borrow().count;
    if count > MODES_ROOM {
        return Err(BadInput("more screen modes than the table has room for").into());
    }
    // Every capability is on.
    let cards = draw_calls.settings.get();
    cards.fog_state.set(1);
    cards.mips.set(1);
    let before: Vec<rc2k_core::system::tables::Entry> = {
        let modes = display.modes.borrow();
        (0..count as usize)
            .map(|n| [modes.table[2 * n], modes.table[2 * n + 1]])
            .collect()
    };
    let mut marked = before.clone();
    rc2k_core::gfx::screen_modes::mark_3d(
        &mut marked,
        kind,
        DEVICE_PIXEL_KINDS,
        DEVICE_PIXEL_KINDS,
    );
    let mut modes = display.modes.borrow_mut();
    for (n, e) in marked.into_iter().enumerate() {
        if e != before[n] {
            modes.table[2 * n] = e[0];
            modes.table[2 * n + 1] = e[1];
        }
    }
    Ok(())
}
