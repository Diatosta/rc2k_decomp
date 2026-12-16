//! A race's results, as the program that started it (or any program) is told: the outcome and,
//! for each car, the figures and the state it ended in.

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::limits::{DAMAGE_GAUGES, MAX_HUD_CARS, MAX_SPLITS, SERVICE_PARTS, WHEELS};
use crate::service::SETUPS;
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::vec::Vec;

/// A car's `retirement` when it stood still too long (no time, not broken).
pub const RETIRED_STOPPED: u8 = 1;
/// A car's `retirement` when a drive train gauge reached its top: the car is broken.
pub const RETIRED_BROKEN: u8 = 2;

/// How a race ended for the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Outcome {
    Finished = 0,
    Retired = 1,
    /// The player left for the menu.
    Quit = 2,
    CrashedOut = 3,
}

impl Outcome {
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

/// One car's results.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarResult {
    pub position: u8,
    pub total_ms: u32,
    pub splits: Vec<u32>,
    /// Why the car retired (the game's own cause number), 0 for none.
    pub retirement: u8,
    /// The damage gauges it ended with.
    pub damage: Vec<u32>,
    pub tyre_wear: [u8; WHEELS],
}

/// The results of a race.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RaceResults {
    pub outcome: Outcome,
    /// The token the program gave the race (0 for a race it did not start).
    pub token: u64,
    /// The stage of a rally the race is, counted from 1 (`stage.finished`), or the number of
    /// stages the player ran (`rally.finished`); 0 for a race that is no part of a whole rally.
    pub stage: u8,
    /// The stages the whole rally has, 0 for a race that is no part of one.
    pub stages: u8,
    pub cars: Vec<CarResult>,
}

impl RaceResults {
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
            out.u8(car.retirement).count(car.damage.len());
            for gauge in &car.damage {
                out.u32(*gauge);
            }
            for wear in car.tyre_wear {
                out.u8(wear);
            }
        }
    }

    /// Reads results; a list longer than its limit is refused.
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
            let n = usize::from(f.u16()?);
            if n != 0 && n != DAMAGE_GAUGES {
                return None;
            }
            let mut damage = Vec::new();
            for _ in 0..n {
                damage.push(f.u32()?);
            }
            let mut tyre_wear = [0; WHEELS];
            for w in &mut tyre_wear {
                *w = f.u8()?;
            }
            cars.push(CarResult {
                position,
                total_ms,
                splits,
                retirement,
                damage,
                tyre_wear,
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

/// The input of `race.started`: the token the program gave the race (0 for a race the player
/// started from the game's own menus), and, for a stage of a whole rally, which stage it is and
/// how many the rally has (both 0 otherwise). A whole rally calls it before each of its stages:
/// the program that charges an entry fee does so at stage 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StartedIn {
    pub token: u64,
    pub stage: u8,
    pub stages: u8,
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

    /// The input a `race.started` call got, read back (a program's side).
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

/// The input of `race.refused`: the token of the `StartRace` the game could not carry out, and
/// the reason, as text to show the player.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RaceRefusedIn {
    pub token: u64,
    pub reason: alloc::string::String,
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

    /// The input a `race.refused` call got, read back (a program's side).
    pub fn parse(bytes: &[u8]) -> Option<RaceRefusedIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_RACE_REFUSED).ok()?)?;
        Some(RaceRefusedIn {
            token: rec.fields.u64()?,
            reason: alloc::string::String::from(rec.fields.text()?),
        })
    }
}

/// A part of the car at the service: how worn it is (0 to 100) and the time the game's service
/// area would take to repair it, in seconds (0 for a part that needs nothing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ServicePart {
    pub damage: u32,
    pub seconds: u32,
}

/// The input of `rally.service`: the rally's token, the stage just run (from 1) and how many the
/// rally has, the seconds of repair the service allows (the game's own figure for it), and the
/// car's parts in the order of `SERVICE_PARTS`, the car's setups now (in the order of
/// `service::SETUPS`) and the four flat times of the changes of the gear ratio, the tyre, the ride
/// height and the stiffness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ServiceIn {
    pub token: u64,
    pub stage: u8,
    pub stages: u8,
    pub seconds_available: u32,
    pub parts: [ServicePart; SERVICE_PARTS],
    pub setups: [u32; SETUPS],
    pub flat_seconds: [u32; 4],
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

    /// The input a `rally.service` call got, read back (a program's side).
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

/// The input of `stage.finished`, `race.finished` and `rally.finished`: the results.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ResultsIn {
    pub results: RaceResults,
}

impl ResultsIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut out = Out::new(1);
        self.results.write(&mut out);
        let mut block = BlockWriter::new();
        block.record(tag::IN_RESULTS, &out.finish()?)?;
        Ok(block.finish())
    }

    /// The input a race event got, read back (a program's side).
    pub fn parse(bytes: &[u8]) -> Option<ResultsIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_RESULTS).ok()?)?;
        Some(ResultsIn {
            results: RaceResults::read(&mut rec.fields)?,
        })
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
                },
                CarResult {
                    position: 2,
                    total_ms: 0,
                    splits: alloc::vec![],
                    retirement: 4,
                    damage: alloc::vec![],
                    tyre_wear: [0; WHEELS],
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
}
