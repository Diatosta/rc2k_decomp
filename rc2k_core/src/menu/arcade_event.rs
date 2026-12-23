//! The arcade event: from the car choice on, a level after another, six stages a level; a failed
//! race retries the level from its first stage. No level follows the game's last one or a level past
//! it (a mod's rally, played alone): won or lost, it ends on the menu of a retry (drive it again,
//! watch its replay, leave). The original left the event at once when its last level was won. Its
//! steps, on `Arcade`.

use super::event::EventKind;
use super::leaving::Switch;
use super::player::Participation;
use crate::Invalid;
use crate::race::outcome::RaceOutcome;

/// The variables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Var {
    /// The stage's race failed (a retry).
    Failed,
    /// The level's three totals.
    TotalA8,
    Total798,
    TotalB8,
    /// The stage's two figures.
    Figure768,
    Figure758,
    /// The number of players.
    PlayerCount,
    /// The stage (1 .. 6) and the level (0 .. 5; a mod's past them).
    Stage,
    Level,
    /// The current player.
    Current,
    /// The answer to the last yes / no question.
    Answer,
    /// The race's stage and level.
    RaceStage,
    RaceLevel,
    /// The cheat switch and the cheat bits.
    CheatSwitch,
    Cheats,
    /// The race's two figures.
    RaceFigureFFC,
    RaceFigure000,
    /// A best was made.
    Qualifies,
}

/// The steps, by the place they are called at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Step {
    ClearHudBits = 0,
    HideAllInGameOptions = 1,
    /// `menu::secret_car_list` on the secret car list.
    SecretCarList = 2,
    SelectCarLoop = 3,
    TakeShownCar = 4,
    NextStageLoop = 5,
    TakeStageBest = 6,
    /// `service::repair_car`.
    RepairCar = 7,
    /// `race::single_rally_race` (kind 2, from 0).
    Race = 8,
    ScoreStage = 9,
    ResultsLoop = 10,
    /// `menu::keep_arcade_stage_best` with the stage's record in the level's table.
    KeepStageBest = 11,
    CheckStageTime = 12,
    ClearTimeMarks = 13,
    EnterStageTime = 14,
    BestTimesLoop = 15,
    CheckLevelScore = 16,
    ClearScoreMarks = 17,
    EnterLevelScore = 18,
    BestScoresLoop = 19,
    LevelEnd = 20,
    /// `arcade_next_level_review_loop` (the next level), `arcade_retry_review_loop` (a
    /// retry), `arcade_review_options_loop` (the next stage).
    NextLevelReview = 21,
    RetryReview = 22,
    StageReview = 23,
    /// `menu::show_in_game_options` with the values the event was entered with.
    ShowInGameOptions = 24,
}

pub trait Arcade {
    type Error: From<Invalid>;
    fn get(&mut self, v: Var) -> u32;
    fn set(&mut self, v: Var, value: u32);
    /// Sets how the first player is in the event.
    fn set_player0_participation(&mut self, to: Participation);
    /// Sets how the event's players take part.
    fn set_event_kind(&mut self, kind: EventKind);
    fn flag(&mut self, s: Switch) -> bool;
    fn set_flag(&mut self, s: Switch, on: bool);
    /// What the race left for the first player's car.
    fn race_outcome(&mut self) -> RaceOutcome;
    fn step(&mut self, s: Step) -> Result<(), Self::Error>;
    /// How many stages the level being played has: six, or the one drive of a mod's rally whose
    /// course a program builds.
    fn stages(&mut self) -> i32 {
        STAGES
    }

    fn yes(&mut self) -> bool {
        self.get(Var::Answer) == 1
    }
}

/// The cheat that keeps the race's switch off: bit 0x12.
pub const CHEAT: u32 = 1 << 0x12;
/// The last level (they count from 0), and the stages of a level.
pub(crate) const LAST_LEVEL: u32 = 5;
pub const STAGES: i32 = 6;

/// How far past a stage's number the race's arcade tables (the best place the player can reach)
/// are read for a level of `stages` stages: none for a level of six, which is the game's own; a
/// shorter level's stages count back from the last of six, so that its last stage can climb the
/// whole field to the first place as the sixth of a level does.
pub fn table_shift(stages: u32) -> u32 {
    (STAGES as u32).saturating_sub(stages)
}

enum At {
    Level,
    Stage,
    LevelDone,
    Retry,
    End,
    Out,
}

/// A review: true when it ends the event (the ask-to-leave flag 1, or the left-with-carry flag not
/// 1).
fn review_ends<A: Arcade>(e: &mut A, s: Step) -> Result<bool, A::Error> {
    e.step(s)?;
    Ok(e.flag(Switch::AskLeave) || !e.flag(Switch::LeftWithCarry))
}

/// A step, then whether a yes was given.
fn screen<A: Arcade>(e: &mut A, s: Step) -> Result<bool, A::Error> {
    e.step(s)?;
    Ok(e.yes())
}

/// One stage: where the event goes next.
fn stage<A: Arcade>(e: &mut A) -> Result<At, A::Error> {
    e.set(Var::Failed, 0);
    if screen(e, Step::NextStageLoop)? {
        return Ok(At::End);
    }
    e.step(Step::TakeStageBest)?;
    let stage = e.get(Var::Stage);
    e.set(Var::RaceStage, stage);
    let level = e.get(Var::Level);
    e.set(Var::RaceLevel, level);
    e.set(Var::CheatSwitch, 1);
    if e.get(Var::Cheats) & CHEAT != 0 {
        e.set(Var::CheatSwitch, 0);
    }
    e.step(Step::RepairCar)?;
    e.step(Step::Race)?;
    if !e.race_outcome().has_result() {
        e.set(Var::Figure768, 0);
        e.set(Var::Failed, 1);
    } else {
        let figure = e.get(Var::RaceFigureFFC);
        e.set(Var::Figure758, figure);
        let figure = e.get(Var::RaceFigure000);
        e.set(Var::Figure768, figure);
    }
    e.set(Var::Current, 0);
    e.step(Step::ScoreStage)?;
    if e.get(Var::Failed) == 1 {
        return Ok(At::LevelDone);
    }
    if screen(e, Step::ResultsLoop)? {
        return Ok(At::End);
    }
    e.step(Step::KeepStageBest)?;
    if e.get(Var::Failed) != 1 {
        e.step(Step::CheckStageTime)?;
        if e.get(Var::Qualifies) == 1 {
            e.step(Step::ClearTimeMarks)?;
            e.step(Step::EnterStageTime)?;
            if screen(e, Step::BestTimesLoop)? {
                return Ok(At::End);
            }
        }
    }
    let next = e.get(Var::Stage).wrapping_add(1);
    e.set(Var::Stage, next);
    let stages = e.stages();
    if e.get(Var::Stage) as i32 <= stages {
        if e.get(Var::Failed) == 1 {
            return Ok(At::Retry);
        }
        e.step(Step::StageReview)?;
        if e.flag(Switch::AskLeave) || e.flag(Switch::EventLeft) {
            return Ok(At::End);
        }
        return Ok(At::Stage);
    }
    e.step(Step::CheckLevelScore)?;
    if e.get(Var::Qualifies) == 1 {
        e.step(Step::ClearScoreMarks)?;
        e.step(Step::EnterLevelScore)?;
        if screen(e, Step::BestScoresLoop)? {
            return Ok(At::End);
        }
    }
    Ok(At::LevelDone)
}

/// `menu::arcade_event` (player 0 there, the caller's check).
pub fn arcade_event<A: Arcade>(e: &mut A) -> Result<(), A::Error> {
    e.step(Step::ClearHudBits)?;
    e.set_player0_participation(Participation::TakesPart);
    e.set(Var::Failed, 0);
    e.step(Step::HideAllInGameOptions)?;
    for v in [Var::TotalA8, Var::Total798, Var::TotalB8, Var::Figure768] {
        e.set(v, 0);
    }
    e.set(Var::PlayerCount, 1);
    e.set_event_kind(EventKind::Arcade);
    e.set_flag(Switch::EventLeft, false);
    e.set(Var::Stage, 1);
    let mut at = At::Level;
    loop {
        at = match at {
            At::Level => {
                e.set(Var::Current, 0);
                e.step(Step::SecretCarList)?;
                e.step(Step::SelectCarLoop)?;
                if e.flag(Switch::LeftByKey) {
                    At::Out
                } else {
                    e.step(Step::SecretCarList)?;
                    e.step(Step::TakeShownCar)?;
                    At::Stage
                }
            }
            At::Stage => stage(e)?,
            At::LevelDone => {
                e.step(Step::LevelEnd)?;
                let level = e.get(Var::Level);
                if e.get(Var::Failed) == 1 || level >= LAST_LEVEL {
                    At::Retry
                } else if review_ends(e, Step::NextLevelReview)? {
                    At::End
                } else {
                    let next = e.get(Var::Level).wrapping_add(1);
                    e.set(Var::Level, next);
                    e.set(Var::Stage, 1);
                    for v in [Var::TotalB8, Var::Total798, Var::TotalA8] {
                        e.set(v, 0);
                    }
                    At::Level
                }
            }
            At::Retry => {
                if review_ends(e, Step::RetryReview)? {
                    At::End
                } else {
                    for v in [Var::TotalA8, Var::Total798, Var::TotalB8] {
                        e.set(v, 0);
                    }
                    e.set(Var::Stage, 1);
                    e.set_player0_participation(Participation::TakesPart);
                    e.set(Var::Failed, 0);
                    At::Stage
                }
            }
            At::End => {
                e.set_flag(Switch::EventOver, true);
                At::Out
            }
            At::Out => break,
        };
    }
    e.set_flag(Switch::AskLeave, false);
    e.set_flag(Switch::LeftWithCarry, false);
    e.step(Step::ShowInGameOptions)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_level_of_fewer_stages_reads_its_tables_back_from_the_last_of_six() {
        // A level of six is the game's own: each stage is read as itself.
        assert_eq!(super::table_shift(6), 0);
        // The last stage of a shorter level is read as the sixth.
        for stages in 1..=6 {
            assert_eq!(stages + super::table_shift(stages), 6);
        }
    }

    use super::*;
    use std::collections::HashMap;

    /// The variables, the steps noted; each step's writes by script (per call in turn).
    #[derive(Default)]
    struct Log {
        vars: HashMap<String, u32>,
        switches: HashMap<String, bool>,
        steps: Vec<String>,
        script: HashMap<String, Vec<Vec<(Var, u32)>>>,
        /// The first car's outcome of the races (a result 0 until set).
        outcome: Option<RaceOutcome>,
        switch_script: HashMap<String, Vec<Vec<(Switch, bool)>>>,
        calls: HashMap<String, usize>,
        /// The level's stages when it is not six.
        stages: Option<i32>,
    }

    impl Arcade for Log {
        type Error = Invalid;
        fn get(&mut self, v: Var) -> u32 {
            *self.vars.get(&format!("{v:?}")).unwrap_or(&0)
        }
        fn set(&mut self, v: Var, value: u32) {
            self.vars.insert(format!("{v:?}"), value);
        }
        fn set_player0_participation(&mut self, to: Participation) {
            self.vars.insert("Player0Entry".into(), to.word());
        }
        fn set_event_kind(&mut self, kind: EventKind) {
            self.vars.insert("EventMode".into(), kind.word());
        }
        fn flag(&mut self, s: Switch) -> bool {
            *self.switches.get(&format!("{s:?}")).unwrap_or(&false)
        }
        fn set_flag(&mut self, s: Switch, on: bool) {
            self.switches.insert(format!("{s:?}"), on);
        }
        fn race_outcome(&mut self) -> RaceOutcome {
            self.outcome.unwrap_or(RaceOutcome::Finished(0))
        }
        fn stages(&mut self) -> i32 {
            self.stages.unwrap_or(STAGES)
        }
        fn step(&mut self, s: Step) -> Result<(), Invalid> {
            let name = format!("{s:?}");
            self.steps.push(name.clone());
            let k = *self
                .calls
                .entry(name.clone())
                .and_modify(|k| *k += 1)
                .or_insert(1)
                - 1;
            if self.steps.len() > 500 {
                return Err(Invalid("runs on"));
            }
            for (v, x) in self
                .script
                .get(&name)
                .and_then(|w| w.get(k))
                .cloned()
                .unwrap_or_default()
            {
                self.set(v, x);
            }
            for (s, on) in self
                .switch_script
                .get(&name)
                .and_then(|w| w.get(k))
                .cloned()
                .unwrap_or_default()
            {
                self.set_flag(s, on);
            }
            Ok(())
        }
    }

    fn count(log: &Log, s: &str) -> usize {
        log.steps.iter().filter(|x| *x == s).count()
    }

    #[test]
    fn a_level_through() {
        let mut log = Log::default();
        log.set(Var::Level, LAST_LEVEL);
        // The stage reviews go on (the left-with-carry flag 1 is not looked at there).
        arcade_event(&mut log).unwrap();
        assert_eq!(count(&log, "Race"), 6);
        assert_eq!(count(&log, "StageReview"), 5);
        assert_eq!(count(&log, "LevelEnd"), 1);
        // No level follows: the menu with the replay and the retry, not the one of a next level.
        assert_eq!(count(&log, "NextLevelReview"), 0);
        assert_eq!(count(&log, "RetryReview"), 1);
        assert!(log.flag(Switch::EventOver));
        assert_eq!(log.steps.last().unwrap(), "ShowInGameOptions");
    }

    #[test]
    fn a_mods_level_is_six_stages_and_ends_the_event() {
        let mut log = Log::default();
        log.set(Var::Level, 6);
        arcade_event(&mut log).unwrap();
        assert_eq!(count(&log, "Race"), 6);
        assert_eq!(count(&log, "LevelEnd"), 1);
        // No level after it is offered.
        assert_eq!(count(&log, "NextLevelReview"), 0);
        // The menu with the replay and the retry is, once; left, the event is over.
        assert_eq!(count(&log, "RetryReview"), 1);
        assert!(log.flag(Switch::EventOver));
    }

    #[test]
    fn a_mods_level_won_can_be_driven_again() {
        let mut log = Log {
            stages: Some(1),
            ..Log::default()
        };
        log.set(Var::Level, 6);
        log.switch_script.insert(
            "RetryReview".into(),
            vec![
                vec![(Switch::LeftWithCarry, true)],
                vec![(Switch::LeftWithCarry, false)],
            ],
        );
        log.script
            .insert("ScoreStage".into(), vec![vec![(Var::TotalA8, 40)]]);
        arcade_event(&mut log).unwrap();
        assert_eq!(count(&log, "Race"), 2);
        assert_eq!(count(&log, "LevelEnd"), 2);
        assert_eq!(count(&log, "RetryReview"), 2);
        // The same level from its first stage, its totals begun again.
        assert_eq!(log.get(Var::Level), 6);
        assert_eq!(log.get(Var::TotalA8), 0);
        assert!(log.flag(Switch::EventOver));
    }

    #[test]
    fn a_level_of_one_drive_is_one_race() {
        let mut log = Log {
            stages: Some(1),
            ..Log::default()
        };
        log.set(Var::Level, 6);
        arcade_event(&mut log).unwrap();
        assert_eq!(count(&log, "Race"), 1);
        assert_eq!(count(&log, "StageReview"), 0);
        assert_eq!(count(&log, "CheckLevelScore"), 1);
        assert_eq!(count(&log, "LevelEnd"), 1);
        assert!(log.flag(Switch::EventOver));
    }

    #[test]
    fn retry_and_leave() {
        let mut log = Log {
            outcome: Some(RaceOutcome::NoResult),
            ..Log::default()
        };
        log.switch_script.insert(
            "RetryReview".into(),
            vec![vec![(Switch::LeftWithCarry, true)]],
        );
        log.script
            .insert("NextStageLoop".into(), vec![vec![], vec![(Var::Answer, 1)]]);
        arcade_event(&mut log).unwrap();
        assert_eq!(count(&log, "LevelEnd"), 1);
        assert_eq!(count(&log, "RetryReview"), 1);
        assert_eq!(count(&log, "ResultsLoop"), 0);
        assert_eq!(log.get(Var::Stage), 1);
        assert!(log.flag(Switch::EventOver));

        let mut log = Log::default();
        log.switch_script.insert(
            "SelectCarLoop".into(),
            vec![vec![(Switch::LeftByKey, true)]],
        );
        arcade_event(&mut log).unwrap();
        assert!(!log.flag(Switch::EventOver));
        assert_eq!(count(&log, "SecretCarList"), 1);
    }
}
