//! The program's side of the career: its entry in the rally modes menu, the pages that entry
//! opens, what a change on a page does, and the race events that charge the fee, pay the prize
//! and ask for the results page. An event is a whole rally: the game runs its stages with the
//! service between them and ranks the player against the event's field, and tells the program
//! the rally's place and total at its end.
//!
//! The pages (home, garage, events, a question, the last race's results) are told apart by the
//! number the game asks `page.build` for; the game asks for the page again after every change, so
//! a purchase shows at once. Anything that must outlive the session is in the store (`career`).

use crate::career::{self, Career};
use crate::rules::{self, Dealing, EVENTS, NotRepaired, PARTS, Part, Terms};
use rc2k_program::action::{
    Action, CourseRef, Environment, MessageKind, Mode, Modifiers, Opponents, PlayerSpec, Rules,
    StartSpec, StartState,
};
use rc2k_program::block::{Block, BlockWriter};
use rc2k_program::event::Event;
use rc2k_program::guest::{Failure, Level, log, query};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, PickIn, Place, Visibility};
use rc2k_program::page::{ListItem, Page, PageBuildIn, PageEventIn, PageValue, Widget};
use rc2k_program::picker::{CarOffer, CarPickedIn, CarPicker};
use rc2k_program::query::{CarRecord, QueryArgs, RallyRecord, Topic};
use rc2k_program::registration::{InitOut, Param, Registration};
use rc2k_program::results::{Outcome, ResultsIn, ServiceIn, StartedIn};
use rc2k_program::service::{Account, SETUP_MOST, SETUPS, ServiceTable, clear_parts, part_damages};
use rc2k_program::wire::Rec;
use std::cell::RefCell;

const ENTRIES: u32 = 1;
const PICK: u32 = 2;
const STARTED: u32 = 3;
const FINISHED: u32 = 4;
const BUILD: u32 = 5;
const EVENT: u32 = 6;
const SERVICE: u32 = 7;
const CAR_PICKED: u32 = 8;

/// What a query's answer may take.
const ROOM: usize = 64 << 10;
/// The most characters of a label.
const LABEL: usize = 64;
/// The tokens of this program's races: the base and the event's number from 1.
const TOKEN_BASE: u64 = 0x4341_5245_0000;
/// The token of the dealer's car choice.
const DEALER_TOKEN: u64 = 0x4341_5245_1000;

/// The key of the entry in the rally modes menu.
const ENTRY_KEY: &str = "career";

/// The pages: the number the game asks for.
const HOME: u32 = 1;
const GARAGE: u32 = 2;
const EVENTS_PAGE: u32 = 3;
const ASK: u32 = 4;
const RESULTS: u32 = 5;
const SERVICE_PAGE: u32 = 6;

/// The widgets' tokens: what a button is, or (with a number added) which one of a list.
const NEW: u32 = 1;
const GO_REPAIR: u32 = 2;
const AGAIN: u32 = 4;
const GO_EVENTS: u32 = 5;
const GO_GARAGE: u32 = 6;
const GO_ASK: u32 = 7;
const GO_HOME: u32 = 8;
const BACK: u32 = 9;
const REPAIR_ALL: u32 = 10;
/// The garage's button that opens the game's car choice with the dealer's cars.
const DEALER: u32 = 11;
const UPGRADE: u32 = 200;
const EVENT_AT: u32 = 300;
/// A part of the service's page: this and its number.
const PART_AT: u32 = 400;
/// A setup of the service's page: this and its place in `SETUPS`.
const SETUP_AT: u32 = 500;
/// The first token past the setups.
const EVENT_END: u32 = 600;
/// The setups the game's service area shows as bars (ride height, suspension stiffness, brake
/// balance, steering sensitivity); the gear ratio and the tyre are steps.
const SLIDER_SETUPS: std::ops::Range<usize> = 2..6;
/// The tyre's place among the setups.
const TYRE_SETUP: usize = 1;

thread_local! {
    static CATALOG: RefCell<Option<Catalog>> = const { RefCell::new(None) };
    static LAST_RACE: RefCell<Option<LastRace>> = const { RefCell::new(None) };
    static SERVICING: RefCell<Option<Servicing>> = const { RefCell::new(None) };
}

/// The service the repair page is open for, between two stages of the rally that runs or (the
/// garage) between rallies: what the game told of it, kept while the page is open, with the work
/// done so far.
struct Servicing {
    /// Between rallies: no stage to go over the time for, and no setups.
    garage: bool,
    stage: u8,
    stages: u8,
    /// The seconds the service allows without a penalty.
    available: u32,
    account: Account,
    parts: [Part; PARTS],
    /// The setups now and as the service began.
    setups: [u32; SETUPS],
    start: [u32; SETUPS],
}

impl Servicing {
    fn used(&self) -> u32 {
        self.account.used()
    }

    /// The most seconds of work: with the overrun in a rally, without it between rallies.
    fn limit(&self) -> u32 {
        rules::work_limit(!self.garage, self.available)
    }

    fn left(&self) -> u32 {
        self.limit().saturating_sub(self.used())
    }

    /// The seconds still free of a penalty.
    fn free(&self) -> u32 {
        self.available.saturating_sub(self.used())
    }

    fn penalty(&self) -> u32 {
        if self.garage {
            0
        } else {
            self.account.penalty()
        }
    }

    /// The parts with the seconds each would add now (an item the work done counts already adds
    /// none: the gearbox of a gear ratio changed).
    fn effective(&self) -> [Part; PARTS] {
        std::array::from_fn(|k| {
            let mut after = self.account.clone();
            let added = after
                .repair(1 << k)
                .map_or(self.parts[k].seconds, |()| after.used() - self.used());
            Part {
                damage: self.parts[k].damage,
                seconds: added,
            }
        })
    }
}

/// What the last race of this session came to, for the results page.
struct LastRace {
    event: String,
    result: String,
    prize: i64,
    /// What repairing the car of what the race left would cost.
    repairs: i64,
}

/// A car for sale.
#[derive(Clone)]
struct CarInfo {
    id: String,
    name: String,
    price: i64,
}

/// An event of the calendar: one of the game's rallies, run whole.
#[derive(Clone)]
struct EventInfo {
    rally: String,
    name: String,
    records_key: String,
    terms: Terms,
}

/// What the game has that the career is made of, asked once.
struct Catalog {
    cars: Vec<CarInfo>,
    /// The ids of the cars the rivals drive.
    rivals: Vec<String>,
    events: Vec<EventInfo>,
}

fn blocked(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure(format!("{what}: {e}"))
}

/// The records of `topic`, read with `read`.
fn records<T>(
    topic: Topic,
    read: impl Fn(&mut rc2k_program::block::Fields<'_>) -> Option<T>,
) -> Result<Vec<T>, Failure> {
    let bytes = query(
        topic.code(),
        u32::from(topic.latest_version()),
        &QueryArgs::default(),
        ROOM,
    )
    .map_err(|e| blocked("the game's answer to a query was refused", e))?;
    let block = Block::parse(&bytes).map_err(|e| blocked("the game's answer does not read", e))?;
    block
        .all(topic.answer_tag())
        .map(|data| {
            let mut rec =
                Rec::open(data).ok_or_else(|| Failure("a record has no version".into()))?;
            read(&mut rec.fields).ok_or_else(|| Failure("a record does not read".into()))
        })
        .collect()
}

fn catalog() -> Result<Catalog, Failure> {
    let mut cars = records(Topic::Cars, CarRecord::read)?;
    cars.retain(|c| c.id.starts_with("game:"));
    cars.sort_by_key(|c| c.power_hp);
    let for_sale = rules::for_sale(cars.len())
        .into_iter()
        .map(|n| CarInfo {
            id: cars[n].id.clone(),
            name: cars[n].name.clone(),
            price: rules::car_price(cars[n].power_hp),
        })
        .collect();
    let rivals = cars.iter().map(|c| c.id.clone()).collect();
    let rallies = records(Topic::Rallies, RallyRecord::read)?;
    let events = rallies
        .into_iter()
        .filter(|r| r.id.starts_with("game:") && r.playable_in & Mode::SingleRally.bit() != 0)
        .take(EVENTS)
        .enumerate()
        .map(|(n, r)| EventInfo {
            rally: r.id,
            name: r.name,
            records_key: r.records_key,
            terms: rules::terms(n),
        })
        .collect();
    Ok(Catalog {
        cars: for_sale,
        rivals,
        events,
    })
}

/// `f` with the catalog, asked for on first use.
fn with_catalog<T>(f: impl FnOnce(&Catalog) -> T) -> Result<T, Failure> {
    CATALOG.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(catalog()?);
        }
        Ok(f(slot.as_ref().expect("just made")))
    })
}

pub fn init() -> Result<InitOut, Failure> {
    let registration = |event, handler, param| Registration {
        event,
        handler,
        param,
    };
    Ok(InitOut {
        registrations: vec![
            registration(Event::MenuEntries, ENTRIES, Param::Place(Place::RallyModes)),
            registration(Event::MenuPick, PICK, Param::None),
            registration(Event::PageBuild, BUILD, Param::None),
            registration(Event::PageEvent, EVENT, Param::None),
            registration(Event::RaceStarted, STARTED, Param::None),
            registration(Event::RallyFinished, FINISHED, Param::None),
            registration(Event::RallyService, SERVICE, Param::None),
            registration(Event::CarPicked, CAR_PICKED, Param::None),
        ],
        ..Default::default()
    })
}

/// The career's one entry in the rally modes menu.
fn entries(input: &[u8]) -> Result<Vec<u8>, Failure> {
    EntriesIn::parse(input).ok_or_else(|| Failure("the entries' input does not read".into()))?;
    EntriesOut {
        add: vec![Entry {
            key: ENTRY_KEY.to_owned(),
            label: "text:entry".to_owned(),
            order: Order::Last,
            enabled: true,
            visibility: Visibility::Shown,
        }],
    }
    .block()
    .map_err(|e| blocked("the entries do not fit a block", format!("{e:?}")))
}

/// The entry is picked: the career's home page opens.
fn pick(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let pick =
        PickIn::parse(input).ok_or_else(|| Failure("the pick's input does not read".into()))?;
    let reply = if pick.pick.key == ENTRY_KEY {
        Action::OpenPage(HOME)
    } else {
        Action::Nothing
    };
    reply
        .block()
        .map_err(|e| blocked("the action does not fit a block", format!("{e:?}")))
}

fn button(token: u32, label: &str) -> Widget {
    Widget::Button {
        token,
        label: rules::fit(label, LABEL),
    }
}

/// A text of the mod's language files with its figures: the host puts them in the text's `{n}`.
fn told(key: &str, figures: &[String]) -> String {
    let mut text = format!("text:{key}");
    for figure in figures {
        text.push('|');
        text.push_str(figure);
    }
    text
}

fn fact(label: &str, value: &str) -> Widget {
    Widget::Fact {
        label: rules::fit(label, LABEL),
        value: rules::fit(if value.is_empty() { "-" } else { value }, LABEL),
    }
}

/// A row of a list that can be picked while `enabled`; when it cannot, `value` says why.
fn row(token: u32, label: &str, value: &str, enabled: bool) -> ListItem {
    ListItem {
        label: rules::fit(label, LABEL),
        value: rules::fit(value, LABEL),
        enabled,
        token,
    }
}

fn owned_name(catalog: &Catalog, career: &Career) -> String {
    match &career.car {
        None => "-".to_owned(),
        Some(id) => catalog
            .cars
            .iter()
            .find(|c| c.id == *id)
            .map_or_else(|| id.clone(), |c| c.name.clone()),
    }
}

/// The parts of the car, worn as the career's gauges say.
fn worn_parts(career: &Career) -> [Part; PARTS] {
    let damages = part_damages(&career.damage);
    std::array::from_fn(|k| Part {
        damage: damages[k],
        seconds: 0,
    })
}

fn condition(career: &Career) -> String {
    let parts = worn_parts(career);
    let worn = parts.iter().filter(|p| p.damage > 0).count();
    if worn == 0 {
        "text:as_new".to_owned()
    } else {
        told(
            "condition_worn",
            &[worn.to_string(), rules::repair_total(&parts).to_string()],
        )
    }
}

fn home(career: &Career, catalog: &Catalog) -> Page {
    Page {
        title: "text:career".to_owned(),
        widgets: vec![
            fact("text:money", &career.money.to_string()),
            fact(
                "text:car",
                &format!(
                    "{} {}/{}/{}",
                    owned_name(catalog, career),
                    career.ups[0],
                    career.ups[1],
                    career.ups[2]
                ),
            ),
            fact("text:condition", &condition(career)),
            fact("text:last_race", &career.last),
            button(GO_EVENTS, "text:events"),
            button(GO_GARAGE, "text:garage"),
            Widget::List(vec![if career.car.is_none() {
                row(GO_REPAIR, "text:repair", "text:buy_first", false)
            } else if worn_parts(career).iter().all(|p| p.damage == 0) {
                row(GO_REPAIR, "text:repair", "text:nothing_to_do", false)
            } else {
                row(GO_REPAIR, "text:repair", "text:repair_page", true)
            }]),
            button(GO_ASK, "text:start_again"),
        ],
    }
}

/// The dealer's cars as the game's car choice shows them: the price beside each, the car the
/// player has marked, a car that costs more than the money refused with the reason.
fn dealer_picker(career: &Career, catalog: &Catalog) -> CarPicker {
    let offers = catalog
        .cars
        .iter()
        .map(|car| {
            let owned = career.car.as_deref() == Some(car.id.as_str());
            let (note, choosable, reason) = match rules::dealing(car.price, career.money, owned) {
                Dealing::Owned => ("text:you_have_it".to_owned(), false, "text:you_have_it"),
                Dealing::TooDear => (car.price.to_string(), false, "text:dealer_no_money"),
                Dealing::Buy => (car.price.to_string(), true, ""),
            };
            CarOffer {
                car: car.id.clone(),
                note,
                choosable,
                reason: reason.to_owned(),
            }
        })
        .collect();
    CarPicker {
        token: DEALER_TOKEN,
        title: "text:dealer_title".to_owned(),
        start: career.car.clone().unwrap_or_default(),
        offers,
    }
}

/// The player chose a car at the dealer's (or left it): the car is bought when the money allows.
fn car_picked(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let given = CarPickedIn::parse(input)
        .ok_or_else(|| Failure("the car.picked input does not read".into()))?;
    if given.token == DEALER_TOKEN
        && let Some(id) = given.car
        && let Some(mut career) = career::load()?
    {
        with_catalog(|catalog| {
            let car = catalog.cars.iter().find(|c| c.id == id);
            if let Some(car) = car.filter(|c| {
                rules::dealing(c.price, career.money, career.car.as_deref() == Some(&c.id))
                    == Dealing::Buy
            }) {
                career.money -= car.price;
                // A new car is a new car: no upgrades, no damage.
                career.car = Some(car.id.clone());
                career.ups = [0; rules::UPGRADES];
                career.damage.clear();
                career::save(&career)
            } else {
                Ok(())
            }
        })??;
    }
    Action::Nothing
        .block()
        .map_err(|e| blocked("the action does not fit a block", format!("{e:?}")))
}

fn garage(career: &Career, catalog: &Catalog) -> Page {
    let mut upgrades = Vec::new();
    for n in 0..career.ups.len() {
        let token = UPGRADE + n as u32;
        let level = career.ups[n];
        // Each upgrade has its own texts: the player's language names it in its own order.
        let upgrade =
            |key: &str, figure: u8| told(&format!("upgrade_{n}{key}"), &[figure.to_string()]);
        upgrades.push(match (career.car.is_some(), rules::upgrade_price(level)) {
            (false, _) => row(token, &upgrade("", level), "text:buy_first", false),
            (true, None) => row(token, &upgrade("_at", level), "text:the_top", false),
            (true, Some(price)) if price > career.money => row(
                token,
                &upgrade("_to", level + 1),
                &told("not_enough", &[price.to_string()]),
                false,
            ),
            (true, Some(price)) => row(token, &upgrade("_to", level + 1), &price.to_string(), true),
        });
    }
    Page {
        title: "text:garage".to_owned(),
        widgets: vec![
            fact("text:money", &career.money.to_string()),
            fact("text:car", &owned_name(catalog, career)),
            button(DEALER, "text:dealer"),
            Widget::List(upgrades),
            button(BACK, "text:back"),
        ],
    }
}

fn events(career: &Career, catalog: &Catalog) -> Page {
    let mut list = Vec::new();
    for (n, event) in catalog.events.iter().enumerate() {
        let token = EVENT_AT + n as u32;
        let label = rules::fit(&event.name, 28);
        let terms = told(
            "terms",
            &[
                event.terms.fee.to_string(),
                rules::prize(1, event.terms.fee).to_string(),
            ],
        );
        list.push(if career.car.is_none() {
            row(token, &label, "text:buy_first", false)
        } else if event.terms.fee > career.money {
            row(token, &label, &told("short_of_money", &[terms]), false)
        } else {
            row(token, &label, &terms, true)
        });
    }
    Page {
        title: "text:events".to_owned(),
        widgets: vec![
            fact("text:money", &career.money.to_string()),
            Widget::List(list),
            button(BACK, "text:back"),
        ],
    }
}

fn ask() -> Page {
    Page {
        title: "text:ask_title".to_owned(),
        widgets: vec![
            Widget::Text("text:ask_text".to_owned()),
            button(AGAIN, "text:ask_yes"),
            button(BACK, "text:ask_no"),
        ],
    }
}

/// Why a repair is not offered, for a row's value.
fn why_not(why: NotRepaired) -> String {
    format!("text:{}", why_key(why))
}

/// The key of the words for why a repair is not offered.
fn why_key(why: NotRepaired) -> &'static str {
    match why {
        NotRepaired::Sound => "nothing_to_do",
        NotRepaired::NoMoney => "no_money",
        NotRepaired::NoTime => "no_time",
    }
}

/// The repair page of the service: the money, the time left and the penalty the work done has
/// built up, a row for each part that has damage with its damage, time and price (and the penalty
/// it would add, before it is chosen), the repair of all of them that fit the time with no
/// penalty, the setups, and the way back.
fn service_page(career: &Career) -> Page {
    SERVICING.with(|servicing| {
        let servicing = servicing.borrow();
        let Some(service) = servicing.as_ref() else {
            return Page {
                title: "text:service".to_owned(),
                widgets: vec![
                    Widget::Text("text:no_service".to_owned()),
                    button(BACK, "text:back_rally"),
                ],
            };
        };
        // The money, the time and the penalty stay on every screen of the page.
        let mut widgets = vec![fact("text:money", &career.money.to_string())];
        widgets.push(fact(
            "text:time_left",
            &format!(
                "{} / {}",
                rules::seconds_clock(service.free()),
                rules::seconds_clock(service.available)
            ),
        ));
        if !service.garage {
            let over = service.used().saturating_sub(service.available);
            widgets.push(fact(
                "text:penalty",
                &told(
                    "penalty_value",
                    &[service.penalty().to_string(), rules::seconds_clock(over)],
                ),
            ));
        }
        widgets.push(Widget::Divider);
        if !service.garage {
            widgets.push(fact(
                "text:stage",
                &format!("{}/{}", service.stage, service.stages),
            ));
        }
        let parts = service.effective();
        let mut rows = Vec::new();
        for (k, part) in parts.iter().enumerate().filter(|(_, p)| p.damage > 0) {
            let price = rules::part_price(k, part.damage);
            let mut figures = format!(
                "{}% {} {price}",
                part.damage.min(100),
                rules::seconds_clock(part.seconds)
            );
            let token = PART_AT + k as u32;
            let label = format!("text:part_{k}");
            rows.push(
                match rules::repair_check(k, &parts, career.money, service.left()) {
                    Ok(_) => {
                        // The penalty this repair would add, shown before it is chosen.
                        let mut after = service.account.clone();
                        if after.repair(1 << k).is_ok() && !service.garage {
                            let more = after.penalty() - service.penalty();
                            if more > 0 {
                                figures.push_str(&format!(" +{more}s"));
                            }
                        }
                        row(token, &label, &figures, true)
                    }
                    Err(why) => row(
                        token,
                        &label,
                        &told(&format!("figures_{}", why_key(why)), &[figures]),
                        false,
                    ),
                },
            );
        }
        if rows.is_empty() {
            widgets.push(Widget::Text("text:car_sound".to_owned()));
        } else {
            // "Repair all" comes first: it is on the first screen however many parts are worn.
            let (mask, price, seconds) = rules::plan_all(&parts, career.money, service.free());
            widgets.push(Widget::List(vec![if mask == 0 {
                row(REPAIR_ALL, "text:repair_all", "text:nothing_fits", false)
            } else {
                row(
                    REPAIR_ALL,
                    "text:repair_all",
                    &told(
                        "repair_all_value",
                        &[
                            mask.count_ones().to_string(),
                            rules::seconds_clock(seconds),
                            price.to_string(),
                        ],
                    ),
                    true,
                )
            }]));
            widgets.push(Widget::List(rows));
        }
        if !service.garage {
            for (k, most) in SETUP_MOST.into_iter().enumerate() {
                let token = SETUP_AT + k as u32;
                // What the setup's change takes and costs, beside its name as the parts' rows have it.
                let seconds = service.account.setup_seconds(k);
                let label = if seconds == 0 && rules::SETUP_PRICE[k] == 0 {
                    told(&format!("setup_{k}"), &[])
                } else {
                    told(
                        &format!("setup_{k}"),
                        &[
                            rules::seconds_clock(seconds),
                            rules::SETUP_PRICE[k].to_string(),
                        ],
                    )
                };
                // The tyre is told by its name (the game's six), not a number; the bars of the
                // game's service area are sliders.
                widgets.push(if k == TYRE_SETUP {
                    Widget::Choice {
                        token,
                        label,
                        options: (0..=most).map(|t| format!("text:tyre_{t}")).collect(),
                        selected: service.setups[k],
                    }
                } else if SLIDER_SETUPS.contains(&k) {
                    Widget::Slider {
                        token,
                        label,
                        min: 0,
                        max: most as i32,
                        step: 1,
                        value: service.setups[k] as i32,
                    }
                } else {
                    Widget::Number {
                        token,
                        label,
                        min: 0,
                        max: most as i32,
                        step: 1,
                        value: service.setups[k] as i32,
                        decimals: 0,
                    }
                });
            }
        }
        widgets.push(button(BACK, "text:back_rally"));
        Page {
            title: "text:service".to_owned(),
            widgets,
        }
    })
}

/// The page after a race: what it came to, from what this session's race left.
fn results(career: &Career) -> Page {
    let widgets = LAST_RACE.with(|last| match &*last.borrow() {
        Some(race) => vec![
            fact("text:event", &race.event),
            fact("text:result", &race.result),
            fact("text:prize", &race.prize.to_string()),
            fact("text:repairs", &race.repairs.to_string()),
            fact("text:money", &career.money.to_string()),
            button(GO_HOME, "text:back_career"),
        ],
        None => vec![
            Widget::Text("text:no_race".to_owned()),
            button(GO_HOME, "text:back_career"),
        ],
    });
    Page {
        title: "text:results".to_owned(),
        widgets,
    }
}

/// The page `page` of the career: the start of a career for a player who has none.
fn build(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let PageBuildIn { page } = PageBuildIn::parse(input)
        .ok_or_else(|| Failure("the page.build input does not read".into()))?;
    let page = match career::load()? {
        None => Page {
            title: "text:career".to_owned(),
            widgets: vec![
                Widget::Text("text:no_career".to_owned()),
                button(NEW, &told("new_career", &[rules::START_MONEY.to_string()])),
            ],
        },
        Some(career) => with_catalog(|catalog| match page {
            GARAGE => garage(&career, catalog),
            EVENTS_PAGE => events(&career, catalog),
            ASK => ask(),
            RESULTS => results(&career),
            SERVICE_PAGE => service_page(&career),
            _ => home(&career, catalog),
        })?,
    };
    let mut block = BlockWriter::new();
    page.write(&mut block)
        .map_err(|e| blocked("the page does not fit a block", format!("{e:?}")))?;
    Ok(block.finish())
}

/// What the player changed on a page: a purchase, a repair, a race to start, or the way to another
/// page.
fn event(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let change = PageEventIn::parse(input)
        .ok_or_else(|| Failure("the page.event input does not read".into()))?;
    let token = change.token;
    let mut career = career::load()?;
    let reply = match (token, career.as_mut()) {
        (NEW, None) => {
            career::save(&Career::new())?;
            Action::Nothing
        }
        (GO_EVENTS, Some(_)) => Action::OpenPage(EVENTS_PAGE),
        (GO_GARAGE, Some(_)) => Action::OpenPage(GARAGE),
        (GO_ASK, Some(_)) => Action::OpenPage(ASK),
        (GO_HOME, _) => Action::OpenPage(HOME),
        (BACK, _) => Action::ClosePage,
        (AGAIN, Some(_)) => {
            career::erase()?;
            LAST_RACE.with(|last| *last.borrow_mut() = None);
            Action::OpenPage(HOME)
        }
        (SETUP_AT..EVENT_END, Some(career)) => {
            let value = match change.value {
                PageValue::Int(value) => u32::try_from(value).unwrap_or(0),
                PageValue::Index(value) => value,
                _ => 0,
            };
            set_setup(career, (token - SETUP_AT) as usize, value)?
        }
        (token, Some(career)) => with_catalog(|catalog| act(token, career, catalog))??,
        _ => Action::Nothing,
    };
    reply
        .block()
        .map_err(|e| blocked("the action does not fit a block", format!("{e:?}")))
}

fn message(text: String) -> Action {
    Action::ShowMessage {
        text,
        kind: MessageKind::Info,
    }
}

/// The whole rally of event `n`: the owned car with its upgrades and the damage it carries, a field
/// of rivals of the event's skill.
fn race(career: &Career, catalog: &Catalog, n: usize) -> Result<StartSpec, String> {
    let event = catalog.events.get(n).ok_or("text:no_such_event")?;
    let car = career.car.clone().ok_or("text:buy_first")?;
    if career.money < event.terms.fee {
        return Err("text:no_money_for_fee".into());
    }
    let rivals: Vec<String> = (0..event.terms.rivals)
        .map(|j| {
            rules::rival_slot(n, j, catalog.rivals.len())
                .map(|k| catalog.rivals[k].clone())
                .ok_or("text:no_rivals")
        })
        .collect::<Result<_, _>>()?;
    Ok(StartSpec {
        mode: Mode::SingleRally,
        course: CourseRef::Rally(event.rally.clone()),
        players: vec![PlayerSpec {
            car,
            setup: Vec::new(),
            modifiers: Modifiers {
                power: rules::modifier(career.ups[0]),
                grip: rules::modifier(career.ups[1]),
                brakes: rules::modifier(career.ups[2]),
                ..Modifiers::NEUTRAL
            },
            start_state: (!career.damage.is_empty()).then(|| StartState {
                damage: career.damage.clone(),
                tyre_wear: None,
            }),
        }],
        environment: Environment::default(),
        opponents: Some(Opponents {
            cars: rivals,
            skill: event.terms.skill,
        }),
        rules: Rules::default(),
        records_key: event.records_key.clone(),
        token: TOKEN_BASE + n as u64 + 1,
    })
}

/// A purchase, a repair or a race: the career changed and saved, or the race to start.
fn act(token: u32, career: &mut Career, catalog: &Catalog) -> Result<Action, Failure> {
    let cost = |amount: i64, career: &mut Career| {
        (amount <= career.money)
            .then(|| career.money -= amount)
            .is_some()
    };
    match token {
        GO_REPAIR => return begin_garage_service(career),
        REPAIR_ALL => return repair(career, None),
        PART_AT..SETUP_AT => return repair(career, Some((token - PART_AT) as usize)),
        DEALER => return Ok(Action::PickCar(Box::new(dealer_picker(career, catalog)))),
        UPGRADE..EVENT_AT => {
            let n = (token - UPGRADE) as usize;
            let level = career.ups.get(n).copied().unwrap_or(rules::MAX_LEVEL);
            if let Some(price) = rules::upgrade_price(level)
                && career.car.is_some()
                && cost(price, career)
            {
                career.ups[n] = level + 1;
                career::save(career)?;
            }
        }
        EVENT_AT..PART_AT => {
            let n = (token - EVENT_AT) as usize;
            return Ok(match race(career, catalog, n) {
                Ok(spec) => Action::StartRace(Box::new(spec)),
                Err(why) => message(why),
            });
        }
        _ => {}
    }
    Ok(Action::Nothing)
}

/// A part of the service repaired, or all that fit with no penalty (`None`): the money is paid
/// and the time counted; in a rally the game is asked to repair the parts, between rallies the
/// career's gauges are cleared; or the reason it is not, as a message.
fn repair(career: &mut Career, part: Option<usize>) -> Result<Action, Failure> {
    SERVICING.with(|servicing| {
        let mut servicing = servicing.borrow_mut();
        let Some(service) = servicing.as_mut() else {
            return Ok(Action::Nothing);
        };
        let parts = service.effective();
        let (mask, price) = match part {
            Some(k) => match rules::repair_check(k, &parts, career.money, service.left()) {
                Ok(price) => (1u16 << k, price),
                Err(why) => return Ok(message(why_not(why))),
            },
            None => {
                let (mask, price, _) = rules::plan_all(&parts, career.money, service.free());
                (mask, price)
            }
        };
        if mask == 0 {
            return Ok(Action::Nothing);
        }
        if let Err(why) = service.account.repair(mask) {
            // The only refusal is more work than the service allows, overrun included.
            let _ = why;
            return Ok(message("text:no_time".to_owned()));
        }
        career.money -= price;
        for k in (0..PARTS).filter(|k| mask >> k & 1 == 1) {
            service.parts[k].damage = 0;
        }
        if service.garage {
            clear_parts(&mut career.damage, mask);
        }
        career::save(career)?;
        Ok(if service.garage {
            Action::Nothing
        } else {
            Action::RepairParts(mask)
        })
    })
}

/// A setup of the service set to `value`: charged when it is changed from what the service found,
/// given back when it is put back; refused for the time or the money.
fn set_setup(career: &mut Career, setup: usize, value: u32) -> Result<Action, Failure> {
    SERVICING.with(|servicing| {
        let mut servicing = servicing.borrow_mut();
        let Some(service) = servicing.as_mut().filter(|s| !s.garage) else {
            return Ok(Action::Nothing);
        };
        let Some(&most) = SETUP_MOST.get(setup) else {
            return Ok(Action::Nothing);
        };
        let value = value.min(most);
        let mut account = service.account.clone();
        if account.set_setup(setup, value).is_err() {
            return Ok(message("text:no_time".to_owned()));
        }
        let Some(money) = rules::setup_money(
            career.money,
            rules::SETUP_PRICE[setup],
            service.start[setup],
            service.setups[setup],
            value,
        ) else {
            return Ok(message("text:no_money".to_owned()));
        };
        service.account = account;
        service.setups[setup] = value;
        career.money = money;
        career::save(career)?;
        Ok(Action::SetSetup {
            setup: setup as u8,
            value,
        })
    })
}

/// The service table of the car `id`, as the game's service area has it.
fn service_table(id: &str) -> Result<ServiceTable, Failure> {
    let topic = Topic::ServiceTable;
    let args = QueryArgs {
        ids: vec![id.to_owned()],
        ints: Vec::new(),
    };
    let bytes = query(topic.code(), u32::from(topic.latest_version()), &args, ROOM)
        .map_err(|e| blocked("the game's answer to a query was refused", e))?;
    let block = Block::parse(&bytes).map_err(|e| blocked("the game's answer does not read", e))?;
    let data = block
        .all(topic.answer_tag())
        .next()
        .ok_or_else(|| Failure("the game has no service table for the car".into()))?;
    let mut rec = Rec::open(data).ok_or_else(|| Failure("a record has no version".into()))?;
    ServiceTable::read(&mut rec.fields)
        .ok_or_else(|| Failure("a service table does not read".into()))
}

/// The repair page between rallies: the service of the first stage of a rally, with the time it
/// gives and the times the car's table gives the parts the career's gauges say are worn, and no
/// overrun and no setups.
fn begin_garage_service(career: &Career) -> Result<Action, Failure> {
    let Some(car) = career.car.as_deref() else {
        return Ok(message("text:buy_first".to_owned()));
    };
    let table = match service_table(car) {
        Ok(table) => table,
        Err(_) => return Ok(message("text:no_service_table".to_owned())),
    };
    let damages = part_damages(&career.damage);
    let times = table.times(&damages);
    SERVICING.with(|servicing| {
        *servicing.borrow_mut() = Some(Servicing {
            garage: true,
            stage: 0,
            stages: 0,
            available: rules::GARAGE_SECONDS,
            account: Account::new(times, rules::GARAGE_SECONDS, [0; SETUPS]),
            parts: std::array::from_fn(|k| Part {
                damage: damages[k],
                seconds: times[k],
            }),
            setups: [0; SETUPS],
            start: [0; SETUPS],
        });
    });
    Ok(Action::OpenPage(SERVICE_PAGE))
}

/// The service between two stages begins: what the game tells of it is kept, and the repair page
/// asked for. The program that has no career, or a rally that is not its own, has no service of
/// its own.
fn service(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let given = ServiceIn::parse(input)
        .ok_or_else(|| Failure("rally.service's input does not read".into()))?;
    let reply = if event_of(given.token).is_some() && career::load()?.is_some() {
        let mut times = [0; rc2k_program::service::TIMES];
        for (k, part) in given.parts.iter().enumerate() {
            times[k] = part.seconds;
        }
        times[12..].copy_from_slice(&given.flat_seconds);
        SERVICING.with(|servicing| {
            *servicing.borrow_mut() = Some(Servicing {
                garage: false,
                stage: given.stage,
                stages: given.stages,
                available: given.seconds_available,
                account: Account::new(times, given.seconds_available, given.setups),
                parts: given.parts.map(|p| Part {
                    damage: p.damage,
                    seconds: p.seconds,
                }),
                setups: given.setups,
                start: given.setups,
            });
        });
        Action::OpenPage(SERVICE_PAGE)
    } else {
        Action::Nothing
    };
    reply
        .block()
        .map_err(|e| blocked("the action does not fit a block", format!("{e:?}")))
}

/// The event a token of this program's races stands for.
fn event_of(token: u64) -> Option<usize> {
    let n = token.checked_sub(TOKEN_BASE)?;
    (1..=EVENTS as u64).contains(&n).then(|| n as usize - 1)
}

fn nothing() -> Result<Vec<u8>, Failure> {
    Ok(BlockWriter::new().finish())
}

/// A stage of the rally starts: the fee is paid with the first, not again with the others.
fn started(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let started = StartedIn::parse(input)
        .ok_or_else(|| Failure("race.started's input does not read".into()))?;
    if started.stage != 1 {
        return nothing();
    }
    let (Some(n), Some(mut career)) = (event_of(started.token), career::load()?) else {
        return nothing();
    };
    let fee = with_catalog(|c| c.events.get(n).map(|e| e.terms.fee))?.unwrap_or(0);
    career.money = career.money.saturating_sub(fee).max(0);
    career::save(&career)?;
    log(Level::Info, &format!("event {n}: fee {fee} paid"));
    nothing()
}

/// The rally ends: the damage is kept, the prize paid by the place the game ranked the player at
/// (a rally left or retired from pays nothing), and the results page is asked for: the game shows
/// it when the player is back on the career's pages.
fn finished(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let ResultsIn { results } = ResultsIn::parse(input)
        .ok_or_else(|| Failure("rally.finished's input does not read".into()))?;
    let (Some(n), Some(mut career)) = (event_of(results.token), career::load()?) else {
        return nothing();
    };
    let car = results
        .cars
        .first()
        .ok_or_else(|| Failure("rally.finished has no car".into()))?;
    let event = with_catalog(|c| c.events.get(n).cloned())?
        .ok_or_else(|| Failure("the rally's event is not on the calendar".into()))?;
    if car.damage.len() == rules::GAUGES {
        career.damage = car.damage.clone();
    }
    career.races = career.races.saturating_add(1);
    let repairs = rules::repair_total(&worn_parts(&career));
    let (result, last, prize) = match results.outcome {
        Outcome::Finished => {
            let place = usize::from(car.position);
            let prize = rules::prize(place, event.terms.fee);
            career.money = rules::paid(career.money, prize);
            career.wins = career.wins.saturating_add(u32::from(place == 1));
            let place = place.to_string();
            let clock = rules::clock(car.total_ms);
            (
                told("race_finished", &[place.clone(), clock.clone()]),
                told("last_finished", &[place, clock, prize.to_string()]),
                prize,
            )
        }
        other => {
            let how = match other {
                Outcome::Retired => "retired",
                Outcome::Quit => "quit",
                _ => "crashed_out",
            };
            let stage = results.stage.saturating_add(1).min(results.stages);
            (
                told(
                    &format!("race_{how}"),
                    &[stage.to_string(), results.stages.to_string()],
                ),
                told(&format!("last_{how}"), &[]),
                0,
            )
        }
    };
    career.last = last;
    career::save(&career)?;
    LAST_RACE.with(|last| {
        *last.borrow_mut() = Some(LastRace {
            event: event.name,
            result,
            prize,
            repairs,
        });
    });
    Action::OpenPage(RESULTS)
        .block()
        .map_err(|e| blocked("the action does not fit a block", format!("{e:?}")))
}

pub fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    match handler {
        ENTRIES => entries(input),
        PICK => pick(input),
        BUILD => build(input),
        EVENT => event(input),
        STARTED => started(input),
        FINISHED => finished(input),
        SERVICE => service(input),
        CAR_PICKED => car_picked(input),
        other => Err(Failure(format!("no handler {other}"))),
    }
}

rc2k_program::interface_program!(init, call);
