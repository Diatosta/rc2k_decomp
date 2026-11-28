//! `menu::run_item_action`: calls the action of the highlighted item of a menu.
//!
//! It goes through the menu's items (0x5C bytes each after a 4-byte head, ended by -1) until
//! one's type (its first field) is the highlighted item `loop_flags.item`. For that one it stores the
//! whether the item's action value is the staying one in `draw_work.action_stays`, calls the item's action with that
//! value, and then sets `loop_flags.item` to the item's type again, whatever the action did to
//! it. No item is found: nothing happens. The first item is looked at without being checked
//! for the end mark. Refuses a menu without an end in its first 256 items.

use crate::menu::menus_store::{MenuId, MenuItem};
use crate::owners::Owners;

pub use rc2k_core::menu::screen_loop::ActionResult;

/// The highlighted item's action, with its value. What the action leaves is nobody's.
pub fn run_item_action(
    o: Owners<'static>,
    menu: MenuId,
) -> Result<ActionResult, crate::errors::Refused> {
    let menus = o.menus;
    let screens = &menus.screens;
    let items = menu.items(&menus.tables.menus);
    let highlighted: u32 = screens.loop_flags.read().item;
    // The logic is in `rc2k_core::menu::items::highlighted_item`. It asks for item n's type only
    // while item n is there, and for the x of one past the last: the end mark after it.
    let found = rc2k_core::menu::items::highlighted_item(
        highlighted,
        |n| {
            items
                .get(n as usize)
                .map_or(MenuItem::END, |i| i.fixed().id)
        },
        |n| {
            items
                .get(n as usize)
                .map_or(MenuItem::END, |i| i.fixed().x as u32)
        },
    )?;
    if let Some(n) = found {
        let item = &items[n as usize];
        screens.draw_work.write().action_stays =
            item.fixed().action_value == rc2k_core::menu::tables::STAYING_ACTION;
        let action = item.fixed().action;
        if menu == menus.tables.menus.main_menu.id() {
            // The main menu's items run the whole game (an event, a race, a viewer): a trouble
            // the game can go back from inside one leaves it and the main menu goes on.
            let ran = crate::error_dialog::recover::guarded(|| {
                crate::menu::table_calls::call_action(o, action);
                Ok(())
            });
            if let Err(reason) = ran {
                crate::menu::run_front_end::back_at_main_menu(o, &reason);
            }
        } else {
            crate::menu::table_calls::call_action(o, action);
        }
        screens.loop_flags.write().item = item.fixed().id;
    }
    Ok(ActionResult {
        ask_leave: screens.loop_flags.read().ask_leave,
        event_over: screens.event.read().event_over,
        leave_screen: screens.loop_flags.read().leave_screen,
        event_left: screens.loop_flags.read().event_left,
        stays: screens.draw_work.read().action_stays,
    })
}
