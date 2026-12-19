//! The car choice screen as a picker a mod's program opens (`PickCar`): the screen shows the cars
//! the program names, in its order, with a note beside the car shown; a car the program says may
//! not be chosen shows its reason, and Enter on it tells the reason and stays. Leaving with Escape
//! chooses none. The screen is the game's own; with no picker open it is as it always was.
//!
//! The program's half (looking the ids up, telling the program the outcome) is `programs::menus`.

use crate::errors::Refused;
use crate::gfx::typefaces::{FontId, fonts};
use crate::menu::lists_store::CarList;
use crate::menu::owner::Menus;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_screen};
use crate::owners::Owners;
use crate::strings::append_string_by_id::own_text;
use crate::text::draw_text::{Canvas, draw_text};
use rc2k_core::options::advanced::shorten_to_width;
use rc2k_core::programs::interface::picker::{beside, chosen};
use rc2k_core::strings::text::FontMode;
use std::sync::{Mutex, MutexGuard};

/// The x the car's name button is centred on, and the y the note sits at (just over the button,
/// under the cars).
const NOTE_CENTRE_X: i32 = 426;
const NOTE_Y: i32 = 476;
/// The widest the note may be, in pixels: the button's width.
const NOTE_WIDTH: i32 = 340;
/// The title's right edge and y, under the screen's own title.
const TITLE_RIGHT: i32 = 784;
const TITLE_Y: i32 = 82;
const TITLE_WIDTH: i32 = 360;

/// One car of the picker, its texts in the player's language.
#[derive(Clone, Debug)]
pub struct Offer {
    /// The car's place in the cars' table (the game's description number).
    pub car: usize,
    pub note: String,
    pub choosable: bool,
    pub reason: String,
}

/// The picker that is open.
struct Open {
    title: String,
    offers: Vec<Offer>,
    start: usize,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open_picker() -> MutexGuard<'static, Option<Open>> {
    OPEN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Closes the picker when the screen is over, however it ended.
struct Closing;

impl Drop for Closing {
    fn drop(&mut self) {
        *open_picker() = None;
    }
}

/// The screen with `offers` (at least one), starting on offer `start`, for the player `player` (0
/// for the first, whom its title names): the offer the player chose, none when the player left
/// with Escape.
pub fn pick(
    o: Owners<'static>,
    title: String,
    offers: Vec<Offer>,
    start: usize,
    player: u32,
) -> Result<Option<usize>, Refused> {
    use crate::game_data::cars_store::car_handle;
    let menus = o.menus;
    {
        let mut tables = menus.lists.write();
        tables.picked_cars.fill(u32::MAX);
        for (slot, offer) in tables.picked_cars.iter_mut().zip(&offers) {
            *slot = car_handle(offer.car);
        }
    }
    let count = offers.len();
    *open_picker() = Some(Open {
        title,
        offers,
        start,
    });
    let _closing = Closing;
    // The page the picker was asked from is still open under the screen: the screen has the keys.
    let _handed_over = crate::menu::advanced_items::HandedOver::begin();
    // The screen runs for the player who chooses (its title names the player) and sets the
    // carousel's last car; both are put back.
    let current = menus.screens.event.read().current_player;
    let last_car = o.data.cars.table.read().last_car;
    menus.screens.event.write().current_player = player;
    menus.tables.captions.write().left_by_key = false;
    let ran = run_screen(
        ScreenId::SelectCar,
        &Entry::with_cars(o, Some(CarList::Picked)),
    );
    let left_by_key = std::mem::take(&mut menus.tables.captions.write().left_by_key);
    let position = menus.screens.event.read().shown.car;
    menus.screens.event.write().current_player = current;
    o.data.cars.table.write().last_car = last_car;
    ran?;
    Ok(chosen(left_by_key, position, count))
}

/// The position the screen starts on, when a picker is open.
pub fn start() -> Option<u32> {
    open_picker().as_ref().map(|open| open.start as u32)
}

/// The offer of the car the carousel shows, when a picker is open.
fn shown_offer(menus: &Menus) -> Option<Offer> {
    shown_offer_in(open_picker().as_ref()?, menus)
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// The words for a car that may not be chosen and has no reason of its own.
fn fallback(o: Owners<'static>) -> String {
    latin1(&own_text(
        o.strings,
        rc2k_core::strings::own::id::PICKER_REFUSED,
    ))
}

/// Enter on the car shown: it is taken, as the game's button does, unless a picker is open and the
/// car may not be chosen: then its reason is told and the screen stays as it is.
pub fn choose(o: Owners<'static>) -> Result<(), Refused> {
    let menus = o.menus;
    match shown_offer(menus) {
        Some(offer) if !offer.choosable => {
            let words = fallback(o);
            crate::notices::notice(beside(false, &offer.note, &offer.reason, &words));
            menus.screens.draw_work.write().action_stays = true;
        }
        _ => crate::menu::go_back::go_back(menus),
    }
    Ok(())
}

/// `text` in `font`, cut to the `room` pixels of the box that starts at `left`, placed in the box
/// as `mode` says (centred, or ending at its right edge), with its top at `y`.
fn draw_in_box(
    font: FontId,
    mode: FontMode,
    text: &str,
    left: i32,
    room: i32,
    y: i32,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    let width = |t: &str, canvas: &mut dyn Canvas| {
        crate::text::measure_text::text_width(font, &crate::files::ansi_bytes(t), canvas)
    };
    let fits = shorten_to_width(text, room, |t| width(t, canvas));
    let mut bytes = crate::files::ansi_bytes(&fits);
    bytes.push(0);
    let mut placed = font.object(canvas.typefaces()).get();
    placed.mode = mode;
    placed.box_width = room as u32;
    draw_text(&mut placed, &bytes[..], left, y, canvas)?;
    Ok(())
}

/// Draws the picker's note under the cars and its title under the screen's: nothing when no
/// picker is open.
pub fn draw(o: Owners<'static>, canvas: &mut dyn Canvas) -> Result<(), Refused> {
    let (title, offer) = {
        let guard = open_picker();
        let Some(open) = guard.as_ref() else {
            return Ok(());
        };
        (open.title.clone(), shown_offer_in(open, o.menus))
    };
    if !title.is_empty() {
        draw_in_box(
            fonts::SMALL,
            FontMode::Right,
            &title,
            TITLE_RIGHT - TITLE_WIDTH,
            TITLE_WIDTH,
            TITLE_Y,
            canvas,
        )?;
    }
    if let Some(offer) = offer {
        let words = fallback(o);
        let text = beside(offer.choosable, &offer.note, &offer.reason, &words);
        if !text.is_empty() {
            let font = if offer.choosable {
                fonts::CAPTION_A
            } else {
                fonts::ITEM_GREY
            };
            let left = NOTE_CENTRE_X - NOTE_WIDTH / 2;
            draw_in_box(
                font,
                FontMode::Centre,
                text,
                left,
                NOTE_WIDTH,
                NOTE_Y,
                canvas,
            )?;
        }
    }
    Ok(())
}

fn shown_offer_in(open: &Open, menus: &Menus) -> Option<Offer> {
    let at = menus.screens.event.read().shown.car as usize;
    open.offers.get(at).cloned()
}
