//! Race probe: a test mod that does what a mode that runs races needs from the engine. Six entries
//! on the mods page each start a race of the game: "Probe race" a stage of a rally with a start
//! state (worn tyres), upgrade modifiers (more power, grip and brakes) and a field of rivals;
//! "Probe stage" a stage by its number alone, driven backwards as a time trial, with a set-up and
//! a gearbox; "Probe fragile car" a stage in a car that wears and breaks four times as fast as it
//! does; "Probe rally" a rally of three stages that the game makes for the race from the
//! program's own list; "Probe dusk rain" a sunny stage in the look of a dark, wet one and in
//! heavy rain; "Probe built course" the course that the course builder of another mod, the sample
//! `rebuild_test`, makes of a stage the program names. The race events tell the program how the
//! race began and ended, and it shows the end as a message.
//!
//! The mod's files are in mods/race_probe/: `mod.toml` names this program. The
//! entries' labels and the messages are plain words in this file: the mod has no language files.
#![deny(unsafe_code)]

use rc2k_program::action::{
    Action, CourseRef, Fall, FallKind, Gearbox, Look, MessageKind, Mode, Opponents, PlayerSpec,
    StageRef, StartSpec, StartState,
};
use rc2k_program::guest::{Failure, Level, log};
use rc2k_program::handlers::{Handlers, Races};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
use rc2k_program::registration::InitIn;
use rc2k_program::results::{RallyFinishedIn, ResultsIn, StartedIn};
use std::cell::Cell;

/// The token the probe's race carries, echoed back in its events.
const TOKEN: u64 = 4242;
/// The token of the probe's single stage.
const STAGE_TOKEN: u64 = 4243;
/// The token of the probe's race in a fragile car.
const FRAGILE_TOKEN: u64 = 4244;
/// The token of the probe's rally made of a list of stages.
const RALLY_TOKEN: u64 = 4245;
/// The token of the probe's race at dusk in the rain.
const DUSK_TOKEN: u64 = 4246;
/// The token of the probe's race on a course a builder makes.
const BUILT_TOKEN: u64 = 4247;

/// The keys of the six entries: what the game tells the program when the player picks one.
const RACE_KEY: &str = "probe_race";
const STAGE_KEY: &str = "probe_stage";
const FRAGILE_KEY: &str = "probe_fragile";
const RALLY_KEY: &str = "probe_rally";
const DUSK_KEY: &str = "probe_dusk";
const BUILT_KEY: &str = "probe_built";

/// The game's stage the dusk race is driven on (a sunny, dry one), and the stage whose look it
/// takes (a dark one, the cars' lights on, with rain of its own).
const DUSK_STAGE: u32 = 41;
const DUSK_LOOK_OF: u32 = 65;
/// How much rain falls on the dusk race, all along the stage: 0 none to 255 the heaviest.
const DUSK_RAIN: u8 = 220;

/// The course builder of the probe's built course: the mod's id, a colon, then the program's kind.
/// It is the builder of the sample mod `rebuild_test`, which must be switched on; a builder of this
/// mod's own would be named by its kind alone, `"course_builder"`.
const BUILDER: &str = "rebuild_test:course_builder";

/// The durability of the fragile car, in thousandths of the car's own: a quarter, so every
/// rise of a damage or wear gauge counts four times (1000 / 250).
const FRAGILE_DURABILITY: u16 = 250;

/// The places of two of a car's six set-up values (`rc2k_program::service::SETUPS` lists all
/// six): the tyre and the brake balance.
const SETUP_TYRE: u8 = 1;
const SETUP_BRAKE_BALANCE: u8 = 4;
/// The tyres, counted from 0 as the service area lists them: slicks, intermediate, wets, dry
/// gravel, wet gravel, snow.
const TYRE_WET_GRAVEL: u32 = 4;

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

/// The handler of `Event::MenuEntries` for the mods page: six entries, "Probe race", "Probe
/// stage", "Probe fragile car", "Probe rally", "Probe dusk rain" and "Probe built course", each
/// with its key.
fn mods_page_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    entries.add.push(Entry::new(RACE_KEY, "Probe race"));
    entries.add.push(Entry::new(STAGE_KEY, "Probe stage"));
    entries
        .add
        .push(Entry::new(FRAGILE_KEY, "Probe fragile car"));
    entries.add.push(Entry::new(RALLY_KEY, "Probe rally"));
    entries.add.push(Entry::new(DUSK_KEY, "Probe dusk rain"));
    entries
        .add
        .push(Entry::new(BUILT_KEY, "Probe built course"));
    Ok(entries)
}

/// The handler of `Event::MenuPick`: the player picked one of the six entries, told by its key.
/// The answer starts that entry's race.
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    let race = match picked.pick.key.as_str() {
        RACE_KEY => rally_stage_race(),
        STAGE_KEY => single_stage_race(),
        FRAGILE_KEY => fragile_car_race(),
        RALLY_KEY => made_rally_race(),
        DUSK_KEY => dusk_rain_race(),
        BUILT_KEY => built_course_race(),
        other => return Err(Failure(format!("the entry {other:?} is not the probe's"))),
    };
    Ok(Action::StartRace(Box::new(race)))
}

/// The race of "Probe stage": the game's stage 41 by its number alone, driven backwards, as a
/// time trial, in a car on wet gravel tyres with its brakes balanced to the front and an
/// automatic gearbox.
fn single_stage_race() -> StartSpec {
    // The player's car: the game's car 4.
    let mut player = PlayerSpec::new("game:4");
    // The set-up: each value by its place and what it is set to. The values not named stay as
    // the time trial has them (as the player's car last was).
    player.setup = vec![(SETUP_TYRE, TYRE_WET_GRAVEL), (SETUP_BRAKE_BALANCE, 65)];
    // The gearbox changes gear by itself.
    player.gearbox = Some(Gearbox::Automatic);

    // Where the race is driven: the stage whose number is 41 (`StageRecord::place` of a query
    // of the stages gives the numbers), from its finish to its start. The game finds the rally
    // the stage is in.
    let course = CourseRef::Stage(StageRef::new(41, true));
    let mut race = StartSpec::new(Mode::TimeTrial, course, player);
    race.token = STAGE_TOKEN;
    race
}

/// The race of "Probe fragile car": the first stage of the game's first rally in a car that
/// stands a quarter of what it does, and nothing else changed.
fn fragile_car_race() -> StartSpec {
    // The player's car: the game's car 4.
    let mut player = PlayerSpec::new("game:4");
    // How well the car stands wear and hits, in thousandths of the car's own. Every rise of one
    // of its gauges (the engine, the suspension, each tyre's wear and the rest) counts
    // 1000 / durability times: four times here. 2000 would be a car that lasts twice as long.
    player.modifiers.durability = FRAGILE_DURABILITY;

    // Where the race is driven: stage 1 of the game's rally 1.
    let course = CourseRef::RallyStage {
        rally: "game:1".into(),
        stage: 1,
    };
    let mut race = StartSpec::new(Mode::SingleRally, course, player);
    race.token = FRAGILE_TOKEN;
    race
}

/// The race of "Probe built course": the course the builder [`BUILDER`] makes of the game's stage
/// 34, raced alone in the single rally mode. The builder of `rebuild_test` makes its course of the
/// first stage it is given, as the stage's files hold it (the road turned round for a stage driven
/// backwards); another builder could join several stages, or read numbers it is given.
fn built_course_race() -> StartSpec {
    // The player's car: the game's car 4.
    let player = PlayerSpec::new("game:4");

    // Where the race is driven: the course the builder makes. It is given the stages, each by its
    // number and the way it is driven (one to 64 of them, in the order the builder gets them), and
    // named whole numbers. This builder reads no numbers, so none is given; one that does would
    // get, say, `("steps".into(), 4)`.
    let course = CourseRef::Source {
        program: BUILDER.into(),
        stages: vec![StageRef::new(34, false)],
        args: Vec::new(),
    };
    // The game builds the course as soon as it takes this answer, before the race starts (or reads
    // the build it kept of the same course). A builder that is not switched on, or that fails, is
    // a refusal: the game tells this program the reason in `race.refused` and starts nothing.
    let mut race = StartSpec::new(Mode::SingleRally, course, player);
    // A course a builder makes for the race has no records: `race.records_key` stays empty, and
    // the times come to this program in the results alone.
    race.token = BUILT_TOKEN;
    race
}

/// The race of "Probe rally": a rally of three stages that is in no file. The program lists the
/// stages and the game makes a rally of them for this race alone: the game's stage 41 from its
/// start to its finish, the same stage back again, then the game's stage 62. The game runs it as
/// a whole rally, against two rivals: a service before the first stage and after the second,
/// and the field ranked after each stage.
fn made_rally_race() -> StartSpec {
    // The player's car: the game's car 4.
    let player = PlayerSpec::new("game:4");

    // Where the race is driven: each stage by its number and the way it is driven (`false`:
    // from its start to its finish; `true`: from its finish to its start), in the order they
    // are raced. One to six stages make a rally.
    let course = CourseRef::Stages(vec![
        StageRef::new(41, false),
        StageRef::new(41, true),
        StageRef::new(62, false),
    ]);
    // A whole rally is run in the mode of the single rally, by one player.
    let mut race = StartSpec::new(Mode::SingleRally, course, player);
    // A whole rally needs its field. The rivals: the game's cars 3 and 7, at 60 % of the game's
    // best driving.
    race.opponents = Some(Opponents::new(vec!["game:3".into(), "game:7".into()], 60));
    // A rally made for the race has no records, so `race.records_key` stays empty, as
    // `StartSpec::new` set it: the times come to this program in the results, and nowhere else.
    race.token = RALLY_TOKEN;
    race
}

/// The race of "Probe dusk rain": the game's stage 41, a sunny and dry one, in the look of its
/// stage 65 (dusk: dark, foggy, the cars' lights on) and in heavy rain. Nothing else is changed:
/// a look is drawn and heard, and the car drives as it does on the stage's own.
fn dusk_rain_race() -> StartSpec {
    // The player's car: the game's car 4.
    let player = PlayerSpec::new("game:4");
    // Where the race is driven: the stage whose number is 41, from its start to its finish.
    let course = CourseRef::Stage(StageRef::new(DUSK_STAGE, false));
    let mut race = StartSpec::new(Mode::SingleRally, course, player);
    // The look: the light, fog, sun, lamps, the cars' lights and the sky's turn of stage 65.
    // The road, the scenery and the sky's picture stay stage 41's.
    race.environment.look = Some(Look::OfStage(DUSK_LOOK_OF));
    // The rain, in place of the look's own: the same amount all along the stage. The replay
    // keeps it, and the look, and plays in them.
    race.environment.fall = Some(Fall::new(FallKind::Rain, DUSK_RAIN));
    race.token = DUSK_TOKEN;
    race
}

/// The race of "Probe race": the first stage of the game's first rally, in a car with worn tyres
/// and more power, grip and brakes than it has, against two rivals.
fn rally_stage_race() -> StartSpec {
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
    race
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
        "rally.finished: outcome={:?} token={} started_token={seen:?} ms={} place={} tyres={:?} gauges={} counts={}",
        rally.outcome,
        rally.token,
        rally.total_ms,
        rally.position,
        rally.tyre_wear,
        rally.damage.len(),
        rally.counts
    );
    log(Level::Info, &text);
    Ok(Action::ShowMessage {
        text,
        kind: MessageKind::Info,
    })
}

/// What the two handlers of a race's end answer: a message with the event's name and what its results
/// hold (the outcome, the token, and the first car's time, place, tyres, damage gauges and whether
/// its race counts). The
/// same line goes to the log.
fn show_results(event: &str, results: ResultsIn) -> Result<Action, Failure> {
    let results = results.results;
    let car = results
        .cars
        .first()
        .ok_or_else(|| Failure(format!("{event} has no car")))?;
    let seen = STARTED_TOKEN.with(|t| t.take());
    let text = format!(
        "{event}: outcome={:?} token={} started_token={seen:?} ms={} place={} tyres={:?} gauges={} counts={}",
        results.outcome,
        results.token,
        car.total_ms,
        car.position,
        car.tyre_wear,
        car.damage.len(),
        car.counts
    );
    log(Level::Info, &text);
    Ok(Action::ShowMessage {
        text,
        kind: MessageKind::Info,
    })
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
