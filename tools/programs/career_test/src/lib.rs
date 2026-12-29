//! The program of the mod `career_test`: a small career. The player has money, buys a car and
//! upgrades for it, enters events (whole rallies of the game) for a fee and is paid a prize by
//! the place; the car's damage stays from one rally to the next until it is repaired.
//!
//! How the game and this program work together:
//!
//! 1. The game calls [`init`] once. `init` answers with the program's handlers.
//! 2. The rally modes menu asks [`rally_modes_entries`] for the entry "Career", and the
//!    player's pick of it goes to [`entry_picked`], which opens the career's home page.
//! 3. Each time one of the career's pages is to be shown, the game calls [`build_page`] with
//!    the page's number; when the player presses a button or picks a row, [`page_changed`]
//!    with its token. That is where a car, an upgrade and a repair are bought and an event's
//!    rally is started.
//! 4. The dealer is the game's own car choice screen with the career's cars and prices;
//!    [`car_picked`] is told the car the player took.
//! 5. While the rally runs the game tells [`race_started`] (the fee is paid),
//!    [`rally_service`] between stages (the career's own repair page opens) and
//!    [`rally_finished`] (the prize is paid and the results page opens).
//!
//! The other files: `rules` is the career's arithmetic (prices, prizes, repair costs), with
//! tests; `career` keeps the career in the program's store, so that it is there the next time
//! the game runs; `catalog` asks the game for its cars and rallies; `pages` builds the pages;
//! `service` is the repair page's state.
//!
//! A text that begins with `text:` is a key of the mod's language files,
//! `mods/career_test/lang/en.toml` (English) and `mods/career_test/lang/pt.toml` (Portuguese):
//! the game shows the words the key has in the file of the player's language, or in the English
//! file when the mod has no file for it. Figures after `|`s go into the words' `{0}`, `{1}`.
#![deny(unsafe_code)]

mod career;
mod catalog;
mod pages;
mod rules;
mod service;

use crate::career::Career;
use crate::rules::{Dealing, Weather};
use crate::tokens::*;
use rc2k_program::action::{
    Action, CourseRef, Fall, FallKind, Look, MessageKind, Mode, Opponents, PlayerSpec, StartSpec,
    StartState,
};
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::handlers::{Handlers, Races};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
use rc2k_program::page::{Page, PageBuildIn, PageEventIn, PageValue};
use rc2k_program::picker::{CarOffer, CarPickedIn, CarPicker};
use rc2k_program::registration::InitIn;
use rc2k_program::results::{Outcome, RallyFinishedIn, ServiceIn, StartedIn};
use rc2k_program::service::part_damages;
use std::cell::RefCell;

/// The pages' numbers: the program chooses them. `Action::OpenPage` names one, and
/// `build_page` is asked for it by the same number.
const HOME_PAGE: u32 = 1;
const GARAGE_PAGE: u32 = 2;
const EVENTS_PAGE: u32 = 3;
const ASK_PAGE: u32 = 4;
const RESULTS_PAGE: u32 = 5;
const SERVICE_PAGE: u32 = 6;

/// The weather the career gives an event (`rules::weather`). The game has no list of weathers:
/// night is another stage's look (stage 31's, a dark Scottish stage with the cars' lights on),
/// rain and snow fall the same all along every stage (0 none to 255 the heaviest), and the
/// snowy event takes a white-fogged stage's look too (stage 44's, in Wales).
const NIGHT_LOOK: u32 = 31;
const SNOW_LOOK: u32 = 44;
const RAIN_AMOUNT: u8 = 150;
const SNOW_AMOUNT: u8 = 160;

/// The tokens of the pages' buttons and rows: the program chooses them, and `page_changed` is
/// told the token of the one the player picked.
mod tokens {
    /// "New career", on the page of a player who has none.
    pub const NEW: u32 = 1;
    /// The home page's row that opens the garage's repair page.
    pub const GO_REPAIR: u32 = 2;
    /// "Yes, start a new career".
    pub const AGAIN: u32 = 4;
    /// The buttons that open the events page, the garage, the question and the home page.
    pub const GO_EVENTS: u32 = 5;
    pub const GO_GARAGE: u32 = 6;
    pub const GO_ASK: u32 = 7;
    pub const GO_HOME: u32 = 8;
    /// "Back": closes the page.
    pub const BACK: u32 = 9;
    /// The repair page's "Repair all that fit".
    pub const REPAIR_ALL: u32 = 10;
    /// The garage's button that opens the dealer.
    pub const DEALER: u32 = 11;
    /// The rows of lists: the first token of each list. A row's token is this plus its place
    /// (the second upgrade is `UPGRADE + 1`), so the ranges must not meet.
    pub const UPGRADE: u32 = 200;
    pub const EVENT_AT: u32 = 300;
    pub const PART_AT: u32 = 400;
    pub const SETUP_AT: u32 = 500;
    /// The first token past the setups.
    pub const SETUP_END: u32 = 600;
}

/// The token of the career's races is this plus the event's number from 1. A race the program
/// starts carries its token, and the game gives it back in the race's events.
const RACE_TOKEN_BASE: u64 = 0x4341_5245_0000;
/// The token of the dealer's car choice, given back to `car_picked`.
const DEALER_TOKEN: u64 = 0x4341_5245_1000;

/// What the last rally of this run of the game came to, for the results page.
struct LastRally {
    /// The event's name.
    event: String,
    /// The place and the time, or why there is no result: a text with its figures.
    result: String,
    prize: i64,
    /// Whether the rally counts: the page says why it pays nothing when it does not.
    counts: bool,
    /// What repairing everything the rally left would cost.
    repairs: i64,
}

thread_local! {
    /// The last rally. A static keeps its value from one call to the next, until the game is
    /// closed; what must be there the next day is in the store (`career`).
    static LAST_RALLY: RefCell<Option<LastRally>> = const { RefCell::new(None) };
}

/// Called once, when the game starts the program. The answer is the list of what the program
/// handles.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the rally modes menu opens, call `rally_modes_entries`: I add an entry to it."
    handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    // "When the player picks my entry, call `entry_picked`."
    handlers.menu_pick(entry_picked);
    // "When one of my pages is to be shown, call `build_page` for its widgets."
    handlers.page_build(build_page);
    // "When the player presses a button or picks a row of one of my pages, call `page_changed`."
    handlers.page_event(page_changed);
    // "When the player leaves a car choice screen I opened, call `car_picked`."
    handlers.car_picked(car_picked);
    // "When a stage of a race I started begins, call `race_started`."
    handlers.race_started(Races::Own, race_started);
    // "Between the stages of a rally I started, call `rally_service` in place of the game's
    // service area."
    handlers.rally_service(Races::Own, rally_service);
    // "When a rally I started is over, call `rally_finished`."
    handlers.rally_finished(Races::Own, rally_finished);
    Ok(handlers)
}

/// The handler of `Event::MenuEntries` for the rally modes menu: one entry, after the game's
/// own, with the key `career` and the words of `text:entry` ("Career").
fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    // The label is a text key: the game shows `entry` of the mod's language file,
    // mods/career_test/lang/en.toml (`entry = "Career"`), in the player's language.
    entries.add.push(Entry::new("career", "text:entry"));
    Ok(entries)
}

/// The handler of `Event::MenuPick`: the player picked the entry (the program has only one).
/// The game opens the career's home page.
fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenPage(HOME_PAGE))
}

/// The handler of `Event::PageBuild`: the game is about to show the page `asked.page`. The
/// answer is the page's title and widgets; `pages` builds each from the saved career.
fn build_page(asked: PageBuildIn) -> Result<Page, Failure> {
    // The career from the program's store. A player without one sees the same page whatever
    // the number: the button that begins a career.
    let Some(career) = career::load()? else {
        return Ok(pages::no_career());
    };
    // The game's cars and rallies the career is made of.
    let catalog = catalog::get()?;
    match asked.page {
        HOME_PAGE => Ok(pages::home(&career, &catalog)),
        GARAGE_PAGE => Ok(pages::garage(&career, &catalog)),
        EVENTS_PAGE => Ok(pages::events(&career, &catalog)),
        ASK_PAGE => Ok(pages::ask_start_again()),
        RESULTS_PAGE => Ok(pages::results(&career)),
        SERVICE_PAGE => Ok(pages::service(&career, service::open_service())),
        other => Err(Failure(format!("the career has no page {other}"))),
    }
}

/// The handler of `Event::PageEvent`: the player pressed the button or picked the row
/// `change.token`, or changed a setup to `change.value`. The answer says what the game does
/// next; after `Action::Nothing` it asks for the same page again, so a purchase shows at once.
fn page_changed(change: PageEventIn) -> Result<Action, Failure> {
    let token = change.token;

    // The two buttons that need no career.
    if token == GO_HOME {
        return Ok(Action::OpenPage(HOME_PAGE));
    }
    if token == BACK {
        return Ok(Action::ClosePage);
    }
    // A player without a career has one more button: "New career".
    let Some(mut career) = career::load()? else {
        if token == NEW {
            career::save(&Career::new())?;
        }
        return Ok(Action::Nothing);
    };

    match token {
        // The buttons that open another page.
        GO_EVENTS => Ok(Action::OpenPage(EVENTS_PAGE)),
        GO_GARAGE => Ok(Action::OpenPage(GARAGE_PAGE)),
        GO_ASK => Ok(Action::OpenPage(ASK_PAGE)),

        // "Yes, start a new career": the career is taken out of the store.
        AGAIN => {
            career::erase()?;
            LAST_RALLY.set(None);
            Ok(Action::OpenPage(HOME_PAGE))
        }

        // The garage's "Car dealer...": the game's own car choice screen, with the career's
        // cars. The player's choice comes to `car_picked`.
        DEALER => {
            let catalog = catalog::get()?;
            let mut offers = Vec::new();
            for car in &catalog.cars {
                let owned = career.car.as_ref() == Some(&car.id);
                let mut offer = CarOffer::new(car.id.clone());
                match rules::dealing(car.price, career.money, owned) {
                    // A car the player can buy: its price beside it.
                    Dealing::Buy => offer.note = car.price.to_string(),
                    // A car that cannot be taken is shown with the reason. The reasons and the
                    // screen's title are keys of mods/career_test/lang/en.toml:
                    // `dealer_no_money = "Not enough money"`, `you_have_it = "you have it"` and
                    // `dealer_title = "Car dealer"`.
                    Dealing::TooDear => {
                        offer.choosable = false;
                        offer.reason = "text:dealer_no_money".into();
                    }
                    Dealing::Owned => {
                        offer.choosable = false;
                        offer.reason = "text:you_have_it".into();
                    }
                }
                offers.push(offer);
            }
            let mut picker = CarPicker::new(DEALER_TOKEN, offers);
            picker.title = "text:dealer_title".into();
            // The screen opens on the car the player has.
            picker.start = career.car.clone().unwrap_or_default();
            Ok(Action::PickCar(Box::new(picker)))
        }

        // A row of the garage's upgrades: the next level of power (0), grip (1) or brakes (2)
        // is bought when there is a car, a level left and the money for it.
        UPGRADE..EVENT_AT => {
            let upgrade = (token - UPGRADE) as usize;
            if upgrade < career.ups.len()
                && career.car.is_some()
                && let Some(price) = rules::upgrade_price(career.ups[upgrade])
                && price <= career.money
            {
                career.money -= price;
                career.ups[upgrade] += 1;
                career::save(&career)?;
            }
            Ok(Action::Nothing)
        }

        // A row of the events page: the event's rally is started.
        EVENT_AT..PART_AT => {
            let number = (token - EVENT_AT) as usize;
            let catalog = catalog::get()?;
            // The rows are greyed when these do not hold; a pick that comes anyway is told why.
            // The messages are keys of mods/career_test/lang/en.toml:
            // `buy_first = "buy a car first"` and
            // `no_money_for_fee = "Not enough money for the fee."`.
            let (Some(event), Some(car)) = (catalog.events.get(number), &career.car) else {
                return Ok(Action::ShowMessage {
                    text: "text:buy_first".into(),
                    kind: MessageKind::Info,
                });
            };
            if career.money < event.terms.fee {
                return Ok(Action::ShowMessage {
                    text: "text:no_money_for_fee".into(),
                    kind: MessageKind::Info,
                });
            }

            // The player's car, with the upgrades bought (thousandths of the car's own power,
            // grip and brakes) and the damage the career carries.
            let mut player = PlayerSpec::new(car.clone());
            player.modifiers.power = rules::modifier(career.ups[0]);
            player.modifiers.grip = rules::modifier(career.ups[1]);
            player.modifiers.brakes = rules::modifier(career.ups[2]);
            if !career.damage.is_empty() {
                let mut start_state = StartState::new();
                start_state.damage = career.damage.clone();
                player.start_state = Some(start_state);
            }

            // The rivals: as many as the event's terms say, taken from the game's cars. The
            // message is a key of mods/career_test/lang/en.toml:
            // `no_rivals = "The game has no cars to race against."`.
            let mut rivals = Vec::new();
            for rival in 0..event.terms.rivals {
                let Some(car) = rules::rival_slot(number, rival, catalog.rivals.len()) else {
                    return Ok(Action::ShowMessage {
                        text: "text:no_rivals".into(),
                        kind: MessageKind::Info,
                    });
                };
                rivals.push(catalog.rivals[car].clone());
            }

            // The whole rally, as the game's single rally runs one: every stage, with the
            // service between them.
            let course = CourseRef::Rally(event.rally.clone());
            let mut race = StartSpec::new(Mode::SingleRally, course, player);
            race.opponents = Some(Opponents::new(rivals, event.terms.skill));
            // The times go to the rally's own records (a race in another look or in rain or snow
            // stays out of them: the game says it is not the rally as its menus run it).
            race.records_key = event.records_key.clone();
            // The weather, the same for every stage of the rally. It changes how the stages look
            // and sound, not how the car drives. The events page says which it is.
            match rules::weather(number) {
                Weather::Own => {}
                Weather::Rain => {
                    race.environment.fall = Some(Fall::new(FallKind::Rain, RAIN_AMOUNT));
                }
                Weather::Night => {
                    race.environment.look = Some(Look::OfStage(NIGHT_LOOK));
                }
                Weather::Snow => {
                    race.environment.look = Some(Look::OfStage(SNOW_LOOK));
                    race.environment.fall = Some(Fall::new(FallKind::Snow, SNOW_AMOUNT));
                }
            }
            // The token says which event this is when the race's events come back.
            race.token = RACE_TOKEN_BASE + number as u64 + 1;
            Ok(Action::StartRace(Box::new(race)))
        }

        // The home page's "Repair the car": the garage's service opens on the career's damage.
        // The message is a key of mods/career_test/lang/en.toml:
        // `no_service_table = "The game has no service table for this car."`.
        GO_REPAIR => {
            if service::open_in_garage(&career)? {
                Ok(Action::OpenPage(SERVICE_PAGE))
            } else {
                Ok(Action::ShowMessage {
                    text: "text:no_service_table".into(),
                    kind: MessageKind::Info,
                })
            }
        }

        // The repair page: "Repair all that fit", a part's row, a setup's widget.
        REPAIR_ALL => service::repair(&mut career, None),
        PART_AT..SETUP_AT => service::repair(&mut career, Some((token - PART_AT) as usize)),
        SETUP_AT..SETUP_END => {
            // A number and a slider tell their value, a choice the place of its option.
            let value = match change.value {
                PageValue::Int(value) => u32::try_from(value).unwrap_or(0),
                PageValue::Index(option) => option,
                _ => 0,
            };
            service::set_setup(&mut career, (token - SETUP_AT) as usize, value)
        }

        _ => Ok(Action::Nothing),
    }
}

/// The handler of `Event::CarPicked`: the player left the dealer's car choice screen, with the
/// car `picked.car` or with none. The car is bought when the money allows.
fn car_picked(picked: CarPickedIn) -> Result<Action, Failure> {
    // The screen left without a car, or a screen that is not the dealer's.
    let Some(id) = picked.car else {
        return Ok(Action::Nothing);
    };
    if picked.token != DEALER_TOKEN {
        return Ok(Action::Nothing);
    }
    let Some(mut career) = career::load()? else {
        return Ok(Action::Nothing);
    };
    let catalog = catalog::get()?;
    let Some(car) = catalog.cars.iter().find(|car| car.id == id) else {
        return Ok(Action::Nothing);
    };
    let owned = career.car.as_ref() == Some(&car.id);
    if rules::dealing(car.price, career.money, owned) == Dealing::Buy {
        career.money -= car.price;
        // A new car has no upgrades and no damage.
        career.car = Some(car.id.clone());
        career.ups = [0; rules::UPGRADES];
        career.damage.clear();
        career::save(&career)?;
    }
    Ok(Action::Nothing)
}

/// The event (from 0) that a race token of this program stands for.
fn event_of(token: u64) -> Option<usize> {
    let number = token.checked_sub(RACE_TOKEN_BASE)?;
    if (1..=rules::EVENTS as u64).contains(&number) {
        Some(number as usize - 1)
    } else {
        None
    }
}

/// The handler of `Event::RaceStarted`: a stage of the career's rally is on the start line.
/// The fee is paid with the first stage.
fn race_started(started: StartedIn) -> Result<(), Failure> {
    if started.stage != 1 {
        return Ok(());
    }
    let (Some(number), Some(mut career)) = (event_of(started.token), career::load()?) else {
        return Ok(());
    };
    let catalog = catalog::get()?;
    let Some(event) = catalog.events.get(number) else {
        return Ok(());
    };
    career.money = (career.money - event.terms.fee).max(0);
    career::save(&career)?;
    // A line in the game's log (rc2k.log).
    guest::log(
        Level::Info,
        &format!("event {number}: fee {} paid", event.terms.fee),
    );
    Ok(())
}

/// The handler of `Event::RallyService`: a stage of the career's rally is over and the next
/// waits. `told` is the state of the car's parts, the repair times and the time the service
/// has. The career's own repair page opens in place of the game's service area.
fn rally_service(told: ServiceIn) -> Result<Action, Failure> {
    if event_of(told.token).is_none() || career::load()?.is_none() {
        return Ok(Action::Nothing);
    }
    service::open_in_rally(&told);
    Ok(Action::OpenPage(SERVICE_PAGE))
}

/// The handler of `Event::RallyFinished`: the career's rally is over, driven to its end or
/// left. The damage is kept, the prize paid by the place, and the results page opens.
fn rally_finished(finished: RallyFinishedIn) -> Result<Action, Failure> {
    // A rally a program started has `RallyResults`: the player's place, time and car. (The
    // game's own championship ends with other results, which the career has no use for.)
    let RallyFinishedIn::Rally(rally) = finished else {
        return Ok(Action::Nothing);
    };
    let (Some(number), Some(mut career)) = (event_of(rally.token), career::load()?) else {
        return Ok(Action::Nothing);
    };
    let catalog = catalog::get()?;
    let event = catalog
        .events
        .get(number)
        .ok_or("the rally's event is not on the calendar")?;

    // The car's damage gauges as the rally left them: the next rally starts with them.
    if rally.damage.len() == rules::GAUGES {
        career.damage = rally.damage.clone();
    }
    career.races += 1;
    // What repairing all of it would cost.
    let repairs = rules::repair_total(&part_damages(&career.damage));

    // The result as texts with their figures: one line for the results page, one for the
    // home page's "Last race". They are keys of mods/career_test/lang/en.toml with the figures
    // after `|`s: `race_finished = "Place {0} in {1}"`, `last_finished = "Place {0} in {1}, +{2}"`,
    // for a rally that does not count `race_uncounted` and `last_uncounted`,
    // and for a rally not driven to its end `race_retired`, `last_retired`, `race_quit`,
    // `last_quit`, `race_crashed_out` and `last_crashed_out`.
    let result;
    let mut prize = 0;
    match rally.outcome {
        // The computer drove the car in one of its stages, or a debug tool moved, froze or held it:
        // the rally pays nothing, and its place and total mean nothing.
        Outcome::Finished if !rally.counts => {
            result = "text:race_uncounted".into();
            career.last = "text:last_uncounted".into();
        }
        Outcome::Finished => {
            // The place the game ranked the player at among the rivals, and the rally's time.
            let place = usize::from(rally.position);
            let time = rules::clock(rally.total_ms);
            prize = rules::prize(place, event.terms.fee);
            career.money = rules::paid(career.money, prize);
            if place == 1 {
                career.wins += 1;
            }
            result = format!("text:race_finished|{place}|{time}");
            career.last = format!("text:last_finished|{place}|{time}|{prize}");
        }
        // A rally not driven to its end pays nothing.
        other => {
            let how = match other {
                Outcome::Retired => "retired",
                Outcome::Quit => "quit",
                _ => "crashed_out",
            };
            // The stage it ended on, of how many.
            let stage = (rally.stages_finished + 1).min(rally.stages);
            result = format!("text:race_{how}|{stage}|{}", rally.stages);
            career.last = format!("text:last_{how}");
        }
    }
    career::save(&career)?;
    LAST_RALLY.set(Some(LastRally {
        event: event.name.clone(),
        result,
        prize,
        counts: rally.counts,
        repairs,
    }));
    // The game shows the page when the player is back in the menus.
    Ok(Action::OpenPage(RESULTS_PAGE))
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
