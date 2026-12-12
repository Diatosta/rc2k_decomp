//! `menu::replay_slot_loop`: the replay slots' screen: the loading one (`menu::load_replay_loop`)
//! or else the saving one (`menu::save_replay_loop`); each leaves the slot chosen, none for none.

use crate::errors::Refused;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_slot_screen};
use std::sync::atomic::{AtomicU32, Ordering};

/// The slot chosen (none for none), on the saving screen when `saving`, else on the loading one.
/// A row of the Auto page answers with the replay file it shows.
pub fn replay_slot_loop(
    o: crate::owners::Owners<'static>,
    saving: bool,
) -> Result<Option<u32>, Refused> {
    let screen = if saving {
        ScreenId::SaveReplay
    } else {
        ScreenId::LoadReplay
    };
    // Both screens leave the slot in their `result`.
    let listed = run_slot_screen(screen, &Entry::new(o))?;
    Ok(rc2k_core::saves::auto_slots::replay_slot(
        listed,
        o.race.shared.replays().auto_rows.get(),
    ))
}

/// The item the loading screen opens on, 0 for its first.
static START_ITEM: AtomicU32 = AtomicU32::new(0);

/// The loading screen with the highlight opening on `item` (counted from 1 on its page); only the
/// stage editor's list asks for one.
#[cfg(debug_ui)]
pub fn replay_slot_loop_on(
    o: crate::owners::Owners<'static>,
    item: u32,
) -> Result<Option<u32>, Refused> {
    START_ITEM.store(item, Ordering::Relaxed);
    let slot = replay_slot_loop(o, false);
    START_ITEM.store(0, Ordering::Relaxed);
    slot
}

/// The item the loading screen is to open on, when one was asked for.
pub(super) fn take_start_item() -> Option<u32> {
    Some(START_ITEM.swap(0, Ordering::Relaxed)).filter(|&item| item != 0)
}
