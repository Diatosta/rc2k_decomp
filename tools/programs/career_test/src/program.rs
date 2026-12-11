//! The program's side of the career: the entries of its page in the Mods list, what picking one
//! does, and the race events that charge the fee and pay the prize.
//!
//! The page is a few screens (home, garage, events, a question), told apart by `SCREEN` in the
//! program's memory; the game asks for the entries again after every pick, so a purchase shows at
//! once. Anything that must outlive the session is in the store (`career`).

use crate::career::{self, Career};
use crate::rules::{self, CARS_FOR_SALE, EVENTS, Terms};
use rc2k_program::action::{
    Action, CourseRef, Environment, MessageKind, Mode, Modifiers, Opponents, PlayerSpec, Rules,
    StartSpec, StartState,
};
use rc2k_program::block::{Block, BlockWriter};
use rc2k_program::event::Event;
use rc2k_program::guest::{Failure, Level, log, query};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, PickIn, Place, Visibility};
use rc2k_program::query::{CarRecord, QueryArgs, RallyRecord, StageRecord, Topic};
use rc2k_program::registration::{InitOut, Param, Registration};
use rc2k_program::results::{Outcome, ResultsIn, StartedIn};
use rc2k_program::wire::Rec;
use std::cell::{Cell, RefCell};

const ENTRIES: u32 = 1;
const PICK: u32 = 2;
const STARTED: u32 = 3;
const FINISHED: u32 = 4;

/// What a query's answer may take.
const ROOM: usize = 64 << 10;
/// The most characters of an entry's label.
const LABEL: usize = 64;
/// The tokens of this program's races: the base and the event's number from 1.
const TOKEN_BASE: u64 = 0x4341_5245_0000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Garage,
    Events,
    Ask,
}

thread_local! {
    static SCREEN: Cell<Screen> = const { Cell::new(Screen::Home) };
    static CATALOG: RefCell<Option<Catalog>> = const { RefCell::new(None) };
}

/// A car for sale.
#[derive(Clone)]
struct CarInfo {
    id: String,
    name: String,
    price: i64,
}

/// An event of the calendar: a stage of one of the game's rallies.
#[derive(Clone)]
struct EventInfo {
    rally: String,
    name: String,
    records_key: String,
    length_m: u32,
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
    let stages = records(Topic::Stages, StageRecord::read)?;
    let rallies = records(Topic::Rallies, RallyRecord::read)?;
    let events = rallies
        .into_iter()
        .filter(|r| r.id.starts_with("game:") && r.playable_in & Mode::SingleRally.bit() != 0)
        .filter_map(|r| {
            let first = r.stages.first()?;
            let stage = stages.iter().find(|s| s.place == first.place)?;
            Some((r, stage.length_m))
        })
        .take(EVENTS)
        .enumerate()
        .map(|(n, (r, length_m))| EventInfo {
            rally: r.id,
            name: r.name,
            records_key: r.records_key,
            length_m,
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
            registration(Event::MenuEntries, ENTRIES, Param::Place(Place::ModsPages)),
            registration(Event::MenuPick, PICK, Param::None),
            registration(Event::RaceStarted, STARTED, Param::None),
            registration(Event::RaceFinished, FINISHED, Param::None),
        ],
        ..Default::default()
    })
}

fn entry(key: &str, label: &str, visibility: Visibility) -> Entry {
    Entry {
        key: key.to_owned(),
        label: rules::fit(label, LABEL),
        order: Order::Last,
        enabled: true,
        visibility,
    }
}

fn action(key: &str, label: &str) -> Entry {
    entry(key, label, Visibility::Shown)
}

/// A line that is told, not picked: the value shows greyed beside the label.
fn line(key: &str, label: &str, value: &str) -> Entry {
    let value = if value.is_empty() { "-" } else { value };
    entry(key, label, Visibility::Locked(rules::fit(value, 120)))
}

/// An action that cannot be taken now, with the reason.
fn locked(key: &str, label: &str, reason: &str) -> Entry {
    entry(key, label, Visibility::Locked(reason.to_owned()))
}

fn owned_name(catalog: &Catalog, career: &Career) -> String {
    match &career.car {
        None => "none".to_owned(),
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
        "as new".to_owned()
    } else {
        format!("repairs {body}, tyres {tyres}")
    }
}

fn home(career: &Career, catalog: &Catalog) -> Vec<Entry> {
    let (body, tyres) = rules::repair_costs(&career.damage);
    let repair = |key: &str, what: &str, cost: i64| {
        if cost == 0 {
            locked(key, what, "nothing to do")
        } else if cost > career.money {
            locked(key, &format!("{what} ({cost})"), "not enough money")
        } else {
            action(key, &format!("{what} ({cost})"))
        }
    };
    vec![
        line("i_money", "Money", &career.money.to_string()),
        line(
            "i_car",
            "Car (power/grip/brakes)",
            &format!(
                "{} {}/{}/{}",
                owned_name(catalog, career),
                career.ups[0],
                career.ups[1],
                career.ups[2]
            ),
        ),
        line("i_cond", "Condition", &condition(career)),
        line(
            "i_last",
            &format!("Last race ({} raced, {} won)", career.races, career.wins),
            &career.last,
        ),
        action("events", "Events"),
        action("garage", "Garage"),
        repair("repair", "Repair the car", body),
        repair("tyres", "New tyres", tyres),
        action("ask", "Start a new career"),
    ]
}

fn garage(career: &Career, catalog: &Catalog) -> Vec<Entry> {
    let mut list = vec![
        action("home", "< Back"),
        line("i_money", "Money", &career.money.to_string()),
    ];
    for (n, car) in catalog.cars.iter().enumerate() {
        let key = format!("buy{n}");
        let label = format!("Buy {} ({})", car.name, car.price);
        list.push(if career.car.as_deref() == Some(car.id.as_str()) {
            locked(&key, &format!("{} (yours)", car.name), "you have it")
        } else if car.price > career.money {
            locked(&key, &label, "not enough money")
        } else {
            action(&key, &label)
        });
    }
    for (n, name) in ["power", "grip", "brakes"].into_iter().enumerate() {
        let key = format!("up{n}");
        let level = career.ups[n];
        list.push(match (career.car.is_some(), rules::upgrade_price(level)) {
            (false, _) => locked(&key, &format!("Upgrade {name}"), "buy a car first"),
            (true, None) => locked(&key, &format!("Upgrade {name} (level {level})"), "the top"),
            (true, Some(price)) if price > career.money => locked(
                &key,
                &format!("Upgrade {name} to level {} ({price})", level + 1),
                "not enough money",
            ),
            (true, Some(price)) => action(
                &key,
                &format!("Upgrade {name} to level {} ({price})", level + 1),
            ),
        });
    }
    list
}

fn events(career: &Career, catalog: &Catalog) -> Vec<Entry> {
    let mut list = vec![
        action("home", "< Back"),
        line("i_money", "Money", &career.money.to_string()),
    ];
    for (n, event) in catalog.events.iter().enumerate() {
        let key = format!("ev{n}");
        let label = format!(
            "{}: fee {}, win {}",
            rules::fit(&event.name, 24),
            event.terms.fee,
            rules::prize(1, event.terms.fee)
        );
        list.push(if career.car.is_none() {
            locked(&key, &label, "buy a car first")
        } else if event.terms.fee > career.money {
            locked(&key, &label, "not enough money")
        } else {
            action(&key, &label)
        });
    }
    list
}

fn ask() -> Vec<Entry> {
    vec![
        line("i_ask", "Start again?", "this deletes the career"),
        action("again", "Yes, start a new career"),
        action("home", "No, go back"),
    ]
}

fn entries(input: &[u8]) -> Result<Vec<u8>, Failure> {
    EntriesIn::parse(input).ok_or_else(|| Failure("the entries' input does not read".into()))?;
    let add = match career::load()? {
        None => vec![action(
            "new",
            &format!("New career ({} to spend)", rules::START_MONEY),
        )],
        Some(career) => with_catalog(|catalog| match SCREEN.get() {
            Screen::Home => home(&career, catalog),
            Screen::Garage => garage(&career, catalog),
            Screen::Events => events(&career, catalog),
            Screen::Ask => ask(),
        })?,
    };
    EntriesOut {
        add,
        ..Default::default()
    }
    .block()
    .map_err(|e| blocked("the entries do not fit a block", format!("{e:?}")))
}

fn message(text: String) -> Action {
    Action::ShowMessage {
        text,
        kind: MessageKind::Info,
    }
}

/// The race of event `n`: the owned car with its upgrades and the damage it carries, a field of
/// rivals of the event's skill.
fn race(career: &Career, catalog: &Catalog, n: usize) -> Result<StartSpec, String> {
    let event = catalog.events.get(n).ok_or("there is no such event")?;
    let car = career.car.clone().ok_or("buy a car first")?;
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

fn pick(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let pick =
        PickIn::parse(input).ok_or_else(|| Failure("the pick's input does not read".into()))?;
    let key = pick.pick.key.as_str();
    let mut career = career::load()?;
    let reply = match (key, career.as_mut()) {
        ("new", None) => {
            career::save(&Career::new())?;
            SCREEN.set(Screen::Home);
            Action::Nothing
        }
        ("home" | "events" | "garage" | "ask", Some(_)) => {
            SCREEN.set(match key {
                "events" => Screen::Events,
                "garage" => Screen::Garage,
                "ask" => Screen::Ask,
                _ => Screen::Home,
            });
            Action::Nothing
        }
        ("again", Some(_)) => {
            career::erase()?;
            SCREEN.set(Screen::Home);
            Action::Nothing
        }
        (key, Some(career)) => with_catalog(|catalog| act(key, career, catalog))??,
        _ => Action::Nothing,
    };
    reply
        .block()
        .map_err(|e| blocked("the action does not fit a block", format!("{e:?}")))
}

/// A purchase, a repair or a race: the career changed and saved, or the race to start.
fn act(key: &str, career: &mut Career, catalog: &Catalog) -> Result<Action, Failure> {
    let (body, tyres) = rules::repair_costs(&career.damage);
    let cost = |amount: i64, career: &mut Career| {
        (amount <= career.money)
            .then(|| career.money -= amount)
            .is_some()
    };
    if let Some(n) = key
        .strip_prefix("buy")
        .and_then(|n| n.parse::<usize>().ok())
    {
        let Some(car) = catalog.cars.get(n) else {
            return Ok(Action::Nothing);
        };
        if cost(car.price, career) {
            // A new car is a new car: no upgrades, no damage.
            career.car = Some(car.id.clone());
            career.ups = [0; rules::UPGRADES];
            career.damage.clear();
            career::save(career)?;
        }
    } else if let Some(n) = key.strip_prefix("up").and_then(|n| n.parse::<usize>().ok()) {
        let level = career.ups.get(n).copied().unwrap_or(rules::MAX_LEVEL);
        if let Some(price) = rules::upgrade_price(level)
            && career.car.is_some()
            && cost(price, career)
        {
            career.ups[n] = level + 1;
            career::save(career)?;
        }
    } else if key == "repair" && body > 0 && cost(body, career) {
        career.damage = rules::body_repaired(&career.damage);
        career::save(career)?;
    } else if key == "tyres" && tyres > 0 && cost(tyres, career) {
        career.damage = rules::tyres_renewed(&career.damage);
        career::save(career)?;
    } else if let Some(n) = key.strip_prefix("ev").and_then(|n| n.parse::<usize>().ok()) {
        return Ok(match race(career, catalog, n) {
            Ok(spec) => Action::StartRace(Box::new(spec)),
            Err(why) => message(why),
        });
    }
    Ok(Action::Nothing)
}

/// The event a token of this program's races stands for.
fn event_of(token: u64) -> Option<usize> {
    let n = token.checked_sub(TOKEN_BASE)?;
    (1..=EVENTS as u64).contains(&n).then(|| n as usize - 1)
}

fn nothing() -> Result<Vec<u8>, Failure> {
    Ok(BlockWriter::new().finish())
}

/// The race starts: the fee is paid.
fn started(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let started = StartedIn::parse(input)
        .ok_or_else(|| Failure("race.started's input does not read".into()))?;
    let (Some(n), Some(mut career)) = (event_of(started.token), career::load()?) else {
        return nothing();
    };
    let fee = with_catalog(|c| c.events.get(n).map(|e| e.terms.fee))?.unwrap_or(0);
    career.money = career.money.saturating_sub(fee).max(0);
    career::save(&career)?;
    log(Level::Info, &format!("event {n}: fee {fee} paid"));
    nothing()
}

/// The race ends: the damage is kept, the prize paid, and what it came to told.
fn finished(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let ResultsIn { results } = ResultsIn::parse(input)
        .ok_or_else(|| Failure("race.finished's input does not read".into()))?;
    let (Some(n), Some(mut career)) = (event_of(results.token), career::load()?) else {
        return nothing();
    };
    let car = results
        .cars
        .first()
        .ok_or_else(|| Failure("race.finished has no car".into()))?;
    let event = with_catalog(|c| c.events.get(n).cloned())?
        .ok_or_else(|| Failure("the race's event is not on the calendar".into()))?;
    if car.damage.len() == rules::GAUGES {
        career.damage = car.damage.clone();
    }
    career.races = career.races.saturating_add(1);
    let (body, tyres) = rules::repair_costs(&career.damage);
    let (text, last) = match results.outcome {
        Outcome::Finished => {
            let place = rules::place_of(car.total_ms, event.length_m, event.terms);
            let prize = rules::prize(place, event.terms.fee);
            career.money = rules::paid(career.money, prize);
            career.wins = career.wins.saturating_add(u32::from(place == 1));
            (
                format!(
                    "{}: {} in {}, prize {prize}. Repairs {body}, tyres {tyres}.",
                    rules::fit(&event.name, 24),
                    rules::ordinal(place),
                    rules::clock(car.total_ms),
                ),
                format!(
                    "{} {} +{prize}",
                    rules::ordinal(place),
                    rules::clock(car.total_ms)
                ),
            )
        }
        other => (
            format!(
                "{}: no result ({other:?}), no prize. Repairs {body}, tyres {tyres}.",
                rules::fit(&event.name, 24)
            ),
            format!("no result ({other:?})"),
        ),
    };
    career.last = last;
    career::save(&career)?;
    SCREEN.set(Screen::Home);
    message(text)
        .block()
        .map_err(|e| blocked("the action does not fit a block", format!("{e:?}")))
}

pub fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    match handler {
        ENTRIES => entries(input),
        PICK => pick(input),
        STARTED => started(input),
        FINISHED => finished(input),
        other => Err(Failure(format!("no handler {other}"))),
    }
}

rc2k_program::interface_program!(init, call);
