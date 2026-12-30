//! The graphics page's two parts: the first has the original game's rows and the screen mode
//! (what "test new mode" acts on), the second the rows added since (rain and snow, frame limit,
//! 3D resolution, HUD area, anisotropic filtering, anti-aliasing, sharp scaling, the driver seen
//! from inside the car). One menu holds both: a part shows its items and hides the others
//! (`screens::draw_graphics_settings`), and one button turns to the other part and back, as the
//! advanced page's does; "back" leaves the page from either.

use crate::errors::Refused;
use crate::menu::owner::Menus;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the second part is shown.
static SECOND: AtomicBool = AtomicBool::new(false);

/// Whether the second part is shown.
pub fn second_part() -> bool {
    SECOND.load(Ordering::Relaxed)
}

/// The page is opened: it starts on its first part.
pub(super) fn reset() {
    SECOND.store(false, Ordering::Relaxed);
}

/// The page shows its other part, with the cursor kept on the turning button.
pub(super) fn turn(menus: &Menus) -> Result<(), Refused> {
    SECOND.fetch_xor(true, Ordering::Relaxed);
    menus.screens.loop_flags.write().item = TURN_ITEM;
    menus.screens.items.set_current(
        crate::menu::screen_items_store::slot::VISUAL_OPTIONS,
        TURN_ITEM,
    );
    Ok(())
}

/// The page's turning button ("more options" on the first part, "first page" on the second).
const TURN_ITEM: u32 = 0x13;
