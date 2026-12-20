//! The loop of the best championship scores screen, overall. Screen-specific part of
//! `menu::screen_loop`: background `bascores.png` through `menu::load_background`; leaving is asked
//! about; its own 3D scene list is set before the first frame only. A program's best scores
//! (`menu::program_screen`) run on this screen and are left by Escape without the question.
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{Asking, Callee, Frames, List, Screen, Step};

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.unread_list,
            table: |_| DRAW_LISTS.unread_draw_list.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.best_overall_scores_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.best_overall_scores_overlay.id(),
            run: false,
        },
    ],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.best_overall_scores_picture
    }))],
    asking: Some(Asking {
        // A program's best scores are left by Escape without the question.
        unless: Some(|_| u32::from(crate::menu::program_screen::is_open())),
        ..Asking::DEFAULT
    }),
    frames: Frames {
        first_frame_lists: Some(&[
            List {
                pointer: |m| &m.screens.flow.scene_list,
                table: |_| DRAW_LISTS.best_overall_scores_scene.id(),
                run: false,
            },
            List {
                pointer: |m| &m.screens.flow.draw_list,
                table: |_| DRAW_LISTS.best_overall_scores_draw.id(),
                run: false,
            },
            List {
                pointer: |m| &m.screens.flow.overlay_list,
                table: |_| DRAW_LISTS.best_overall_scores_overlay.id(),
                run: false,
            },
        ]),
        ..Frames::DEFAULT
    },
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.best_overall_scores.id(),
        slot::BEST_OVERALL_SCORES,
    )
};
