//! The graphics page's two parts: the first has the original game's rows and the screen mode
//! (what "test new mode" acts on), the second the rows added since (rain and snow, frame limit,
//! 3D resolution, HUD area, anisotropic filtering, anti-aliasing, sharp scaling). One menu holds both: a part
//! shows its items and hides the others (`screens::draw_graphics_settings`), and one button turns
//! to the other part and back, as the advanced page's does.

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

/// The page shows its other part, with the cursor on the button that leads back: "back" on the
/// second part, "more" on the first.
pub(super) fn turn(menus: &Menus) -> Result<(), Refused> {
    let second = !SECOND.fetch_xor(true, Ordering::Relaxed);
    let item = if second { BACK_ITEM } else { TURN_ITEM };
    menus.screens.loop_flags.write().item = item;
    menus
        .screens
        .items
        .set_current(crate::menu::screen_items_store::slot::VISUAL_OPTIONS, item);
    Ok(())
}

/// The page's "back" and "more" buttons.
const BACK_ITEM: u32 = 1;
const TURN_ITEM: u32 = 0x13;
