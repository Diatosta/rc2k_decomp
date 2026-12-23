//! The names of the saved games on the page shown (`pages.save_page`), ten in two columns of
//! five. The twin of `screens::draw_setup_slot_names`. The pages after the eleventh, the Auto one
//! (the list has 100 names and the page's ten), are the mods' saved states': their entries' names.

use crate::errors::Refused;
use crate::text::draw_text::Canvas;

pub fn draw_savegame_names(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
) -> Result<bool, Refused> {
    let menus = o.menus;
    // The logic is in `rc2k_core::screens::slot_lists::names`.
    let page: u32 = menus.tables.pages.read().save_page;
    // A page of the mods' saved states shows their entries' names.
    if let Some(k) = rc2k_core::saves::mods_pages::mods_page(page) {
        let names = crate::programs::saved_games::page_names(k, canvas)?;
        return rc2k_core::screens::slot_lists::texts(
            &mut crate::screens::game_screen::SlotScreen::new(canvas, o),
            &rc2k_core::screens::slot_lists::SAVED_GAMES,
            &names,
        );
    }
    rc2k_core::screens::slot_lists::names(
        &mut crate::screens::game_screen::SlotScreen::new(canvas, o),
        &rc2k_core::screens::slot_lists::SAVED_GAMES,
        page,
        |slot| {
            crate::screens::game_screen::HeldText::Slot(
                crate::screens::game_screen::SlotNames::SavedGames,
                slot,
            )
        },
    )
}
