//! What the game has that the career is made of: the cars the dealer sells, the cars the rivals
//! drive and the rallies of the calendar. Asked of the game once, with two queries, and kept
//! for as long as the program runs.

use crate::rules::{self, EVENTS, Terms};
use rc2k_program::action::Mode;
use rc2k_program::guest::{self, Failure};
use rc2k_program::query::{CarRecord, QueryArgs, RallyRecord};
use std::cell::RefCell;
use std::rc::Rc;

/// The most bytes of a query's answer.
const ANSWER_BYTES: usize = 64 << 10;

/// A car for sale.
pub struct CarForSale {
    /// The car's id, as the game names cars everywhere (`game:4`).
    pub id: String,
    pub name: String,
    pub price: i64,
}

/// An event of the calendar: one of the game's rallies, run whole.
pub struct Event {
    /// The rally's id (`game:1`).
    pub rally: String,
    pub name: String,
    /// The key the game keeps the rally's records under.
    pub records_key: String,
    /// The entry fee, and how good and how many the rivals are.
    pub terms: Terms,
}

/// The catalog.
pub struct Catalog {
    pub cars: Vec<CarForSale>,
    /// The ids of the cars the rivals drive: every car of the game.
    pub rivals: Vec<String>,
    pub events: Vec<Event>,
}

thread_local! {
    /// The catalog, once it has been asked for.
    static CATALOG: RefCell<Option<Rc<Catalog>>> = const { RefCell::new(None) };
}

/// The catalog: asked of the game the first time, the same one from then on.
pub fn get() -> Result<Rc<Catalog>, Failure> {
    if let Some(catalog) = CATALOG.with_borrow(|kept| kept.clone()) {
        return Ok(catalog);
    }

    // Every car in the game now: the record type names the question (`CarRecord` asks for the
    // cars). The mods' cars come with them; the career keeps the game's own, weakest first.
    let mut cars: Vec<CarRecord> = guest::query(&QueryArgs::none(), ANSWER_BYTES)?;
    cars.retain(|car| car.id.starts_with("game:"));
    cars.sort_by_key(|car| car.power_hp);
    let mut for_sale = Vec::new();
    for index in rules::for_sale(cars.len()) {
        for_sale.push(CarForSale {
            id: cars[index].id.clone(),
            name: cars[index].name.clone(),
            price: rules::car_price(cars[index].power_hp),
        });
    }
    let mut rivals = Vec::new();
    for car in &cars {
        rivals.push(car.id.clone());
    }

    // Every rally in the game now (`RallyRecord` asks for the rallies). The calendar is the
    // first of the game's own that can be driven as a single rally.
    let rallies: Vec<RallyRecord> = guest::query(&QueryArgs::none(), ANSWER_BYTES)?;
    let mut events = Vec::new();
    for rally in rallies {
        if events.len() == EVENTS {
            break;
        }
        if rally.id.starts_with("game:") && rally.playable_in & Mode::SingleRally.bit() != 0 {
            events.push(Event {
                terms: rules::terms(events.len()),
                rally: rally.id,
                name: rally.name,
                records_key: rally.records_key,
            });
        }
    }

    let catalog = Rc::new(Catalog {
        cars: for_sale,
        rivals,
        events,
    });
    CATALOG.set(Some(catalog.clone()));
    Ok(catalog)
}
