//! The entries of the mods' programs in the rally modes menu (the one titled "START RALLY", with
//! the simple rally, the simulations, the arcade and the time trial): asked when the menu opens,
//! each shown as one more entry of the carousel after the game's own, and picked like them. A
//! program answers the pick of its entry with the page to open (`OpenPage`), which is shown on the
//! pages' screen (`menu::program_page`); any other verb is done as it is for any menu entry.

use crate::errors::Refused;
use crate::owners::Owners;
use crate::programs::menus::{Picked, pick, rally_mode_rows};
use rc2k_core::menu::places::{MOST_RALLY_MODE_ENTRIES, RALLY_MODES, Row};
use rc2k_program::menu::Place;
use std::sync::{Mutex, MutexGuard};

/// The menu's item of the first entry of a program (the items 1 to 5 are the game's own, the way
/// back follows the entries).
pub const FIRST_ITEM: u32 = RALLY_MODES.len() as u32 + 1;

/// The menu's way-back item.
pub const BACK_ITEM: u32 = FIRST_ITEM + MOST_RALLY_MODE_ENTRIES as u32;

/// The first of the caption lists' numbers that belong to this menu: the game's captions of its
/// five items, in order.
const CAPTIONS_FROM: usize = 6;

static ROWS: Mutex<Vec<Row>> = Mutex::new(Vec::new());

fn rows() -> MutexGuard<'static, Vec<Row>> {
    ROWS.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A caption's bytes (Windows-1252, a NUL at the end) as text.
fn text_of(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| char::from(b))
        .collect()
}

/// The menu opens: every program in force is asked for its entries, the game's own captions given
/// as the rows to order against.
pub(super) fn refresh(o: Owners<'static>) -> Result<(), Refused> {
    let captions = o.menus.tables.captions.read().caption_lists;
    let labels = (0..RALLY_MODES.len())
        .map(|n| {
            crate::text::draw_string_by_id::string_text(
                o.string_owners(),
                captions[CAPTIONS_FROM + n],
            )
            .map(|bytes| text_of(&bytes))
        })
        .collect::<Result<Vec<_>, _>>()?;
    *rows() = rally_mode_rows(o, &labels);
    Ok(())
}

/// How many entries the programs have in the menu.
pub fn count() -> usize {
    rows().len()
}

/// Whether the entry item `n` (1 to `MOST_RALLY_MODE_ENTRIES`) stands for is not there: the item is
/// left out of the menu.
pub fn hidden(n: u8) -> bool {
    usize::from(n) > count()
}

/// The entry of the menu's item `item`, if it is one of the programs'.
pub fn entry_of(item: u32) -> Option<Row> {
    let at = usize::try_from(item.checked_sub(FIRST_ITEM)?).ok()?;
    rows().get(at).cloned()
}

/// The carousel's entry of the menu's item `item`: the items are in order, but the way back's
/// follows only the entries there are.
pub fn carousel_entry(item: u32) -> u32 {
    if item == BACK_ITEM {
        FIRST_ITEM - 1 + count() as u32
    } else {
        item.wrapping_sub(1)
    }
}

/// The item a saved item stands for now: an entry that is not there any more is the first item.
pub fn kept_item(item: u32) -> u32 {
    if (FIRST_ITEM..BACK_ITEM).contains(&item) && entry_of(item).is_none() {
        1
    } else {
        item
    }
}

/// The caption of an entry: its label, and why it cannot be picked when it cannot.
pub fn caption(row: &Row) -> String {
    let label = rc2k_core::options::advanced::shorten(&row.shown_label(), CAPTION_CHARS);
    match &row.locked {
        Some(reason) => format!(
            "{label} - {}",
            rc2k_core::options::advanced::shorten(reason, CAPTION_CHARS)
        ),
        None => label,
    }
}

/// The most characters of a caption's label, and of the reason after it.
const CAPTION_CHARS: usize = 28;

/// Enter on the item of entry `n` (1 to `MOST_RALLY_MODE_ENTRIES`): a locked or switched off entry
/// plays the closed sound; any other is picked, and the page its program opens is shown.
pub(super) fn pick_entry(o: Owners<'static>, n: u32) -> Result<(), Refused> {
    let Some(row) = entry_of(FIRST_ITEM - 1 + n) else {
        return Ok(());
    };
    if !row.pickable() {
        crate::sound::play_menu_sound::play_menu_sound(
            o.sound,
            o.audio,
            o.menus,
            &o.system.session.picture_clock,
            rc2k_core::menu::arcade::CLOSED_SOUND,
        );
        return Ok(());
    }
    let picked = pick(o, Place::RallyModes, &row, 0, 0)?;
    if let (
        Picked::OpenPage(page),
        rc2k_core::menu::places::Origin::Mod {
            mod_id, mod_name, ..
        },
    ) = (picked, &row.origin)
    {
        crate::menu::advanced_loop::run_page(o, mod_id, mod_name, page)?;
    }
    Ok(())
}
