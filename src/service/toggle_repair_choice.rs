//! The item action of the service area's repair items: the status and edit mode 0, the
//! highlighted item's flag flipped, the chosen repairs' time added up into the repairs' total,
//! and by `budget - total` (signed):
//!   at least 900:  every mark (`Service::repair_marks`) off;
//!   0 .. 899:      the item's mark on;
//!   below 0:       the flag flipped back and the status 1.
//! Then the total is added up and stored again.
//!
//! Refuses (before anything) a highlighted item past the flag table, and what
//! `chosen_repairs_time` refuses (an item without a time chosen).

use crate::errors::{BadInput, Refused};
use crate::menu::owner::Menus;
use crate::service::state::flagged_item;
use crate::service::state::time_of;
use rc2k_core::service::repairs::Status;

pub fn toggle_repair_choice(
    menus: &Menus,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let screens = &menus.screens;
    let item = flagged_item(screens)?;
    let (mut f, mut m) = (
        data.service.repair_flags.all(),
        data.service.repair_marks.all(),
    );
    let budget = screens.event.read().service.minutes as i32;
    let (total, status) =
        rc2k_core::service::repairs::toggle_choice(&mut f, &mut m, item as usize, budget, |item| {
            time_of(&data.service, item)
        })
        .map_err(|e| BadInput(e.0))?;
    data.service.repair_flags.store(&f);
    data.service.repair_marks.store(&m);
    {
        screens.state.write().service_ui.status = status.map_or(0, Status::number);
        screens.state.write().service_ui.box_shown = false;
        data.service.repair_time.set(total);
    }
    Ok(())
}
