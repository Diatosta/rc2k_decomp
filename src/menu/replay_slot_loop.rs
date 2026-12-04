//! `menu::replay_slot_loop`: the replay slots' screen: the loading one (`menu::load_replay_loop`)
//! or else the saving one (`menu::save_replay_loop`); each leaves the slot chosen, none for none.

use crate::errors::Refused;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_slot_screen};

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
