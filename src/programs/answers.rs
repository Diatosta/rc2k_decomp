//! The answers to a program's `query` calls: what the game has now (the registry), the mod's own
//! settings and the progress the game keeps, behind the topic table of
//! `rc2k_core::programs::answers`.
//!
//! The sources are taken once, when a program's instance is made (and again when the mods change:
//! the instance is made again then), so every query of a call is answered from the same snapshot.

use crate::owners::Owners;
use rc2k_core::programs::answers::Sources;
use std::sync::Arc;

/// The sources for the program of the mod `mod_id`. The menus' place is set by whoever calls the
/// program. The game keeps no progress a program may read yet: those topics are refused
/// (`AnswerError::NotKept`) until it does.
pub(crate) fn take(o: Owners<'static>, mod_id: &str) -> Result<Arc<Sources>, String> {
    keep_service_tables(o);
    Ok(Arc::new(Sources::new(
        crate::programs::content::registry(o)?,
        crate::mods::setting_records(mod_id)?,
    )))
}

/// The service tables of the game's cars, kept for `Topic::ServiceTable` (a car with no readable
/// table has none, and a query for it is refused).
fn keep_service_tables(o: Owners<'static>) {
    use rc2k_core::menu::driver_figures::Table;
    use std::cell::Cell;
    let cars = &o.data.cars;
    let tables = (0..rc2k_core::race::car_def::CARS as u32)
        .filter_map(|n| {
            // The Clio has the rally car's table.
            let model = if n == 0x21 { 0x17 } else { n };
            let entry = crate::game_data::cars_store::car_entry(&cars.table, model).ok()?;
            let at = crate::game_data::cars_store::description_table(&cars.table, entry).ok()?;
            let unread = Cell::new(false);
            let read = Table::read(|offset| {
                at.dword(&cars.table, offset).unwrap_or_else(|_| {
                    unread.set(true);
                    0
                })
            });
            (!unread.get()).then(|| {
                (
                    format!("game:{n}"),
                    rc2k_program::service::ServiceTable {
                        pairs: read.pairs,
                        flat: [read.extra[0], read.extra[1], read.extra[2], read.extra[3]],
                    },
                )
            })
        })
        .collect();
    rc2k_core::programs::service_tables::set(tables);
}
