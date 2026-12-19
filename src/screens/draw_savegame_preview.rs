//! The preview of the highlighted saved game on the load-game screen, reading its file when
//! the highlight has moved. A highlighted item above 10 is no slot: the empty panel, and the
//! remembered slot becomes 999. Otherwise the slot is `pages.save_page * 10 + item - 1`; if it is
//! not the remembered one it is read with `read_savegame_slot`. Then `draw_savegame_details` or
//! `draw_empty_savegame`. Confirmed: switching it off made the block under the slot list go
//! away. On a page of the mods' saved states the panel is the highlighted entry's.

use crate::errors::Refused;
use crate::saves::read_savegame_slot::read_savegame_slot_in;
use crate::screens::draw_empty_savegame::draw_empty_savegame;
use crate::screens::draw_savegame_details::draw_savegame_details;
use crate::text::draw_text::Canvas;

// ---- game data ----

/// Returns whether the panel's last text was too wide for its box.
pub fn draw_savegame_preview(
    o: crate::owners::Owners<'static>,
    saves: &crate::saves::owner::Saves,
    system: &crate::system::owner::System,
    canvas: &mut dyn Canvas,
) -> Result<bool, Refused> {
    let menus = o.menus;
    let savegame_preview = &saves.savegame_preview;
    // The logic is in `rc2k_core::screens::savegame_preview::preview` (the slot); the panels
    // are converted in their own functions.
    use rc2k_core::screens::savegame_preview::{Preview, preview};
    let page = menus.tables.pages.read().save_page;
    if rc2k_core::saves::mods_pages::mods_page(page).is_some() {
        return draw_mods_entry(o, page, canvas);
    }
    match preview(
        menus.screens.loop_flags.read().item,
        page,
        savegame_preview.shown_slot.get(),
    ) {
        Preview::NoSlot => {
            savegame_preview.nothing_to_show.set(true);
            savegame_preview.shown_slot.set(None);
            return draw_empty_savegame(o, canvas);
        }
        Preview::Slot { slot, read: true } => {
            // Refused before anything is written: a slot past the list.
            let found = read_savegame_slot_in(saves, slot)?.is_taken();
            savegame_preview.shown_slot.set(Some(slot));
            savegame_preview.nothing_to_show.set(!found);
        }
        Preview::Slot { .. } => {}
    }
    if savegame_preview.nothing_to_show.get() {
        draw_empty_savegame(o, canvas)
    } else {
        draw_savegame_details(o, saves, system, canvas)
    }
}

/// The panel of the highlighted row of a page of the mods' saved states: what its entry shows,
/// or the empty slot's panel for a row with no entry or an entry that shows nothing. The slot
/// remembered is none, so a page of the game's reads its slot again.
fn draw_mods_entry(
    o: crate::owners::Owners<'static>,
    page: u32,
    canvas: &mut dyn Canvas,
) -> Result<bool, Refused> {
    let preview = &o.saves.savegame_preview;
    preview.shown_slot.set(None);
    let item = o.menus.screens.loop_flags.read().item;
    let entry =
        rc2k_core::saves::mods_pages::entry_of(page, item, crate::programs::saved_games::count());
    let panel = match entry {
        Some(at) => crate::programs::saved_games::panel(o, at, canvas)?,
        None => None,
    };
    preview.nothing_to_show.set(panel.is_none());
    match panel {
        Some(panel) => rc2k_core::screens::savegame_preview::saved_state(
            &mut crate::screens::game_screen::PreviewScreen::new(canvas, o),
            &panel.title,
            &panel.players,
        ),
        None => draw_empty_savegame(o, canvas),
    }
}
