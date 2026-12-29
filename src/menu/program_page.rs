//! The pages of a mod's interface program on the game's list screen (the advanced page's screen,
//! which the Mods page uses too): a title, then a row for each line of the page's widgets in the
//! game's own menu style, with the mod's name always on the screen. The program owns what the page
//! says; this is the half that keeps the pages open, works the keys and passes what the player
//! did to the program (`programs::pages`).
//!
//! The pages open from an entry in the rally modes menu or from an entry on the mod's own page of
//! the Mods list (`Origin`), as the program answers the pick of the entry with `OpenPage`. Each
//! page the program opens after it lies over the one before (`Trail`); `ClosePage` and Escape take
//! the top one off, and the first one's end leaves the screen. After every change the player makes,
//! the program is asked for the page again, so what it answered drives what is shown.

use crate::errors::Refused;
use crate::owners::Owners;
use crate::programs::{
    menus::{Picked, Unable},
    pages,
};
use rc2k_core::programs::interface::page_rows::{
    Event, Look, Row, TooDeep, Trail, screen_after, screen_caption, screen_rows, screens,
};
use rc2k_program::page::PageValue;
use std::sync::{Mutex, MutexGuard};

/// Where the pages were opened from: what leaving the first page does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The rally modes menu: the screen ends and the menu is shown again.
    RallyModes,
    /// The mod's entries on the Mods page: the entries are shown again.
    ModsPage,
    /// The service of a program's rally: the screen ends and the rally goes on.
    Service,
    /// The Mods page's "new mod" row: the page is the game's own form (`new_mod_page`), not a
    /// program's, and leaving it shows the Mods page again.
    NewMod,
}

struct Open {
    mod_id: String,
    mod_name: String,
    origin: Origin,
    trail: Trail,
    title: String,
    rows: Vec<Row>,
    /// How many of the first rows are on every screen.
    header: usize,
    /// Which screen of rows is shown (a page of more than `ROWS_PER_SCREEN` rows has several).
    screen: usize,
    /// The text entry being typed into, when there is one.
    editing: Option<Editing>,
    /// The yes or no question being asked, when there is one.
    asking: Option<Asking>,
    /// The key being captured for an action, when there is one.
    capturing: Option<Capturing>,
    /// The token of the widget whose event the program is answering now.
    event_token: u32,
    /// The backdrop the page asks for.
    backdrop: Option<rc2k_program::page::Backdrop>,
    /// How the page's rows are laid out.
    layout: rc2k_program::page::PageLayout,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open_page() -> MutexGuard<'static, Option<Open>> {
    OPEN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A page left (its mod and its number) with its screen and the caret's row.
type LeftAt = ((String, u32), (usize, usize));

/// Where the player left a page: the screen of its rows and the row the caret was on. Kept for
/// each page of each mod, so a page the player backs out of (to the page under it, or to the menu
/// the pages were opened from) is as it was left when he comes back to it.
static LEFT_AT: Mutex<Vec<LeftAt>> = Mutex::new(Vec::new());

fn left_at() -> MutexGuard<'static, Vec<LeftAt>> {
    LEFT_AT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The page shown, left: its screen and its caret row are kept for when it is shown again.
fn remember_current(o: Owners<'static>) {
    let item = o.menus.screens.loop_flags.read().item;
    let guard = open_page();
    let Some(open) = guard.as_ref() else {
        return;
    };
    let key = (open.mod_id.clone(), open.trail.shown());
    // The caret on a button of the screen (back, the page selector) is not on a row.
    let slot = item
        .checked_sub(super::advanced_items::FIRST_ROW_ITEM)
        .map_or(0, |n| n as usize);
    let place = (open.screen, slot);
    drop(guard);
    let mut kept = left_at();
    match kept.iter_mut().find(|(k, _)| *k == key) {
        Some((_, at)) => *at = place,
        None => kept.push((key, place)),
    }
}

/// The page shown has the screen it was left on, if it was left before.
fn restore_screen(open: &mut Open) {
    let key = (open.mod_id.clone(), open.trail.shown());
    if let Some((_, (screen, _))) = left_at().iter().find(|(k, _)| *k == key) {
        open.screen = (*screen).min(screens(open.rows.len(), open.header) - 1);
    }
}

/// The caret goes to the row of the page shown that it was left on (the first the player can work
/// when that row is gone, is a line told or the page was not left before).
fn restore_caret(o: Owners<'static>) {
    let guard = open_page();
    let Some(open) = guard.as_ref() else {
        return;
    };
    let key = (open.mod_id.clone(), open.trail.shown());
    let rows = screen_of(open);
    drop(guard);
    let slot = left_at()
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, (_, slot))| *slot)
        .filter(|&slot| rows.get(slot).is_some_and(|row| !row.is_static()))
        .unwrap_or_else(|| first_choosable(&rows));
    super::advanced_items::highlight_row(o, slot);
}

fn log(text: &str) {
    crate::program_log::log(&format!("menu: program page: {text}"));
}

/// How many characters a paragraph's line has: the row's text keeps clear of the caret, and the
/// game's font is about 13 pixels to a character.
const TEXT_CHARS: i32 = 52;

/// The width of a text in characters: lines are cut by count, and a row that still does not fit
/// the pixels is shortened when it is drawn.
fn chars(text: &str) -> i32 {
    text.chars().count() as i32
}

/// Whether a program's page is open on the screen.
pub fn is_open() -> bool {
    open_page().is_some()
}

/// What the screen draws of the open page.
pub struct View {
    pub mod_name: String,
    pub title: String,
    /// The rows of the screen shown.
    pub rows: Vec<Row>,
    /// The page selector's caption (the screen's name, or "Page 2 of 3"); none when the page has
    /// one screen.
    pub range: Option<String>,
    /// The question being asked and whether yes is the answer chosen.
    pub asking: Option<(String, bool)>,
    /// How the rows are laid out.
    pub layout: rc2k_program::page::PageLayout,
}

pub fn view() -> Option<View> {
    let guard = open_page();
    let open = guard.as_ref()?;
    let range = screen_rows(open.screen, open.rows.len(), open.header);
    Some(View {
        mod_name: open.mod_name.clone(),
        title: open.title.clone(),
        rows: range
            .iter()
            .map(|&at| {
                let mut row = open.rows[at].clone();
                // The text typed so far, with the cursor.
                if let Some(editing) = open.editing.as_ref().filter(|e| e.at == at) {
                    row.right = rc2k_core::files::ansi::ansi_text(&editing.text) + "_";
                }
                // The row whose widget asked for a key waits for it.
                if open
                    .capturing
                    .as_ref()
                    .is_some_and(|c| c.token != 0 && c.token == row.act.token())
                {
                    match &mut row.look {
                        // A table row's last cell is where its key is told.
                        Look::Cells(cells) => {
                            if let Some(last) = cells.texts.last_mut() {
                                *last = CAPTURE_PROMPT.to_owned();
                            }
                        }
                        _ => row.right = CAPTURE_PROMPT.to_owned(),
                    }
                }
                row
            })
            .collect(),
        range: screen_caption(
            open.screen,
            &open.rows,
            open.header,
            &crate::notices::own_text(rc2k_core::strings::own::id::PAGE_OF),
        ),
        asking: open.asking.as_ref().map(|a| (a.question.clone(), a.yes)),
        layout: open.layout,
    })
}

/// Opens the page `page` of the mod's program, which a pick of its entry asked for. False: the
/// program gave no page (it is off or was stopped for what it answered), and nothing is open.
pub(super) fn open(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    page: u32,
    origin: Origin,
) -> bool {
    // A page asked for after a race belongs to that race, not to a page opened afresh.
    pages::forget_asked();
    super::page_pictures::forget();
    let mut next = Open {
        mod_id: mod_id.to_owned(),
        mod_name: mod_name.to_owned(),
        origin,
        trail: Trail::new(page),
        title: String::new(),
        rows: Vec::new(),
        header: 0,
        screen: 0,
        editing: None,
        asking: None,
        capturing: None,
        event_token: 0,
        backdrop: None,
        layout: rc2k_program::page::PageLayout::List,
    };
    if !rebuild(o, &mut next) {
        log(&format!("{mod_id}: its page {page} did not open"));
        return false;
    }
    restore_screen(&mut next);
    *open_page() = Some(next);
    restore_caret(o);
    true
}

/// The page open, set aside for another screen of pages (the service of a rally the page started)
/// to use the screen's one place; `resume` puts it back.
pub(super) struct SetAside(Option<Open>);

pub(super) fn set_aside() -> SetAside {
    SetAside(open_page().take())
}

pub(super) fn resume(aside: SetAside) {
    // The pages that ran in the meantime forgot the pictures read: the page put back reads its own
    // again, or it would be shown without them (and the screen refuses a picture it was not given).
    super::page_pictures::forget();
    let mut page = aside.0;
    if let Some(open) = &page {
        let failed = rc2k_core::programs::interface::page_rows::picture_sources(&open.rows)
            .into_iter()
            .find_map(|source| super::page_pictures::read(&open.mod_id, source).err());
        if let Some(why) = failed {
            log(&format!("{}: {why}", open.mod_id));
            crate::programs::session::refuse(&open.mod_id, &why);
            page = None;
        }
    }
    *open_page() = page;
}

/// The screen is left: no page stays open for the next screen's keys.
pub(super) fn close() {
    super::new_mod_page::end();
    super::page_ring::forget();
    *open_page() = None;
    pages::forget_asked();
}

/// The pictures of the screen shown and the mod they are of: each starts at the row of its look
/// and covers the rows the screen has left of it.
fn placed_pictures(open: &Open) -> Vec<super::page_pictures::Placed> {
    let shown = screen_of(open);
    shown
        .iter()
        .enumerate()
        .filter_map(|(slot, row)| match &row.look {
            // A carousel's pictures turn on the ring the scene draws, not on the background.
            rc2k_core::programs::interface::page_rows::Look::Picture {
                source,
                rows,
                ring: None,
                ..
            } => Some(super::page_pictures::Placed {
                source: source.clone(),
                slot,
                rows: usize::from(*rows).min(shown.len() - slot),
            }),
            _ => None,
        })
        .collect()
}

/// The page's pictures laid over the background picture as it is loaded (none when no page is
/// open: the pictures noted as laid are cleared).
pub(super) fn lay_pictures(gfx: &crate::gfx::owner::Gfx) -> Result<(), Refused> {
    let (mod_id, placed, backdrop) = {
        let guard = open_page();
        match guard.as_ref() {
            Some(open) => (
                open.mod_id.clone(),
                placed_pictures(open),
                backdrop_quads(open),
            ),
            None => (String::new(), Vec::new(), Vec::new()),
        }
    };
    super::page_pictures::lay(gfx, &mod_id, &placed, &backdrop)
}

/// The see-through quads of the page's backdrop (none when it has none): the game's own panels,
/// tinted into the background so the page's pictures are laid over them.
fn backdrop_quads(open: &Open) -> Vec<rc2k_core::screens::panels::Quad> {
    rc2k_core::screens::page_spots::backdrop_quads(
        open.layout,
        open.backdrop,
        rc2k_core::screens::panels::FULL_SEE,
    )
}

/// Each frame: when the screen shown has other pictures than the background has, the background
/// is loaded again.
pub(super) fn sync_pictures(o: Owners<'static>) -> Result<(), Refused> {
    let (wanted, backdrop) = open_page().as_ref().map_or_else(Default::default, |open| {
        (placed_pictures(open), backdrop_quads(open))
    });
    if super::page_pictures::changed(&wanted, &backdrop) {
        super::advanced_items::reload_background(o)?;
    }
    Ok(())
}

/// Builds the page the trail shows, and lays out its rows. False when the program gave none.
fn rebuild(o: Owners<'static>, open: &mut Open) -> bool {
    let built = match open.origin {
        Origin::NewMod => super::new_mod_page::page(),
        _ => pages::build(o, &open.mod_id, open.trail.shown()),
    };
    let Some(page) = built else {
        return false;
    };
    // A picture the page names is read now: one that cannot be stops the program with the reason.
    for widget in &page.widgets {
        // Every picture of a carousel turns on its ring.
        let sources: Vec<&rc2k_program::page::PictureSource> = match widget {
            rc2k_program::page::Widget::Picture { source, .. } => vec![source],
            rc2k_program::page::Widget::Carousel { items, .. } => {
                items.iter().map(|item| &item.source).collect()
            }
            _ => Vec::new(),
        };
        if let Some(why) = sources
            .into_iter()
            .find_map(|source| super::page_pictures::read(&open.mod_id, source).err())
        {
            log(&format!("{}: {why}", open.mod_id));
            crate::programs::session::refuse(&open.mod_id, &why);
            return false;
        }
    }
    // A car a table shows must be one in force: its picture is the game's or its mod's.
    let cars = crate::race::active_cars::count() as u32;
    if let Some(car) = rc2k_core::programs::interface::page_rows::highest_car(&page)
        && car >= cars
    {
        let why = format!(
            "its page shows car {car}, and the cars in force are 0 to {}",
            cars - 1
        );
        log(&format!("{}: {why}", open.mod_id));
        crate::programs::session::refuse(&open.mod_id, &why);
        return false;
    }
    open.title = page.title.clone();
    open.layout = page
        .widgets
        .iter()
        .find_map(|widget| match widget {
            rc2k_program::page::Widget::Layout(layout) => Some(*layout),
            _ => None,
        })
        .unwrap_or_default();
    open.backdrop = page.widgets.iter().find_map(|widget| match widget {
        rc2k_program::page::Widget::Backdrop(style) => Some(*style),
        _ => None,
    });
    open.rows = rc2k_core::programs::interface::page_rows::rows(&page, TEXT_CHARS, &chars);
    open.header = rc2k_core::programs::interface::page_rows::header_rows(&page, TEXT_CHARS, &chars);
    open.screen = open.screen.min(screens(open.rows.len(), open.header) - 1);
    true
}

/// The rows of the screen shown.
fn screen_of(open: &Open) -> Vec<Row> {
    screen_rows(open.screen, open.rows.len(), open.header)
        .into_iter()
        .map(|at| open.rows[at].clone())
        .collect()
}

/// The first row of the screen shown that the moves stop on (the first when none does).
fn first_choosable(rows: &[Row]) -> usize {
    rows.iter().position(|r| !r.is_static()).unwrap_or(0)
}

/// The highlight on the first row of the screen the player can work.
fn highlight_first(o: Owners<'static>) {
    let guard = open_page();
    let Some(open) = guard.as_ref() else {
        return;
    };
    let rows = screen_of(open);
    let first = first_choosable(&rows);
    drop(guard);
    super::advanced_items::highlight_row(o, first);
}

/// After the page was built again: the highlight stays on its row, or moves to the first row the
/// player can work when that row is gone or is a line told.
fn keep_highlight(o: Owners<'static>) {
    let item = o.menus.screens.loop_flags.read().item;
    let slot = item.saturating_sub(super::advanced_items::FIRST_ROW_ITEM) as usize;
    let guard = open_page();
    let Some(open) = guard.as_ref() else {
        return;
    };
    let rows = screen_of(open);
    let holds = rows.get(slot).is_some_and(|row| !row.is_static());
    let first = first_choosable(&rows);
    drop(guard);
    if !holds {
        super::advanced_items::highlight_row(o, first);
    }
}

/// Enter on the row slot `slot` of the screen: the row's widget is worked as Enter does it.
pub(super) fn choose(o: Owners<'static>, slot: u8) -> Result<(), Refused> {
    if begin_typing(slot) || begin_asking(slot) {
        return Ok(());
    }
    // Enter on a carousel steps it on, as the right key does.
    turn_ring(o, slot, true);
    work(o, slot, Row::pick)
}

/// What the screen draws of a carousel on the page: its items and the one in front, and the rows
/// of the screen it is over.
pub struct RingView {
    pub mod_id: String,
    pub items: Vec<rc2k_program::page::PictureSource>,
    pub selected: u32,
    /// The screen's row the carousel starts at and the rows it covers.
    pub slot: usize,
    pub rows: usize,
}

/// The carousel of the screen shown, if the page has one.
pub fn ring_view() -> Option<RingView> {
    use rc2k_core::programs::interface::page_rows::Look;
    let guard = open_page();
    let open = guard.as_ref()?;
    let shown = screen_of(open);
    shown
        .iter()
        .enumerate()
        .find_map(|(slot, row)| match &row.look {
            Look::Picture {
                rows,
                ring: Some(ring),
                ..
            } => Some(RingView {
                mod_id: open.mod_id.clone(),
                items: ring.items.clone(),
                selected: ring.selected,
                slot,
                rows: usize::from(*rows).min(shown.len() - slot),
            }),
            _ => None,
        })
}

/// A key on the carousel row in `slot` turns the game's ring (`up`: the right key); the program is
/// told the item's place as for any choice.
fn turn_ring(o: Owners<'static>, slot: u8, up: bool) {
    let is_ring = {
        let guard = open_page();
        guard.as_ref().is_some_and(|open| {
            screen_of(open)
                .get(usize::from(slot))
                .is_some_and(|row| row.is_ring() && row.enabled)
        })
    };
    if is_ring {
        super::page_ring::turn(o.menus, up);
    }
}

/// The left key (`up` false) or the right key on the row slot `slot`.
pub(super) fn step(o: Owners<'static>, slot: u8, up: bool) -> Result<(), Refused> {
    // A row the keys change nothing on leaves them to the page arrows.
    if turn_by_arrows(o, slot, up) {
        return Ok(());
    }
    turn_ring(o, slot, up);
    work(o, slot, |row| row.step(up))
}

/// The page arrows: the right key (`up`) or the left on a row that takes neither turns the page's
/// screens on or back, round the ends; a page of one screen stays as it is. True when the key was
/// the arrows'.
fn turn_by_arrows(o: Owners<'static>, slot: u8, up: bool) -> bool {
    {
        let mut guard = open_page();
        let Some(open) = guard.as_mut() else {
            return false;
        };
        let count = screens(open.rows.len(), open.header);
        let on_a_turning_row = screen_rows(open.screen, open.rows.len(), open.header)
            .get(usize::from(slot))
            .and_then(|&at| open.rows.get(at))
            .is_some_and(Row::turns_screens);
        if count < 2 || !on_a_turning_row {
            return false;
        }
        open.screen = screen_after(open.screen, count, up);
    }
    // The highlight stays on its place when the new screen has a row there to go on turning from.
    let keeps = {
        let guard = open_page();
        let rows = guard.as_ref().map(screen_of).unwrap_or_default();
        rows.get(usize::from(slot))
            .filter(|row| row.turns_screens() && !row.is_static())
            .map(|_| usize::from(slot))
            .unwrap_or_else(|| first_choosable(&rows))
    };
    super::advanced_items::highlight_row(o, keeps);
    true
}

/// What the player did on the row in `slot` (`event` says what it comes to for the row) is told to
/// the program, and what it answers is done.
fn work(
    o: Owners<'static>,
    slot: u8,
    event: impl Fn(&Row) -> Option<Event>,
) -> Result<(), Refused> {
    let change = {
        let guard = open_page();
        let Some(open) = guard.as_ref() else {
            return Ok(());
        };
        let at = screen_rows(open.screen, open.rows.len(), open.header)
            .get(usize::from(slot))
            .copied();
        at.and_then(|at| open.rows.get(at)).and_then(event)
    };
    match change {
        Some(change) => tell(o, change),
        None => Ok(()),
    }
}

/// A change of the open page is told to the program, and what it answers is done.
fn tell(o: Owners<'static>, (token, value): Event) -> Result<(), Refused> {
    let (mod_id, mod_name, page) = {
        let guard = open_page();
        let Some(open) = guard.as_ref() else {
            return Ok(());
        };
        (
            open.mod_id.clone(),
            open.mod_name.clone(),
            open.trail.shown(),
        )
    };
    if let Some(open) = open_page().as_mut() {
        open.event_token = token;
    }
    if is_the_games_form() {
        return tell_form(o, token, &value);
    }
    let picked = pages::event(o, &mod_id, &mod_name, page, token, value)?;
    // The program may have run a race or shown a message: the screen goes on with its page, the
    // page's background is loaded again.
    stay_on_the_page(o);
    super::advanced_items::reload_background(o)?;
    done(o, &mod_id, picked)
}

/// Whether the page open is the game's own form, which no program answers.
fn is_the_games_form() -> bool {
    open_page()
        .as_ref()
        .is_some_and(|open| open.origin == Origin::NewMod)
}

/// A change on the game's own form: the form takes it and is shown again, or the mod it asked
/// for was made and the form is over (the list shows the new mod).
fn tell_form(o: Owners<'static>, token: u32, value: &PageValue) -> Result<(), Refused> {
    match super::new_mod_page::event(o, token, value)? {
        super::new_mod_page::Done::Made => {
            *open_page() = None;
            super::advanced_items::back_to_mods_list(o);
            Ok(())
        }
        super::new_mod_page::Done::Shown => {
            let mut guard = open_page();
            let rebuilt = guard.as_mut().is_some_and(|open| rebuild(o, open));
            drop(guard);
            if !rebuilt {
                return leave(o);
            }
            keep_highlight(o);
            Ok(())
        }
    }
}

/// What the row shows while the game waits for the player's key.
const CAPTURE_PROMPT: &str = "press a key";

/// A key being captured for one of the driving actions.
struct Capturing {
    /// The token of the widget that asked.
    token: u32,
    /// The mod whose program asked: it is asked for the page again when the capture ends.
    mod_id: String,
}

/// The program asked for the key of `action` to be captured (`CaptureKey`): the game's own
/// redefining starts on the action's key place, with the player's keys as its work copy, and the
/// page's keys are the redefining's until a key is taken or Escape ends it. Refused, in words: an
/// action the game has not, a page not open, a capture already going on.
pub(crate) fn begin_capture(o: Owners<'static>, mod_id: &str, action: &str) -> Result<(), Unable> {
    let place = rc2k_core::programs::game_options::key_action(action)
        .ok_or_else(|| {
            Unable::Asked(format!(
                "captures a key for the action {action:?}, which the game has not"
            ))
        })?
        .place as u32;
    let mut guard = open_page();
    let Some(open) = guard.as_mut() else {
        return Err(Unable::Asked("captures a key with no page open".into()));
    };
    if open.capturing.is_some() {
        return Err(Unable::Asked(
            "captures a key while another capture is going on".into(),
        ));
    }
    let player = crate::game_data::player::player(&o.data.slots, 0)
        .ok_or_else(|| Unable::Now("there is no player to give a key to".into()))?;
    let keys = player.get().keys;
    o.menus.keys.tables_mut().redefined_keys[..keys.len()].copy_from_slice(&keys);
    super::choose_key::choose_key(&o.menus.screens, place);
    open.capturing = Some(Capturing {
        token: open.event_token,
        mod_id: mod_id.to_owned(),
    });
    Ok(())
}

/// One frame of a key's capture: the game's redefining takes the key (Escape gives it up, a
/// reserved key is not taken and the wait goes on). When it ends, the keys are kept and the page is
/// asked for again. True while the capture goes on.
fn capture_frame(o: Owners<'static>) -> Result<bool, Refused> {
    let waiting = open_page()
        .as_ref()
        .is_some_and(|open| open.capturing.is_some());
    if !waiting {
        return Ok(false);
    }
    super::redefine_keys::redefine_key(
        o.menus,
        o.input,
        crate::game_data::player::player(&o.data.slots, 0),
    )?;
    if o.menus.screens.entry.read().redefining_key {
        return Ok(true);
    }
    let mod_id = open_page()
        .as_mut()
        .and_then(|open| open.capturing.take())
        .map(|c| c.mod_id);
    crate::saves::save_game_data::save_options_when_left(o);
    if let Some(mod_id) = mod_id {
        done(o, &mod_id, Some(Picked::Done))?;
    }
    Ok(true)
}

/// A text the player is typing on an entry row.
struct Editing {
    token: u32,
    /// Where the row is among the page's rows.
    at: usize,
    /// The text so far, as the game's name fields keep text (Windows-1252).
    text: Vec<u8>,
    max: usize,
}

/// Enter on the row in `slot`, when it is a text entry: the typing begins with its text.
fn begin_typing(slot: u8) -> bool {
    let mut guard = open_page();
    let Some(open) = guard.as_mut() else {
        return false;
    };
    let Some(at) = screen_rows(open.screen, open.rows.len(), open.header)
        .get(usize::from(slot))
        .copied()
    else {
        return false;
    };
    let Some((token, max)) = open.rows.get(at).and_then(Row::entry) else {
        return false;
    };
    let mut text = crate::files::ansi_bytes(&open.rows[at].right);
    text.truncate(usize::from(max));
    open.editing = Some(Editing {
        token,
        at,
        text,
        max: usize::from(max),
    });
    true
}

/// A yes or no question asked on an ask row.
struct Asking {
    token: u32,
    question: String,
    /// Whether the answer chosen is yes (it starts as no).
    yes: bool,
}

/// Enter on the row in `slot`, when it is an ask row: its question is put to the player.
fn begin_asking(slot: u8) -> bool {
    let mut guard = open_page();
    let Some(open) = guard.as_mut() else {
        return false;
    };
    let Some(at) = screen_rows(open.screen, open.rows.len(), open.header)
        .get(usize::from(slot))
        .copied()
    else {
        return false;
    };
    let Some((token, question)) = open.rows.get(at).and_then(Row::question) else {
        return false;
    };
    open.asking = Some(Asking {
        token,
        question: question.to_owned(),
        yes: false,
    });
    true
}

/// One frame of a question: the arrow keys turn the answer on the button between yes and no (the
/// game's spinner, which two answers make a toggle), Enter answers with the one shown, the key of the game's yes word and of its no
/// word answer at once, Escape answers no. What the program is told is `PageValue::Bool`.
fn ask_frame(o: Owners<'static>, input: &crate::input::owner::Input) -> Result<(), Refused> {
    use rc2k_core::input::key_meaning::KeyMeaning;
    let key = crate::input::take_key::take_key(input);
    let answer = {
        let mut guard = open_page();
        let Some(asking) = guard.as_mut().and_then(|open| open.asking.as_mut()) else {
            return Ok(());
        };
        match KeyMeaning::of(key) {
            KeyMeaning::Left | KeyMeaning::Up | KeyMeaning::Right | KeyMeaning::Down => {
                asking.yes = !asking.yes;
                None
            }
            KeyMeaning::Enter => Some(asking.yes),
            KeyMeaning::Escape => Some(false),
            KeyMeaning::Delete | KeyMeaning::Backspace | KeyMeaning::Digit | KeyMeaning::Other => {
                match crate::input::yes_no_key::answer_for_key(
                    o.string_owners(),
                    input,
                    u32::from(key),
                )? {
                    crate::input::yes_no_key::YES => Some(true),
                    crate::input::yes_no_key::NO => Some(false),
                    _ => None,
                }
            }
        }
        .map(|yes| (asking.token, yes))
    };
    if let Some((token, yes)) = answer {
        if let Some(open) = open_page().as_mut() {
            open.asking = None;
        }
        tell(o, (token, PageValue::Bool(yes)))?;
    }
    Ok(())
}

/// Whether a text entry is being typed into or a question asked: the page's keys are theirs.
pub fn typing() -> bool {
    open_page().as_ref().is_some_and(|open| {
        open.editing.is_some() || open.asking.is_some() || open.capturing.is_some()
    })
}

/// One frame of the typing: the characters typed are added (the game's name fields' limits:
/// printable, and no more than the entry holds), Backspace takes one off, Delete clears, Enter ends
/// the typing and tells the program the text, Escape gives it up. False when no typing is going on.
pub(super) fn type_frame(
    o: Owners<'static>,
    input: &crate::input::owner::Input,
) -> Result<bool, Refused> {
    use rc2k_core::menu::text_entry::{Key, key};
    if !typing() {
        return Ok(false);
    }
    if capture_frame(o)? {
        return Ok(true);
    }
    if open_page()
        .as_ref()
        .is_some_and(|open| open.asking.is_some())
    {
        ask_frame(o, input)?;
        return Ok(true);
    }
    let typed = crate::input::typed_text::take();
    let pressed = key(crate::input::take_key::take_key(input));
    let told = {
        let mut guard = open_page();
        let Some(open) = guard.as_mut() else {
            return Ok(false);
        };
        let Some(editing) = open.editing.as_mut() else {
            return Ok(false);
        };
        for &c in &typed.chars {
            if c >= 0x20 && editing.text.len() < editing.max {
                editing.text.push(c);
            }
        }
        match pressed {
            Key::Backspace => {
                editing.text.pop();
                None
            }
            Key::Clear => {
                editing.text.clear();
                None
            }
            Key::Escape => {
                open.editing = None;
                None
            }
            Key::Enter => open.editing.take().map(|editing| {
                (
                    editing.token,
                    PageValue::Text(rc2k_core::files::ansi::ansi_text(&editing.text)),
                )
            }),
            Key::None | Key::Other(_) => None,
        }
    };
    if let Some(change) = told {
        tell(o, change)?;
    }
    Ok(true)
}

/// What a race left set on its way out (the player chose the main menu, or the event was over)
/// would end this screen and every one under it: the player is back on the page the race was
/// started from, and leaves it by the page's own ways.
fn stay_on_the_page(o: Owners<'static>) {
    super::leaving::with_leaving(o.menus, |leaving| {
        leaving.event_left = false;
        leaving.leave_screen = false;
        leaving.left_with_carry = false;
        leaving.ask_leave = false;
    });
    o.menus.screens.event.write().event_over = false;
}

/// What the program answered a change with is carried out on the screen: the same page built
/// again, another one on top of it, the top one closed, or (the program gave no answer) the
/// screen left. A page the program asked to see after a race comes last.
fn done(o: Owners<'static>, mod_id: &str, picked: Option<Picked>) -> Result<(), Refused> {
    match picked {
        None => return leave(o),
        Some(Picked::OpenPage(page)) => open_on_top(o, page)?,
        Some(Picked::ClosePage) => {
            if !close_top(o) {
                return leave(o);
            }
        }
        Some(Picked::Done | Picked::NotAnEntry | Picked::OpenSettings) => {
            let mut guard = open_page();
            let rebuilt = guard.as_mut().is_some_and(|open| rebuild(o, open));
            drop(guard);
            if !rebuilt {
                return leave(o);
            }
            keep_highlight(o);
        }
    }
    match pages::take_asked(mod_id) {
        Some(page) if is_open() => open_on_top(o, page),
        _ => Ok(()),
    }
}

/// `OpenPage(page)`: the page is put on the trail and built, and shown from its first row.
fn open_on_top(o: Owners<'static>, page: u32) -> Result<(), Refused> {
    remember_current(o);
    let mut guard = open_page();
    let Some(open) = guard.as_mut() else {
        return Ok(());
    };
    if let Err(TooDeep) = open.trail.open(page) {
        let why = format!(
            "has more than {} pages open",
            rc2k_program::limits::MAX_OPEN_PAGES
        );
        log(&format!("{}: {why}", open.mod_id));
        let mod_id = open.mod_id.clone();
        drop(guard);
        crate::programs::session::refuse(&mod_id, &why);
        return leave(o);
    }
    open.screen = 0;
    // A page opened afresh reads its pictures again.
    super::page_pictures::forget();
    let built = rebuild(o, open);
    if built {
        restore_screen(open);
    }
    drop(guard);
    if !built {
        return leave(o);
    }
    restore_caret(o);
    Ok(())
}

/// The page shown is closed and the one under it built again. False when it was the first.
fn close_top(o: Owners<'static>) -> bool {
    remember_current(o);
    let mut guard = open_page();
    let Some(open) = guard.as_mut() else {
        return false;
    };
    if !open.trail.close() {
        return false;
    }
    open.screen = 0;
    let built = rebuild(o, open);
    if built {
        restore_screen(open);
    }
    drop(guard);
    if !built {
        // The page under it is not there any more: the pages end.
        let _ = leave(o);
        return true;
    }
    restore_caret(o);
    true
}

/// The pages end: the Mods page shows its entries again, and the rally modes menu is shown.
fn leave(o: Owners<'static>) -> Result<(), Refused> {
    let origin = open_page().as_ref().map(|open| open.origin);
    pages::forget_asked();
    match origin {
        Some(Origin::ModsPage) => {
            *open_page() = None;
            super::advanced_items::back_to_mod_menu(o);
        }
        Some(Origin::NewMod) => {
            *open_page() = None;
            super::new_mod_page::end();
            super::advanced_items::back_to_mods_actions(o);
        }
        // The screen ends; its page stays on it until then, and `close` clears it.
        Some(Origin::RallyModes | Origin::Service) => crate::menu::go_back::go_back(o.menus),
        None => {}
    }
    Ok(())
}

/// Escape: the page shown is closed. True: the key was used; false: the first page of the rally
/// modes' entry is shown, and the screen's own Escape leaves.
pub(super) fn escape(o: Owners<'static>) -> bool {
    // The first page too is left as it was: it is shown so when the entry is picked again.
    remember_current(o);
    let origin = match open_page().as_ref() {
        Some(open) => open.origin,
        None => return false,
    };
    if close_top(o) {
        return true;
    }
    match origin {
        Origin::RallyModes | Origin::Service => false,
        Origin::ModsPage | Origin::NewMod => {
            let _ = leave(o);
            true
        }
    }
}

/// The button of a page that has more rows than a screen shows: the next screen of rows, the first
/// after the last.
pub(super) fn turn_screen(o: Owners<'static>) {
    if turn_to(true) {
        highlight_first(o);
    }
}

/// The page selector's left or right key (`up`: the right one): the screen back or on, round the
/// ends, with the selector still the highlighted item.
pub(super) fn step_screen(up: bool) {
    turn_to(up);
}

/// Turns the open page's screen on (`up`) or back; false when no page is open.
fn turn_to(up: bool) -> bool {
    let mut guard = open_page();
    let Some(open) = guard.as_mut() else {
        return false;
    };
    open.screen = screen_after(open.screen, screens(open.rows.len(), open.header), up);
    true
}
