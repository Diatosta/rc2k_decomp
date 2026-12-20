//! The best times screen of the time trial, by its title "BEST TIMES".
//! Screen-specific part of `menu::screen_loop`: background `btimes.png`; leaving is asked about;
//! left without the question, the highlight is not saved; its own 3D scene list is set before the
//! first frame only. A program's best times (`menu::program_screen`) run on this screen and are
//! left by Escape without the question.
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
            table: |_| DRAW_LISTS.time_trial_best_times_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.time_trial_best_times_overlay.id(),
            run: false,
        },
    ],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.time_trial_best_times_picture
    }))],
    asking: Some(Asking {
        unasked_skips_save: true,
        // A program's best times are left by Escape without the question.
        unless: Some(|_| u32::from(crate::menu::program_screen::is_open())),
        ..Asking::DEFAULT
    }),
    frames: Frames {
        first_frame_lists: Some(&[
            List {
                pointer: |m| &m.screens.flow.scene_list,
                table: |_| DRAW_LISTS.time_trial_best_times_scene.id(),
                run: false,
            },
            List {
                pointer: |m| &m.screens.flow.draw_list,
                table: |_| DRAW_LISTS.time_trial_best_times_draw.id(),
                run: false,
            },
            List {
                pointer: |m| &m.screens.flow.overlay_list,
                table: |_| DRAW_LISTS.time_trial_best_times_overlay.id(),
                run: false,
            },
        ]),
        ..Frames::DEFAULT
    },
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.time_trial_best_times.id(),
        slot::TIME_TRIAL_BEST_TIMES,
    )
};
