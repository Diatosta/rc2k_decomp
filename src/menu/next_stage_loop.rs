//! The stage details screen before a stage of a championship, by its title "NEXT STAGE" and
//! its draw list, which is that of `screens::draw_stage_info`. Screen-specific part of
//! `menu::screen_loop`: leaving is asked about; it has a step of its own once a frame.

use crate::errors::Refused;
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::owner::Screens;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{Asking, Callee, Frames, List, Screen, Step, screen_entry};
use rc2k_core::menu::event::MapStage;

fn before(screens: &Screens) -> Result<(), Refused> {
    screens
        .items
        .set_current(slot::NEXT_STAGE, screens.items.first(slot::NEXT_STAGE));
    Ok(())
}

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.scene_list,
            table: |_| DRAW_LISTS.next_stage_scene.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.next_stage_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.next_stage_overlay.id(),
            run: false,
        },
    ],
    before: &[Step::DoScreens(before)],
    after_lists: &[Step::ShowMap(MapStage::Championship)],
    background: &[Step::Call(Callee::DrawStageMap)],
    after_first_frame: &[Step::Call(Callee::PlayStageSpeech)],
    after: &[Step::Call(Callee::StopStream)],
    asking: Some(Asking {
        // A program's stage page is left by Escape without the question.
        unless: Some(|_| u32::from(crate::menu::program_screen::is_open())),
        ..Asking::DEFAULT
    }),
    frames: Frames {
        each_frame: &[Step::Call(Callee::StepCarStream)],
        ..Frames::DEFAULT
    },
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.next_stage.id(),
        slot::NEXT_STAGE,
    )
};

pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    screen_entry(o, ScreenId::NextStage)
}
