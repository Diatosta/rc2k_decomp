//! The loop of the best scores screen opened from the menus. Screen-specific part of
//! `menu::screen_loop`: background `bascores.png`; leaving is not asked about.

use crate::errors::Refused;
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::owner::Menus;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{Callee, List, Screen, Step, log_line, screen_entry};
use crate::system::owner::System;

/// The first item is current, and the page is one there is: the rallies of the mods in force,
/// and their series' best scores (read again here), may have changed since the screen was last
/// open.
fn before(menus: &Menus, system: &System) -> Result<(), Refused> {
    let order: Vec<usize> = menus
        .lists
        .read()
        .page_titles_b
        .iter()
        .take(rc2k_core::mods::series_scores::GROUPS)
        .map(|&group| group as usize)
        .collect();
    crate::programs::series_scores::refresh(&order);
    let screens = &menus.screens;
    screens.items.set_current(
        slot::VIEW_BEST_SCORES,
        screens.items.first(slot::VIEW_BEST_SCORES),
    );
    let pages = &menus.tables.pages;
    let kept = rc2k_core::menu::steps::kept_scores_page(
        pages.read().scores_page,
        system.records().stage_tables().mod_rally_count() + crate::programs::series_scores::count(),
    );
    pages.write().scores_page = kept;
    Ok(())
}

fn set_up_first() -> Result<(), Refused> {
    log_line(c"BScoresScr: Start");
    Ok(())
}

fn after() -> Result<(), Refused> {
    log_line(c"BScoresScr: End");
    Ok(())
}

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.scene_list,
            table: |_| DRAW_LISTS.view_best_scores_scene.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.view_best_scores_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.setup_list,
            table: |_| DRAW_LISTS.view_best_scores_setup.id(),
            run: true,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.view_best_scores_overlay.id(),
            run: false,
        },
    ],
    before: &[Step::DoMenusSystem(before)],
    set_up_first: &[Step::DoPlain(set_up_first)],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.view_best_scores_picture
    }))],
    after: &[Step::DoPlain(after)],
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.view_best_scores.id(),
        slot::VIEW_BEST_SCORES,
    )
};

pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    screen_entry(o, ScreenId::ViewBestScores)
}
