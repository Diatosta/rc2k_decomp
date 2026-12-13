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
use crate::rules::{self, CARS_FOR_SALE, EVENTS, NotRepaired, PARTS, Part, Terms};
use rc2k_program::action::{
    Action, CourseRef, Environment, MessageKind, Mode, Modifiers, Opponents, PlayerSpec, Rules,
    StartSpec, StartState,
};
use rc2k_program::block::{Block, BlockWriter};
use rc2k_program::event::Event;
use rc2k_program::guest::{Failure, Level, log, query};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, PickIn, Place, Visibility};
use rc2k_program::page::{ListItem, Page, PageBuildIn, PageEventIn, Widget};
use rc2k_program::query::{CarRecord, QueryArgs, RallyRecord, Topic};
use rc2k_program::registration::{InitOut, Param, Registration};
use rc2k_program::results::{Outcome, ResultsIn, ServiceIn, StartedIn};
use rc2k_program::wire::Rec;
use std::cell::RefCell;

const ENTRIES: u32 = 1;
const PICK: u32 = 2;
const STARTED: u32 = 3;
const FINISHED: u32 = 4;
const BUILD: u32 = 5;
const EVENT: u32 = 6;
const SERVICE: u32 = 7;

/// What a query's answer may take.
const ROOM: usize = 64 << 10;
/// The most characters of a label.
const LABEL: usize = 64;
/// The tokens of this program's races: the base and the event's number from 1.
const TOKEN_BASE: u64 = 0x4341_5245_0000;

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
const REPAIR: u32 = 2;
const TYRES: u32 = 3;
const AGAIN: u32 = 4;
const GO_EVENTS: u32 = 5;
const GO_GARAGE: u32 = 6;
const GO_ASK: u32 = 7;
const GO_HOME: u32 = 8;
const BACK: u32 = 9;
const REPAIR_ALL: u32 = 10;
const BUY: u32 = 100;
const UPGRADE: u32 = 200;
const EVENT_AT: u32 = 300;
/// A part of the service's page: this and its number.
const PART_AT: u32 = 400;

thread_local! {
    static CATALOG: RefCell<Option<Catalog>> = const { RefCell::new(None) };
    static LAST_RACE: RefCell<Option<LastRace>> = const { RefCell::new(None) };
    static SERVICING: RefCell<Option<Servicing>> = const { RefCell::new(None) };
}

/// The service between two stages of the rally that runs: what the game told of it, kept while the
/// repair page is open, with the repairs done so far.
struct Servicing {
    stage: u8,
    stages: u8,
    /// The seconds the service allows, and those the repairs done have used.
    available: u32,
    used: u32,
    parts: [Part; PARTS],
}

impl Servicing {
    fn left(&self) -> u32 {
        self.available.saturating_sub(self.used)
    }
}

/// What the last race of this session came to, for the results page.
struct LastRace {
    event: String,
    result: String,
    prize: i64,
    repairs: (i64, i64),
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
    let for_sale = cars
        .iter()
        .take(CARS_FOR_SALE)
        .map(|c| CarInfo {
            id: c.id.clone(),
            name: c.name.clone(),
            price: rules::car_price(c.power_hp),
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

fn condition(career: &Career) -> String {
    let (body, tyres) = rules::repair_costs(&career.damage);
    if body + tyres == 0 {
        "text:as_new".to_owned()
    } else {
        format!("repairs {body}, tyres {tyres}")
    }
}

fn home(career: &Career, catalog: &Catalog) -> Page {
    let (body, tyres) = rules::repair_costs(&career.damage);
    let repair = |token: u32, what: &str, cost: i64| {
        if cost == 0 {
            Widget::List(vec![row(token, what, "text:nothing_to_do", false)])
        } else {
            Widget::List(vec![row(
                token,
                what,
                &if cost > career.money {
                    format!("{cost} - not enough money")
                } else {
                    cost.to_string()
                },
                cost <= career.money,
            )])
        }
    };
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
            repair(REPAIR, "text:repair", body),
            repair(TYRES, "text:tyres", tyres),
            button(GO_ASK, "text:start_again"),
        ],
    }
}

fn garage(career: &Career, catalog: &Catalog) -> Page {
    let mut cars = Vec::new();
    for (n, car) in catalog.cars.iter().enumerate() {
        let token = BUY + n as u32;
        cars.push(if career.car.as_deref() == Some(car.id.as_str()) {
            row(token, &car.name, "text:you_have_it", false)
        } else if car.price > career.money {
            row(
                token,
                &format!("Buy {}", car.name),
                &format!("{} - not enough money", car.price),
                false,
            )
        } else {
            row(
                token,
                &format!("Buy {}", car.name),
                &car.price.to_string(),
                true,
            )
        });
    }
    let mut upgrades = Vec::new();
    for (n, name) in ["power", "grip", "brakes"].into_iter().enumerate() {
        let token = UPGRADE + n as u32;
        let level = career.ups[n];
        upgrades.push(match (career.car.is_some(), rules::upgrade_price(level)) {
            (false, _) => row(token, &format!("Upgrade {name}"), "text:buy_first", false),
            (true, None) => row(
                token,
                &format!("Upgrade {name} (level {level})"),
                "the top",
                false,
            ),
            (true, Some(price)) if price > career.money => row(
                token,
                &format!("Upgrade {name} to level {}", level + 1),
                &format!("{price} - not enough money"),
                false,
            ),
            (true, Some(price)) => row(
                token,
                &format!("Upgrade {name} to level {}", level + 1),
                &price.to_string(),
                true,
            ),
        });
    }
    Page {
        title: "text:garage".to_owned(),
        widgets: vec![
            fact("text:money", &career.money.to_string()),
            Widget::List(cars),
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
        let terms = format!(
            "fee {}, win {}",
            event.terms.fee,
            rules::prize(1, event.terms.fee)
        );
        list.push(if career.car.is_none() {
            row(token, &label, "text:buy_first", false)
        } else if event.terms.fee > career.money {
            row(token, &label, &format!("{terms} - not enough money"), false)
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
fn why_not(why: NotRepaired) -> &'static str {
    match why {
        NotRepaired::Sound => "text:nothing_to_do",
        NotRepaired::NoMoney => "(money)",
        NotRepaired::NoTime => "(time)",
    }
}

/// The repair page of the service between two stages: the money and the time left, a row for each
/// part that has damage with its price and time, the repair of all of them that fit, and the way
/// back to the rally.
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
        let mut widgets = vec![
            fact(
                "text:stage",
                &format!("{}/{}", service.stage, service.stages),
            ),
            fact("text:money", &career.money.to_string()),
            fact(
                "text:time_left",
                &format!(
                    "{} / {}",
                    rules::seconds_clock(service.left()),
                    rules::seconds_clock(service.available)
                ),
            ),
        ];
        let mut rows = Vec::new();
        for (k, part) in service
            .parts
            .iter()
            .enumerate()
            .filter(|(_, p)| p.damage > 0)
        {
            let price = rules::part_price(k, part.damage);
            let figures = format!(
                "{}%  {}  {price}",
                part.damage.min(100),
                rules::seconds_clock(part.seconds)
            );
            let token = PART_AT + k as u32;
            let label = format!("text:part_{k}");
            rows.push(
                match rules::repair_check(k, &service.parts, career.money, service.left()) {
                    Ok(_) => row(token, &label, &figures, true),
                    Err(why) => row(token, &label, &format!("{figures} {}", why_not(why)), false),
                },
            );
        }
        if rows.is_empty() {
            widgets.push(Widget::Text("text:car_sound".to_owned()));
        } else {
            // "Repair all" comes first: it is on the first screen however many parts are worn.
            let (mask, price, seconds) =
                rules::plan_all(&service.parts, career.money, service.left());
            widgets.push(Widget::List(vec![if mask == 0 {
                row(REPAIR_ALL, "text:repair_all", "text:nothing_fits", false)
            } else {
                row(
                    REPAIR_ALL,
                    "text:repair_all",
                    &format!(
                        "{} parts  {}  {price}",
                        mask.count_ones(),
                        rules::seconds_clock(seconds)
                    ),
                    true,
                )
            }]));
            widgets.push(Widget::List(rows));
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
            fact(
                "text:repairs",
                &format!("{}, {}", race.repairs.0, race.repairs.1),
            ),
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
                button(
                    NEW,
                    &format!("New career ({} to spend)", rules::START_MONEY),
                ),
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
    let event = catalog.events.get(n).ok_or("there is no such event")?;
    let car = career.car.clone().ok_or("text:buy_first")?;
    if career.money < event.terms.fee {
        return Err("not enough money for the fee".into());
    }
    let rivals: Vec<String> = (0..event.terms.rivals)
        .map(|j| {
            rules::rival_slot(n, j, catalog.rivals.len())
                .map(|k| catalog.rivals[k].clone())
                .ok_or("the game has no cars to race against")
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
    let (body, tyres) = rules::repair_costs(&career.damage);
    let cost = |amount: i64, career: &mut Career| {
        (amount <= career.money)
            .then(|| career.money -= amount)
            .is_some()
    };
    match token {
        REPAIR if body > 0 && cost(body, career) => {
            career.damage = rules::body_repaired(&career.damage);
            career::save(career)?;
        }
        TYRES if tyres > 0 && cost(tyres, career) => {
            career.damage = rules::tyres_renewed(&career.damage);
            career::save(career)?;
        }
        BUY..UPGRADE => {
            let Some(car) = catalog.cars.get((token - BUY) as usize) else {
                return Ok(Action::Nothing);
            };
            if cost(car.price, career) {
                // A new car is a new car: no upgrades, no damage.
                career.car = Some(car.id.clone());
                career.ups = [0; rules::UPGRADES];
                career.damage.clear();
                career::save(career)?;
            }
        }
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
        PART_AT.. => return repair(career, Some((token - PART_AT) as usize)),
        REPAIR_ALL => return repair(career, None),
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

/// A part of the service repaired, or all that fit (`None`): the money is paid and the time used,
/// and the game is asked to repair them; or the reason it is not, as a message.
fn repair(career: &mut Career, part: Option<usize>) -> Result<Action, Failure> {
    SERVICING.with(|servicing| {
        let mut servicing = servicing.borrow_mut();
        let Some(service) = servicing.as_mut() else {
            return Ok(Action::Nothing);
        };
        let (mask, price, seconds) = match part {
            Some(k) => match rules::repair_check(k, &service.parts, career.money, service.left()) {
                Ok(price) => (1u16 << k, price, service.parts[k].seconds),
                Err(why) => return Ok(message(why_not(why).to_owned())),
            },
            None => rules::plan_all(&service.parts, career.money, service.left()),
        };
        if mask == 0 {
            return Ok(Action::Nothing);
        }
        career.money -= price;
        career::save(career)?;
        service.used += seconds;
        for k in (0..PARTS).filter(|k| mask >> k & 1 == 1) {
            service.parts[k].damage = 0;
        }
        Ok(Action::RepairParts(mask))
    })
}

/// The service between two stages begins: what the game tells of it is kept, and the repair page
/// asked for. The program that has no career, or a rally that is not its own, has no service of
/// its own.
fn service(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let given = ServiceIn::parse(input)
        .ok_or_else(|| Failure("rally.service's input does not read".into()))?;
    let reply = if event_of(given.token).is_some() && career::load()?.is_some() {
        SERVICING.with(|servicing| {
            *servicing.borrow_mut() = Some(Servicing {
                stage: given.stage,
                stages: given.stages,
                available: given.seconds_available,
                used: 0,
                parts: given.parts.map(|p| Part {
                    damage: p.damage,
                    seconds: p.seconds,
                }),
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
    let repairs = rules::repair_costs(&career.damage);
    let (result, last, prize) = match results.outcome {
        Outcome::Finished => {
            let place = usize::from(car.position);
            let prize = rules::prize(place, event.terms.fee);
            career.money = rules::paid(career.money, prize);
            career.wins = career.wins.saturating_add(u32::from(place == 1));
            (
                format!(
                    "{} in {}",
                    rules::ordinal(place),
                    rules::clock(car.total_ms)
                ),
                format!(
                    "{} {} +{prize}",
                    rules::ordinal(place),
                    rules::clock(car.total_ms)
                ),
                prize,
            )
        }
        other => {
            let after = format!(
                "stage {} of {}",
                results.stage.saturating_add(1).min(results.stages),
                results.stages
            );
            (
                format!("no result ({other:?}, {after})"),
                format!("no result ({other:?})"),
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
        other => Err(Failure(format!("no handler {other}"))),
    }
}

rc2k_program::interface_program!(init, call);
