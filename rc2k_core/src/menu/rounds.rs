//! The single rally's and the time trial's events: the players' car choices, then round after round
//! the stage, the races and the pages after them, until a yes or a leaving ends it. Each event
//! runs its steps in order on `flow::Game`.

use super::event::{EventKind, EventType};
use super::flow::{Call, CarList, Game, RaceKind, Var};
use super::leaving::Switch;
use super::modes::EventMode;
use super::player::Participation;
use crate::Invalid;
use crate::race::outcome::{RaceOutcome, any_has_result};

/// Players 2 and 3's times in the time trial (3 601 000 and 3 602 000: a little past `NO_TIME`).
pub(crate) const TIME_2: u32 = 0x36F268;
pub(crate) const TIME_3: u32 = 0x36F650;

/// Whether the event goes on after a screen or a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Course {
    GoesOn,
    Ends,
}

impl Course {
    /// The event ends when `ends`.
    fn ends_if(ends: bool) -> Self {
        if ends { Course::Ends } else { Course::GoesOn }
    }
}

/// The single rally's car list: the first with `ScreenFlow.car_list_kind` 1, else the second; the
/// cheats' with cheat bit 1.
fn rally_car_list<G: Game>(e: &mut G) {
    let first = e.get(Var::CarListKind) == 1;
    let cheat = e.get(Var::Cheats) & 2 != 0;
    e.hand_cars(if cheat {
        CarList::Cheat
    } else if first {
        CarList::First
    } else {
        CarList::Second
    });
}

/// The time trial's car list: the second, through `menu::cheat_car_list`.
fn time_trial_car_list<G: Game>(e: &mut G) -> Result<(), G::Error> {
    e.hand_cars(CarList::Second);
    e.run(Call::CheatCarList)
}

/// The car choices of players 0 .. n: the event ends when one was left (`CaptionTables.left_by_key` 1).
/// `list_again[k]`: the time trial's list made again before player k's car is taken.
fn choose_cars<G: Game>(
    e: &mut G,
    n: u32,
    time_trial: bool,
    list_again: &[u32],
) -> Result<Course, G::Error> {
    for k in 0..n {
        e.set(Var::Current, k);
        if time_trial {
            time_trial_car_list(e)?;
        } else {
            rally_car_list(e);
        }
        e.run(Call::SelectCarLoop)?;
        if e.flag(Switch::LeftByKey) {
            return Ok(Course::Ends);
        }
        if list_again.contains(&k) {
            time_trial_car_list(e)?;
        }
        e.run(Call::TakeShownCar)?;
    }
    Ok(Course::GoesOn)
}

/// The four players' repairs.
fn repair_all<G: Game>(e: &mut G) -> Result<(), G::Error> {
    for k in 0..4 {
        e.set(Var::Current, k);
        e.run(Call::RepairCar)?;
    }
    Ok(())
}

/// Players 2 and 3's times.
fn times_2_3<G: Game>(e: &mut G) {
    e.set(Var::PlayerTime(2), TIME_2);
    e.set(Var::PlayerTime(3), TIME_3);
}

/// How a series of races ended.
enum Series {
    /// A race was left: the players' times were reset and the front end set up again.
    Left,
    /// Every race was run; whether any player has a result.
    Raced { any_result: bool },
}

/// The races of players 0 .. n one after another (the single rally repairs each car first): a race
/// left resets the players' times and sets the front end up again; else whether any of the
/// results (each read after its race, the first's kept between the races) is one.
fn race_series<G: Game>(
    e: &mut G,
    n: u32,
    kind: RaceKind,
    repair: bool,
) -> Result<Series, G::Error> {
    let mut any_result = false;
    for k in 0..n {
        e.set(Var::Current, k);
        if repair {
            e.run(Call::RepairCar)?;
        }
        e.run(Call::Race {
            next: k + 1 < n,
            kind,
        })?;
        let outcome = e.race_outcome(0);
        if outcome == RaceOutcome::Left {
            e.run(Call::ResetPlayerTimes)?;
            e.run(Call::ReloadFrontEnd)?;
            return Ok(Series::Left);
        }
        any_result |= outcome.has_result();
    }
    Ok(Series::Raced { any_result })
}

/// The split screen's one race: whether either car has a result.
fn split_race<G: Game>(e: &mut G, kind: RaceKind) -> Result<bool, G::Error> {
    e.run(Call::Race { next: false, kind })?;
    Ok(any_has_result([e.race_outcome(0), e.race_outcome(1)]))
}

/// Players 0 .. n's figures kept for the stage.
fn keep_bests<G: Game>(e: &mut G, n: u32) -> Result<(), G::Error> {
    for k in 0..n {
        e.set(Var::Current, k);
        e.run(Call::KeepStageBest)?;
    }
    Ok(())
}

/// Players `from` .. n: whether the time qualifies, and if it does, the time entered.
fn qualify<G: Game>(e: &mut G, from: u32, n: u32) -> Result<(), G::Error> {
    for k in from..n {
        e.set(Var::Current, k);
        e.run(Call::TimeTrialQualifies)?;
        if e.get(Var::Qualifies) == 1 {
            e.run(Call::EnterTimeTrialBest)?;
        }
    }
    Ok(())
}

/// The best times page when one qualified: the event ends after a yes on it.
fn best_times<G: Game>(e: &mut G) -> Result<Course, G::Error> {
    if e.flag(Switch::Entered) {
        e.run(Call::TimeTrialBestTimesLoop)?;
        if e.yes() {
            return Ok(Course::Ends);
        }
    }
    Ok(Course::GoesOn)
}

/// The review, the in-game options hidden for `hide` players or shown: it ends the event on
/// a yes when `ask` says so, `LoopFlags.ask_leave` or `LoopFlags.event_left`.
fn review<G: Game>(e: &mut G, hide: Option<u32>, ask: bool) -> Result<Course, G::Error> {
    match hide {
        Some(players) => e.run(Call::HideInGameOptions { players })?,
        None => e.run(Call::ShowInGameOptions)?,
    }
    e.run(Call::SingleRallyReview)?;
    Ok(Course::ends_if(
        (ask && e.yes()) || e.flag(Switch::AskLeave) || e.flag(Switch::EventLeft),
    ))
}

/// The end: done, the leave flags 0, the in-game options shown.
fn end<G: Game>(e: &mut G) -> Result<(), G::Error> {
    e.set_flag(Switch::EventOver, true);
    e.set_flag(Switch::EventLeft, false);
    e.set_flag(Switch::AskLeave, false);
    e.set_flag(Switch::LeftWithCarry, false);
    e.run(Call::ShowInGameOptions)
}

/// The stage choice: a yes or the leaving ends the event.
fn stage_chosen<G: Game>(e: &mut G, screen: Call) -> Result<Course, G::Error> {
    e.run(screen)?;
    Ok(Course::ends_if(e.yes() || e.flag(Switch::EventLeft)))
}

/// `menu::single_rally`: one player (event mode 0x18).
pub fn single_rally<G: Game>(e: &mut G) -> Result<(), G::Error> {
    e.run(Call::BeginEvent)?;
    e.run(Call::ClearHudBits)?;
    e.run(Call::TakePlayer1Units)?;
    e.set(Var::PlayerCount, 1);
    e.set_event_kind(EventKind::SingleRallyOne);
    e.set_flag(Switch::EventLeft, false);
    e.run(Call::ClearEventState)?;
    e.set(Var::Current, 0);
    rally_car_list(e);
    e.run(Call::SelectCarLoop)?;
    if e.flag(Switch::LeftByKey) {
        return Ok(());
    }
    e.run(Call::TakeShownCar)?;
    loop {
        if stage_chosen(e, Call::SelectStageLoop)? == Course::Ends {
            break;
        }
        let current = e.get(Var::Current);
        if current >= 4 {
            return Err(Invalid("a current player past the four").into());
        }
        e.set_participation(current, Participation::TakesPart);
        e.run(Call::RepairCar)?;
        e.run(Call::Race {
            next: false,
            kind: RaceKind::SingleRally,
        })?;
        if e.race_outcome(0).has_result() {
            e.set(Var::Current, 0);
            e.run(Call::StageResultLoop)?;
            if e.yes() {
                break;
            }
        }
        e.run(Call::HideInGameOptions { players: 1 })?;
        e.run(Call::SingleRallyReview)?;
        if e.flag(Switch::EscapePressed) || e.flag(Switch::AskLeave) || e.flag(Switch::EventLeft) {
            break;
        }
    }
    end(e)
}

/// The start of the single rally's events for two to four players.
fn rally_start<G: Game>(e: &mut G) -> Result<(), G::Error> {
    e.run(Call::BeginEvent)?;
    e.run(Call::ClearHudBits)?;
    e.run(Call::TakePlayer1Units)
}

/// `menu::single_rally_split`: two players on a split screen (event mode 5).
pub fn single_rally_split<G: Game>(e: &mut G) -> Result<(), G::Error> {
    rally_start(e)?;
    e.set(Var::PlayerCount, 2);
    e.set_event_kind(EventKind::SingleRallySplit);
    e.set_flag(Switch::EventLeft, false);
    e.run(Call::ClearEventState)?;
    if choose_cars(e, 2, false, &[])? == Course::Ends {
        return Ok(());
    }
    loop {
        e.set(Var::Current, 0);
        e.run(Call::ReadyPlayers)?;
        repair_all(e)?;
        if stage_chosen(e, Call::SelectStageLoop)? == Course::Ends {
            break;
        }
        e.set(Var::Current, 0);
        e.set_participation(0, Participation::TakesPart);
        // Both cars repaired (fixed bug: "The second player's car is not repaired between
        // split-screen stages" in wiki/playing/Fixed-bugs.md); the current player is 0 again for the race.
        for player in 0..2 {
            e.set(Var::Current, player);
            e.run(Call::RepairCar)?;
        }
        e.set(Var::Current, 0);
        if split_race(e, RaceKind::SingleRally)? {
            e.run(Call::SingleRallyTwoResults)?;
            if e.yes() {
                break;
            }
        }
        if review(e, Some(2), false)? == Course::Ends {
            break;
        }
    }
    end(e)
}

/// The split screen's one race for `n` players (2 .. 4): whether any car has a result.
fn split_race_many<G: Game>(e: &mut G, n: u32, kind: RaceKind) -> Result<bool, G::Error> {
    e.run(Call::Race { next: false, kind })?;
    let outcomes: Vec<RaceOutcome> = (0..n).map(|car| e.race_outcome(car)).collect();
    Ok(any_has_result(outcomes))
}

/// `menu::single_rally_split` for three or four players (event mode 5, the player count 3 or 4):
/// the cars race together on one split screen, and the results go to the three / four players'
/// results page.
pub fn single_rally_split_many<G: Game>(e: &mut G, n: u32) -> Result<(), G::Error> {
    if !(3..=4).contains(&n) {
        return Err(Invalid("a split screen of other than three or four players").into());
    }
    rally_start(e)?;
    e.run(Call::ClearEventState)?;
    e.set(Var::Round, 0);
    e.set(Var::PlayerCount, n);
    e.set_event_kind(EventKind::SingleRallySplit);
    e.set_flag(Switch::EventLeft, false);
    if choose_cars(e, n, false, &[])? == Course::Ends {
        return Ok(());
    }
    loop {
        e.set(Var::Current, 0);
        e.run(Call::ReadyPlayers)?;
        repair_all(e)?;
        // With three players the fourth record's time keeps it last on the results page.
        if n == 3 {
            e.set(Var::PlayerTime(3), TIME_3);
        }
        if stage_chosen(e, Call::SelectStageLoop)? == Course::Ends {
            break;
        }
        e.set(Var::Current, 0);
        e.set_participation(0, Participation::TakesPart);
        for player in 0..n {
            e.set(Var::Current, player);
            e.run(Call::RepairCar)?;
        }
        e.set(Var::Current, 0);
        if split_race_many(e, n, RaceKind::SingleRally)? {
            e.run(Call::SingleRallyThreeFourResults)?;
            if e.yes() {
                break;
            }
        }
        if review(e, Some(n), true)? == Course::Ends {
            break;
        }
    }
    end(e)
}

/// `menu::single_rally_two`: two players in turn (event mode 8).
pub fn single_rally_two<G: Game>(e: &mut G) -> Result<(), G::Error> {
    rally_start(e)?;
    e.set(Var::PlayerCount, 2);
    e.set_event_kind(EventKind::SingleRallyInTurn);
    e.set_flag(Switch::EventLeft, false);
    e.run(Call::ClearEventState)?;
    if choose_cars(e, 2, false, &[])? == Course::Ends {
        return Ok(());
    }
    loop {
        e.set(Var::Current, 0);
        e.run(Call::ReadyPlayers)?;
        repair_all(e)?;
        if stage_chosen(e, Call::SelectStageLoop)? == Course::Ends {
            break;
        }
        if let Series::Raced { any_result: true } = race_series(e, 2, RaceKind::SingleRally, true)?
        {
            e.run(Call::SingleRallyTwoResults)?;
            if e.yes() {
                break;
            }
        }
        if review(e, Some(2), true)? == Course::Ends {
            break;
        }
    }
    end(e)
}

/// The three and four players' rounds after the car choices (the four players' start
/// without the current player 0 and the fourth's time); `Results.round` counts them.
fn rally_rounds<G: Game>(e: &mut G, n: u32) -> Result<(), G::Error> {
    loop {
        if n == 3 {
            e.set(Var::Current, 0);
        }
        e.run(Call::ReadyPlayers)?;
        repair_all(e)?;
        if n == 3 {
            e.set(Var::PlayerTime(3), TIME_3);
        }
        if stage_chosen(e, Call::SelectStageLoop)? == Course::Ends {
            return Ok(());
        }
        if let Series::Raced { any_result: true } = race_series(e, n, RaceKind::SingleRally, true)?
        {
            e.run(Call::SingleRallyThreeFourResults)?;
            if e.yes() {
                return Ok(());
            }
            if e.get(Var::Round) != 0 {
                e.run(Call::SingleRallyOverallResults)?;
                if e.yes() {
                    return Ok(());
                }
            }
        }
        if review(e, Some(n), true)? == Course::Ends {
            return Ok(());
        }
        e.inc(Var::Round);
    }
}

/// `menu::single_rally_three`: three players in turn (event mode 8).
pub fn single_rally_three<G: Game>(e: &mut G) -> Result<(), G::Error> {
    rally_start(e)?;
    e.run(Call::ClearEventState)?;
    e.set(Var::Round, 0);
    e.set(Var::PlayerCount, 3);
    e.set_event_kind(EventKind::SingleRallyInTurn);
    e.set_flag(Switch::EventLeft, false);
    if choose_cars(e, 3, false, &[])? == Course::Ends {
        return Ok(());
    }
    rally_rounds(e, 3)?;
    end(e)
}

/// `menu::single_rally_four`: four players in turn (event mode 8; no round or leave
/// flag cleared).
pub fn single_rally_four<G: Game>(e: &mut G) -> Result<(), G::Error> {
    rally_start(e)?;
    e.run(Call::ClearEventState)?;
    e.set(Var::PlayerCount, 4);
    e.set_event_kind(EventKind::SingleRallyInTurn);
    if choose_cars(e, 4, false, &[])? == Course::Ends {
        return Ok(());
    }
    rally_rounds(e, 4)?;
    end(e)
}

/// `menu::time_trial_one`: one player (event mode 0x14).
pub fn time_trial_one<G: Game>(e: &mut G) -> Result<(), G::Error> {
    e.run(Call::ClearHudBits)?;
    e.run(Call::TakePlayer1Units)?;
    e.set(Var::PlayerCount, 1);
    e.set_event_kind(EventKind::TimeTrialOne);
    e.set_event_type(EventType::TimeTrial);
    e.set_flag(Switch::EventLeft, false);
    e.set(Var::Mode, EventMode::TimeTrial.word());
    e.run(Call::BeginEvent)?;
    if choose_cars(e, 1, true, &[])? == Course::Ends {
        return Ok(());
    }
    loop {
        if stage_chosen(e, Call::TimeTrialSelectStage)? == Course::Ends {
            break;
        }
        e.run(Call::BeginEvent)?;
        e.set(Var::ServiceDue, 1);
        e.run(Call::TimeTrialService)?;
        if e.yes() {
            break;
        }
        e.run(Call::Race {
            next: false,
            kind: RaceKind::TimeTrial,
        })?;
        if e.race_outcome(0).has_result() {
            e.set(Var::Current, 0);
            e.run(Call::StageResultLoop)?;
            if e.yes() {
                break;
            }
            e.run(Call::KeepStageBest)?;
            e.set(Var::Qualifies, 0);
            e.run(Call::TimeTrialQualifies)?;
            if e.get(Var::Qualifies) == 1 {
                e.run(Call::ClearTimeTrialMarks)?;
                e.run(Call::EnterTimeTrialBest)?;
                e.run(Call::TimeTrialBestTimesLoop)?;
                if e.yes() {
                    break;
                }
            }
        }
        if review(e, Some(1), true)? == Course::Ends {
            break;
        }
    }
    end(e)
}

/// The time trial's start for two to four players: event mode 3, the event begun, the players'
/// `hud_bits` cleared, player 1's units.
fn time_trial_start<G: Game>(e: &mut G) -> Result<(), G::Error> {
    e.set(Var::Mode, EventMode::TimeTrial.word());
    e.run(Call::BeginEvent)?;
    e.run(Call::ClearHudBits)?;
    e.run(Call::TakePlayer1Units)
}

/// The variables the two players' time trials clear (`Results.totals[0]`, `_BC`, `_A8`, `_AC`).
const CLEARED_TWO: [u32; 4] = [4, 5, 0, 1];
/// The three players' (`Results.totals[0]` .. `_C4`, then `_A8` .. `_B4`).
const CLEARED_THREE: [u32; 8] = [4, 5, 6, 7, 0, 1, 2, 3];

/// The two players' time trials' start (event kind `kind`).
fn time_trial_two_start<G: Game>(e: &mut G, kind: EventKind) -> Result<Course, G::Error> {
    time_trial_start(e)?;
    e.set(Var::PlayerCount, 2);
    e.set_event_kind(kind);
    e.set_event_type(EventType::TimeTrial);
    e.set_flag(Switch::EventLeft, false);
    for k in CLEARED_TWO {
        e.set(Var::Cleared(k), 0);
    }
    choose_cars(e, 2, true, &[])
}

/// `menu::time_trial_split`: two players on a split screen (event mode 4).
pub fn time_trial_split<G: Game>(e: &mut G) -> Result<(), G::Error> {
    if time_trial_two_start(e, EventKind::TimeTrialSplit)? == Course::Ends {
        return Ok(());
    }
    loop {
        e.set(Var::Current, 0);
        e.run(Call::ReadyPlayers)?;
        for k in 0..2 {
            e.set(Var::Current, k);
            e.run(Call::RepairCar)?;
        }
        times_2_3(e);
        if stage_chosen(e, Call::TimeTrialSelectStage)? == Course::Ends {
            break;
        }
        e.set(Var::ServiceDue, 1);
        e.run(Call::TimeTrialService)?;
        if split_race(e, RaceKind::TimeTrial)? {
            e.run(Call::TimeTrialResultsLoop)?;
            if e.yes() {
                break;
            }
            keep_bests(e, 2)?;
            e.set_flag(Switch::Entered, false);
            e.run(Call::ClearTimeTrialMarks)?;
            qualify(e, 0, 2)?;
        }
        if best_times(e)? == Course::Ends {
            break;
        }
        if review(e, Some(2), false)? == Course::Ends {
            break;
        }
    }
    end(e)
}

/// `menu::time_trial_two`: two players in turn (event mode 0x15).
pub fn time_trial_two<G: Game>(e: &mut G) -> Result<(), G::Error> {
    if time_trial_two_start(e, EventKind::TimeTrialTwo)? == Course::Ends {
        return Ok(());
    }
    loop {
        e.set(Var::Current, 0);
        e.run(Call::ReadyPlayers)?;
        repair_all(e)?;
        for (k, time) in [(2, TIME_2), (3, TIME_3)] {
            e.set(Var::Current, k);
            let current = e.get(Var::Current);
            e.set(Var::PlayerTime(current), time);
        }
        if stage_chosen(e, Call::TimeTrialSelectStage)? == Course::Ends {
            break;
        }
        e.set(Var::ServiceDue, 1);
        e.run(Call::TimeTrialService)?;
        if let Series::Raced { any_result } = race_series(e, 2, RaceKind::TimeTrial, false)? {
            // No result at all: the flow goes to player 1's qualifying.
            let first = if any_result {
                e.run(Call::TimeTrialResultsLoop)?;
                if e.yes() {
                    break;
                }
                keep_bests(e, 2)?;
                e.set_flag(Switch::Entered, false);
                e.run(Call::ClearTimeTrialMarks)?;
                0
            } else {
                1
            };
            qualify(e, first, 2)?;
            if best_times(e)? == Course::Ends {
                break;
            }
        }
        if review(e, Some(2), true)? == Course::Ends {
            break;
        }
    }
    end(e)
}

/// The three and four players' time trials' rounds after the car choices: `four` for
/// `menu::time_trial_four`'s differences (no current player 0 before `ready_players`, the
/// service's yes looked at, no stage handed, the review after the in-game options shown).
fn time_trial_rounds<G: Game>(e: &mut G, n: u32, four: bool) -> Result<(), G::Error> {
    loop {
        if !four {
            e.set(Var::Current, 0);
        }
        e.run(Call::ReadyPlayers)?;
        repair_all(e)?;
        times_2_3(e);
        if stage_chosen(e, Call::TimeTrialSelectStage)? == Course::Ends {
            return Ok(());
        }
        e.set(Var::ServiceDue, 1);
        e.run(Call::TimeTrialService)?;
        if four && e.yes() {
            return Ok(());
        }
        if let Series::Raced { any_result: true } = race_series(e, n, RaceKind::TimeTrial, false)? {
            e.run(Call::TimeTrialResultsLoop)?;
            if e.yes() {
                return Ok(());
            }
            keep_bests(e, n)?;
            e.set_flag(Switch::Entered, false);
            e.run(Call::ClearTimeTrialMarks)?;
            qualify(e, 0, n)?;
            if best_times(e)? == Course::Ends {
                return Ok(());
            }
        }
        if review(e, if four { None } else { Some(n) }, true)? == Course::Ends {
            return Ok(());
        }
    }
}

/// `menu::time_trial_three`: three players in turn (event mode 0x16).
pub fn time_trial_three<G: Game>(e: &mut G) -> Result<(), G::Error> {
    time_trial_start(e)?;
    e.set(Var::Round, 0);
    e.set(Var::PlayerCount, 3);
    e.set_event_kind(EventKind::TimeTrialThree);
    e.set_event_type(EventType::TimeTrial);
    e.set_flag(Switch::EventLeft, false);
    for k in CLEARED_THREE {
        e.set(Var::Cleared(k), 0);
    }
    if choose_cars(e, 3, true, &[1, 2])? == Course::Ends {
        return Ok(());
    }
    time_trial_rounds(e, 3, false)?;
    end(e)
}

/// `menu::time_trial_four`: four players in turn (event mode 0x17; nothing else cleared;
/// player 0's list made again before its car is taken).
pub fn time_trial_four<G: Game>(e: &mut G) -> Result<(), G::Error> {
    time_trial_start(e)?;
    e.set(Var::PlayerCount, 4);
    e.set_event_kind(EventKind::TimeTrialFour);
    e.set_event_type(EventType::TimeTrial);
    e.set_flag(Switch::EventLeft, false);
    if choose_cars(e, 4, true, &[0])? == Course::Ends {
        return Ok(());
    }
    time_trial_rounds(e, 4, true)?;
    end(e)
}

#[cfg(test)]
mod tests {
    use super::super::flow::Var;
    use super::super::flow::log::Log;
    use super::*;

    #[test]
    fn split_screen_repairs_both_cars() {
        // One stage, then the stage choice's yes.
        let mut log = Log::default().on("SelectStageLoop", vec![vec![], vec![(Var::Answer, 1)]]);
        single_rally_split(&mut log).unwrap();
        let race = log
            .steps
            .iter()
            .position(|s| s.starts_with("Race "))
            .unwrap();
        assert_eq!(
            log.steps[race - 6..race],
            [
                "PlayerEntry(0)=TakesPart",
                "Current=0",
                "RepairCar",
                "Current=1",
                "RepairCar",
                "Current=0"
            ]
        );
    }

    #[test]
    fn four_players_race_together() {
        // One stage, then the stage choice's yes; the race's results are all "none yet" (0).
        let mut log = Log::default().on("SelectStageLoop", vec![vec![], vec![(Var::Answer, 1)]]);
        single_rally_split_many(&mut log, 4).unwrap();
        // The four car choices, then every car repaired before the one race of all of them.
        assert_eq!(log.count("SelectCarLoop"), 4);
        assert!(log.has("PlayerCount=4"));
        assert!(log.has("EventMode=5"));
        assert_eq!(log.count("Race { next: false, kind: SingleRally }"), 1);
        let race = log
            .steps
            .iter()
            .position(|s| s.starts_with("Race "))
            .unwrap();
        let repairs = log.steps[..race]
            .iter()
            .rev()
            .take(9)
            .filter(|s| *s == "RepairCar")
            .count();
        assert_eq!(repairs, 4);
        assert!(single_rally_split_many(&mut Log::default(), 2).is_err());
    }

    #[test]
    fn car_choice_left() {
        let mut log = Log::default().on_switches(
            "SelectCarLoop",
            vec![vec![], vec![(Switch::LeftByKey, true)]],
        );
        time_trial_three(&mut log).unwrap();
        assert_eq!(log.count("SelectCarLoop"), 2);
        assert_eq!(log.count("CheatCarList"), 2);
        assert!(!log.has("Done=1"));
    }

    #[test]
    fn rally_rounds_and_end() {
        // A race left (-2) in the first round, then the stage choice's yes.
        let mut log = Log::default()
            .on_outcomes(
                "Race",
                vec![
                    vec![(0, RaceOutcome::Finished(5))],
                    vec![(0, RaceOutcome::Left)],
                ],
            )
            .on("SelectStageLoop", vec![vec![], vec![(Var::Answer, 1)]]);
        single_rally_three(&mut log).unwrap();
        assert_eq!(log.count("Race { next: true, kind: SingleRally }"), 2);
        assert!(log.has("ReloadFrontEnd"));
        assert!(!log.has("SingleRallyThreeFourResults"));
        assert!(log.has("Round=1"));
        assert_eq!(log.steps.last().unwrap(), "ShowInGameOptions");
    }

    #[test]
    fn time_trial_qualifying() {
        let mut log = Log::default()
            .with(Var::PlayerCount, 2)
            .on_outcomes("Race", vec![vec![(0, RaceOutcome::NoResult)]])
            .on("TimeTrialQualifies", vec![vec![(Var::Qualifies, 1)]])
            .on_switches(
                "TimeTrialSelectStage",
                vec![vec![], vec![(Switch::EventLeft, true)]],
            );
        time_trial_two(&mut log).unwrap();
        // All -1: only player 1's qualifying, without the player count.
        assert!(log.has("TimeTrialQualifies"));
        assert!(!log.has("TimeTrialResultsLoop"));
        assert!(log.has("EnterTimeTrialBest"));
        assert!(log.has("PlayerTime(3)=3602000"));
    }

    #[test]
    fn single_rally_refuses() {
        // The stage choice leaves a current player past the four.
        let mut log = Log::default()
            .with(Var::Cheats, 2)
            .on("SelectStageLoop", vec![vec![(Var::Current, 4)]]);
        assert!(single_rally(&mut log).is_err());
        assert!(log.has("CarList(Cheat)"));
    }
}
