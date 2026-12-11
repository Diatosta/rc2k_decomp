//! The names of the 20 replay slots of the current page (`pages.replay_page`) in two columns
//! of 10: the save and load replay pages' drawer. Refuses a page past the sixth, the Auto
//! one (the table has 100 names and the page's twenty).

use crate::errors::Refused;
use crate::text::draw_text::Canvas;

// ---- game data ----

// FontObjects.objects[41].first_char
pub fn draw_replay_slot_names(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    let menus = o.menus;
    if crate::screens::best_scores::list_shown() {
        fit_list_names(o, canvas)?;
    }
    // The logic is in `rc2k_core::screens::slot_lists::names`.
    let page = menus.tables.pages.read().replay_page;
    rc2k_core::screens::slot_lists::names(
        &mut crate::screens::game_screen::SlotScreen::new(canvas, o),
        &rc2k_core::screens::slot_lists::REPLAYS,
        page,
        |slot| {
            crate::screens::game_screen::HeldText::Slot(
                crate::screens::game_screen::SlotNames::Replays,
                slot,
            )
        },
    )
    .map(|_| ())
}

/// The names of the page of a list of the program's own (the editor's stages) cut between words
/// to the room of their column, so none runs off the page.
fn fit_list_names(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    use crate::menu::name_lists::NAME_LEN;
    use rc2k_core::screens::slot_lists::REPLAYS;
    let names = &o.race.shared.replays().names;
    let mut table = names.read();
    let per_column = REPLAYS.rows as usize;
    let first = o.menus.tables.pages.read().replay_page as usize * per_column * 2;
    let used: Vec<bool> = (first..first + per_column * 2)
        .map(|slot| table.get(slot * NAME_LEN).is_some_and(|&b| b != 0))
        .collect();
    // The highlight goes over the slots with no name: they are not stages.
    for (row, &filled) in used.iter().enumerate() {
        crate::menu::disable_item::set_item(o.menus, row as u32 + 1, filled)?;
    }
    let mut changed = false;
    for slot in first..first + per_column * 2 {
        let at = slot * NAME_LEN;
        let Some(cell) = table.get(at..at + NAME_LEN) else {
            break;
        };
        let len = cell.iter().position(|&b| b == 0).unwrap_or(NAME_LEN);
        let name = String::from_utf8_lossy(&cell[..len]).into_owned();
        let column = (slot - first) / per_column;
        // The room a name has depends on its own row: a first-column name has the page's width
        // unless a name stands beside it, whatever the rest of the page holds.
        let row = (slot - first) % per_column;
        let beside = used[per_column + row];
        let room = rc2k_core::stage_edit::list::column_room(column, beside);
        let fitted = rc2k_core::options::advanced::fit_label(&name, room, |text| {
            crate::text::measure_text::text_width(
                crate::gfx::typefaces::fonts::LIST,
                &crate::files::ansi_bytes(text),
                canvas,
            )
        });
        if fitted != name {
            let bytes = crate::files::ansi_bytes(&fitted);
            let cell = &mut table[at..at + NAME_LEN];
            cell.fill(0);
            cell[..bytes.len()].copy_from_slice(&bytes);
            changed = true;
        }
    }
    if changed {
        names.write(&table);
    }
    Ok(())
}
