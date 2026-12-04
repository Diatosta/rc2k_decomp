//! The Auto pages of the saved games' and replays' lists (their last pages: the newest auto
//! saves) are read-only. The loading screens show them; the saving screens never do (they open on
//! the last ordinary page and their page steps stop there), so naming a save on one is a fault.

use crate::owners::Owners;
use rc2k_core::saves::auto_slots::Kind;

/// Whether the saved games' list shows its Auto page.
pub(super) fn savegames_on_auto_page(o: Owners<'static>) -> bool {
    o.menus.tables.pages.read().save_page == Kind::Savegame.auto_page()
}

/// Whether the replays' list shows its Auto page.
pub(super) fn replays_on_auto_page(o: Owners<'static>) -> bool {
    o.menus.tables.pages.read().replay_page == Kind::Replay.auto_page()
}
