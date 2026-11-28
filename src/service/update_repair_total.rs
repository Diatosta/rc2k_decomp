//! Adds up the times of the chosen items into the repairs' total and, if the time budget minus
//! that total is at least 900, clears the marks (`clear_repair_marks`).
//!
//! Refuses what `state::chosen_repairs_time` refuses.

use crate::errors::Refused;
use crate::menu::owner::Menus;
use crate::service::state::time_of;

pub(super) fn update_repair_total(
    menus: &Menus,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let screens = &menus.screens;
    let mut m = data.service.repair_marks.all();
    let budget = screens.event.read().service.minutes as i32;
    let total = rc2k_core::service::repairs::update_total(
        &data.service.repair_flags.all(),
        &mut m,
        budget,
        |item| time_of(&data.service, item),
    )
    .map_err(|e| crate::errors::BadInput(e.0))?;
    data.service.repair_marks.store(&m);
    data.service.repair_time.set(total);
    Ok(())
}
