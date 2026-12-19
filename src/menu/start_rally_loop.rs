//! The mode menu, titled "START RALLY". Screen-specific part of `menu::screen_loop`: background
//! `sral.png`; leaving is not asked about; the next frame begins with the steps after the first
//! frame; it has steps of its own first on leaving; the menu sound is cleared every frame.

use crate::errors::Refused;
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::owner::Menus;
use crate::menu::owner::Tables;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{
    Callee, Entry, Flow, Frames, List, Screen, SetUp, Step, screen_entry,
};
use rc2k_core::scene::carousel::CarouselMenu;

/// The mods' programs are asked for their entries when the menu opens, before the carousel is made
/// with an object for each; the models the entries show are loaded first. A program's own ring has
/// its items already.
fn ask_programs(entry: &Entry) -> Result<(), Refused> {
    if !crate::menu::program_screen::ring_open() {
        crate::menu::rally_modes::refresh(entry.owners)?;
    }
    let models: Vec<String> = crate::programs::menus::rally_mode_objects()
        .into_iter()
        .filter_map(|object| match object {
            Some(rc2k_program::menu::MenuObject::Model(id)) => Some(id),
            _ => None,
        })
        .collect();
    crate::menu::ring_models::load(entry.owners, &models)
}

fn set_up_first(set_up: &SetUp) -> Result<(), Refused> {
    let screens = &set_up.menus.screens;
    screens.flow.write().turning = true;
    screens.carousel.write().menu = CarouselMenu::StartRally;
    set_up.carousel_with(None)?;
    // An entry of a program that was the last chosen may not be there any more.
    let item = crate::menu::rally_modes::kept_item(screens.items.current(slot::START_RALLY));
    screens.loop_flags.write().item = item;
    screens.carousel.write().front = crate::menu::rally_modes::carousel_entry(item);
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

fn leaving(menus: &Menus) -> Result<(), Refused> {
    if menus.tables.captions.read().left_by_key {
        crate::menu::go_back::go_back(menus);
    }
    Ok(())
}

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.scene_list,
            table: |_| DRAW_LISTS.start_rally_scene.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.start_rally_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.start_rally_overlay.id(),
            run: false,
        },
    ],
    before: &[Step::Do(ask_programs)],
    set_up_first: &[Step::DoSetUp(set_up_first)],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.start_rally_picture
    }))],
    after_first_frame: &[Step::DoTablesFlow(after_first_frame)],
    leaving: &[Step::DoMenus(leaving)],
    frames: Frames {
        next_frame_repeats_first: true,
        clears_menu_sound: true,
        ..Frames::DEFAULT
    },
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.start_rally.id(),
        slot::START_RALLY,
    )
};

pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    screen_entry(o, ScreenId::StartRally)
}
