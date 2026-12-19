//! The event drivers' steps on the two standings tables (A: the rally's, B: the
//! championship's; see `menu::standings`): clearing a table's figures and numbering its
//! entries. Each refuses a table without its end entry (or a player past 4 or missing)
//! before changing anything.

use crate::errors::Refused;
use crate::game_data::players_store::PlayerSlots;
use crate::menu::owner::Screens;
use crate::menu::standings::*;
use rc2k_core::menu::modes::ClassMode;
use rc2k_core::menu::standings::Numbering;

/// Gives every entry of `table` a figure of 0 (table A, `figure`) or a position of 0
/// (table B, `position`).
pub(super) fn clear_standings(
    table: Which,
    tables: &crate::saves::best_times::BestTables,
) -> Result<(), Refused> {
    match table {
        Which::A => {
            let n = walked_a(tables)?;
            with_a(tables, |t| {
                t.entries[..n].iter_mut().for_each(|e| e.head.figure = 0);
            })?;
        }
        Which::B => {
            let n = walked_b(tables)?;
            with_b(tables, |t| {
                t.entries[..n].iter_mut().for_each(|e| e.position = 0);
            })?;
        }
    }
    Ok(())
}

/// Numbers the entries of `table` 1, 2, .. in order (with the class mode 2 only those with
/// a group), each player's number also into its record. Table A's count goes into
/// `EventState.standings_count`.
pub(super) fn number_all(
    screens: &Screens,
    slots: &PlayerSlots,
    table: Which,
    tables: &crate::saves::best_times::BestTables,
) -> Result<Numbered, Refused> {
    let grouped = screens.state.read().menus.class_mode == ClassMode::Championship;
    // A program's series numbers the drivers of its own classes.
    let numbering = match crate::programs::series::classes() {
        Some(classes) => Numbering::Classes(classes.0),
        None => Numbering::All { grouped },
    };
    let numbered = match table {
        Which::A => number_table(slots, tables, table, numbering, |p| &mut p.number_all_a)?,
        Which::B => number_table(slots, tables, table, numbering, |p| &mut p.number_all_b)?,
    };
    if table == Which::A {
        screens.event.write().standings_count = numbered.last_number;
    }
    Ok(numbered)
}

/// Numbers the entries of group `class` of `table` 1, 2, .. in order, each player's number
/// also into its record.
pub(super) fn number_standings(
    slots: &PlayerSlots,
    table: Which,
    class: u32,
    tables: &crate::saves::best_times::BestTables,
) -> Result<Numbered, Refused> {
    let numbering = Numbering::Group(class);
    match table {
        Which::A => number_table(slots, tables, table, numbering, |p| {
            &mut p.number_standings_a
        }),
        Which::B => number_table(slots, tables, table, numbering, |p| {
            &mut p.number_standings_b
        }),
    }
}
