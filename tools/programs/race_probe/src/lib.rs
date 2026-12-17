//! Race probe: a test mod that does what a mode that runs races needs from the engine. An entry on the
//! mods page starts a race of the game with a start state (worn tyres), upgrade modifiers (more
//! power, grip and brakes) and a field of rivals; the race events tell the program how the race
//! began and ended, and it shows the end as a message.
#![deny(unsafe_code)]

use rc2k_program::action::{
    Action, CourseRef, MessageKind, Mode, Opponents, PlayerSpec, StartSpec, StartState,
};
use rc2k_program::guest::{Failure, Level, log};
use rc2k_program::handlers::{Handlers, Races};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
use rc2k_program::registration::InitIn;
use rc2k_program::results::{RallyFinishedIn, ResultsIn, StartedIn};
use std::cell::Cell;

/// The token the probe's race carries, echoed back in its events.
const TOKEN: u64 = 4242;

thread_local! {
    /// The token the last `race.started` brought.
    static STARTED_TOKEN: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Called once, when the game starts the program: says which function answers which event.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // The mods page asks `mods_page_entries` for this mod's entries...
    handlers.menu_entries(Place::ModsPages, mods_page_entries);
    // ...and the player's pick of one goes to `entry_picked`, which starts the race.
    handlers.menu_pick(entry_picked);
    // The race's news, for the races this program started.
    handlers.race_started(Races::Own, race_started);
    handlers.stage_finished(Races::Own, stage_finished);
    handlers.race_finished(Races::Own, race_finished);
    handlers.rally_finished(Races::Own, rally_finished);
    Ok(handlers)
}

/// The handler of `Event::MenuEntries` for the mods page: one entry, "Probe race", with the key
/// `probe_race`.
fn mods_page_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    entries.add.push(Entry::new("probe_race", "Probe race"));
    Ok(entries)
}

/// The handler of `Event::MenuPick`: the player picked the entry "Probe race", this program's only
/// one. The answer starts a race: the first stage of the game's first rally, in a car with worn
/// tyres and more power, grip and brakes than it has, against two rivals.
fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
    // The player's car: the game's car 4.
    let mut player = PlayerSpec::new("game:4");
    // Upgrades, in thousandths of the car's own: 10 % more power, 5 % more grip, 20 % more brakes.
    player.modifiers.power = 1100;
    player.modifiers.grip = 1050;
    player.modifiers.brakes = 1200;
    // The state the car starts in: its four tyres worn by 10, 20, 30 and 40 %.
    let mut start_state = StartState::new();
    start_state.tyre_wear = Some([10, 20, 30, 40]);
    player.start_state = Some(start_state);

    // Where the race is driven: stage 1 of the game's rally 1.
    let course = CourseRef::RallyStage {
        rally: "game:1".into(),
        stage: 1,
    };
    let mut race = StartSpec::new(Mode::SingleRally, course, player);
    // The rivals: the game's cars 3 and 7, at 60 % of the game's best driving.
    race.opponents = Some(Opponents::new(vec!["game:3".into(), "game:7".into()], 60));
    // The times are kept with the game's records of rally 1.
    race.records_key = "game:1".into();
    // The game hands the token back in every event of this race.
    race.token = TOKEN;
    Ok(Action::StartRace(Box::new(race)))
}

/// The handler of `Event::RaceStarted`: the probe's race is on the start line. The log says with
/// which token, and the program remembers it for the race's end.
fn race_started(started: StartedIn) -> Result<(), Failure> {
    log(
        Level::Info,
        &format!("race.started token={}", started.token),
    );
    STARTED_TOKEN.with(|t| t.set(Some(started.token)));
    Ok(())
}

/// The handler of `Event::StageFinished`: a stage of the probe's race is over.
fn stage_finished(results: ResultsIn) -> Result<Action, Failure> {
    show_results("stage.finished", results)
}

/// The handler of `Event::RaceFinished`: the probe's race is over.
fn race_finished(results: ResultsIn) -> Result<Action, Failure> {
    show_results("race.finished", results)
}

/// The handler of `Event::RallyFinished`: the probe's rally is over. A rally has results of its
/// own (`RallyResults`): the same line is made of them.
fn rally_finished(finished: RallyFinishedIn) -> Result<Action, Failure> {
    // The game's own championship ends with other results; the probe started none.
    let RallyFinishedIn::Rally(rally) = finished else {
        return Ok(Action::Nothing);
    };
    let seen = STARTED_TOKEN.with(|t| t.take());
    let text = format!(
        "rally.finished: outcome={:?} token={} started_token={seen:?} ms={} place={} tyres={:?} gauges={}",
        rally.outcome,
        rally.token,
        rally.total_ms,
        rally.position,
        rally.tyre_wear,
        rally.damage.len()
    );
    log(Level::Info, &text);
    Ok(Action::ShowMessage {
        text,
        kind: MessageKind::Info,
    })
}

/// What the two handlers of a race's end answer: a message with the event's name and what its results
/// hold (the outcome, the token, and the first car's time, place, tyres and damage gauges). The
/// same line goes to the log.
fn show_results(event: &str, results: ResultsIn) -> Result<Action, Failure> {
    let results = results.results;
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
    Ok(Action::ShowMessage {
        text,
        kind: MessageKind::Info,
    })
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
