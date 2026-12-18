//! The loop of the screen where a championship is saved and its name typed. Screen-specific part of
//! `menu::screen_loop`: background `loadsv.png`; leaving is not asked about; its own 3D scene list
//! is set before the first frame only; the Escape flag is looked at at the top of every frame; it
//! has a step of its own once a frame.

use crate::errors::Refused;
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::owner::{Menus, Screens};
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{
    Callee, Entry, Flow, Frames, Keys, List, Screen, Step, screen_entry,
};
use rc2k_core::saves::auto_slots::{Kind, ListUse};

fn before(screens: &Screens) -> Result<(), Refused> {
    screens.draw_work.write().escape_pressed = false;
    screens.items.set_current(
        slot::SAVE_CHAMPIONSHIP,
        screens.items.first(slot::SAVE_CHAMPIONSHIP),
    );
    Ok(())
}

/// The list opens on a page the player saves into, never on the read-only Auto page.
fn open_on_ordinary_page(menus: &Menus) -> Result<(), Refused> {
    let page = menus.tables.pages.read().save_page;
    menus.tables.pages.write().save_page = Kind::Savegame.page_to_open(page, ListUse::Saving);
    Ok(())
}

fn each_frame(entry: &Entry) -> Result<Flow, Refused> {
    let screens = &entry.menus.screens;
    if screens.entry.read().typing {
        Callee::EditSavegameName.run(entry)?;
        if screens.entry.read().typing {
            return Ok(Flow::NextFrame);
        }
    }
    Ok(Flow::On)
}

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.unread_list,
            table: |_| DRAW_LISTS.unread_draw_list.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.save_championship_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.setup_list,
            table: |_| DRAW_LISTS.save_championship_setup.id(),
            run: true,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.save_championship_overlay.id(),
            run: false,
        },
    ],
    before: &[
        Step::DoScreens(before),
        Step::DoMenus(open_on_ordinary_page),
    ],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.save_championship_picture
    }))],
    keys: Keys {
        escape_leaves: true,
        ..Keys::DEFAULT
    },
    frames: Frames {
        first_frame_lists: Some(&[
            List {
                pointer: |m| &m.screens.flow.scene_list,
                table: |_| DRAW_LISTS.save_championship_scene.id(),
                run: false,
            },
            List {
                pointer: |m| &m.screens.flow.draw_list,
                table: |_| DRAW_LISTS.save_championship_draw.id(),
                run: false,
            },
            List {
                pointer: |m| &m.screens.flow.overlay_list,
                table: |_| DRAW_LISTS.save_championship_overlay.id(),
                run: false,
            },
        ]),
        each_frame: &[Step::DoFlow(each_frame)],
        ..Frames::DEFAULT
    },
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.save_championship.id(),
        slot::SAVE_CHAMPIONSHIP,
    )
};

pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    // A program's series is saved by its program, which is given the state at once.
    if crate::programs::series::runs() {
        return crate::programs::series::save_progress(o, true);
    }
    screen_entry(o, ScreenId::SaveChampionship)
}
