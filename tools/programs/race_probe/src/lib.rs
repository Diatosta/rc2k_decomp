//! Race probe: a test mod that does what a mode that runs races needs from the engine. An entry on the
//! mods page starts a race of the game with a start state (worn tyres), upgrade modifiers (more
//! power, grip and brakes) and a field of rivals; the race events tell the program how the race
//! began and ended, and it shows the end as a message.
#![deny(unsafe_code)]

use rc2k_program::action::{
    Action, CourseRef, Environment, MessageKind, Mode, Modifiers, Opponents, PlayerSpec, Rules,
    StartSpec, StartState,
};
use rc2k_program::event::Event;
use rc2k_program::guest::{Failure, Level, log};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, PickIn, Place, Visibility};
use rc2k_program::registration::{InitOut, Param, Registration};
use rc2k_program::results::{ResultsIn, StartedIn};
use std::cell::Cell;

const ENTRIES: u32 = 1;
const PICK: u32 = 2;
const STARTED: u32 = 3;
const STAGE_FINISHED: u32 = 4;
const RACE_FINISHED: u32 = 5;
const RALLY_FINISHED: u32 = 6;

/// The token the probe's race carries, echoed back in its events.
const TOKEN: u64 = 4242;

thread_local! {
    /// The token the last `race.started` brought.
    static STARTED_TOKEN: Cell<Option<u64>> = const { Cell::new(None) };
}

fn init() -> Result<InitOut, Failure> {
    let events = [
        (Event::MenuPick, PICK, Param::None),
        (Event::RaceStarted, STARTED, Param::None),
        (Event::StageFinished, STAGE_FINISHED, Param::None),
        (Event::RaceFinished, RACE_FINISHED, Param::None),
        (Event::RallyFinished, RALLY_FINISHED, Param::None),
    ];
    let mut registrations = vec![Registration {
        event: Event::MenuEntries,
        handler: ENTRIES,
        param: Param::Place(Place::ModsPages),
    }];
    registrations.extend(events.into_iter().map(|(event, handler, param)| Registration {
        event,
        handler,
        param,
    }));
    Ok(InitOut {
        registrations,
        ..Default::default()
    })
}

fn entries(input: &[u8]) -> Result<Vec<u8>, Failure> {
    EntriesIn::parse(input).ok_or_else(|| Failure("the entries' input does not read".into()))?;
    EntriesOut {
        add: vec![Entry {
            key: "probe_race".into(),
            label: "Probe race".into(),
            order: Order::Last,
            enabled: true,
            visibility: Visibility::Shown,
        }],
    }
    .block()
    .map_err(|e| Failure(format!("the entries do not fit a block: {e:?}")))
}

/// The race the entry starts: the first stage of the first rally, a car with worn tyres and better power, grip and
/// brakes, and two rivals.
fn race() -> StartSpec {
    StartSpec {
        mode: Mode::SingleRally,
        course: CourseRef::RallyStage {
            rally: "game:1".into(),
            stage: 1,
        },
        players: vec![PlayerSpec {
            car: "game:4".into(),
            setup: Vec::new(),
            modifiers: Modifiers {
                power: 1100,
                grip: 1050,
                brakes: 1200,
                ..Modifiers::NEUTRAL
            },
            start_state: Some(StartState {
                damage: Vec::new(),
                tyre_wear: Some([10, 20, 30, 40]),
            }),
        }],
        environment: Environment::default(),
        opponents: Some(Opponents {
            cars: vec!["game:3".into(), "game:7".into()],
            skill: 60,
        }),
        rules: Rules::default(),
        records_key: "game:1".into(),
        token: TOKEN,
    }
}

fn pick(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let pick =
        PickIn::parse(input).ok_or_else(|| Failure("the pick's input does not read".into()))?;
    let action = match pick.pick.key.as_str() {
        "probe_race" => Action::StartRace(Box::new(race())),
        _ => Action::Nothing,
    };
    action
        .block()
        .map_err(|e| Failure(format!("the action does not fit a block: {e:?}")))
}

fn started(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let started =
        StartedIn::parse(input).ok_or_else(|| Failure("race.started's input does not read".into()))?;
    log(Level::Info, &format!("race.started token={}", started.token));
    STARTED_TOKEN.with(|t| t.set(Some(started.token)));
    Ok(rc2k_program::block::BlockWriter::new().finish())
}

/// What a finished race says, as one line: the event, the outcome, the token, and the first car's
/// time, place and tyres.
fn finished(event: &str, input: &[u8]) -> Result<Vec<u8>, Failure> {
    let ResultsIn { results } =
        ResultsIn::parse(input).ok_or_else(|| Failure(format!("{event}'s input does not read")))?;
    let car = results
        .cars
        .first()
        .ok_or_else(|| Failure(format!("{event} has no car")))?;
    let seen = STARTED_TOKEN.with(|t| t.take());
    let text = format!(
        "{event}: outcome={:?} token={} started_token={seen:?} ms={} place={} tyres={:?} gauges={}",
        results.outcome,
        results.token,
        car.total_ms,
        car.position,
        car.tyre_wear,
        car.damage.len()
    );
    log(Level::Info, &text);
    Action::ShowMessage {
        text,
        kind: MessageKind::Info,
    }
    .block()
    .map_err(|e| Failure(format!("the action does not fit a block: {e:?}")))
}

fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    match handler {
        ENTRIES => entries(input),
        PICK => pick(input),
        STARTED => started(input),
        STAGE_FINISHED => finished("stage.finished", input),
        RACE_FINISHED => finished("race.finished", input),
        RALLY_FINISHED => finished("rally.finished", input),
        other => Err(Failure(format!("no handler {other}"))),
    }
}

rc2k_program::interface_program!(init, call);
