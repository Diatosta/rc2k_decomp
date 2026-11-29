//! The start screen of the normal championship, by its title "NEW SIMULATION" and its place in the
//! mode menu. Screen-specific part of `menu::screen_loop`: background `sral.png`; leaving is not
//! asked about; the next frame begins with the steps after the first frame.

use crate::errors::Refused;
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::owner::Tables;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{
    Callee, Flow, Frames, List, Screen, ScreenFlag, SetUp, Step, screen_entry,
};
use rc2k_core::scene::carousel::CarouselMenu;

fn set_up_first(set_up: &SetUp) -> Result<(), Refused> {
    let menus = set_up.menus;
    menus.tables.captions.write().left_by_key = false;
    menus.screens.flow.write().turning = true;
    menus.screens.carousel.write().menu = CarouselMenu::NewSimulation;
    set_up.carousel_with(None)?;
    let item = menus
        .screens
        .items
        .current(slot::CHAMPIONSHIP_NEW_SIMULATION);
    menus.screens.loop_flags.write().item = item;
    menus.screens.carousel.write().front = item.wrapping_sub(1);
    set_up.set_view(7, 10, 0x100);
    set_up.prepare_scene();
    Ok(())
}

fn after_first_frame(tables: &Tables) -> Result<Flow, Refused> {
    if tables.captions.read().left_by_key {
        tables.captions.write().left_by_key = false;
        return Ok(Flow::SetUp);
    }
    Ok(Flow::On)
}

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.scene_list,
            table: |_| DRAW_LISTS.championship_new_simulation_scene.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.championship_new_simulation_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.championship_new_simulation_overlay.id(),
            run: false,
        },
    ],
    before: &[Step::WriteFlag(ScreenFlag::EventOver, false)],
    set_up_first: &[Step::DoSetUp(set_up_first)],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.championship_new_simulation_picture
    }))],
    after_first_frame: &[Step::DoTablesFlow(after_first_frame)],
    frames: Frames {
        next_frame_repeats_first: true,
        ..Frames::DEFAULT
    },
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.championship_new_simulation.id(),
        slot::CHAMPIONSHIP_NEW_SIMULATION,
    )
};

pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    screen_entry(o, ScreenId::ChampionshipNewSimulation)
}
