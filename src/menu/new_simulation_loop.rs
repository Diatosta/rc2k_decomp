//! The loop of the screen that starts a new simulation. Screen-specific part of
//! `menu::screen_loop`: background `sral.png`; leaving is not asked about.

use crate::errors::Refused;
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::owner::Screens;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{Callee, List, SceneVar, Screen, SetUp, Step, screen_entry};
use rc2k_core::scene::carousel::CarouselMenu;

fn before(screens: &Screens) -> Result<(), Refused> {
    screens.items.set_current(
        slot::NEW_SIMULATION,
        screens.items.first(slot::NEW_SIMULATION),
    );
    screens.event.write().event_over = false;
    Ok(())
}

fn set_up_first(set_up: &SetUp) -> Result<(), Refused> {
    let screens = &set_up.menus.screens;
    screens.flow.write().turning = true;
    screens.carousel.write().menu = CarouselMenu::NewSimulation;
    set_up.carousel_with(None)?;
    let item = screens.items.current(slot::NEW_SIMULATION);
    screens.loop_flags.write().item = item;
    screens.carousel.write().front = item.wrapping_sub(1);

    Ok(())
}

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.scene_list,
            table: |_| DRAW_LISTS.new_simulation_scene.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.new_simulation_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.new_simulation_overlay.id(),
            run: false,
        },
    ],
    before: &[Step::DoScreens(before)],
    set_up_first: &[Step::DoSetUp(set_up_first)],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.new_simulation_picture
    }))],
    after_first_frame: &[
        Step::WriteScene(SceneVar::ViewOffsetX, 0x7),
        Step::WriteScene(SceneVar::ViewOffsetY, 0xA),
        Step::WriteScene(SceneVar::ViewZoom, 0x100),
        Step::Call(Callee::PrepareScene),
    ],
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.new_simulation.id(),
        slot::NEW_SIMULATION,
    )
};

pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    screen_entry(o, ScreenId::NewSimulation)
}
