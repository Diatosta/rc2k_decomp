//! The loop of the best times screen opened from the menus. Screen-specific part of
//! `menu::screen_loop`: background `btimes.png`; leaving is not asked about.

use crate::errors::Refused;
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::owner::Menus;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{Callee, List, Screen, Step, screen_entry};
use crate::system::owner::System;

/// The first item is current, and the rally and stage shown are ones there are: the rallies of the
/// mods in force may have changed since the screen was last open.
fn before(menus: &Menus, system: &System) -> Result<(), Refused> {
    let screens = &menus.screens;
    screens.items.set_current(
        slot::VIEW_BEST_TIMES,
        screens.items.first(slot::VIEW_BEST_TIMES),
    );
    let view = &menus.play.champ_view;
    let stages = system.records().stage_tables();
    let (set, rally, stage) = {
        let v = view.read();
        (
            v.switches.records_set,
            v.shown_stage.group,
            v.shown_stage.number,
        )
    };
    let rally = rc2k_core::menu::steps::kept_rally(rally, stages.mod_rally_count());
    let stage = rc2k_core::menu::steps::kept_stage(stage, stages.stages_in(set, rally));
    let mut v = view.write();
    v.shown_stage.group = rally;
    v.shown_stage.number = stage;
    Ok(())
}

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.scene_list,
            table: |_| DRAW_LISTS.view_best_times_scene.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.view_best_times_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.setup_list,
            table: |_| DRAW_LISTS.view_best_times_setup.id(),
            run: true,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.view_best_times_overlay.id(),
            run: false,
        },
    ],
    before: &[Step::DoMenusSystem(before)],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.view_best_times_picture
    }))],
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.view_best_times.id(),
        slot::VIEW_BEST_TIMES,
    )
};

pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    screen_entry(o, ScreenId::ViewBestTimes)
}
