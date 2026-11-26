//! The item action of the service area's repair items: the status and edit mode 0, the
//! highlighted item's flag flipped, the chosen repairs' time added up into the repairs' total,
//! and by `budget - total` (signed):
//!   at least 900:  every mark (`Service::repair_marks`, from entry 0 to the end mark) 0;
//!   0 .. 899:      the item's mark 1;
//!   below 0:       the flag flipped back and the status 1.
//! Then the total is added up and stored again.
//!
//! Refuses (before anything) a highlighted item past the flag table, what `chosen_repairs_time`
//! refuses (an item without a time chosen), and a mark table without its end.

use crate::errors::{BadInput, Refused};
use crate::menu::owner::Menus;
use crate::service::state::flagged_item;
use crate::service::state::{flags, marks, store_flags, store_marks, time_of};

pub fn toggle_repair_choice(
    menus: &Menus,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let screens = &menus.screens;
    let item = flagged_item(screens)?;
    let (mut f, mut m) = (flags(&data.service), marks(&data.service));
    let budget = screens.event.read().service.minutes as i32;
    let (total, status) =
        rc2k_core::service::repairs::toggle_choice(&mut f, &mut m, item as usize, budget, |item| {
            time_of(&data.service, item)
        })
        .map_err(|e| BadInput(e.0))?;
    store_flags(&data.service, &f);
    store_marks(&data.service, &m);
    {
        screens.state.write().service_ui.status = status;
        screens.state.write().service_ui.box_shown = false;
        data.service.repair_time.set(total as u32);
    }
    Ok(())
}
