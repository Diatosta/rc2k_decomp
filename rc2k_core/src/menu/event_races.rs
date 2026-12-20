//! An event's races: the computer drivers' times shaken by lot (eight get time added, one to four
//! drop out), the standings before the race, then the players' races by the event mode, the event
//! ended when no car has a result. Its steps, on `EventRaces`.

use super::event::{EventKind, MIN_SPLIT_PLAYERS, NO_TIME};
use crate::race::outcome::{RaceOutcome, any_has_result};

/// The drivers the lot picks from (the first 0xB2).
pub const PICKED: u32 = 0xB2;
/// The time added to eight drivers: 0x4844 and a random number under 3000.
pub(crate) const ADDED_FROM: u32 = 0x4844;
pub(crate) const ADDED_BELOW: u32 = 3000;
/// How many drivers by lot get time added.
pub(crate) const SLOWED: u32 = 8;
/// A driver still running (`in_event`) and one dropped out, with its times (`time`, `total`).
pub const RUNNING: u32 = 1;
pub const DROPPED: u32 = 4;
pub const DROPPED_TIME: u32 = NO_TIME + 10;
/// The cheat that keeps the race's switch on: bit 0x12.
pub const CHEAT: u32 = 1 << 0x12;

/// How an event mode that runs races races them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RacesMode {
    /// One race (modes 9 and 0xE).
    One,
    /// One race of `players` cars on a split screen, with the kept value handed on before it,
    /// and, in mode 0xA, after it too.
    OneKept { again_after: bool, players: u32 },
    /// The players race in turn (modes 0xB .. 0xD and 0x10 .. 0x12): the fourth's dropping out is
    /// noted when `note_fourth`.
    InTurn { players: u32, note_fourth: bool },
}

impl RacesMode {
    /// The races an event mode's word runs with `player_count` players, none for the modes that
    /// run none.
    pub fn of_event_mode(kind: EventKind, player_count: u32) -> Option<Self> {
        let players = kind
            .split_players(player_count)
            .unwrap_or(MIN_SPLIT_PLAYERS);
        match kind {
            EventKind::ChampionshipOne | EventKind::Other(0xE) => Some(Self::One),
            EventKind::ChampionshipSplit => Some(Self::OneKept {
                again_after: true,
                players,
            }),
            EventKind::Other(0xF) => Some(Self::OneKept {
                again_after: false,
                players,
            }),
            EventKind::ChampionshipTwo | EventKind::Other(0x10) => Some(Self::InTurn {
                players: 2,
                note_fourth: false,
            }),
            EventKind::ChampionshipThree | EventKind::Other(0x11) => Some(Self::InTurn {
                players: 3,
                note_fourth: false,
            }),
            EventKind::ChampionshipFour => Some(Self::InTurn {
                players: 4,
                note_fourth: true,
            }),
            EventKind::Other(0x12) => Some(Self::InTurn {
                players: 4,
                note_fourth: false,
            }),
            _ => None,
        }
    }
}

/// The variables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Var {
    /// The event goes on.
    GoesOn,
    /// `RaceState.settings.direction`, the cheat bits.
    CheatSwitch,
    Cheats,
    /// `ScreenFlow.kept`, `RaceState.settings.kept`.
    Kept,
    RaceKept,
    /// `Event.current_player`.
    Current,
}

/// The steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    CpuTimes,
    ResetPlayerTimes,
    StandingsFromDrivers,
    SortByTime,
    CopySummary,
    /// `RaceState.settings.rivals` the summary table, `RaceState.settings.stage` the track pack
    /// entry's stage figure.
    RaceInfo,
    /// `race::single_rally_race` (kind 1); `next` when another player's race follows
    /// (1 from `menu::player_entered`; 0 otherwise).
    Race {
        next: bool,
    },
    ReloadFrontEnd,
    ClearServiceSpent,
}

pub trait EventRaces {
    type Error;
    fn get(&mut self, v: Var) -> u32;
    fn set(&mut self, v: Var, value: u32);
    /// What the race left for player `car`'s car.
    fn outcome(&mut self, car: u32) -> RaceOutcome;
    /// Player `car`'s car has no result.
    fn clear_outcome(&mut self, car: u32);
    fn step(&mut self, s: Step) -> Result<(), Self::Error>;
    /// A random number below `n`.
    fn below(&mut self, n: u32) -> Result<u32, Self::Error>;
    /// Driver `k` (of the picked) gets `added` on its two times.
    fn slow(&mut self, k: u32, added: u32);
    /// Whether driver `k` still runs.
    fn running(&mut self, k: u32) -> bool;
    /// The driver last asked about drops out.
    fn drop_out(&mut self);
    /// Whether player `i` takes part.
    fn takes_part(&mut self, i: u32) -> bool;
    /// The fourth player's dropping out noted.
    fn fourth_out(&mut self);
}

/// The players' races of the modes 0xB .. 0xD, 0x10 .. 0x12.
fn players_races<E: EventRaces>(e: &mut E, n: u32, note_fourth: bool) -> Result<(), E::Error> {
    // Whether no player has a result so far (the results and-ed together are all ones); a player
    // that sits out has none.
    let mut none_so_far = true;
    for i in 0..n {
        e.set(Var::Current, i);
        if !e.takes_part(i) {
            if i > 0 {
                e.clear_outcome(0);
            }
            continue;
        }
        let next = i + 1 < n && e.takes_part(i + 1);
        e.step(Step::Race { next })?;
        let outcome = e.outcome(0);
        if outcome == RaceOutcome::Left {
            e.step(Step::ResetPlayerTimes)?;
            e.step(Step::ReloadFrontEnd)?;
            return Ok(());
        }
        none_so_far &= !outcome.has_result();
    }
    if none_so_far {
        if note_fourth {
            e.fourth_out();
        }
        e.set(Var::GoesOn, 0);
    }
    Ok(())
}

/// `menu::run_event_races` (its checks made by the caller): `mode` the races the event mode runs
/// (none for a mode that runs none), `reset_only` `MenuPages.reset_times` 1, `lot` whether the
/// drivers' times are shaken by lot (the championship's own drivers; a program's field keeps the
/// times it was given).
pub fn run_event_races<E: EventRaces>(
    e: &mut E,
    mode: Option<RacesMode>,
    reset_only: bool,
    lot: bool,
) -> Result<(), E::Error> {
    e.set(Var::GoesOn, 1);
    let cheat = e.get(Var::Cheats) & CHEAT != 0;
    e.set(Var::CheatSwitch, u32::from(cheat));
    e.set(Var::Kept, 0);
    e.step(Step::CpuTimes)?;
    if lot {
        for _ in 0..SLOWED {
            let k = e.below(PICKED)?;
            let added = e.below(ADDED_BELOW)?.wrapping_add(ADDED_FROM);
            e.slow(k, added);
        }
        let out = e.below(4)? + 1;
        for _ in 0..out {
            loop {
                let k = e.below(PICKED)?;
                if e.running(k) {
                    break;
                }
            }
            e.drop_out();
        }
    }
    if reset_only {
        e.step(Step::ResetPlayerTimes)?;
    } else {
        e.step(Step::StandingsFromDrivers)?;
        e.step(Step::SortByTime)?;
        e.step(Step::CopySummary)?;
        e.step(Step::RaceInfo)?;
        match mode {
            Some(RacesMode::One) => {
                e.set(Var::Current, 0);
                e.step(Step::Race { next: false })?;
                if !e.outcome(0).has_result() {
                    e.set(Var::GoesOn, 0);
                }
            }
            Some(RacesMode::OneKept {
                again_after,
                players,
            }) => {
                e.set(Var::Current, 0);
                let v = e.get(Var::Kept);
                e.set(Var::RaceKept, v);
                e.step(Step::Race { next: false })?;
                if again_after {
                    let v = e.get(Var::Kept);
                    e.set(Var::RaceKept, v);
                }
                if !any_has_result((0..players).map(|car| e.outcome(car))) {
                    e.set(Var::GoesOn, 0);
                }
            }
            Some(RacesMode::InTurn {
                players,
                note_fourth,
            }) => players_races(e, players, note_fourth)?,
            None => {}
        }
    }
    e.step(Step::ClearServiceSpent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Log {
        steps: Vec<String>,
        draws: Vec<u32>,
        results: Vec<RaceOutcome>,
        running: Vec<bool>,
        parts: Vec<bool>,
        vars: std::collections::HashMap<String, u32>,
        /// The outcome of the last race (the first car's).
        outcome: Option<RaceOutcome>,
        /// The other cars' outcomes of a split screen's race, the second car's first (none: the
        /// first car's).
        others: Vec<RaceOutcome>,
    }

    impl EventRaces for Log {
        type Error = ();
        fn get(&mut self, v: Var) -> u32 {
            *self.vars.get(&format!("{v:?}")).unwrap_or(&0)
        }
        fn set(&mut self, v: Var, value: u32) {
            self.steps.push(format!("{v:?}={value}"));
            self.vars.insert(format!("{v:?}"), value);
        }
        fn outcome(&mut self, car: u32) -> RaceOutcome {
            let first = self.outcome.unwrap_or(RaceOutcome::Finished(0));
            match car.checked_sub(1) {
                Some(other) => self.others.get(other as usize).copied().unwrap_or(first),
                None => first,
            }
        }
        fn clear_outcome(&mut self, _: u32) {
            self.steps.push("clear".into());
            self.outcome = Some(RaceOutcome::NoResult);
        }
        fn step(&mut self, s: Step) -> Result<(), ()> {
            self.steps.push(format!("{s:?}"));
            if let Step::Race { .. } = s {
                self.outcome = Some(self.results.remove(0));
            }
            Ok(())
        }
        fn below(&mut self, n: u32) -> Result<u32, ()> {
            Ok(self.draws.pop().unwrap_or(0) % n)
        }
        fn slow(&mut self, k: u32, added: u32) {
            self.steps.push(format!("slow {k} {added}"));
        }
        fn running(&mut self, _: u32) -> bool {
            self.running.remove(0)
        }
        fn drop_out(&mut self) {
            self.steps.push("out".into());
        }
        fn takes_part(&mut self, i: u32) -> bool {
            self.parts[i as usize]
        }
        fn fourth_out(&mut self) {
            self.steps.push("fourth".into());
        }
    }

    #[test]
    fn lot_and_players() {
        // Draws popped from the end: eight pairs, the count (1 => two out), then the
        // drop-outs' picks (the first not running).
        let mut draws = vec![5, 7, 9];
        draws.push(1);
        for k in 0..8 {
            draws.extend([100 + k, k]);
        }
        let mut log = Log {
            draws,
            running: vec![false, true, true],
            parts: vec![true, false, true, true],
            results: vec![RaceOutcome::NoResult; 3],
            ..Log::default()
        };
        run_event_races(
            &mut log,
            RacesMode::of_event_mode(EventKind::ChampionshipFour, 4),
            false,
            true,
        )
        .unwrap();
        assert!(log.steps.contains(&format!("slow 0 {}", 100 + ADDED_FROM)));
        assert_eq!(log.steps.iter().filter(|s| *s == "out").count(), 2);
        // Player 1 sits out: player 0's race is not followed by one, player 2's is.
        assert_eq!(
            log.steps
                .iter()
                .filter(|s| s.starts_with("Race "))
                .collect::<Vec<_>>(),
            [
                "Race { next: false }",
                "Race { next: true }",
                "Race { next: false }"
            ]
        );
        assert!(log.steps.contains(&"fourth".to_string()));
        assert!(log.steps.contains(&"GoesOn=0".to_string()));
        assert_eq!(log.steps.last().unwrap(), "ClearServiceSpent");

        let mut log = Log {
            running: vec![true; 4],
            results: vec![RaceOutcome::Finished(3)],
            ..Log::default()
        };
        run_event_races(
            &mut log,
            RacesMode::of_event_mode(EventKind::ChampionshipSplit, 2),
            false,
            true,
        )
        .unwrap();
        assert_eq!(log.steps.iter().filter(|s| *s == "RaceKept=0").count(), 2);
        assert!(!log.steps.contains(&"GoesOn=0".to_string()));
        // A program's field is not shaken: no draw, no slowing, no drop-out.
        let mut log = Log {
            results: vec![RaceOutcome::Finished(3)],
            ..Log::default()
        };
        run_event_races(
            &mut log,
            RacesMode::of_event_mode(EventKind::ChampionshipOne, 1),
            false,
            false,
        )
        .unwrap();
        assert!(
            log.steps
                .iter()
                .all(|s| !s.starts_with("slow") && s != "out")
        );
        assert!(log.steps.contains(&"CpuTimes".to_string()));
        assert_eq!(
            RacesMode::of_event_mode(EventKind::from_word(0x11), 3),
            Some(RacesMode::InTurn {
                players: 3,
                note_fourth: false
            })
        );
        assert_eq!(
            RacesMode::of_event_mode(EventKind::from_word(0x13), 1),
            None
        );
    }

    #[test]
    fn a_split_screen_of_four_goes_on_while_any_of_its_four_cars_has_a_result() {
        let mode = RacesMode::of_event_mode(EventKind::ChampionshipSplit, 4);
        assert_eq!(
            mode,
            Some(RacesMode::OneKept {
                again_after: true,
                players: 4
            })
        );
        let race = |others: Vec<RaceOutcome>| {
            let mut log = Log {
                running: vec![true; 4],
                results: vec![RaceOutcome::NoResult],
                others,
                ..Log::default()
            };
            run_event_races(&mut log, mode, false, true).unwrap();
            assert_eq!(
                log.steps.iter().filter(|s| s.starts_with("Race ")).count(),
                1
            );
            !log.steps.contains(&"GoesOn=0".to_string())
        };
        // Only the fourth car finished: the event goes on.
        let none = RaceOutcome::NoResult;
        assert!(race(vec![none, none, RaceOutcome::Finished(5)]));
        // No car has a result: it ends.
        assert!(!race(vec![none, none, none]));
        // The game's own two-player split screen looks at its two cars only.
        assert_eq!(
            RacesMode::of_event_mode(EventKind::ChampionshipSplit, 2),
            Some(RacesMode::OneKept {
                again_after: true,
                players: 2
            })
        );
    }
}
