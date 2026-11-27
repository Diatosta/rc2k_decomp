//! The Auto pages of the saved games' and replays' lists (their last pages: the ten newest auto
//! saves) can be loaded from but not saved into: a row chosen on a saving screen is refused with
//! the menu's refusal sound, and no name is typed.

use crate::owners::Owners;
use rc2k_core::saves::auto_slots::{REPLAY_PAGE, SAVEGAME_PAGE};

/// The menu sound of a row that cannot be chosen (the one a slot that cannot be read has).
const REFUSAL_SOUND: u32 = 8;

/// Whether the saved games' list shows its Auto page.
pub(super) fn savegames_on_auto_page(o: Owners<'static>) -> bool {
    o.menus.tables.pages.read().save_page == SAVEGAME_PAGE
}

/// Whether the replays' list shows its Auto page.
pub(super) fn replays_on_auto_page(o: Owners<'static>) -> bool {
    o.menus.tables.pages.read().replay_page == REPLAY_PAGE
}

/// The refusal: the menu's sound.
pub(super) fn refuse(o: Owners<'static>) {
    crate::sound::play_menu_sound::play_menu_sound(
        o.sound,
        o.audio,
        o.menus,
        &o.system.session.picture_clock,
        REFUSAL_SOUND,
    );
}
