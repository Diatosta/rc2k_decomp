//! The screen titled "CAR SPECIFICATIONS". Screen-specific part of `menu::screen_loop`:
//! leaving is not asked about; it has a step of its own once a frame, and one after the loop
//! (the shown car kept for the cheats).

use crate::errors::Refused;
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{Callee, Entry, Frames, List, Screen, SetUp, Step, screen_entry};
use rc2k_core::scene::carousel::CarouselMenu;

fn before(entry: &Entry) -> Result<(), Refused> {
    let (menus, data) = (entry.menus, entry.owners.data);
    menus.screens.event.write().shown.car = data.cheats.read().kept_car;
    menus.screens.event.write().shown.car_page = 0x0u32;

    Ok(())
}

fn set_up_first(set_up: &SetUp) -> Result<(), Refused> {
    let screens = &set_up.menus.screens;
    set_up.set_view(-160, -100, 0x100);
    set_up.prepare_scene();
    screens.flow.write().turning = true;
    screens.carousel.write().menu = CarouselMenu::AllCars;
    set_up.carousel_with(None)?;
    let item = screens.items.current(slot::CAR_SPECIFICATION);
    screens.loop_flags.write().item = item;
    screens.carousel.write().front = item.wrapping_sub(1);
    screens.flow.write().turning = false;
    screens.carousel.write().front = screens.event.read().shown.car;
    Ok(())
}

fn after(entry: &Entry) -> Result<(), Refused> {
    let (menus, data) = (entry.menus, entry.owners.data);
    data.cheats.write().kept_car = menus.screens.event.read().shown.car;

    Ok(())
}

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.scene_list,
            table: |_| DRAW_LISTS.car_specification_scene.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.car_specification_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.setup_list,
            table: |_| DRAW_LISTS.car_specification_setup.id(),
            run: true,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.car_specification_overlay.id(),
            run: false,
        },
    ],
    before: &[Step::Do(before)],
    set_up_first: &[Step::DoSetUp(set_up_first)],
    background: &[
        Step::Call(Callee::LoadCarBackground),
        Step::Call(Callee::PlayCarStream),
    ],
    after: &[Step::Do(after)],
    after_restored: &[Step::Call(Callee::StopStream)],
    frames: Frames {
        each_frame: &[Step::Call(Callee::StepCarStream)],
        ..Frames::DEFAULT
    },
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.car_specification.id(),
        slot::CAR_SPECIFICATION,
    )
};

pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    screen_entry(o, ScreenId::CarSpecification)
}
