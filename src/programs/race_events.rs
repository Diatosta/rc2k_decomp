//! The race events the programs are told of (`race.started`, `stage.finished`, `race.finished`,
//! `rally.finished`): the input is made from what the game holds as the event happens, each
//! program of a mod in force that registered for the event is called once, and its answer, a
//! notice at most, is shown. The events are not input to a race or a replay: nothing a program
//! says here reaches the race, and a race that has ended is the same whatever the programs did.
//!
//! The token is the one the program gave `StartRace`; every program that registered gets it, so
//! a program tells its own races by the token it chose (0 is a race of the game's menus).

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

/// Calls every program in force that registered for `event` with `input`.
fn deliver(o: Owners<'static>, event: Event, input: &[u8]) {
    for (mod_id, mod_name) in super::menus::programs_in_force() {
        let result = super::session::call(
            o,
            &mod_id,
            &EventCall {
                event,
                param: Param::None,
                input,
                context: super::menus::context(),
                menu_state: None,
            },
        );
        if let CallResult::Reply(Decoded::Action(action)) = result {
            notice(&mod_id, &mod_name, event, action);
        }
    }
}

/// The notice an event's answer is: a message, or a page of the program's to show when the player
/// is back on the program's pages (`pages::ask_to_show`). Any other verb is refused.
fn notice(mod_id: &str, mod_name: &str, event: Event, action: Action) {
    match action {
        Action::Nothing => {}
        Action::ShowMessage { text, .. } => {
            crate::error_dialog::notice(&format!("{mod_name}: {text}"));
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
    match (StartedIn { token }).block() {
        Ok(input) => deliver(o, Event::RaceStarted, &input),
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
    let results = match results_of(token, cars) {
        Ok(results) => results,
        Err(why) => {
            log(&format!("the race's results cannot be told: {why}"));
            return;
        }
    };
    let input = match (ResultsIn { results }).block() {
        Ok(input) => input,
        Err(e) => {
            log(&format!("results input: {e}"));
            return;
        }
    };
    deliver(o, Event::StageFinished, &input);
    if ended == Ended::Race {
        deliver(o, Event::RaceFinished, &input);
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
    let results = match results_of(super::race_setup::token(), &cars) {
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
        Ok(input) => deliver(o, Event::RallyFinished, &input),
        Err(e) => log(&format!("rally results input: {e}")),
    }
}
