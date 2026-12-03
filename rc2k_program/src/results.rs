//! A race's results, as the program that started it (or any program) is told: the outcome and,
//! for each car, the figures and the state it ended in.

use crate::block::Fields;
use crate::limits::{DAMAGE_GAUGES, MAX_HUD_CARS, MAX_SPLITS, WHEELS};
use crate::wire::Out;
use alloc::vec::Vec;

/// How a race ended for the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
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
pub struct CarResult {
    pub position: u8,
    pub total_ms: u32,
    pub splits: Vec<u32>,
    pub penalty_ms: u32,
    /// Why the car retired (the game's own cause number), 0 for none.
    pub retirement: u8,
    /// The damage gauges it ended with.
    pub damage: Vec<u32>,
    pub tyre_wear: [u8; WHEELS],
    pub points: u32,
}

/// The results of a race.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RaceResults {
    pub outcome: Outcome,
    /// The token the program gave the race (0 for a race it did not start).
    pub token: u64,
    pub cars: Vec<CarResult>,
}

impl RaceResults {
    pub fn write(&self, out: &mut Out) {
        out.u8(self.outcome as u8)
            .u64(self.token)
            .count(self.cars.len());
        for car in &self.cars {
            out.u8(car.position)
                .u32(car.total_ms)
                .count(car.splits.len());
            for split in &car.splits {
                out.u32(*split);
            }
            out.u32(car.penalty_ms)
                .u8(car.retirement)
                .count(car.damage.len());
            for gauge in &car.damage {
                out.u32(*gauge);
            }
            for wear in car.tyre_wear {
                out.u8(wear);
            }
            out.u32(car.points);
        }
    }

    /// Reads results; a list longer than its limit is refused.
    pub fn read(f: &mut Fields<'_>) -> Option<RaceResults> {
        let outcome = Outcome::from_code(f.u8()?)?;
        let token = f.u64()?;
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
            let penalty_ms = f.u32()?;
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
                penalty_ms,
                retirement,
                damage,
                tyre_wear,
                points: f.u32()?,
            });
        }
        Some(RaceResults {
            outcome,
            token,
            cars,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Rec;

    fn sample() -> RaceResults {
        RaceResults {
            outcome: Outcome::Quit,
            token: 42,
            cars: alloc::vec![
                CarResult {
                    position: 1,
                    total_ms: 123_456,
                    splits: alloc::vec![1000, 2000],
                    penalty_ms: 0,
                    retirement: 0,
                    damage: alloc::vec![7; DAMAGE_GAUGES],
                    tyre_wear: [10, 20, 30, 40],
                    points: 10,
                },
                CarResult {
                    position: 2,
                    total_ms: 0,
                    splits: alloc::vec![],
                    penalty_ms: 3000,
                    retirement: 4,
                    damage: alloc::vec![],
                    tyre_wear: [0; WHEELS],
                    points: 0,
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
