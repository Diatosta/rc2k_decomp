//! The race events the programs are told of (`race.started`, `stage.finished`, `race.finished`,
//! `rally.finished`): the input is made from what the game holds as the event happens, each
//! program of a mod in force that registered for the event is called once, and its answer, a
//! notice at most, is shown. The events are not input to a race or a replay: nothing a program
//! says here reaches the race, and a race that has ended is the same whatever the programs did.
//!
//! The token is the one the program gave `StartRace` (0 is a race of the game's menus). A program
//! is told of the races it started; one that registered for all races (`Param::AllRaces`) is
//! told of every race, the menus', other mods' and championships' too.

use super::interface::{CallResult, EventCall};
use crate::owners::Owners;
use rc2k_core::programs::interface::reply::Decoded;
use rc2k_core::programs::race_events::{CarEnd, results_of};
use rc2k_program::action::Action;
use rc2k_program::event::Event;
use rc2k_program::registration::Param;
use rc2k_program::results::{ResultsIn, StartedIn};

fn log(text: &str) {
    crate::program_log::log(&format!("mods: race events: {text}"));
}

/// The answer of a program to a race event: its handler for all races if it has one, else its
/// handler for its own races when the race is one of those, else nothing (`NoHandler`).
fn answer_of(own_race: bool, mut call: impl FnMut(Param) -> CallResult) -> CallResult {
    match call(Param::AllRaces) {
        CallResult::NoHandler if own_race => call(Param::None),
        other => other,
    }
}

/// Calls every program in force that is to be told of the race (see the module's text) with
/// `input`; `owner` is the mod whose program started the race, if one did.
fn deliver(o: Owners<'static>, event: Event, owner: Option<&str>, input: &[u8]) {
    for (mod_id, mod_name) in super::menus::programs_in_force() {
        let result = answer_of(owner == Some(mod_id.as_str()), |param| {
            super::session::call(
                o,
                &mod_id,
                &EventCall {
                    event,
                    param,
                    input,
                    context: super::menus::context(),
                    menu_state: None,
                },
            )
        });
        if let CallResult::Reply(Decoded::Action(action)) = result {
            notice(&mod_id, &mod_name, event, action);
        }
    }
}

/// Tells `event` to every program in force that asked to be told of all races, but the program
/// of the mod `but`, which was asked already: each answer, a notice at most, is shown.
pub(crate) fn tell_the_others(o: Owners<'static>, event: Event, but: &str, input: &[u8]) {
    for (mod_id, mod_name) in super::menus::programs_in_force() {
        if mod_id == but {
            continue;
        }
        let result = answer_of(false, |param| {
            super::session::call(
                o,
                &mod_id,
                &EventCall {
                    event,
                    param,
                    input,
                    context: super::menus::context(),
                    menu_state: None,
                },
            )
        });
        if let CallResult::Reply(Decoded::Action(action)) = result {
            notice(&mod_id, &mod_name, event, action);
        }
    }
}

/// Shows the notice the program of the mod `mod_id` answered `event` with (`notice`).
pub(crate) fn show_notice(mod_id: &str, mod_name: &str, event: Event, action: Action) {
    notice(mod_id, mod_name, event, action);
}

/// The answer of the program of mod `mod_id`, the one that started the race, to `event`: it is
/// asked first, and its answer decides what the game does.
pub(crate) fn ask_owner(
    o: Owners<'static>,
    event: Event,
    mod_id: &str,
    input: &[u8],
) -> CallResult {
    answer_of(true, |param| {
        super::session::call(
            o,
            mod_id,
            &EventCall {
                event,
                param,
                input,
                context: super::menus::context(),
                menu_state: None,
            },
        )
    })
}

/// The notice an event's answer is: a message, or a page of the program's to show when the player
/// is back on the program's pages (`pages::ask_to_show`). Any other verb is refused.
fn notice(mod_id: &str, mod_name: &str, event: Event, action: Action) {
    match action {
        Action::Nothing => {}
        Action::ShowMessage { text, .. } => {
            crate::notices::notice(&format!("{mod_name}: {text}"));
        }
        Action::OpenPage(page) => super::pages::ask_to_show(mod_id, page),
        other => {
            let why = format!(
                "asked for {:?} after {}, which a notice cannot do yet",
                other.verb(),
                event.name()
            );
            log(&format!("{mod_id}: {why}"));
            super::session::refuse(mod_id, &why);
        }
    }
}

/// A race is about to start: `race.started` with the token of the race (0 when the game's menus
/// started it).
pub(crate) fn race_started(o: Owners<'static>) {
    // A page asked for after an earlier race is not for this one's end.
    super::pages::forget_asked();
    let token = super::race_setup::token();
    let in_rally = super::race_setup::in_rally();
    let started = StartedIn {
        token,
        stage: in_rally.stage,
        stages: in_rally.stages,
    };
    match started.block() {
        Ok(input) => deliver(
            o,
            Event::RaceStarted,
            super::race_setup::owner().as_deref(),
            &input,
        ),
        Err(e) => log(&format!("race.started input: {e}")),
    }
}

/// What kind of event a finished race is for the programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ended {
    /// A stage of a rally or a championship: `stage.finished` only.
    Stage,
    /// A race that is the whole event (a single stage, a time trial, an arcade level):
    /// `stage.finished` and `race.finished`.
    Race,
}

/// The race is over: the cars' ends are told as `stage.finished`, and, for a race that is the
/// whole event, as `race.finished` too. A set of cars that cannot be told (none, or too many)
/// is logged, not guessed at.
pub(crate) fn race_ended(o: Owners<'static>, ended: Ended, cars: &[CarEnd]) {
    let token = super::race_setup::token();
    let results = match results_of(
        token,
        cars,
        &super::race_setup::field_times(),
        super::race_setup::in_rally(),
    ) {
        Ok(results) => results,
        Err(why) => {
            log(&format!("the race's results cannot be told: {why}"));
            return;
        }
    };
    if let Some(player) = results.cars.first() {
        let gauges = std::array::from_fn(|n| player.damage.get(n).copied().unwrap_or(0));
        super::race_setup::stage_ended(results.outcome, player.retirement, gauges);
    }
    let input = match (ResultsIn { results }).block() {
        Ok(input) => input,
        Err(e) => {
            log(&format!("results input: {e}"));
            return;
        }
    };
    let owner = super::race_setup::owner();
    deliver(o, Event::StageFinished, owner.as_deref(), &input);
    if ended == Ended::Race {
        deliver(o, Event::RaceFinished, owner.as_deref(), &input);
    }
}

/// A championship's last race is run: `rally.finished`, with the players that took part, each
/// with the time it has over the rally (in the rally's total). The championship's standings
/// are not told: a position is 0 there, and so are the gauges (the car is repaired between the
/// rally's stages).
pub(crate) fn rally_ended(o: Owners<'static>) {
    use rc2k_core::menu::player::Participation;
    let cars: Vec<CarEnd> = (0..4)
        .map(|n| crate::menu::standings::player(&o.data.slots, n).get())
        .filter(|p| p.participation() == Participation::TakesPart)
        .map(|p| CarEnd {
            outcome: rc2k_core::race::outcome::RaceOutcome::CROSSED_THE_LINE,
            broken: false,
            time: p.total,
            splits: Vec::new(),
            gauges: [0; rc2k_program::limits::DAMAGE_GAUGES],
        })
        .collect();
    if cars.is_empty() {
        return;
    }
    let results = match results_of(
        super::race_setup::token(),
        &cars,
        &[],
        rc2k_core::programs::race_events::InRally::default(),
    ) {
        Ok(mut results) => {
            // Several players' times are one rally's: the places are the championship's, not
            // these cars'.
            for car in &mut results.cars {
                car.position = 0;
            }
            results
        }
        Err(why) => {
            log(&format!("the rally's results cannot be told: {why}"));
            return;
        }
    };
    match (ResultsIn { results }).block() {
        Ok(input) => deliver(
            o,
            Event::RallyFinished,
            super::race_setup::owner().as_deref(),
            &input,
        ),
        Err(e) => log(&format!("rally results input: {e}")),
    }
}

/// A program's whole rally is over: `rally.finished` with how it ended for the player (its place
/// by the rally's total among the field's `rival_totals`, or why it did not end), to the program
/// that started it and the programs told of every race.
pub(crate) fn program_rally_ended(o: Owners<'static>, total: u32, rival_totals: &[u32]) {
    use rc2k_core::programs::race_events::{RallyEnd, rally_results_of};
    let Some(progress) = super::race_setup::rally_progress() else {
        return;
    };
    let (outcome, retirement, gauges) = progress.last.map_or(
        (
            rc2k_program::results::Outcome::Quit,
            0,
            [0; rc2k_program::limits::DAMAGE_GAUGES],
        ),
        |last| (last.outcome, last.retirement, last.gauges),
    );
    let end = RallyEnd {
        finished: u8::try_from(progress.finished).unwrap_or(u8::MAX),
        stages: u8::try_from(progress.stages).unwrap_or(u8::MAX),
        last: (outcome, retirement),
        total,
        gauges,
    };
    let results = rally_results_of(super::race_setup::rally_token(), end, rival_totals);
    match (ResultsIn { results }).block() {
        Ok(input) => deliver(
            o,
            Event::RallyFinished,
            super::race_setup::rally_owner().as_deref(),
            &input,
        ),
        Err(e) => log(&format!("rally results input: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answers(own_race: bool, all: bool, own: bool) -> (CallResult, Vec<&'static str>) {
        let mut asked = Vec::new();
        let result = answer_of(own_race, |param| match param {
            Param::AllRaces if all => {
                asked.push("all");
                CallResult::Reply(Decoded::Nothing)
            }
            Param::None if own => {
                asked.push("own");
                CallResult::Reply(Decoded::Nothing)
            }
            _ => CallResult::NoHandler,
        });
        (result, asked)
    }

    #[test]
    fn a_program_is_told_of_its_own_races_and_a_program_asking_for_all_of_every_race() {
        let told = || CallResult::Reply(Decoded::Nothing);
        // Registered for its own races: its race, not another's.
        assert_eq!(answers(true, false, true), (told(), vec!["own"]));
        assert_eq!(
            answers(false, false, true),
            (CallResult::NoHandler, Vec::new())
        );
        // Registered for all races: every race, once, and its own handler is not also called.
        assert_eq!(answers(false, true, false), (told(), vec!["all"]));
        assert_eq!(answers(true, true, false), (told(), vec!["all"]));
        // No handler: not told.
        assert_eq!(
            answers(true, false, false),
            (CallResult::NoHandler, Vec::new())
        );
    }

    /// A race's start and end are the only places a program is told of a race: opening, playing and
    /// closing a replay call no event (a replay plays as it was made, whatever programs are in force).
    #[test]
    fn only_a_race_that_starts_and_ends_tells_the_programs_and_a_replay_tells_none() {
        for (file, source) in [
            (
                "open_viewed_replay.rs",
                include_str!("../race/open_viewed_replay.rs"),
            ),
            (
                "close_viewed_replay.rs",
                include_str!("../race/close_viewed_replay.rs"),
            ),
            (
                "replay_v2_cars.rs",
                include_str!("../race/replay_v2_cars.rs"),
            ),
        ] {
            assert!(!source.contains("race_events"), "{file} tells the programs");
        }
        let single_rally = include_str!("../race/single_rally.rs");
        for call in ["race_events::race_started", "race_events::race_ended"] {
            assert!(single_rally.contains(call), "{call}");
        }
    }
}
