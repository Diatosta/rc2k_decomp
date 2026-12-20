//! `menu::rally_stages_loop`: the loop of the screen that shows a rally's stages,
//! on the map (`ukmap.png`), before the service area in a championship.
//!
//! The owner: "the screen before the service area in championship that shows that rally's stages".
//!
//! The loop itself is `menu::screen_loop`; this file says what is this screen's own (`SCREEN`):
//! before the loop it clears the Escape flag `draw_work.escape_pressed`; its background comes from
//! `menu::load_background` (a failed load is fatal error 0x80712345); leaving is asked about, and a
//! "no" sets the screen up again.
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{Asking, Callee, List, Screen, ScreenFlag, Step};

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.scene_list,
            table: |_| DRAW_LISTS.rally_stages_scene.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.rally_stages_list.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.rally_stages_overlay.id(),
            run: false,
        },
    ],
    before: &[Step::WriteFlag(ScreenFlag::EscapePressed, false)],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.rally_stages_picture
    }))],
    asking: Some(Asking {
        // A program's itinerary is left by Escape without the question.
        unless: Some(|_| u32::from(crate::menu::program_screen::is_open())),
        ..Asking::DEFAULT
    }),
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.rally_stages.id(),
        slot::RALLY_STAGES,
    )
};
