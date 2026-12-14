//! `menu::keep_record_best`: the current record (the record table, `section`,
//! `index`) takes each counted player's (`event.player_count`) `figure` while it beats the
//! record's `fastest_speed` (signed), with the player's nationality and car number (the
//! record's `fastest_nation` / `fastest_car`) and name (0x20 bytes into `fastest_name`); it stops at the first that does not. `event.current_player` the player looked
//! at last.
//!
//! Refuses a record past the table, a player count of 0 or past 4, a missing player or name, before
//! anything.
use crate::errors::{BadInput, Refused};
use crate::menu::owner::Menus;
use crate::menu::standings::*;
use crate::records::stages_store::{Holder, RecordRef};
use crate::system::owner::System;

/// The current record (the record table, `section`, `index`), refused past the table.
fn current_record(menus: &Menus, system: &System) -> Result<RecordRef, BadInput> {
    let table = system.records().stage_tables().championship();
    let section: u32 = menus.screens.event.read().section;
    let index: u32 = menus.screens.event.read().stage_in_section;
    if section >= 64
        || index >= 64
        || !crate::records::find_record::has_section(
            &system.records().stage_tables(),
            table,
            section,
            600,
        )?
    {
        return Err(BadInput("a record past the table"));
    }
    crate::records::find_record::find_record_in(
        &system.records().stage_tables(),
        table,
        index as i32,
        section,
    )
}

pub(super) fn keep_record_best(
    menus: &Menus,
    system: &System,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let players = counted_players(&menus.screens, &data.slots)?;
    if any_unnamed(&players)? {
        return Err(BadInput("a player without a name").into());
    }
    let record = current_record(menus, system)?;
    // A mod's rally keeps its records in its own table, never in the game's rows.
    if record.table.mod_rally().is_some() {
        return Ok(());
    }
    use rc2k_core::menu::bests;
    // The end mark is no record.
    record.record(&system.records().stage_tables())?;
    for (n, &p) in players.iter().enumerate() {
        menus.screens.event.write().current_player = n as u32;
        let p = p.get();
        let speed = record
            .record(&system.records().stage_tables())?
            .holder(Holder::Fastest)
            .speed;
        if !bests::takes_record(p.figure, speed) {
            break;
        }
        let (row, name) = as_holder(&data.slots, &p)?;
        record
            .record_mut(&mut system.records().stage_tables_mut())?
            .set_holder(Holder::Fastest, &row, &name);
    }
    Ok(())
}
