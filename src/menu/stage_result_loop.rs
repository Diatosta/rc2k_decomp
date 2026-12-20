//! The loop of a stage's result screen. Seen after a single race's stage. Screen-specific part of
//! `menu::screen_loop`: background `results1.png` through `menu::load_background` (a failed load is
//! fatal error 0x80712345); leaving is asked about; its own 3D scene list is set before the first
//! frame only. Screen: the one player's result after a stage, "RESULTS": the rally and stage,
//! then "driver", "time" and "top speed". A program's result page (`menu::program_screen`) runs
//! on this screen and is left by Escape without the question.
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{Asking, Callee, Frames, List, MenuSound, Screen, ScreenFlag, Step};

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.unread_list,
            table: |_| DRAW_LISTS.unread_draw_list.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.stage_result_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.stage_result_overlay.id(),
            run: false,
        },
    ],
    before: &[Step::WriteFlag(ScreenFlag::EventOver, false)],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.stage_result_picture
    }))],
    after: &[Step::Sound(MenuSound::None)],
    asking: Some(Asking {
        // A program's result page is left by Escape without the question.
        unless: Some(|_| u32::from(crate::menu::program_screen::is_open())),
        ..Asking::DEFAULT
    }),
    frames: Frames {
        first_frame_lists: Some(&[
            List {
                pointer: |m| &m.screens.flow.scene_list,
                table: |_| DRAW_LISTS.stage_result_scene.id(),
                run: false,
            },
            List {
                pointer: |m| &m.screens.flow.draw_list,
                table: |_| DRAW_LISTS.stage_result_draw.id(),
                run: false,
            },
            List {
                pointer: |m| &m.screens.flow.overlay_list,
                table: |_| DRAW_LISTS.stage_result_overlay.id(),
                run: false,
            },
        ]),
        ..Frames::DEFAULT
    },
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.stage_result.id(),
        slot::STAGE_RESULT,
    )
};
