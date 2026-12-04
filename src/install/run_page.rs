//! One of the installer's pages (a list menu) run until it is left: the page is told the start
//! (`install::page_actions`), the items are marked, the highlight moved past items that cannot
//! be chosen, the backdrop shown; then each frame: the pieces laid out, measured, placed, the
//! page drawn, a key taken. A key goes to the item (`install::page_key`); if it did nothing, to
//! the page's own keys; if that did nothing either, an arrow moves the highlight
//! (`rc2k_core::install::highlight`), which then passes the items that cannot be chosen. Leaving
//! tells the page the end. The game quitting ends it.
//!
//! Returns the answer, or None when the game was quitting. Refused: a page whose every item
//! cannot be chosen.

use crate::errors::{BadInput, Refused};
use crate::gfx::with_locked_surface::draw_locked;
use crate::install::installer::{copy_picture, run_frame};
use crate::install::page_key::PAST_ITEMS;
use crate::shell::frame::show_frame_now;
use rc2k_core::install::flow::{Answer, Page};
use rc2k_core::install::highlight::{self, Direction};
use rc2k_core::install::items::{self, Arrow};
use rc2k_core::install::model::{self, Kind, List, PageDef, PathProblem};
use std::sync::atomic::Ordering::Relaxed;

const NO_CHOICE: BadInput = BadInput("a page whose every item cannot be chosen");

/// Whether item `item` cannot be chosen.
fn unusable(def: &PageDef, item: usize) -> Result<bool, BadInput> {
    def.items
        .get(item)
        .map(model::Item::unusable)
        .ok_or(PAST_ITEMS)
}

/// The page's marks made again: those its facts give, then the highlight lit.
fn mark(
    list_state: &crate::menu::list_state::ListState,
    facts: &model::Facts,
    def: &mut PageDef,
    highlight: usize,
) -> Result<(), Refused> {
    def.clear_marks();
    def.apply_marks(facts)?;
    mark_highlight(list_state, def, highlight);
    Ok(())
}

/// The highlighted item lit (by the blink clock) unless it has marks.
fn mark_highlight(
    list_state: &crate::menu::list_state::ListState,
    def: &mut PageDef,
    highlight: usize,
) {
    let clock = list_state
        .read()
        .frame_clock
        .wrapping_sub(list_state.read().move_clock);
    def.mark_highlight(highlight, clock);
}

/// `highlight`, or the first item after it in `direction` that can be chosen; refused: none can.
fn settle(def: &PageDef, highlight: usize, direction: Direction) -> Result<usize, BadInput> {
    highlight::first_usable(highlight, def.items.len(), direction, |item| {
        unusable(def, item).map(|unusable| !unusable)
    })?
    .ok_or(NO_CHOICE)
}

/// The item (its number in the list) a tap on the page since the last frame landed on, if it can
/// be chosen: the piece the tap is in belongs to it.
#[cfg(touch_screen)]
fn tapped_item(def: &PageDef, laid: &[crate::install::page_pieces::Piece]) -> Option<usize> {
    use crate::install::page_pieces::Piece;
    use rc2k_core::install::model::Owner;
    let (x, y) = crate::input::touch_pages::take_installer_tap()?;
    let inside = |piece: &Piece| {
        let (px, py) = (piece.x as i32 as f32, piece.y as i32 as f32);
        let width = piece.width as f32;
        // A piece's place is where its text starts or where it is centred, by how the page lays
        // it out: both are taken, from half a width before the place to a width after it.
        x >= px - width / 2.0 && x < px + width && y >= py && y < py + piece.height as f32
    };
    let piece = laid.iter().find(|piece| inside(piece))?;
    // The title's piece belongs to no item.
    let Some(Owner::Item(found)) = piece.item else {
        return None;
    };
    let found = found as usize;
    let usable = def.items.get(found).is_some_and(|item| !item.unusable());
    if usable {
        crate::input::touch_pages::tap_used();
    }
    usable.then_some(found)
}

/// `page` run until it is left; its answer, or None when the game was quitting. The folder
/// page says what is wrong with the folder in `path_problem`, which leaving the drive or the
/// folder page clears.
pub fn run_page(
    install: &'static crate::install::owner::Install,
    o: crate::owners::Owners<'static>,
    page: Page,
    path_problem: &mut PathProblem,
) -> Result<Option<Answer>, Refused> {
    let list_state = &o.menus.list;
    use crate::install as i;
    let (strings, system) = (o.strings, o.system);
    let facts = i::page_state::facts(install, *path_problem);
    let mut def = model::build(List::of(page, facts.drives), &facts)?;
    if page == Page::Folder {
        // The folder typed is the edit's text while the page is shown.
        if let Some(Kind::Edit(edit)) = def.items.get_mut(1).map(|item| &mut item.kind) {
            edit.text = i::page_state::typed_text(install);
        }
    }
    // The answer a key leaves the page with; the page is shown until there is one.
    let mut left = None;
    list_state.write().move_clock = system.session.key_clock.ticks.load(Relaxed);
    list_state.write().key_clock = system.session.key_clock.ticks.load(Relaxed);
    let mut highlight =
        i::page_actions::start(install, page, &mut def, install.highlights.get(page))?;
    // A tap on the page is for its items (`shell::touch_menu`).
    #[cfg(touch_screen)]
    let _taps = crate::input::touch_pages::InstallerPage::begin();
    'page: {
        mark_highlight(list_state, &mut def, highlight);
        highlight = settle(&def, highlight, Direction::Forward)?;
        i::backdrop::show_backdrop(o)?;
        loop {
            let mut laid = def.lay_out();
            i::page_pieces::measure_pieces(o.string_owners(), &def, &mut laid, strings, o.gfx)?;
            i::page_pieces::place_pieces(&def, &mut laid)?;
            run_frame(o, None)?;
            if draw_locked(o.gfx, system, || {
                copy_picture(o.gfx, system)?;
                i::draw_pieces::draw_pieces(o.string_owners(), &def, &laid, strings, o.gfx)?;
                Ok(())
            })?
            .is_some()
            {
                show_frame_now(o);
            }
            list_state.write().frame_clock = system.session.key_clock.ticks.load(Relaxed);
            let key = crate::menu::list_take_key::list_take_key(list_state, o.input);
            if system.session.flags.quitting.is_set() {
                break 'page;
            }
            // A tap on an item highlights it and chooses it, as Enter does.
            #[cfg(touch_screen)]
            let key = match tapped_item(&def, &laid) {
                Some(chosen) => {
                    highlight = chosen;
                    rc2k_core::input::scan_codes::ENTER
                }
                None => key,
            };
            i::page_key::type_into_edit(o, &mut def, highlight)?;
            let arrow = Arrow::of(key);
            if items::page_key(key).is_some() {
                let keyed = i::page_key::page_key(o, install, page, &mut def, highlight, key)?;
                left = keyed.leave.or(left);
                // A key the item did nothing with moves the highlight, if it is an arrow that does.
                let stepped = if keyed.taken {
                    None
                } else {
                    arrow.and_then(|arrow| highlight::moved_by(arrow, highlight, def.items.len()))
                };
                if let Some(item) = stepped {
                    highlight = item;
                }
                if keyed.taken || stepped.is_some() {
                    let frame_clock = list_state.read().frame_clock;
                    list_state.write().move_clock = frame_clock;
                }
            }
            // Whatever the key did, the highlight moves on in the arrow's direction (forward for any
            // other key) past an item that can no longer be chosen.
            mark(list_state, &facts, &mut def, highlight)?;
            highlight = settle(&def, highlight, Direction::of(arrow))?;
            if left.is_some() {
                break;
            }
        }
        i::backdrop::show_backdrop(o)?;
        i::page_actions::end(install, o, page, left, highlight, path_problem)?;
    }
    if page == Page::Folder
        && let Some(Kind::Edit(edit)) = def.items.get(1).map(|item| &item.kind)
    {
        i::page_state::store_typed_text(install, &edit.text);
    }
    install.highlights.set(page, highlight);
    Ok(left)
}
