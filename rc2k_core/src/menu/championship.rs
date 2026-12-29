//! The two championships' driver: a whole championship from its start or a saved game, section by
//! section and record by record of the record table, with the stages' races, results, services
//! and standings, to its finish. Its steps, on `flow::Game`; `a8` for the A8's differences.

use super::flow::{Call, Game, Var};
use super::leaving::Switch;
use super::modes::{ClassMode, EventMode};

/// The records' kinds (their first dword).
pub const STAGE: u32 = 0;
pub const SERVICE: u32 = 1;
pub const THE_END: u32 = 3;
pub const SECTION_END: u32 = 4;
pub const WELCOME: u32 = 5;

/// An unknown record kind: fatal error 0x8070DBA0 "Invalid Level Type" (the A8's
/// 0x8070DBA9 "Invalid Level Type(A8)").
pub(crate) fn invalid_level(a8: bool) -> (u32, &'static str) {
    if a8 {
        (0x8070_DBA9, "Invalid Level Type(A8)")
    } else {
        (0x8070_DBA0, "Invalid Level Type")
    }
}

/// Where the driver is.
enum At {
    Section,
    Record,
    Standings,
    RallyResults,
    Races,
    Finish,
    End,
}

/// The calls of `list` in order.
fn calls<G: Game>(e: &mut G, list: &[Call]) -> Result<(), G::Error> {
    for &c in list {
        e.run(c)?;
    }
    Ok(())
}

/// The calls of `list`, then whether a yes was given.
fn screens<G: Game>(e: &mut G, list: &[Call]) -> Result<bool, G::Error> {
    calls(e, list)?;
    Ok(e.yes())
}

/// A yes on a stage's screens: the times reset, on to the rally's results.
fn reset<G: Game>(e: &mut G) -> Result<At, G::Error> {
    e.set(Var::ResetTimes, 1);
    e.run(Call::ResetPlayerTimes)?;
    e.set(Var::Answer, 0);
    Ok(At::RallyResults)
}

/// `reset`, and the event does not go on (a yes after the stage's results).
fn stop<G: Game>(e: &mut G) -> Result<At, G::Error> {
    reset(e)?;
    e.set(Var::GoesOn, 0);
    Ok(At::RallyResults)
}

/// The rally's results after the overall standings (the A8 has only the class pass).
const OVERALL_RALLY: [Call; 3] = [
    Call::ClearStandingsA,
    Call::NumberAllA,
    Call::ShowOverallRallyResults,
];

/// What differs between the two championships, and where a game from a saved section starts.
#[derive(Clone, Copy)]
struct Course {
    a8: bool,
    /// The variable holding the section a saved game starts at (0: from the beginning).
    start_section: Var,
    /// What begins each section's event.
    next_section: Call,
    /// The one section a program's rally runs (the first championship's, for its field of
    /// drivers): no welcome, no saving, the host decides the best times, the review without a save item, and the
    /// end after the rally's own results (none of the season's standings pages).
    rally: Option<u32>,
    /// A program's series: every section of the championship's flow, each made of a rally of
    /// the series when it begins; no saving into the game's slots (the program keeps the state),
    /// the host decides the best times, and none of the game's best scores at the end (the mod's
    /// own instead).
    series: bool,
}

/// The whole championship. Ends with the in-game options shown with the values the entry had.
pub fn run<G: Game>(e: &mut G, a8: bool) -> Result<(), G::Error> {
    run_course(e, a8, None)
}

/// One rally of the first championship, the section `section` of its records, run as the
/// championship runs it (its stages and services, the results and the standings after each
/// stage) with the drivers a program gave, and told to the programs at its end.
pub fn run_rally<G: Game>(e: &mut G, section: u32) -> Result<(), G::Error> {
    run_course(e, false, Some(section))
}

/// A program's series: the first championship's flow from its welcome (or the saved point it goes
/// on from) to its end, each section being a rally of the series, with the drivers of the game.
pub fn run_series<G: Game>(e: &mut G) -> Result<(), G::Error> {
    run_flow(
        e,
        Course {
            rally: None,
            series: true,
            a8: false,
            start_section: Var::StartSection { a8: false },
            next_section: Call::BeginEvent,
        },
    )
}

fn run_course<G: Game>(e: &mut G, a8: bool, rally: Option<u32>) -> Result<(), G::Error> {
    let course = Course {
        rally,
        series: false,
        a8,
        start_section: Var::StartSection { a8 },
        next_section: if a8 {
            Call::ResetSingleEvent
        } else {
            Call::BeginEvent
        },
    };
    run_flow(e, course)
}

fn run_flow<G: Game>(e: &mut G, course: Course) -> Result<(), G::Error> {
    let rally = course.rally;
    let mut at = begin(e, course)?;
    loop {
        at = match at {
            At::Section => start_section(e, course)?,
            At::Record => next_record(e, course)?,
            At::Standings => standings(e, course)?,
            At::RallyResults => rally_results(e, course)?,
            At::Races => races(e, course)?,
            At::Finish => finish(e, course)?,
            At::End => {
                if rally.is_some() || course.series {
                    e.run(Call::RallyOver)?;
                }
                return e.run(Call::ShowInGameOptions);
            }
        };
    }
}

/// The set-up: a new game's drivers and results cleared (a continued game keeps them), the mode,
/// the welcome screen; the first place to go to.
fn begin<G: Game>(e: &mut G, course: Course) -> Result<At, G::Error> {
    let Course {
        a8, start_section, ..
    } = course;
    if e.get(Var::Continuing) == 1 {
        e.set(Var::StagesDone, 2);
    }
    e.set(Var::ResetTimes, 0);
    if e.get(Var::Continuing) != 1 {
        calls(
            e,
            &[
                Call::BeginEvent,
                Call::ShuffleDrivers,
                Call::ClearResultSlots,
                Call::ResetDrivers,
                Call::ResetDriverCondition,
            ],
        )?;
        if course.rally.is_some() {
            e.run(Call::InstallField)?;
        } else if !course.series && !a8 {
            e.run(Call::BorrowDrivers)?;
        }
        if a8 {
            e.run(Call::ClearHudBits)?;
            e.set(Var::Services, 0);
        } else {
            e.set(Var::Services, 0);
            e.run(Call::ClearHudBits)?;
        }
    }
    e.run(Call::TakePlayer1Units)?;
    e.run(Call::HideAllInGameOptions)?;
    e.set(Var::Answer, 0);
    e.set_flag(Switch::LeaveScreen, false);
    e.set_flag(Switch::EventLeft, false);
    let (event_mode, class_mode) = if a8 {
        (EventMode::A8, ClassMode::A8)
    } else {
        (EventMode::Championship, ClassMode::Championship)
    };
    e.set(Var::Mode, event_mode.word());
    e.set(Var::ModeAB40, class_mode.word());
    if let Some(section) = course.rally {
        e.set(Var::Section, section);
        e.run(Call::StopStream)?;
        e.set(Var::Continuing, 0);
        return Ok(At::Section);
    }
    if e.get(start_section) == 0 {
        let welcome = if e.get(Var::Mode) == EventMode::Championship.word() {
            Call::ChampionshipWelcome
        } else {
            Call::A8Welcome
        };
        e.run(welcome)?;
    }
    e.run(Call::StopStream)?;
    Ok(if e.yes() {
        At::End
    } else {
        if !a8 {
            e.set(Var::Continuing, 0);
        }
        At::Section
    })
}

/// A section begins: its counters cleared, the section chosen from the saved game's; in a series
/// its rally's records are made.
fn start_section<G: Game>(e: &mut G, course: Course) -> Result<At, G::Error> {
    e.set_flag(Switch::EscapePressed, false);
    for v in [Var::ServiceTime, Var::ServiceDue, Var::TheEnd] {
        e.set(v, 0);
    }
    e.set(Var::GoesOn, 1);
    e.set(Var::ResetTimes, 0);
    let given = e.get(course.start_section);
    if given != 0 {
        let section = e.get(course.start_section).wrapping_sub(1);
        e.set(Var::Section, section);
    }
    if course.series {
        e.run(Call::SeriesSection)?;
    }
    Ok(At::Record)
}

/// The record at the section's index: a stage goes to its screens, a service is noted, a
/// section's end goes to the standings, an unknown kind is a fatal error.
fn next_record<G: Game>(e: &mut G, course: Course) -> Result<At, G::Error> {
    e.set_flag(Switch::RallyDone, false);
    let section = e.get(Var::Section);
    let index = e.get(Var::Index);
    e.run(Call::FindRecord { section, index })?;
    Ok(match e.get(Var::Record(0)) {
        THE_END => {
            e.set(Var::TheEnd, 1);
            At::Standings
        }
        WELCOME => {
            e.inc(Var::Index);
            e.run(course.next_section)?;
            e.run(Call::WelcomeLoop)?;
            if e.yes() { At::End } else { At::Record }
        }
        SECTION_END => At::Standings,
        SERVICE => {
            e.set(Var::ServiceDue, 1);
            let time = e.get(Var::Record(0x14));
            e.set(Var::ServiceTime, time);
            e.set(Var::CpuSpreadFirst, 1);
            e.set(Var::ServiceNext, 1);
            e.inc(Var::Services);
            e.inc(Var::Index);
            At::Record
        }
        STAGE => stage_screens(e)?,
        _ => {
            let (code, message) = invalid_level(course.a8);
            return Err(e.fatal(code, message));
        }
    })
}

/// A stage's screens before its races; a yes on any of them resets the times.
fn stage_screens<G: Game>(e: &mut G) -> Result<At, G::Error> {
    for screen in [
        Call::RallyStagesLoop,
        Call::NextStageLoop,
        Call::ServicePass,
    ] {
        e.run(screen)?;
        if e.yes() {
            return reset(e);
        }
    }
    Ok(if e.get(Var::GoesOn) == 1 {
        At::Races
    } else {
        At::RallyResults
    })
}

/// The standings after a section: the stage points, the class and (not the A8) the overall
/// standings, then the next section or the finish. A program's rally ends before them: its last
/// word is its own rally results, shown after its last stage; the season's pages are the game's.
fn standings<G: Game>(e: &mut G, course: Course) -> Result<At, G::Error> {
    if course.rally.is_some() {
        return Ok(At::End);
    }
    if course.series {
        e.run(Call::SeriesRallyOver)?;
    }
    let Course {
        a8,
        start_section,
        next_section,
        ..
    } = course;
    if screens(
        e,
        &[
            Call::StandingsBFromAll,
            Call::SortBByFigure,
            Call::AwardStagePoints,
            Call::SortBByFigure,
            Call::SortBByPoints,
            Call::ClassChampionshipPass,
        ],
    )? {
        return Ok(At::End);
    }
    if e.get(start_section) != 0 {
        e.set(Var::TheEnd, 1);
        return Ok(At::Finish);
    }
    if !a8
        && screens(
            e,
            &[
                Call::SortBByFigure,
                Call::AwardOverallPoints,
                Call::ClearStandingsB,
                Call::SortBByFigure,
                Call::SortBByScore,
                Call::NumberAllB,
                Call::ShowChampionshipStandings,
            ],
        )?
    {
        return Ok(At::End);
    }
    if e.get(Var::TheEnd) == 1 {
        return Ok(At::Finish);
    }
    if screens(e, &[Call::SectionFinish])? {
        return Ok(At::End);
    }
    // The section's end offers saving whatever the saving switch says.
    e.run(Call::AutoSaveProgress)?;
    e.run(Call::ChampionshipStandingsReview)?;
    e.set(Var::ResetTimes, 0);
    e.set(Var::GoesOn, 1);
    if e.yes() || e.flag(Switch::AskLeave) || e.flag(Switch::EscapePressed) {
        return Ok(At::End);
    }
    e.inc(Var::Section);
    e.set(Var::Index, 0);
    e.run(next_section)?;
    Ok(At::Section)
}

/// The rally's results: the section's records walked, the class pass and (not the A8) the
/// overall results.
fn rally_results<G: Game>(e: &mut G, course: Course) -> Result<At, G::Error> {
    e.set_flag(Switch::RallyDone, true);
    e.set_flag(Switch::EventLeft, false);
    e.set_flag(Switch::LeaveScreen, false);
    e.set_flag(Switch::LeftByKey, false);
    e.set(Var::GoesOn, 0);
    if screens(
        e,
        &[
            Call::WalkSectionRecords,
            Call::StandingsAFromAll,
            Call::ClassRallyResultsPass,
        ],
    )? {
        return Ok(At::End);
    }
    if !course.a8 && screens(e, &OVERALL_RALLY)? {
        return Ok(At::End);
    }
    Ok(At::Standings)
}

/// The stage's races and the screens after them (results, rally results when it was the last
/// stage, best times, inspection and the review), then on to the next record.
fn races<G: Game>(e: &mut G, course: Course) -> Result<At, G::Error> {
    let a8 = course.a8;
    if !a8 && e.get(Var::ResetTimes) == 1 {
        return Ok(At::RallyResults);
    }
    e.run(Call::RunEventRaces)?;
    if e.get(Var::GoesOn) == 0 {
        return Ok(At::RallyResults);
    }
    if screens(
        e,
        &[
            Call::AddPlayerTimes,
            Call::StandingsAFromAll,
            Call::ClassStageResultsPass,
        ],
    )? {
        return reset(e);
    }
    if !a8
        && screens(
            e,
            &[
                Call::ClearStandingsA,
                Call::NumberAllA,
                Call::ShowOverallStageResults,
            ],
        )?
    {
        return reset(e);
    }
    if e.get(Var::StagesDone) as i32 >= 1 {
        let next = e.next_record_kind()?;
        if next == THE_END || next == SECTION_END {
            e.set_flag(Switch::RallyDone, true);
        }
        if screens(e, &[Call::StandingsAFromAll, Call::ClassRallyResultsPass])? {
            return stop(e);
        }
        if !a8 && screens(e, &OVERALL_RALLY)? {
            return stop(e);
        }
    }
    // A program's rally takes these steps too: the host keeps its times out of the game's
    // records, and enters them in a mod rally's own.
    e.run(Call::KeepRecordBest)?;
    e.run(Call::RecordEntriesPass)?;
    if e.flag(Switch::Entered) && screens(e, &[Call::BestTimesLoop])? {
        return stop(e);
    }
    let reviewed = match e.next_record_kind()? {
        THE_END => false,
        SECTION_END => return Ok(At::Standings),
        SERVICE => {
            e.set(Var::CpuSpreadFirst, 1);
            e.set(Var::ServiceNext, 1);
            true
        }
        _ => {
            e.set(Var::ServiceNext, 0);
            if screens(e, &[Call::InspectionPass])? {
                return stop(e);
            }
            if e.get(Var::GoesOn) == 0 {
                return Ok(At::RallyResults);
            }
            true
        }
    };
    if reviewed {
        // A program's rally is not saved: its field is not the game's drivers.
        let review = if course.rally.is_some() {
            Call::ChampionshipRacesReview
        } else {
            stage_review(e.get(Var::ReviewKind), e.get(Var::ServiceNext))
        };
        // Only the service review has the save item: the stage's other review offers none.
        if review == Call::ChampionshipServiceReview {
            e.run(Call::AutoSaveProgress)?;
        }
        e.run(review)?;
        if e.yes() || e.flag(Switch::EscapePressed) || e.flag(Switch::AskLeave) {
            return Ok(At::End);
        }
    }
    e.inc(Var::Index);
    e.inc(Var::StagesDone);
    if !a8 {
        e.set(Var::Services, 0);
    }
    Ok(At::Record)
}

/// The review after a stage: the one with the save item (the "saving after every stage" switch
/// on, or a service next), else the one without.
fn stage_review(saving_every_stage: u32, service_next: u32) -> Call {
    if saving_every_stage != 0 || service_next == 1 {
        Call::ChampionshipServiceReview
    } else {
        Call::ChampionshipRacesReview
    }
}

/// The finish: the championship's final screens and score tables (not for a game started from a
/// saved section), then the end review.
fn finish<G: Game>(e: &mut G, course: Course) -> Result<At, G::Error> {
    if e.get(course.start_section) == 0 {
        if screens(e, &[Call::ChampionshipFinish])? {
            return Ok(At::End);
        }
        // A series keeps none of the game's records (its best scores are its own
        // championship's): its points go into the mod's own best scores, shown as the game
        // shows its own, the classes' pages then the overall's.
        if course.series {
            if screens(e, &[Call::SeriesBestScores])? {
                return Ok(At::End);
            }
            e.run(Call::SeriesOverallScores)?;
            e.run(Call::ChampionshipEndReview)?;
            return Ok(At::End);
        }
        if screens(e, &[Call::ClearScoreMarks, Call::BestClassScores])? {
            return Ok(At::End);
        }
        if !course.a8 {
            e.run(Call::BestOverallScores)?;
        }
    }
    e.run(Call::ChampionshipEndReview)?;
    Ok(At::End)
}

#[cfg(test)]
mod tests {
    use super::super::flow::Var;
    use super::super::flow::log::Log;
    use super::super::flow::log::Said;
    use super::*;

    #[test]
    fn welcome_yes_ends() {
        let mut log = Log::default().on("ChampionshipWelcome", vec![vec![(Var::Answer, 1)]]);
        run(&mut log, false).unwrap();
        assert_eq!(log.steps.last().unwrap(), "ShowInGameOptions");
        assert!(!log.has("Continuing=0"));
    }

    /// The review that offers saving is preceded by the championship's auto-save, and the end,
    /// which offers none, is not.
    #[test]
    fn a_review_is_preceded_by_the_auto_save() {
        let mut log = Log::default()
            .with(Var::StagesDone, 1)
            .on(
                "FindRecord",
                vec![
                    vec![(Var::Record(0), STAGE)],
                    vec![(Var::Record(0), THE_END)],
                ],
            )
            .reply(
                "NextRecordKind",
                vec![
                    Said::Kind(SERVICE),
                    Said::Kind(SERVICE),
                    Said::Kind(THE_END),
                ],
            );
        run(&mut log, false).unwrap();
        let at = |step: &str| log.steps.iter().position(|s| s == step);
        let (save, review) = (at("AutoSaveProgress"), at("ChampionshipServiceReview"));
        assert!(save.is_some() && review.is_some());
        assert_eq!(save.map(|n| n + 1), review);
    }

    /// The auto-save is where the game offers saving: before a service or, with "saving after
    /// every stage" on, at every stage's review; with it off the stage's review has no save item.
    #[test]
    fn the_review_with_a_save_item_follows_the_switch_or_a_service() {
        assert_eq!(stage_review(0, 0), Call::ChampionshipRacesReview);
        assert_eq!(stage_review(1, 0), Call::ChampionshipServiceReview);
        assert_eq!(stage_review(0, 1), Call::ChampionshipServiceReview);
        let steps_with = |every_stage: u32| {
            let mut log = Log::default()
                .with(Var::StagesDone, 1)
                .with(Var::ReviewKind, every_stage)
                .on(
                    "FindRecord",
                    vec![
                        vec![(Var::Record(0), STAGE)],
                        vec![(Var::Record(0), THE_END)],
                    ],
                )
                .reply(
                    "NextRecordKind",
                    vec![Said::Kind(STAGE), Said::Kind(STAGE), Said::Kind(THE_END)],
                );
            run(&mut log, false).unwrap();
            log
        };
        assert!(!steps_with(0).has("AutoSaveProgress"));
        assert!(steps_with(1).has("AutoSaveProgress"));
    }

    /// A program's rally: the field's drivers installed after the new game's set-up, no welcome,
    /// no save, the host decides the best times, the review without a save item, the section and nothing after the
    /// standings, and the programs told before the options come back.
    #[test]
    fn a_programs_rally_is_one_section_with_no_saving_and_no_records() {
        let mut log = Log::default()
            .with(Var::StagesDone, 1)
            .on(
                "FindRecord",
                vec![
                    vec![(Var::Record(0), STAGE)],
                    vec![(Var::Record(0), SECTION_END)],
                ],
            )
            .reply(
                "NextRecordKind",
                vec![
                    Said::Kind(SERVICE),
                    Said::Kind(SERVICE),
                    Said::Kind(SECTION_END),
                ],
            );
        run_rally(&mut log, 3).unwrap();
        let at = |step: &str| log.steps.iter().position(|s| s == step);
        assert!(log.has("Section=3"));
        assert!(log.has("InstallField") && at("InstallField") > at("ResetDriverCondition"));
        for absent in [
            "ChampionshipWelcome",
            "AutoSaveProgress",
            "ChampionshipServiceReview",
            "SectionFinish",
            "ChampionshipFinish",
            "BestOverallScores",
            // The season's pages: the class and the overall championship standings.
            "StandingsBFromAll",
            "ClassChampionshipPass",
            "AwardOverallPoints",
            "ShowChampionshipStandings",
            "ChampionshipStandingsReview",
        ] {
            assert!(!log.has(absent), "{absent}");
        }
        assert!(log.has("RunEventRaces") && log.has("ChampionshipRacesReview"));
        let (over, options) = (at("RallyOver"), at("ShowInGameOptions"));
        assert!(over.is_some() && over < options);
        assert_eq!(log.steps.last().unwrap(), "ShowInGameOptions");
        // The game's own championship never calls the rally's steps.
        let mut own = Log::default().on("ChampionshipWelcome", vec![vec![(Var::Answer, 1)]]);
        run(&mut own, false).unwrap();
        assert!(!own.has("InstallField") && !own.has("RallyOver"));
    }

    /// A program's series: the welcome, every section's rally made as the section begins, the
    /// series told of each rally's end before its standings, the save before a service, the
    /// season's pages and the finish, but none of the game's best scores (the mod's own after the
    /// finish); the series told at the end.
    #[test]
    fn a_series_runs_the_whole_flow_with_its_own_sections_and_no_best_scores() {
        let mut log = Log::default()
            .with(Var::StagesDone, 1)
            .on(
                "FindRecord",
                vec![
                    vec![(Var::Record(0), STAGE)],
                    vec![(Var::Record(0), THE_END)],
                ],
            )
            .reply(
                "NextRecordKind",
                vec![
                    Said::Kind(SERVICE),
                    Said::Kind(SERVICE),
                    Said::Kind(THE_END),
                ],
            );
        run_series(&mut log).unwrap();
        let at = |step: &str| log.steps.iter().position(|s| s.starts_with(step));
        for present in [
            "ChampionshipWelcome",
            "SeriesSection",
            "AutoSaveProgress",
            "ChampionshipServiceReview",
            "SeriesRallyOver",
            "AwardStagePoints",
            "ShowChampionshipStandings",
            "ChampionshipFinish",
            "SeriesBestScores",
            "ChampionshipEndReview",
            "RallyOver",
        ] {
            assert!(log.has(present), "{present}");
        }
        for absent in ["InstallField", "BestClassScores", "BestOverallScores"] {
            assert!(!log.has(absent), "{absent}");
        }
        assert!(at("SeriesSection") < at("FindRecord"));
        assert!(at("SeriesRallyOver") < at("AwardStagePoints"));
        assert!(at("RallyOver") < at("ShowInGameOptions"));
        assert!(at("ChampionshipFinish") < at("SeriesBestScores"));
        assert!(at("SeriesBestScores") < at("SeriesOverallScores"));
        assert!(at("SeriesOverallScores") < at("ChampionshipEndReview"));
    }

    /// A yes to leaving on a page of the series' class best scores ends the series there, as on
    /// the game's own: no overall page, no end review.
    #[test]
    fn a_yes_on_the_series_class_scores_ends_it_there() {
        let mut log = Log::default()
            .with(Var::StagesDone, 1)
            .on("FindRecord", vec![vec![(Var::Record(0), THE_END)]])
            .on("SeriesBestScores", vec![vec![(Var::Answer, 1)]])
            .reply("NextRecordKind", vec![Said::Kind(THE_END)]);
        run_series(&mut log).unwrap();
        assert!(log.has("SeriesBestScores"));
        assert!(!log.has("SeriesOverallScores"));
        assert!(!log.has("ChampionshipEndReview"));
        assert!(log.has("RallyOver"));
    }

    #[test]
    fn stage_then_end() {
        // Record 0 a stage, the next an end (the log's records all read 0 but for the
        // kind written by FindRecord's script).
        let mut log = Log::default()
            .with(Var::StagesDone, 1)
            .on(
                "FindRecord",
                vec![
                    vec![(Var::Record(0), STAGE)],
                    vec![(Var::Record(0), THE_END)],
                ],
            )
            .reply(
                "NextRecordKind",
                vec![Said::Kind(THE_END), Said::Kind(THE_END)],
            );
        run(&mut log, false).unwrap();
        assert!(log.has("RunEventRaces"));
        assert!(log.has("RallyDone=1"));
        assert!(log.has("ChampionshipFinish"));
        assert!(log.has("BestOverallScores"));
        assert!(log.has("StagesDone=2"));
        assert!(log.has("Services=0"));
        assert!(!log.has("AutoSaveProgress"));

        let mut log = Log::default()
            .with(Var::StartSection { a8: true }, 3)
            .on("FindRecord", vec![vec![(Var::Record(0), 7)]]);
        assert_eq!(
            run(&mut log, true),
            Err(crate::Invalid("Invalid Level Type(A8)"))
        );
        assert!(log.has("Section=2"));
        assert!(!log.has("A8Welcome"));
    }
}
