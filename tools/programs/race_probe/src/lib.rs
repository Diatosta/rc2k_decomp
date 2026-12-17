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

/// The mods page's entries: one, "Probe race", last in its place, shown and pickable.
fn mods_page_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    entries.add.push(Entry::new("probe_race", "Probe race"));
    Ok(entries)
}

/// The race the entry starts: the first stage of the first rally, a car with worn tyres and better power, grip and
/// brakes, and two rivals.
fn race() -> StartSpec {
    // The player's car: more power, grip and brakes than the car has, and worn tyres.
    let mut player = PlayerSpec::new("game:4");
    player.modifiers.power = 1100;
    player.modifiers.grip = 1050;
    player.modifiers.brakes = 1200;
    let mut start_state = StartState::new();
    start_state.tyre_wear = Some([10, 20, 30, 40]);
    player.start_state = Some(start_state);

    let course = CourseRef::RallyStage {
        rally: "game:1".into(),
        stage: 1,
    };
    let mut race = StartSpec::new(Mode::SingleRally, course, player);
    race.opponents = Some(Opponents::new(vec!["game:3".into(), "game:7".into()], 60));
    race.records_key = "game:1".into();
    race.token = TOKEN;
    race
}

/// The player picked an entry: the probe's entry starts the race, any other does nothing.
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    let action = match picked.pick.key.as_str() {
        "probe_race" => Action::StartRace(Box::new(race())),
        _ => Action::Nothing,
    };
    Ok(action)
}

/// The probe's race has started: the log says with which token, and the program remembers it.
fn race_started(started: StartedIn) -> Result<(), Failure> {
    log(
        Level::Info,
        &format!("race.started token={}", started.token),
    );
    STARTED_TOKEN.with(|t| t.set(Some(started.token)));
    Ok(())
}

/// What a finished race says, as one line: the event, the outcome, the token, and the first car's
/// time, place and tyres. The player sees it as a message.
fn finished(event: &str, results: ResultsIn) -> Result<Action, Failure> {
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

/// A stage of the probe's race is finished.
fn stage_finished(results: ResultsIn) -> Result<Action, Failure> {
    finished("stage.finished", results)
}

/// The probe's race is finished.
fn race_finished(results: ResultsIn) -> Result<Action, Failure> {
    finished("race.finished", results)
}

/// The probe's rally is finished: the same line, of the rally's own results. The game's
/// championship, which the probe did not start, says nothing.
fn rally_finished(finished: RallyFinishedIn) -> Result<Action, Failure> {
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

rc2k_program::interface_program!(init);
