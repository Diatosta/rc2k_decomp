//! The loop of the advanced page (our own: the switches of `var\ral.cfg`, the drawing threads and
//! the renderer). Screen-specific part of `menu::screen_loop`: the graphics page's background,
//! scene and overlay, and its own draw list (`screens::advanced_page`); leaving is not asked
//! about, and the changes are applied by its "apply" item (`menu::advanced_items`).
use crate::errors::Refused;
use crate::menu::draw_lists_store::DRAW_LISTS;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::Callee;
use crate::menu::screen_loop::{
    Entry, Flow, Frames, List, Screen, ScreenFlag, SetUp, Step, screen_entry,
};

/// A text entry of a program's page being typed into has the frame: the keys are its own.
fn each_frame(entry: &Entry) -> Result<Flow, Refused> {
    // A page that turned to a screen with other pictures has the background loaded again.
    crate::menu::program_page::sync_pictures(entry.owners)?;
    if crate::menu::program_page::type_frame(entry.owners, entry.owners.input)? {
        return Ok(Flow::NextFrame);
    }
    Ok(Flow::On)
}

/// A page with a carousel turns it on the game's ring in the scene: the menus' camera is put in
/// place, and the keys turn the ring themselves (the screen's own left and right do not).
fn set_up_first(set_up: &SetUp) -> Result<(), Refused> {
    if crate::menu::program_page::is_open() {
        // The car choice's view, so that a car on the ring stands where it does there.
        set_up.set_view(7, -50, 0x100);
        set_up.prepare_scene();
    }
    set_up.menus.screens.flow.write().turning = false;
    Ok(())
}

pub const SCREEN: Screen = Screen {
    lists: &[
        List {
            pointer: |m| &m.screens.flow.scene_list,
            table: |_| DRAW_LISTS.advanced_scene.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.draw_list,
            table: |_| DRAW_LISTS.advanced_draw.id(),
            run: false,
        },
        List {
            pointer: |m| &m.screens.flow.overlay_list,
            table: |_| DRAW_LISTS.visual_options_overlay.id(),
            run: false,
        },
    ],
    // The page leaves only by its own buttons: what an earlier screen left set (a race left, a
    // question answered yes) would otherwise end it at the first key that acts on a row.
    before: &[
        Step::WriteFlag(ScreenFlag::EventLeft, false),
        Step::WriteFlag(ScreenFlag::LeaveScreen, false),
    ],
    set_up_first: &[Step::DoSetUp(set_up_first)],
    background: &[Step::Call(Callee::LoadPageBackground)],
    frames: Frames {
        each_frame: &[Step::DoFlow(each_frame)],
        ..Frames::DEFAULT
    },
    ..Screen::new(
        module_path!(),
        |m| m.tables.menus.advanced.id(),
        slot::ADVANCED,
    )
};

/// Opens the page, showing the switches as they are now.
pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    crate::menu::advanced_items::open(o, false);
    let result = screen_entry(o, ScreenId::Advanced);
    crate::menu::advanced_items::close();
    result
}

/// Opens the same screen as the mods' page: the list of the mods, in the order they are looked
/// in, to switch on and off.
pub fn run_mods(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    crate::menu::advanced_items::open(o, true);
    let result = screen_entry(o, ScreenId::Advanced);
    crate::menu::advanced_items::close();
    result
}

/// Opens the same screen on the pages of the mod's program, from page `page` (the mod's entry in
/// the rally modes was picked). Nothing is shown when the program gives no page.
pub fn run_page(
    o: crate::owners::Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    page: u32,
) -> Result<(), crate::errors::Refused> {
    if !crate::menu::advanced_items::open_page(o, mod_id, mod_name, page) {
        crate::menu::advanced_items::close();
        return Ok(());
    }
    let result = screen_entry(o, ScreenId::Advanced);
    crate::menu::advanced_items::close();
    result
}

/// The service of a program's rally: the same screen on the pages of the mod's program, from page
/// `page`, over the page the rally was started from (which is open again when this ends). The rally
/// goes on when the pages end.
pub fn run_service_page(
    o: crate::owners::Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    page: u32,
) -> Result<(), crate::errors::Refused> {
    let aside = crate::menu::program_page::set_aside();
    let result = crate::menu::advanced_items::with_own_keys(|| {
        if !crate::menu::advanced_items::open_service_page(o, mod_id, mod_name, page) {
            return Ok(());
        }
        screen_entry(o, ScreenId::Advanced)
    });
    crate::menu::advanced_items::close();
    crate::menu::program_page::resume(aside);
    result
}
