//! How races end: what the game tells a program when a race starts, when a stage, a race or a
//! rally is over, when a race the program asked for cannot be started, and at the service
//! between two stages of a rally.
//!
//! | Event | The handler is given |
//! | --- | --- |
//! | [`Event::RaceStarted`] | [`StartedIn`] |
//! | [`Event::StageFinished`], [`Event::RaceFinished`] | [`ResultsIn`], which holds the [`RaceResults`] |
//! | [`Event::RallyFinished`] | [`RallyFinishedIn`]: the [`RallyResults`] of a rally a program started, or the [`ChampionshipResults`] of the game's own championship |
//! | [`Event::RallyService`] | [`ServiceIn`] |
//! | [`Event::RaceRefused`] | [`RaceRefusedIn`] |
//! | [`Event::SeriesProgress`] | [`SeriesProgressIn`] |
//!
//! A program is told of the races it started itself
//! ([`Action::StartRace`](crate::action::Action::StartRace)), or of every race
//! ([`Races`](crate::handlers::Races)). A race is known by its **token**: the number the
//! program chose in the race's [`StartSpec::token`](crate::action::StartSpec::token), which the
//! game passes back unchanged in every event of that race. The token is 0 for a race the
//! player started from the game's own menus.
//!
//! Every time here is in milliseconds. The game counts hundredths of a second, so a time is
//! always a multiple of 10.
//!
//! [`Event::RaceStarted`]: crate::event::Event::RaceStarted
//! [`Event::StageFinished`]: crate::event::Event::StageFinished
//! [`Event::RaceFinished`]: crate::event::Event::RaceFinished
//! [`Event::RallyFinished`]: crate::event::Event::RallyFinished
//! [`Event::RallyService`]: crate::event::Event::RallyService
//! [`Event::RaceRefused`]: crate::event::Event::RaceRefused
//! [`Event::SeriesProgress`]: crate::event::Event::SeriesProgress

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::limits::{DAMAGE_GAUGES, MAX_HUD_CARS, MAX_PLAYERS, MAX_SPLITS, SERVICE_PARTS, WHEELS};
use crate::query::StandingRow;
use crate::service::SETUPS;
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::vec::Vec;

/// The [`CarResult::retirement`] of a car that stood still too long, or was still on the stage
/// when the race was over: it has no time, and it is not broken. Its outcome is
/// [`Outcome::Retired`].
pub const RETIRED_STOPPED: u8 = 1;
/// The [`CarResult::retirement`] of a car that is broken: one of its drive train's damage
/// gauges reached its top. Its outcome is [`Outcome::CrashedOut`].
pub const RETIRED_BROKEN: u8 = 2;

/// How a race, or a whole rally, ended for the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Outcome {
    /// The car crossed the finish line and has a time.
    Finished = 0,
    /// The car has no time and is not broken: it stood still too long, or the race was over
    /// before it finished ([`RETIRED_STOPPED`]).
    Retired = 1,
    /// The player left the race for the menu.
    Quit = 2,
    /// The car is broken and has no time ([`RETIRED_BROKEN`]).
    CrashedOut = 3,
}

impl Outcome {
    /// The outcome of a code. `None` for a code no outcome has.
    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<Outcome> {
        match code {
            0 => Some(Outcome::Finished),
            1 => Some(Outcome::Retired),
            2 => Some(Outcome::Quit),
            3 => Some(Outcome::CrashedOut),
            _ => None,
        }
    }
}

/// How a race ended for one player's car ([`RaceResults::cars`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarResult {
    /// The car's place in the race, from 1: one more than the number of cars with a shorter
    /// time, among the players that finished and the opponents of the race's field
    /// ([`StartSpec::opponents`](crate::action::StartSpec::opponents)). Two cars with the same
    /// time have the same place. 0 for a car that did not finish.
    pub position: u8,
    /// The car's time over the stage, in milliseconds. 0 for a car that did not finish.
    pub total_ms: u32,
    /// The car's time at each split it passed, in milliseconds from the start, in the order of
    /// the splits: at most [`MAX_SPLITS`] (a stage of the game has at most 16).
    pub splits: Vec<u32>,
    /// Why the car has no time: 0 for a car that finished and for one whose player left,
    /// else [`RETIRED_STOPPED`] or [`RETIRED_BROKEN`].
    pub retirement: u8,
    /// The car's [`DAMAGE_GAUGES`] damage gauges as the race left them, each from 0 (whole)
    /// towards 100 (gone). [`hud::gauge`](crate::hud::gauge) names their places, and
    /// [`service::part_damages`](crate::service::part_damages) makes the fourteen parts of the
    /// service of them.
    pub damage: Vec<u32>,
    /// How worn each tyre is, 0 (new) to 100: front left, front right, rear left, rear right.
    pub tyre_wear: [u8; WHEELS],
    /// Whether the car's race counts. `false` when the computer drove the car for the player, or a
    /// debug tool of the game moved it, froze it or held the race back: the game then keeps no
    /// time, record or arcade score of the race. The place, the time and the splits here are still
    /// what the car did; a program that pays or ranks by them should leave them out.
    /// Always `true` from a game older than this field (`rc2k_program` 0.1.1).
    pub counts: bool,
}

impl Default for CarResult {
    fn default() -> Self {
        Self::new()
    }
}

impl CarResult {
    /// A car's result that counts, with every other field empty: no position, no time, no splits,
    /// no damage. For a program's own tests, which call its handlers with inputs of their making:
    /// the game makes the ones a handler is given.
    pub fn new() -> CarResult {
        CarResult {
            position: 0,
            total_ms: 0,
            splits: Vec::new(),
            retirement: 0,
            damage: Vec::new(),
            tyre_wear: [0; WHEELS],
            counts: true,
        }
    }
}

/// How a race ended: what [`ResultsIn`] holds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RaceResults {
    /// How the race ended for the first player (the car `cars[0]`).
    pub outcome: Outcome,
    /// The race's token: the one the program gave in its
    /// [`StartSpec`](crate::action::StartSpec), or 0 for a race the player started from the
    /// game's own menus.
    pub token: u64,
    /// For a stage of a whole rally a program started: which stage it was, counted from 1.
    /// 0 for any other race.
    pub stage: u8,
    /// For a stage of a whole rally a program started: how many stages the rally has. 0 for
    /// any other race.
    pub stages: u8,
    /// One result for each player of the race, 1 to [`MAX_PLAYERS`], the first player first.
    /// The opponents the game drives have no result here: they count only in
    /// [`CarResult::position`].
    pub cars: Vec<CarResult>,
}

impl RaceResults {
    /// The results of the race `token` that ended with `outcome`, a single race (stage 1 of 1) with
    /// no cars. For a program's own tests, which call its handlers with inputs of their making: the
    /// game makes the ones a handler is given.
    pub fn new(token: u64, outcome: Outcome) -> RaceResults {
        RaceResults {
            outcome,
            token,
            stage: 1,
            stages: 1,
            cars: Vec::new(),
        }
    }
}

impl RaceResults {
    /// Writes everything but [`CarResult::counts`], which has a record of its own.
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u8(self.outcome as u8)
            .u64(self.token)
            .u8(self.stage)
            .u8(self.stages)
            .count(self.cars.len());
        for car in &self.cars {
            out.u8(car.position)
                .u32(car.total_ms)
                .count(car.splits.len());
            for split in &car.splits {
                out.u32(*split);
            }
            out.u8(car.retirement);
            write_wear(out, &car.damage, car.tyre_wear);
        }
    }

    /// Reads what `write` wrote, every car counting; a list longer than its limit is refused.
    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<RaceResults> {
        let outcome = Outcome::from_code(f.u8()?)?;
        let token = f.u64()?;
        let stage = f.u8()?;
        let stages = f.u8()?;
        let n = usize::from(f.u16()?);
        if n > MAX_HUD_CARS {
            return None;
        }
        let mut cars = Vec::new();
        for _ in 0..n {
            let position = f.u8()?;
            let total_ms = f.u32()?;
            let n = usize::from(f.u16()?);
            if n > MAX_SPLITS {
                return None;
            }
            let mut splits = Vec::new();
            for _ in 0..n {
                splits.push(f.u32()?);
            }
            let retirement = f.u8()?;
            let (damage, tyre_wear) = read_wear(f)?;
            cars.push(CarResult {
                position,
                total_ms,
                splits,
                retirement,
                damage,
                tyre_wear,
                counts: true,
            });
        }
        Some(RaceResults {
            outcome,
            token,
            stage,
            stages,
            cars,
        })
    }
}

/// Writes a car's damage gauges (a count, then each) and its four tyres' wear.
fn write_wear(out: &mut Out, damage: &[u32], tyre_wear: [u8; WHEELS]) {
    out.count(damage.len());
    for gauge in damage {
        out.u32(*gauge);
    }
    for wear in tyre_wear {
        out.u8(wear);
    }
}

/// Reads what `write_wear` wrote: no gauges or all of them, then the tyres' wear.
fn read_wear(f: &mut Fields<'_>) -> Option<(Vec<u32>, [u8; WHEELS])> {
    let n = usize::from(f.u16()?);
    if n != 0 && n != DAMAGE_GAUGES {
        return None;
    }
    let mut damage = Vec::new();
    for _ in 0..n {
        damage.push(f.u32()?);
    }
    let mut tyre_wear = [0; WHEELS];
    for wear in &mut tyre_wear {
        *wear = f.u8()?;
    }
    Some((damage, tyre_wear))
}

/// Adds the record that says which results count, one for each of `counts`. Left out when all
/// do: that is what a reader takes a block without it to say, as one from an older game is.
fn write_counts(block: &mut BlockWriter, counts: &[bool]) -> Result<(), BlockError> {
    if counts.iter().all(|&counts| counts) {
        return Ok(());
    }
    let mut out = Out::new(1);
    out.count(counts.len());
    for &counts in counts {
        out.bool(counts);
    }
    block.record(tag::IN_RESULTS_COUNT, &out.finish()?)?;
    Ok(())
}

/// Whether each of `n` results counts, as `write_counts` wrote it: all of them without the record.
/// `None`: the record is there and is not one for `n` results.
fn read_counts(block: &Block<'_>, n: usize) -> Option<Vec<bool>> {
    let Some(data) = block.optional(tag::IN_RESULTS_COUNT).ok()? else {
        return Some(alloc::vec![true; n]);
    };
    let mut rec = Rec::open(data)?;
    if usize::from(rec.fields.u16()?) != n {
        return None;
    }
    (0..n).map(|_| rec.fields.bool()).collect()
}

/// What the handler of [`Event::RaceStarted`](crate::event::Event::RaceStarted) is given: which
/// race is about to start. A whole rally calls the handler before each of its stages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StartedIn {
    /// The race's token: the one the program gave in its
    /// [`StartSpec`](crate::action::StartSpec), or 0 for a race the player started from the
    /// game's own menus.
    pub token: u64,
    /// For a stage of a whole rally a program started: which stage is starting, counted from
    /// 1. 0 for any other race.
    pub stage: u8,
    /// For a stage of a whole rally a program started: how many stages the rally has. 0 for
    /// any other race.
    pub stages: u8,
}

impl StartedIn {
    /// The input of the start of the race `token`, a single race (stage 1 of 1). For a program's
    /// own tests, which call its handlers with inputs of their making: the game makes the ones a
    /// handler is given.
    pub fn new(token: u64) -> StartedIn {
        StartedIn {
            token,
            stage: 1,
            stages: 1,
        }
    }
}

impl StartedIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut out = Out::new(1);
        out.u64(self.token).u8(self.stage).u8(self.stages);
        let mut block = BlockWriter::new();
        block.record(tag::IN_TOKEN, &out.finish()?)?;
        Ok(block.finish())
    }

    /// Reads the input of an [`Event::RaceStarted`](crate::event::Event::RaceStarted) call from
    /// its bytes. A handler given to [`Handlers`](crate::handlers::Handlers) is given the
    /// `StartedIn` itself and has no need of this. `None`: the bytes are not such an input.
    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<StartedIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_TOKEN).ok()?)?;
        Some(StartedIn {
            token: rec.fields.u64()?,
            stage: rec.fields.u8()?,
            stages: rec.fields.u8()?,
        })
    }
}

/// What the handler of [`Event::RaceRefused`](crate::event::Event::RaceRefused) is given: the
/// race the program asked for with [`Action::StartRace`](crate::action::Action::StartRace) that
/// the game could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RaceRefusedIn {
    /// The token of the race that was not started.
    pub token: u64,
    /// Why the game could not start it, in English, as a sentence's end ("the rally mymod:cup
    /// is not there"). It is written for the mod's author more than for the player.
    pub reason: alloc::string::String,
}

impl RaceRefusedIn {
    /// The input of the refusal of the start `token`, for `reason`. For a program's own tests,
    /// which call its handlers with inputs of their making: the game makes the ones a handler is
    /// given.
    pub fn new(token: u64, reason: impl Into<alloc::string::String>) -> RaceRefusedIn {
        RaceRefusedIn {
            token,
            reason: reason.into(),
        }
    }
}

impl RaceRefusedIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut out = Out::new(1);
        out.u64(self.token).text(&self.reason);
        let mut block = BlockWriter::new();
        block.record(tag::IN_RACE_REFUSED, &out.finish()?)?;
        Ok(block.finish())
    }

    /// Reads the input of an [`Event::RaceRefused`](crate::event::Event::RaceRefused) call from
    /// its bytes. A handler given to [`Handlers`](crate::handlers::Handlers) is given the
    /// `RaceRefusedIn` itself and has no need of this. `None`: the bytes are not such an input.
    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<RaceRefusedIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_RACE_REFUSED).ok()?)?;
        Some(RaceRefusedIn {
            token: rec.fields.u64()?,
            reason: alloc::string::String::from(rec.fields.text()?),
        })
    }
}

/// One of the car's fourteen parts at a service ([`ServiceIn::parts`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ServicePart {
    /// How worn the part is, from 0 (whole) to 100 (gone).
    pub damage: u32,
    /// The seconds the game's own service area takes to repair the part as it is. 0 for a part
    /// with no damage.
    pub seconds: u32,
}

impl ServicePart {
    /// A part with `damage` to repair in `seconds`. For a program's own tests, which call its
    /// handlers with inputs of their making: the game makes the ones a handler is given.
    pub fn new(damage: u32, seconds: u32) -> ServicePart {
        ServicePart { damage, seconds }
    }
}

/// What the handler of [`Event::RallyService`](crate::event::Event::RallyService) is given: the
/// state of the player's car at the service between two stages of a whole rally, and the time
/// the service allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ServiceIn {
    /// The rally's token: the one the program gave in its
    /// [`StartSpec`](crate::action::StartSpec).
    pub token: u64,
    /// The stage just run, counted from 1: the number of stages finished so far.
    pub stage: u8,
    /// How many stages the rally has.
    pub stages: u8,
    /// The seconds of work the service allows with no penalty. Work may run over it by
    /// [`service::OVERRUN_LIMIT`](crate::service::OVERRUN_LIMIT) seconds, at the cost of
    /// [`service::penalty_seconds`](crate::service::penalty_seconds).
    pub seconds_available: u32,
    /// The car's fourteen parts, in the order of
    /// [`SERVICE_PARTS`]: engine, body, exhaust, electrics, turbo, lights, cooling, steering,
    /// clutch, suspension, differential, brakes, gearbox, tyres. Bit `n` of
    /// [`Action::RepairParts`](crate::action::Action::RepairParts) repairs `parts[n]`.
    pub parts: [ServicePart; SERVICE_PARTS],
    /// The car's set-up values as they are, in the order
    /// [`Action::SetSetup`](crate::action::Action::SetSetup) numbers them: gear ratio, tyre,
    /// ride height, suspension stiffness, brake balance, steering sensitivity. Each goes from 0
    /// to its [`service::SETUP_MOST`](crate::service::SETUP_MOST).
    pub setups: [u32; SETUPS],
    /// The seconds a change of each of the first four set-up values takes: gear ratio, tyre,
    /// ride height, suspension stiffness. A change of the brake balance or of the steering
    /// sensitivity takes no time.
    pub flat_seconds: [u32; 4],
}

impl ServiceIn {
    /// The input of a service of the rally `token` after its first stage of one, with no time, no
    /// damage and the set-ups and flats at 0. For a program's own tests, which call its handlers
    /// with inputs of their making: the game makes the ones a handler is given.
    pub fn new(token: u64) -> ServiceIn {
        ServiceIn {
            token,
            stage: 1,
            stages: 1,
            seconds_available: 0,
            parts: [ServicePart::new(0, 0); SERVICE_PARTS],
            setups: [0; SETUPS],
            flat_seconds: [0; 4],
        }
    }
}

impl ServiceIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut out = Out::new(1);
        out.u64(self.token)
            .u8(self.stage)
            .u8(self.stages)
            .u32(self.seconds_available);
        for part in &self.parts {
            out.u32(part.damage).u32(part.seconds);
        }
        for &setup in &self.setups {
            out.u32(setup);
        }
        for &seconds in &self.flat_seconds {
            out.u32(seconds);
        }
        let mut block = BlockWriter::new();
        block.record(tag::IN_SERVICE, &out.finish()?)?;
        Ok(block.finish())
    }

    /// Reads the input of an [`Event::RallyService`](crate::event::Event::RallyService) call
    /// from its bytes. A handler given to [`Handlers`](crate::handlers::Handlers) is given the
    /// `ServiceIn` itself and has no need of this. `None`: the bytes are not such an input.
    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<ServiceIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_SERVICE).ok()?)?;
        let f = &mut rec.fields;
        let (token, stage, stages, seconds_available) = (f.u64()?, f.u8()?, f.u8()?, f.u32()?);
        let mut parts = [ServicePart {
            damage: 0,
            seconds: 0,
        }; SERVICE_PARTS];
        for part in &mut parts {
            *part = ServicePart {
                damage: f.u32()?,
                seconds: f.u32()?,
            };
        }
        let mut setups = [0; SETUPS];
        for setup in &mut setups {
            *setup = f.u32()?;
        }
        let mut flat_seconds = [0; 4];
        for seconds in &mut flat_seconds {
            *seconds = f.u32()?;
        }
        Some(ServiceIn {
            token,
            stage,
            stages,
            seconds_available,
            parts,
            setups,
            flat_seconds,
        })
    }
}

/// What the handlers of [`Event::StageFinished`](crate::event::Event::StageFinished) and
/// [`Event::RaceFinished`](crate::event::Event::RaceFinished) are given: how the race ended.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ResultsIn {
    /// The race's token, how it ended, and the result of each player's car.
    pub results: RaceResults,
}

impl ResultsIn {
    /// The input of a race's end: its `results`. For a program's own tests, which call its handlers
    /// with inputs of their making: the game makes the ones a handler is given.
    pub fn new(results: RaceResults) -> ResultsIn {
        ResultsIn { results }
    }
}

impl ResultsIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut out = Out::new(1);
        self.results.write(&mut out);
        let mut block = BlockWriter::new();
        block.record(tag::IN_RESULTS, &out.finish()?)?;
        let counts: Vec<bool> = self.results.cars.iter().map(|car| car.counts).collect();
        write_counts(&mut block, &counts)?;
        Ok(block.finish())
    }

    /// Reads the input of an [`Event::StageFinished`](crate::event::Event::StageFinished) or
    /// [`Event::RaceFinished`](crate::event::Event::RaceFinished) call from its bytes. A
    /// handler given to [`Handlers`](crate::handlers::Handlers) is given the `ResultsIn` itself
    /// and has no need of this. `None`: the bytes are not such an input.
    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<ResultsIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_RESULTS).ok()?)?;
        let mut results = RaceResults::read(&mut rec.fields)?;
        let counts = read_counts(&block, results.cars.len())?;
        for (car, counts) in results.cars.iter_mut().zip(counts) {
            car.counts = counts;
        }
        Some(ResultsIn { results })
    }
}

/// How a whole rally that a program started ended for the player
/// ([`RallyFinishedIn::Rally`]).
///
/// A whole rally is a race of several stages, started with one
/// [`Action::StartRace`](crate::action::Action::StartRace). It has one player, but for a rally
/// of a series ([`CourseRef::Series`](crate::action::CourseRef::Series)) of several players,
/// whose results here are the first player's (how every player stands is told in the
/// [`SeriesProgressIn`] given at the end of each rally).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RallyResults {
    /// The rally's token: the one the program gave in its
    /// [`StartSpec`](crate::action::StartSpec).
    pub token: u64,
    /// [`Outcome::Finished`] when the player finished every stage. Else how the last stage
    /// driven ended ([`Outcome::Retired`], [`Outcome::CrashedOut`], [`Outcome::Quit`]), or
    /// [`Outcome::Quit`] when the player left the rally between two stages.
    pub outcome: Outcome,
    /// How many stages the player finished, 0 to `stages`.
    pub stages_finished: u8,
    /// How many stages the rally has.
    pub stages: u8,
    /// The player's place among the rally's field by the time of the whole rally, from 1: one
    /// more than the number of opponents with a shorter time. 0 unless `outcome` is
    /// [`Outcome::Finished`].
    pub position: u8,
    /// The player's time over all the stages, with the penalties of the services, in
    /// milliseconds. 0 unless `outcome` is [`Outcome::Finished`].
    pub total_ms: u32,
    /// Why the last stage driven gave no time: 0, [`RETIRED_STOPPED`] or [`RETIRED_BROKEN`],
    /// as in [`CarResult::retirement`]. 0 when `outcome` is [`Outcome::Finished`].
    pub retirement: u8,
    /// The car's [`DAMAGE_GAUGES`] damage gauges as the last stage driven left them, each from
    /// 0 (whole) towards 100 (gone); all 0 when no stage was driven to its end or its
    /// retirement. [`hud::gauge`](crate::hud::gauge) names their places, and
    /// [`service::part_damages`](crate::service::part_damages) makes the fourteen parts of the
    /// service of them.
    pub damage: Vec<u32>,
    /// How worn each tyre is after the last stage driven, 0 (new) to 100: front left, front
    /// right, rear left, rear right.
    pub tyre_wear: [u8; WHEELS],
    /// Whether the rally counts: `true` when every stage the player drove in it did
    /// ([`CarResult::counts`]). When it does not, `outcome` is told as ever, but the game keeps no
    /// time for a stage that does not count, so `total_ms` has ten hours in the place of each and
    /// `position` is the place by that total: neither means anything. Always `true` from a game
    /// older than this field (`rc2k_program` 0.1.1).
    pub counts: bool,
}

impl RallyResults {
    /// The results of the rally `token` that ended with `outcome`, counting, with every other
    /// field empty.
    /// For a program's own tests, which call its handlers with inputs of their making: the game
    /// makes the ones a handler is given.
    pub fn new(token: u64, outcome: Outcome) -> RallyResults {
        RallyResults {
            token,
            outcome,
            stages_finished: 0,
            stages: 0,
            position: 0,
            total_ms: 0,
            retirement: 0,
            damage: Vec::new(),
            tyre_wear: [0; WHEELS],
            counts: true,
        }
    }
}

impl RallyResults {
    /// Writes everything but [`RallyResults::counts`], which has a record of its own.
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u64(self.token)
            .u8(self.outcome as u8)
            .u8(self.stages_finished)
            .u8(self.stages)
            .u8(self.position)
            .u32(self.total_ms)
            .u8(self.retirement);
        write_wear(out, &self.damage, self.tyre_wear);
    }

    /// Reads what `write` wrote, the rally counting.
    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<RallyResults> {
        let token = f.u64()?;
        let outcome = Outcome::from_code(f.u8()?)?;
        let (stages_finished, stages, position) = (f.u8()?, f.u8()?, f.u8()?);
        let total_ms = f.u32()?;
        let retirement = f.u8()?;
        let (damage, tyre_wear) = read_wear(f)?;
        Some(RallyResults {
            token,
            outcome,
            stages_finished,
            stages,
            position,
            total_ms,
            retirement,
            damage,
            tyre_wear,
            counts: true,
        })
    }
}

/// How the game's own championship, or a series a program started
/// ([`CourseRef::Series`](crate::action::CourseRef::Series)), ended
/// ([`RallyFinishedIn::Championship`]).
///
/// It does not say whether it counts: a stage that does not count ([`CarResult::counts`]) has no
/// time in a championship, so its rally ranks the player behind every driver with a time and the
/// standings hold the points of that place alone. A program that wants to know hears it at each
/// rally of its series ([`RallyResults::counts`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ChampionshipResults {
    /// The series' token: the one the program gave in its
    /// [`StartSpec`](crate::action::StartSpec). 0 for the game's own championship.
    pub token: u64,
    /// [`Outcome::Finished`] when every rally was run to its end; [`Outcome::Quit`] when the
    /// player left the series before (from a review menu or a leaving question). A player who
    /// retires from a stage goes on with the next rally, as in the game's championship.
    pub outcome: Outcome,
    /// The players' rows of the championship's final standings, in the standings' order: one
    /// for each player that took part, at most [`MAX_PLAYERS`]. A row has the player's place in
    /// its class and its points ([`StandingRow`]). The whole table, with the drivers the game
    /// drives, is the answer to a query of
    /// [`Topic::Standings`](crate::query::Topic::Standings).
    pub players: Vec<StandingRow>,
}

impl ChampionshipResults {
    /// The end of the championship or series `token` that ended with `outcome`, whose players'
    /// rows are `players`. For a program's own tests, which call its handlers with inputs of
    /// their making: the game makes the ones a handler is given.
    pub fn new(token: u64, outcome: Outcome, players: Vec<StandingRow>) -> ChampionshipResults {
        ChampionshipResults {
            token,
            outcome,
            players,
        }
    }
}

/// What the handler of [`Event::SeriesProgress`](crate::event::Event::SeriesProgress) is given:
/// where a series the program started ([`CourseRef::Series`](crate::action::CourseRef::Series))
/// stands, and the state that goes on from there.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SeriesProgressIn {
    /// The series' token: the one the program gave in its
    /// [`StartSpec`](crate::action::StartSpec).
    pub token: u64,
    /// The rally the series goes on with, from 1 (the rally that runs, or the next one at the end
    /// of a rally).
    pub rally: u8,
    /// How many rallies the series has.
    pub rallies: u8,
    /// How many stages of that rally are behind the player (0 at the start of a rally).
    pub stages_done: u8,
    /// `true` when the player picked the review menu's save item; `false` where the game saves on
    /// its own (before a service, at a rally's end). A program may tell the player the
    /// championship was kept only when asked.
    pub asked: bool,
    /// The players, the first player first: one for each player of the series (1 to
    /// [`MAX_PLAYERS`]), as the game's results name them and with how each stands so far. A
    /// program that keeps one state for each group of players keys it by their names.
    pub players: Vec<SeriesPlayer>,
    /// Whether the players race together on one split screen
    /// ([`Series::split_screen`](crate::action::Series::split_screen)); `false`: they take turns.
    /// A [`Series::resume`](crate::action::Series::resume) of this state must ask the same.
    pub split_screen: bool,
    /// The game's own record of the series so far (the drivers' and the player's times and
    /// points, the car, where the series stands), at most
    /// [`MAX_SERIES_STATE_BYTES`](crate::limits::MAX_SERIES_STATE_BYTES). Its bytes are the
    /// game's: keep them as they are (in the store, [`guest::store_put`](crate::guest)) and give
    /// them back in [`Series::resume`](crate::action::Series::resume) with the same series to go
    /// on from this point.
    pub state: Vec<u8>,
    /// When the state was made: the player's local date and time. A program that lists its kept
    /// states on the load screen ([`Place::SavedGames`](crate::menu::Place::SavedGames)) shows
    /// it there ([`SavedGame::kept`](crate::menu::SavedGame::kept)).
    pub kept: Stamp,
}

impl SeriesProgressIn {
    /// The progress of the series `token` at `rally` of `rallies`, with no stage done, no
    /// players and no state. For a program's own tests, which call its handlers with inputs of their
    /// making: the game makes the ones a handler is given.
    pub fn new(token: u64, rally: u8, rallies: u8) -> SeriesProgressIn {
        SeriesProgressIn {
            token,
            rally,
            rallies,
            stages_done: 0,
            asked: false,
            players: Vec::new(),
            split_screen: false,
            state: Vec::new(),
            kept: Stamp::new(2000, 1, 1, 0, 0),
        }
    }

    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        if self.players.len() > MAX_PLAYERS {
            return Err(BlockError::TooLong);
        }
        let mut out = Out::new(1);
        out.u64(self.token)
            .u8(self.rally)
            .u8(self.rallies)
            .u8(self.stages_done)
            .bool(self.asked)
            .count(self.players.len());
        for player in &self.players {
            player.write(&mut out);
        }
        out.bool(self.split_screen).blob(&self.state);
        self.kept.write(&mut out);
        let mut block = BlockWriter::new();
        block.record(tag::IN_SERIES_PROGRESS, &out.finish()?)?;
        Ok(block.finish())
    }

    /// Reads the input of an [`Event::SeriesProgress`](crate::event::Event::SeriesProgress) call
    /// from its bytes. A handler given to [`Handlers`](crate::handlers::Handlers) is given the
    /// `SeriesProgressIn` itself and has no need of this. `None`: the bytes are not such an
    /// input.
    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<SeriesProgressIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_SERIES_PROGRESS).ok()?)?;
        let f = &mut rec.fields;
        let (token, rally, rallies, stages_done, asked) =
            (f.u64()?, f.u8()?, f.u8()?, f.u8()?, f.bool()?);
        let n = usize::from(f.u16()?);
        if n > MAX_PLAYERS {
            return None;
        }
        let mut players = Vec::new();
        for _ in 0..n {
            players.push(SeriesPlayer::read(f)?);
        }
        let split_screen = f.bool()?;
        let state = f.blob()?.to_vec();
        Some(SeriesProgressIn {
            token,
            rally,
            rallies,
            stages_done,
            asked,
            players,
            split_screen,
            state,
            kept: Stamp::read(f)?,
        })
    }
}

/// One player of a series and how the player stands in it so far
/// ([`SeriesProgressIn::players`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SeriesPlayer {
    /// The player's name, as the game's results show it.
    pub name: alloc::string::String,
    /// The player's car, by its id ([`CarRecord::id`](crate::query::CarRecord::id)).
    pub car: alloc::string::String,
    /// The player's place in the series' overall table so far, from 1; 0 before the first
    /// rally's points.
    pub overall_place: u32,
    /// The player's place in the table of its class so far, from 1; 0 before the first rally's
    /// points.
    pub class_place: u32,
    /// The player's points in the overall table so far.
    pub overall_points: u32,
    /// The player's points in the table of its class so far.
    pub class_points: u32,
    /// The player's nationality, by the game's number of it (0 Great Britain, 1 Argentina, ...;
    /// the flags of the game's results are in this order).
    pub nation: u8,
    /// The player's place in the class over the rally under way, or the rally just ended, from
    /// 1; 0 before the rally's first results.
    pub rally_class_place: u32,
    /// The player's place among all the drivers over the rally under way, or the rally just
    /// ended, from 1; 0 before the rally's first results.
    pub rally_overall_place: u32,
}

impl SeriesPlayer {
    /// The player `name` in the car `car`, with no place and no points. For a program's own
    /// tests, which call its handlers with inputs of their making: the game makes the ones a
    /// handler is given.
    pub fn new(
        name: impl Into<alloc::string::String>,
        car: impl Into<alloc::string::String>,
    ) -> SeriesPlayer {
        SeriesPlayer {
            name: name.into(),
            car: car.into(),
            overall_place: 0,
            class_place: 0,
            overall_points: 0,
            class_points: 0,
            nation: 0,
            rally_class_place: 0,
            rally_overall_place: 0,
        }
    }
}

impl SeriesPlayer {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.name)
            .text(&self.car)
            .u32(self.overall_place)
            .u32(self.class_place)
            .u32(self.overall_points)
            .u32(self.class_points)
            .u8(self.nation)
            .u32(self.rally_class_place)
            .u32(self.rally_overall_place);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<SeriesPlayer> {
        Some(SeriesPlayer {
            name: alloc::string::String::from(f.text()?),
            car: alloc::string::String::from(f.text()?),
            overall_place: f.u32()?,
            class_place: f.u32()?,
            overall_points: f.u32()?,
            class_points: f.u32()?,
            nation: f.u8()?,
            rally_class_place: f.u32()?,
            rally_overall_place: f.u32()?,
        })
    }
}

/// A local date and time, to the minute: when a series' state was kept
/// ([`SeriesProgressIn::kept`]), and what the load screen shows of a saved state
/// ([`SavedGame::kept`](crate::menu::SavedGame::kept)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Stamp {
    /// The year, in full (2026).
    pub year: u16,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
}

impl Stamp {
    /// The date `year`-`month`-`day` at `hour`:`minute`.
    pub const fn new(year: u16, month: u8, day: u8, hour: u8, minute: u8) -> Stamp {
        Stamp {
            year,
            month,
            day,
            hour,
            minute,
        }
    }

    /// Whether the stamp is a date and a time of day: a month of 1 to 12, a day of 1 to 31, an
    /// hour of 0 to 23 and a minute of 0 to 59.
    pub fn is_date(&self) -> bool {
        (1..=12).contains(&self.month)
            && (1..=31).contains(&self.day)
            && self.hour <= 23
            && self.minute <= 59
    }

    /// The stamp as a text: `2026-12-19 21:04`, which is also its order. A program keeps a
    /// stamp in its store as this text and reads it back with [`Stamp::parse`].
    pub fn text(&self) -> alloc::string::String {
        alloc::format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute
        )
    }

    /// A stamp of its text ([`Stamp::text`]). `None`: the text is not one, or not a date.
    pub fn parse(text: &str) -> Option<Stamp> {
        let (date, time) = text.split_once(' ')?;
        let mut date = date.split('-');
        let mut time = time.split(':');
        let stamp = Stamp {
            year: date.next()?.parse().ok()?,
            month: date.next()?.parse().ok()?,
            day: date.next()?.parse().ok()?,
            hour: time.next()?.parse().ok()?,
            minute: time.next()?.parse().ok()?,
        };
        (date.next().is_none() && time.next().is_none() && stamp.is_date()).then_some(stamp)
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u16(self.year)
            .u8(self.month)
            .u8(self.day)
            .u8(self.hour)
            .u8(self.minute);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<Stamp> {
        Some(Stamp {
            year: f.u16()?,
            month: f.u8()?,
            day: f.u8()?,
            hour: f.u8()?,
            minute: f.u8()?,
        })
    }
}

/// What the handler of [`Event::RallyFinished`](crate::event::Event::RallyFinished) is given.
/// The event is told for two things, and each has its own results:
///
/// ```
/// # #[cfg(feature = "guest")] {
/// use rc2k_program::action::{Action, MessageKind};
/// use rc2k_program::guest::Failure;
/// use rc2k_program::results::RallyFinishedIn;
///
/// /// The handler of `Event::RallyFinished`.
/// fn rally_finished(finished: RallyFinishedIn) -> Result<Action, Failure> {
///     let text = match finished {
///         // A rally this program (or, with `Races::All`, another mod's) started.
///         RallyFinishedIn::Rally(rally) => format!(
///             "{} of {} stages finished, place {}",
///             rally.stages_finished, rally.stages, rally.position
///         ),
///         // The game's own championship: told only to a handler given with `Races::All`.
///         RallyFinishedIn::Championship(championship) => {
///             format!("{} players ended the championship", championship.players.len())
///         }
///         // What a later version of the game may add.
///         _ => return Ok(Action::Nothing),
///     };
///     Ok(Action::ShowMessage { text, kind: MessageKind::Info })
/// }
/// # }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum RallyFinishedIn {
    /// A whole rally that a program started is over: finished, retired from or left.
    Rally(RallyResults),
    /// The game's own championship is over.
    Championship(ChampionshipResults),
}

impl RallyFinishedIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut out = Out::new(1);
        let mut block = BlockWriter::new();
        match self {
            RallyFinishedIn::Rally(rally) => {
                rally.write(&mut out);
                block.record(tag::IN_RALLY_RESULTS, &out.finish()?)?;
                write_counts(&mut block, &[rally.counts])?;
            }
            RallyFinishedIn::Championship(championship) => {
                if championship.players.len() > MAX_PLAYERS {
                    return Err(BlockError::TooLong);
                }
                out.u64(championship.token)
                    .u8(championship.outcome as u8)
                    .count(championship.players.len());
                for player in &championship.players {
                    player.write(&mut out);
                }
                block.record(tag::IN_CHAMPIONSHIP_RESULTS, &out.finish()?)?;
            }
        }
        Ok(block.finish())
    }

    /// Reads the input of an [`Event::RallyFinished`](crate::event::Event::RallyFinished) call
    /// from its bytes. A handler given to [`Handlers`](crate::handlers::Handlers) is given the
    /// `RallyFinishedIn` itself and has no need of this. `None`: the bytes are not such an
    /// input.
    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<RallyFinishedIn> {
        let block = Block::parse(bytes).ok()?;
        let rally = block.optional(tag::IN_RALLY_RESULTS).ok()?;
        let championship = block.optional(tag::IN_CHAMPIONSHIP_RESULTS).ok()?;
        match (rally, championship) {
            (Some(data), None) => {
                let mut rally = RallyResults::read(&mut Rec::open(data)?.fields)?;
                rally.counts = read_counts(&block, 1)?.first().copied()?;
                Some(RallyFinishedIn::Rally(rally))
            }
            (None, Some(data)) => {
                let mut rec = Rec::open(data)?;
                let token = rec.fields.u64()?;
                let outcome = Outcome::from_code(rec.fields.u8()?)?;
                let n = usize::from(rec.fields.u16()?);
                if n > MAX_PLAYERS {
                    return None;
                }
                let mut players = Vec::new();
                for _ in 0..n {
                    players.push(StandingRow::read(&mut rec.fields)?);
                }
                Some(RallyFinishedIn::Championship(ChampionshipResults {
                    token,
                    outcome,
                    players,
                }))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_reads_back_as_given_and_nothing_else_does() {
        let given = RaceRefusedIn {
            token: 9,
            reason: "the rally is not there".into(),
        };
        assert_eq!(RaceRefusedIn::parse(&given.block().unwrap()), Some(given));
        assert_eq!(RaceRefusedIn::parse(&[]), None);
    }

    fn sample() -> RaceResults {
        RaceResults {
            outcome: Outcome::Quit,
            token: 42,
            stage: 2,
            stages: 6,
            cars: alloc::vec![
                CarResult {
                    position: 1,
                    total_ms: 123_456,
                    splits: alloc::vec![1000, 2000],
                    retirement: 0,
                    damage: alloc::vec![7; DAMAGE_GAUGES],
                    tyre_wear: [10, 20, 30, 40],
                    counts: true,
                },
                CarResult {
                    position: 2,
                    total_ms: 0,
                    splits: alloc::vec![],
                    retirement: 4,
                    damage: alloc::vec![],
                    tyre_wear: [0; WHEELS],
                    counts: true,
                },
            ],
        }
    }

    #[test]
    fn results_round_trip() {
        let results = sample();
        let mut out = Out::new(1);
        results.write(&mut out);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        assert_eq!(RaceResults::read(&mut rec.fields), Some(results));
        assert!(rec.ends(1));
    }

    #[test]
    fn the_race_events_inputs_round_trip() {
        let started = StartedIn {
            token: u64::MAX - 3,
            stage: 2,
            stages: 6,
        };
        assert_eq!(StartedIn::parse(&started.block().unwrap()), Some(started));
        let results = ResultsIn { results: sample() };
        assert_eq!(
            ResultsIn::parse(&results.block().unwrap()),
            Some(results.clone())
        );
        // One event's input is not the other's.
        assert_eq!(ResultsIn::parse(&started.block().unwrap()), None);
        assert_eq!(StartedIn::parse(&results.block().unwrap()), None);
        let mut service = ServiceIn {
            token: 7,
            stage: 1,
            stages: 3,
            seconds_available: 2400,
            parts: [ServicePart {
                damage: 0,
                seconds: 0,
            }; SERVICE_PARTS],
            setups: [1, 2, 50, 60, 70, 80],
            flat_seconds: [5, 6, 7, 8],
        };
        service.parts[1] = ServicePart {
            damage: 40,
            seconds: 300,
        };
        assert_eq!(ServiceIn::parse(&service.block().unwrap()), Some(service));
        assert_eq!(ServiceIn::parse(&started.block().unwrap()), None);
    }

    #[test]
    fn odd_results_are_refused() {
        let mut out = Out::new(1);
        sample().write(&mut out);
        let bytes = out.finish().unwrap();
        for cut in 2..bytes.len() {
            assert_eq!(
                RaceResults::read(&mut Rec::open(&bytes[..cut]).unwrap().fields),
                None
            );
        }
        let mut many = sample();
        many.cars = alloc::vec![many.cars[1].clone(); MAX_HUD_CARS + 1];
        let mut out = Out::new(1);
        many.write(&mut out);
        let bytes = out.finish().unwrap();
        assert_eq!(
            RaceResults::read(&mut Rec::open(&bytes).unwrap().fields),
            None
        );
        assert_eq!(Outcome::from_code(4), None);
    }

    fn rally() -> RallyResults {
        RallyResults {
            token: 42,
            outcome: Outcome::CrashedOut,
            stages_finished: 2,
            stages: 6,
            position: 0,
            total_ms: 0,
            retirement: RETIRED_BROKEN,
            damage: alloc::vec![7; DAMAGE_GAUGES],
            tyre_wear: [10, 20, 30, 40],
            counts: true,
        }
    }

    /// A record of a block as its bytes: tag, length, contents, all little-endian.
    fn record(tag: u16, contents: &[u8]) -> Vec<u8> {
        let mut bytes = tag.to_le_bytes().to_vec();
        bytes.extend((contents.len() as u32).to_le_bytes());
        bytes.extend(contents);
        bytes
    }

    fn block_of(records: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = b"RC2P\x01\0\0\0".to_vec();
        records.iter().for_each(|record| bytes.extend(record));
        bytes
    }

    /// The bytes 0.1.0 of this crate has for one car's race: version 1, `Finished`, token 5,
    /// stage 1 of 2, one car: place 3, 1000 ms, no splits, no retirement, no gauges, the tyres.
    const RACE_0_1_0: &[u8] = &[
        1, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 1, 2, 1, 0, 3, 0xE8, 3, 0, 0, 0, 0, 0, 0, 0, 9, 8, 7, 6,
    ];
    /// And for a rally: version 1, token 5, `Finished`, 2 stages of 2, place 3, 1000 ms, no
    /// retirement, no gauges, the tyres.
    const RALLY_0_1_0: &[u8] = &[
        1, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 2, 2, 3, 0xE8, 3, 0, 0, 0, 0, 0, 9, 8, 7, 6,
    ];
    const RACE_TAG: u16 = 0x020A;
    const RALLY_TAG: u16 = 0x021C;
    const COUNTS_TAG: u16 = 0x0222;

    fn race_of(counts: bool) -> ResultsIn {
        let mut results = RaceResults::new(5, Outcome::Finished);
        results.stages = 2;
        results.cars.push(CarResult {
            position: 3,
            total_ms: 1000,
            tyre_wear: [9, 8, 7, 6],
            counts,
            ..CarResult::new()
        });
        ResultsIn { results }
    }

    fn rally_of(counts: bool) -> RallyFinishedIn {
        RallyFinishedIn::Rally(RallyResults {
            stages_finished: 2,
            stages: 2,
            position: 3,
            total_ms: 1000,
            tyre_wear: [9, 8, 7, 6],
            counts,
            ..RallyResults::new(5, Outcome::Finished)
        })
    }

    #[test]
    fn results_of_a_game_that_does_not_say_whether_they_count_count() {
        let race = block_of(&[record(RACE_TAG, RACE_0_1_0)]);
        assert_eq!(ResultsIn::parse(&race), Some(race_of(true)));
        let rally = block_of(&[record(RALLY_TAG, RALLY_0_1_0)]);
        assert_eq!(RallyFinishedIn::parse(&rally), Some(rally_of(true)));
        // What counts is written as those bytes and nothing more.
        assert_eq!(race_of(true).block().unwrap(), race);
        assert_eq!(rally_of(true).block().unwrap(), rally);
    }

    /// A reader of 0.1.0 takes the results' record and skips the tag it does not know, so that
    /// record must be the very bytes it knows.
    #[test]
    fn what_does_not_count_is_said_beside_the_record_an_older_program_reads() {
        // Version 1, one result, which does not count.
        let not = record(COUNTS_TAG, &[1, 0, 1, 0, 0]);
        let race = block_of(&[record(RACE_TAG, RACE_0_1_0), not.clone()]);
        assert_eq!(race_of(false).block().unwrap(), race);
        assert_eq!(ResultsIn::parse(&race), Some(race_of(false)));
        let rally = block_of(&[record(RALLY_TAG, RALLY_0_1_0), not]);
        assert_eq!(rally_of(false).block().unwrap(), rally);
        assert_eq!(RallyFinishedIn::parse(&rally), Some(rally_of(false)));
        for (bytes, tag, known) in [
            (&race, RACE_TAG, RACE_0_1_0),
            (&rally, RALLY_TAG, RALLY_0_1_0),
        ] {
            assert_eq!(Block::parse(bytes).unwrap().required(tag), Ok(known));
        }
        // Of two cars each has its own.
        let mut two = ResultsIn { results: sample() };
        two.results.cars[1].counts = false;
        assert_eq!(ResultsIn::parse(&two.block().unwrap()), Some(two));
        // A record that is not for the results beside it is refused.
        for odd in [&[1, 0, 2, 0, 0, 0][..], &[1, 0, 1, 0, 2], &[1, 0, 1, 0]] {
            let odd = record(COUNTS_TAG, odd);
            let race = block_of(&[record(RACE_TAG, RACE_0_1_0), odd.clone()]);
            assert_eq!(ResultsIn::parse(&race), None);
            let rally = block_of(&[record(RALLY_TAG, RALLY_0_1_0), odd]);
            assert_eq!(RallyFinishedIn::parse(&rally), None);
        }
    }

    fn standing(position: u32) -> StandingRow {
        StandingRow {
            position,
            name: "A driver".into(),
            nation: 3,
            car: "game:4".into(),
            class: 1,
            own: true,
            overall: [10, 8, 6, 4, 3, 2, 33],
            stages: [1, 2, 3, 4, 5, 6, 21],
        }
    }

    #[test]
    fn a_series_progress_reads_back_and_a_cut_one_does_not() {
        let mut progress = SeriesProgressIn::new(9, 2, 3);
        progress.stages_done = 4;
        progress.asked = true;
        let mut first = SeriesPlayer::new("A driver", "game:11");
        first.overall_place = 4;
        first.class_points = 20;
        first.nation = 7;
        first.rally_class_place = 2;
        first.rally_overall_place = 9;
        progress.players = alloc::vec![first, SeriesPlayer::new("Another", "game:12")];
        progress.split_screen = true;
        progress.state = alloc::vec![1, 2, 3, 250];
        progress.kept = Stamp::new(2026, 12, 19, 21, 4);
        let bytes = progress.block().unwrap();
        assert_eq!(SeriesProgressIn::parse(&bytes), Some(progress));
        for cut in 0..bytes.len() {
            assert_eq!(SeriesProgressIn::parse(&bytes[..cut]), None);
        }
        assert_eq!(
            SeriesProgressIn::parse(&RaceRefusedIn::new(1, "x").block().unwrap()),
            None
        );
    }

    #[test]
    fn a_stamp_is_a_date_its_text_reads_back_and_orders_as_it() {
        let stamp = Stamp::new(2026, 12, 19, 21, 4);
        assert!(stamp.is_date());
        assert_eq!(stamp.text(), "2026-12-19 21:04");
        assert_eq!(Stamp::parse(&stamp.text()), Some(stamp));
        let later = Stamp::new(2027, 1, 2, 3, 4);
        assert!(stamp < later && stamp.text() < later.text());
        for bad in [
            Stamp::new(2026, 13, 1, 0, 0),
            Stamp::new(2026, 0, 1, 0, 0),
            Stamp::new(2026, 1, 0, 0, 0),
            Stamp::new(2026, 1, 32, 0, 0),
            Stamp::new(2026, 1, 1, 24, 0),
            Stamp::new(2026, 1, 1, 0, 60),
        ] {
            assert!(!bad.is_date(), "{bad:?}");
            assert_eq!(Stamp::parse(&bad.text()), None);
        }
        for bad in [
            "",
            "2026-12-19",
            "2026-12-19 21",
            "2026-12-19 21:04:05",
            "a-b-c d:e",
        ] {
            assert_eq!(Stamp::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_rally_s_end_is_a_program_s_rally_or_the_championship_and_reads_back_as_which() {
        let own = RallyFinishedIn::Rally(rally());
        let bytes = own.block().unwrap();
        assert_eq!(RallyFinishedIn::parse(&bytes), Some(own.clone()));
        let game = RallyFinishedIn::Championship(ChampionshipResults::new(
            7,
            Outcome::Quit,
            alloc::vec![standing(1), standing(4)],
        ));
        let bytes = game.block().unwrap();
        assert_eq!(RallyFinishedIn::parse(&bytes), Some(game));
        // A race's results are not a rally's, nor a rally's a race's.
        let race = ResultsIn { results: sample() }.block().unwrap();
        assert_eq!(RallyFinishedIn::parse(&race), None);
        assert_eq!(ResultsIn::parse(&own.block().unwrap()), None);
        assert_eq!(RallyFinishedIn::parse(&[]), None);
        // More players than a race has are not written, and a cut record is not read.
        let many = RallyFinishedIn::Championship(ChampionshipResults::new(
            0,
            Outcome::Finished,
            alloc::vec![standing(1); MAX_PLAYERS + 1],
        ));
        assert!(many.block().is_err());
        let mut out = Out::new(1);
        rally().write(&mut out);
        let bytes = out.finish().unwrap();
        for cut in 2..bytes.len() {
            assert_eq!(
                RallyResults::read(&mut Rec::open(&bytes[..cut]).unwrap().fields),
                None
            );
        }
    }
}
