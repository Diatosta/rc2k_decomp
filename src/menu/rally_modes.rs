//! The entries of the mods' programs in the rally modes menu (the one titled "START RALLY", with
//! the simple rally, the simulations, the arcade and the time trial): asked when the menu opens,
//! each shown as one more entry of the carousel after the game's own, all on one item of the menu
//! that stands for the entry in front (`rc2k_core::menu::mode_ring`), and picked like them. A
//! program answers the pick of its entry with the page to open (`OpenPage`), which is shown on the
//! pages' screen (`menu::program_page`); any other verb is done as it is for any menu entry.

use crate::errors::Refused;
use crate::owners::Owners;
use crate::programs::menus::{Picked, ask_rally_modes, pick, rally_mode_count, rally_mode_row};
use rc2k_core::menu::mode_ring::{ENTRY_ITEM, Ring};
use rc2k_core::menu::places::{RALLY_MODES, Row};
use rc2k_core::menu::tables_data::ItemFn;
use rc2k_program::menu::Place;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The first of the caption lists' numbers that belong to this menu: the game's captions of its
/// five items, in order.
const CAPTIONS_FROM: usize = 6;

/// The entry (from 0, among the programs') that the menu's entries' item stands for: the one in
/// front on the ring while the item is highlighted. Kept from one opening of the menu to the next,
/// as the highlighted item is.
static FRONT: AtomicUsize = AtomicUsize::new(0);

/// A caption's bytes (a NUL at the end) as text.
fn text_of(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    rc2k_core::strings::letters::text_of(&bytes[..end])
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
    ask_rally_modes(o, &labels);
    Ok(())
}

/// How many entries the programs have in the menu.
pub fn count() -> usize {
    rally_mode_count()
}

/// The ring the menu turns: the game's objects (none on a program's own ring) and the entries.
pub fn ring() -> Ring {
    Ring {
        game_objects: crate::menu::program_screen::ring_game_objects(),
        entry_item: ENTRY_ITEM,
        entries: count(),
    }
}

/// The entry the entries' item stands for now.
pub fn front() -> usize {
    FRONT.load(Ordering::Relaxed)
}

/// Whether the entries' item is left out of the menu: there is no entry.
pub fn hidden() -> bool {
    count() == 0
}

/// The entry of the menu's item `item`, if it is the programs' item and there is an entry.
pub fn entry_of(item: u32) -> Option<Row> {
    (item == ENTRY_ITEM)
        .then(|| rally_mode_row(front()))
        .flatten()
}

/// The carousel's entry of the menu's item `item` (`mode_ring::Ring::carousel_entry`).
pub fn carousel_entry(item: u32) -> u32 {
    ring().carousel_entry(item, front())
}

/// The item a saved item stands for now (`mode_ring::Ring::kept_item`).
pub fn kept_item(item: u32) -> u32 {
    ring().kept_item(item, front())
}

/// A sideways move (`right`) from an item of action `action`: the entry the entries' item stands
/// for after it, when the move stays on the item (from one entry to the next); none when the move
/// leaves the item, or the item is not the entries'.
pub fn step_on_item(action: ItemFn, right: bool) -> Option<usize> {
    (action == ItemFn::ModRallyMode)
        .then(|| ring().step(front(), right))
        .flatten()
}

/// The move stays on the entries' item, which stands for the entry `entry` now.
pub fn stand_for(entry: usize) {
    FRONT.store(entry, Ordering::Relaxed);
}

/// A sideways move (`right`) landed on an item of action `action`: on the entries' item it stands
/// for the first entry (from the left) or the last (from the right).
pub fn arrived(action: ItemFn, right: bool) {
    if action == ItemFn::ModRallyMode {
        stand_for(ring().arrival(right));
    }
}

/// The caption of an entry: its label, and why it cannot be picked when it cannot.
pub fn caption(row: &Row) -> String {
    let label = rc2k_core::options::advanced::shorten(&row.label, CAPTION_CHARS);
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

/// Enter on the entries' item: a locked or switched off entry plays the closed sound; any other is
/// picked (on a program's own ring, the ring's answer is the entry), and the page its program opens
/// is shown.
pub(super) fn pick_entry(o: Owners<'static>) -> Result<(), Refused> {
    let Some(row) = entry_of(ENTRY_ITEM) else {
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
    if crate::menu::program_screen::ring_open() {
        crate::menu::program_screen::ring_picked(o, front());
        return Ok(());
    }
    let picked = pick(o, Place::RallyModes, &row, 0)?;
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
