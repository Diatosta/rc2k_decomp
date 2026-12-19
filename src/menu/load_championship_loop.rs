//! The loop of the screen where a saved championship is loaded. Screen-specific part of
//! `menu::screen_loop`: background `loadsv.png`; leaving is not asked about; its own 3D scene list
//! is set before the first frame only; the Escape flag is looked at at the top of every frame.
//! As it opens, the mods' programs are asked for the saved states of their Mods pages, and the
//! list opens on the page it was left on, or on the last there is when that page has gone.

use crate::errors::Refused;
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::owner::Screens;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{
    Callee, Entry, Frames, Keys, List, Screen, ScreenFlag, Step, screen_entry,
};

/// The mods' saved states asked for, and the page kept to the pages the list has now.
fn mods_entries(entry: &Entry) -> Result<(), Refused> {
    let o = entry.owners;
    crate::programs::saved_games::refresh(o);
    let page = o.menus.tables.pages.read().save_page;
    o.menus.tables.pages.write().save_page = rc2k_core::saves::mods_pages::page_to_open(
        page,
        rc2k_core::saves::auto_slots::ListUse::Loading,
        crate::programs::saved_games::count(),
    );
    Ok(())
}

fn before(screens: &Screens) -> Result<(), Refused> {
    screens.draw_work.write().escape_pressed = false;
    screens.items.set_current(
        slot::LOAD_CHAMPIONSHIP,
        screens.items.first(slot::LOAD_CHAMPIONSHIP),
    );
    Ok(())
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
            table: |_| DRAW_LISTS.load_championship_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.setup_list,
            table: |_| DRAW_LISTS.load_championship_setup.id(),
            run: true,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.load_championship_overlay.id(),
            run: false,
        },
    ],
    before: &[Step::Do(mods_entries), Step::DoScreens(before)],
    background: &[Step::Call(Callee::LoadBackground(|m| {
        &m.texts.load_championship_picture
    }))],
    after: &[Step::WriteFlag(ScreenFlag::LeftByKey, false)],
    keys: Keys {
        escape_leaves: true,
        ..Keys::DEFAULT
    },
    frames: Frames {
        first_frame_lists: Some(&[
            List {
                pointer: |m| &m.screens.flow.scene_list,
                table: |_| DRAW_LISTS.load_championship_scene.id(),
                run: false,
            },
            List {
                pointer: |m| &m.screens.flow.draw_list,
                table: |_| DRAW_LISTS.load_championship_draw.id(),
                run: false,
            },
            List {
                pointer: |m| &m.screens.flow.overlay_list,
                table: |_| DRAW_LISTS.load_championship_overlay.id(),
                run: false,
            },
        ]),
        ..Frames::DEFAULT
    },
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.load_championship.id(),
        slot::LOAD_CHAMPIONSHIP,
    )
};

pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    screen_entry(o, ScreenId::LoadChampionship)
}
