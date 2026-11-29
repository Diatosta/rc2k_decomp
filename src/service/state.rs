//! Game variables the service area's functions share.

use crate::errors::BadInput;
use crate::menu::owner::Menus;
use crate::menu::owner::Screens;
use crate::service::owner::Service;

/// The current player (`Player`), or None if the index is past the four.
pub fn current_player<'a>(
    menus: &Menus,
    data: &'a crate::game_data::owner::GameData,
) -> Option<crate::game_data::players_store::PlayerCell<'a>> {
    crate::game_data::player::player(&data.slots, menus.screens.event.read().current_player)
}

/// Whether menu item `item` is chosen for repair. The items are the workshop's and the markers'
/// constants and the highlighted item held below `ITEM_COUNT`: 0 ..= 19, the table's 20 flags.
pub fn repair_flag(service: &Service, item: u32) -> bool {
    service.repair_flags.get(item as usize)
}

pub fn edit_mode(menus: &Menus) -> bool {
    menus.screens.state.read().service_ui.box_shown
}

pub fn menu_item(menus: &Menus) -> u32 {
    menus.screens.loop_flags.read().item
}

pub fn blink_on(menus: &Menus) -> bool {
    menus.screens.draw_work.read().blink
}

/// Menu items of the service area that have a flag: 0 .. 19.
pub const ITEM_COUNT: u32 = rc2k_core::service::repairs::ITEMS as u32;

/// The highlighted menu item, if it has a flag.
pub(super) fn flagged_item(screens: &Screens) -> Result<u32, BadInput> {
    let item = screens.loop_flags.read().item;
    if item < ITEM_COUNT {
        Ok(item)
    } else {
        Err(BadInput("the highlighted menu item has no repair flag"))
    }
}

pub fn set_repair_flag(service: &Service, item: u32, chosen: bool) {
    service.repair_flags.set(item as usize, chosen);
}

/// An item's repair time, through its pointer (None: it has none).
pub fn time_of(service: &Service, item: usize) -> Option<i32> {
    let place = service.repair_time_handles.time_of(item)?;
    Some(service.repair_times.get()[place] as i32)
}

/// The time of every chosen item.
pub(super) fn chosen_repairs_time(service: &Service) -> Result<i32, BadInput> {
    Ok(rc2k_core::service::repairs::chosen_time(
        &service.repair_flags.all(),
        |item| time_of(service, item),
    )?)
}

pub(super) fn leave_edit_mode(screens: &Screens) {
    screens.state.write().service_ui.box_shown = false;
}

/// True if menu item `item` has a repair time (a non-null pointer in the table).
pub(super) fn has_repair_time(service: &Service, item: u32) -> bool {
    item < ITEM_COUNT && service.repair_time_handles.time_of(item as usize).is_some()
}
