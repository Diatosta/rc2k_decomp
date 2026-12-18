//! The program of the mod `championship_sample`: a championship of the mod's own rallies, run as
//! the game runs its own championship, on the game's own screens.
//!
//! How the game and this program work together:
//!
//! 1. The game calls [`init`] once. `init` answers with the program's handlers.
//! 2. The rally modes menu asks [`rally_modes_entries`] for its entry: "Sample championship", or
//!    "Continue (name n/3)" when a championship is in progress. The mod's own page of the Mods list
//!    asks [`mods_page_entries`]: "New championship", and "Continue" and "Forget" for each player
//!    with a championship in progress.
//! 3. The player picks one ([`entry_picked`]). A new championship opens the game's car choice
//!    with the cars of the file's `player_class`; [`car_picked`] is told the car chosen and
//!    starts the championship. A championship in progress starts at once, from its kept state.
//! 4. The game runs the championship: the welcome, each rally with its stages and services, the
//!    results, the championship tables, the finish. Wherever the game's championship would save,
//!    it gives [`series_progress`] the state to keep.
//! 5. When the championship is over, [`rally_finished`] is told how it ended: a finished
//!    championship is let go, one the player left stays to be continued.
//!
//! The other files: `championship` reads the championship's file, `programs/championship.toml`,
//! and makes the series the game runs of it; `saved` keeps the championships in progress in the
//! program's store.
//!
//! A text that begins with `text:` is a key of the mod's language files,
//! `mods/championship_sample/lang/en.toml` (English) and `lang/pt.toml` (Portuguese). Figures
//! after `|`s go into the words' `{0}`, `{1}`.
#![deny(unsafe_code)]

mod championship;
mod saved;

use rc2k_program::action::{Action, CourseRef, MessageKind, Mode, PlayerSpec, StartSpec};
use rc2k_program::guest::{self, Failure};
use rc2k_program::handlers::{Handlers, Races};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
use rc2k_program::picker::{CarOffer, CarPickedIn, CarPicker};
use rc2k_program::query::{CarRecord, QueryArgs};
use rc2k_program::registration::InitIn;
use rc2k_program::results::{Outcome, RallyFinishedIn, SeriesProgressIn};

/// The menu entry of the rally modes menu: a new championship, or the last one kept.
const RALLY_MODES_ENTRY: &str = "championship";
/// The entries of the mod's own page of the Mods list: a new championship, and for each player
/// with one in progress "continue" and "forget", with the player's place in the store's list
/// (`continue.0`, `forget.0`, ...).
const NEW_ENTRY: &str = "new";
const CONTINUE_ENTRY: &str = "continue.";
const FORGET_ENTRY: &str = "forget.";

/// The token of the car choice of a new championship, given back to `car_picked`.
const CAR_CHOICE_TOKEN: u64 = 0x4348_414D_0001;
/// The token of the championship the program starts, given back in its events.
const CHAMPIONSHIP_TOKEN: u64 = 0x4348_414D_0002;

/// The most bytes of a query's answer.
const ANSWER_BYTES: usize = 64 << 10;

/// Called once, when the game starts the program. The answer is the list of what the program
/// handles.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the rally modes menu opens, call `rally_modes_entries`: I add an entry to it."
    handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    // "When the player opens my page of the Mods list, call `mods_page_entries`."
    handlers.menu_entries(Place::ModsPages, mods_page_entries);
    // "When the player picks one of my entries, call `entry_picked`."
    handlers.menu_pick(entry_picked);
    // "When the player leaves a car choice screen I opened, call `car_picked`."
    handlers.car_picked(car_picked);
    // "Where the championship I started would be saved, call `series_progress` with its state."
    handlers.series_progress(Races::Own, series_progress);
    // "When a rally of my championship, or the championship itself, is over, call
    // `rally_finished`."
    handlers.rally_finished(Races::Own, rally_finished);
    Ok(handlers)
}

/// The handler of `Event::MenuEntries` for the rally modes menu: one entry (all the mods share
/// three places there). "Sample championship" starts a new one; when a championship is in progress
/// the entry is "Continue (name n/3)" and goes on with the one of the last player in the store's
/// list (the last to begin one). The mod's own page of the
/// Mods list has the others ([`mods_page_entries`]).
fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    let players = saved::players()?;
    let label = match players.len().checked_sub(1).map(saved::about) {
        // `entry_continue = "Continue {0} ({1}/{2})"`: the player, the rally, how many.
        Some(Ok(Some(last))) => format!(
            "text:entry_continue|{}|{}|{}",
            last.player, last.rally, last.rallies
        ),
        // `entry_new = "Sample championship"` of lang/en.toml.
        _ => "text:entry_new".to_owned(),
    };
    entries.add.push(Entry::new(RALLY_MODES_ENTRY, label));
    Ok(entries)
}

/// The handler of `Event::MenuEntries` for the mod's own page of the Mods list: "New
/// championship", then for each player with a championship in progress "Continue (name n/3)" and
/// "Forget (name)".
fn mods_page_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    // `page_new = "New championship"`.
    entries.add.push(Entry::new(NEW_ENTRY, "text:page_new"));
    for n in 0..saved::players()?.len() {
        if let Some(saved) = saved::about(n)? {
            let label = format!(
                "text:entry_continue|{}|{}|{}",
                saved.player, saved.rally, saved.rallies
            );
            entries
                .add
                .push(Entry::new(format!("{CONTINUE_ENTRY}{n}"), label));
            // `page_forget = "Forget {0}'s championship"`.
            let label = format!("text:page_forget|{}", saved.player);
            entries
                .add
                .push(Entry::new(format!("{FORGET_ENTRY}{n}"), label));
        }
    }
    Ok(entries)
}

/// The handler of `Event::MenuPick`: the player picked one of the entries.
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    let mut key = picked.pick.key.clone();

    // The rally modes' entry: the last player's championship goes on, else a new one begins.
    if key == RALLY_MODES_ENTRY {
        key = match saved::players()?.len().checked_sub(1) {
            Some(last) => format!("{CONTINUE_ENTRY}{last}"),
            None => NEW_ENTRY.to_owned(),
        };
    }
    let key = key.as_str();

    // A player's championship let go: the page is asked for its entries again.
    if let Some(n) = key.strip_prefix(FORGET_ENTRY) {
        let n: usize = n
            .parse()
            .map_err(|_| Failure(format!("an entry {key} the program did not make")))?;
        saved::forget(n)?;
        return Ok(Action::Nothing);
    }

    // A new championship: the game's car choice, with the cars of the file's class only.
    if key == NEW_ENTRY {
        let file = championship::read()?;
        // Every car of the game (`CarRecord` asks for the cars); the championship takes those of
        // its class (`class3` is the A5 class).
        let cars: Vec<CarRecord> = guest::query(&QueryArgs::none(), ANSWER_BYTES)?;
        let mut offers = Vec::new();
        for car in cars {
            if car.class == file.player_class {
                offers.push(CarOffer::new(car.id));
            }
        }
        if offers.is_empty() {
            return Ok(Action::ShowMessage {
                text: "text:no_cars".into(),
                kind: MessageKind::Warning,
            });
        }
        let mut picker = CarPicker::new(CAR_CHOICE_TOKEN, offers);
        // `car_title = "Choose your car"` of lang/en.toml.
        picker.title = "text:car_title".into();
        return Ok(Action::PickCar(Box::new(picker)));
    }

    // A championship in progress: started again from its kept state.
    if let Some(n) = key.strip_prefix(CONTINUE_ENTRY) {
        let n: usize = n
            .parse()
            .map_err(|_| Failure(format!("an entry {key} the program did not make")))?;
        let (Some(saved), Some(state)) = (saved::about(n)?, saved::state(n)?) else {
            return Ok(Action::Nothing);
        };
        let file = championship::read()?;
        let series = championship::series(&file, Some(state))?;
        return Ok(start(series, &saved.car));
    }

    Ok(Action::Nothing)
}

/// The handler of `Event::CarPicked`: the player chose a car on the car choice (or left it with
/// none). The championship starts with that car.
fn car_picked(picked: CarPickedIn) -> Result<Action, Failure> {
    if picked.token != CAR_CHOICE_TOKEN {
        return Ok(Action::Nothing);
    }
    let Some(car) = picked.car else {
        return Ok(Action::Nothing);
    };
    let file = championship::read()?;
    let series = championship::series(&file, None)?;
    Ok(start(series, &car))
}

/// The answer that starts `series` with the car `car`: the game's rally mode, one player, the
/// game's own drivers as the field (no opponents of the program's), no records key.
fn start(series: rc2k_program::action::Series, car: &str) -> Action {
    let course = CourseRef::Series(Box::new(series));
    let mut race = StartSpec::new(Mode::SingleRally, course, PlayerSpec::new(car));
    // The token says which race this is when its events come back.
    race.token = CHAMPIONSHIP_TOKEN;
    Action::StartRace(Box::new(race))
}

/// The handler of `Event::SeriesProgress`: where the game's championship would save, the program
/// keeps the state for the player, to be continued from the menu.
fn series_progress(progress: SeriesProgressIn) -> Result<Action, Failure> {
    if progress.token != CHAMPIONSHIP_TOKEN {
        return Ok(Action::Nothing);
    }
    let saved = saved::Saved {
        player: progress.player.clone(),
        car: progress.car.clone(),
        rally: progress.rally,
        rallies: progress.rallies,
    };
    saved::keep(&saved, &progress.state)?;
    guest::log(
        guest::Level::Info,
        &format!(
            "kept {}'s championship at rally {} of {} ({} stages done)",
            progress.player, progress.rally, progress.rallies, progress.stages_done
        ),
    );
    // The player picked "save rally": say it was kept (`kept = "Championship kept: {0}"`). Where
    // the game saves on its own, nothing is said.
    if progress.asked {
        return Ok(Action::ShowMessage {
            text: format!("text:kept|{}", progress.player),
            kind: MessageKind::Info,
        });
    }
    Ok(Action::Nothing)
}

/// The handler of `Event::RallyFinished`. For each rally of the championship it is told the
/// player's place over the rally; at the championship's end, the player's final standing. A
/// finished championship is let go; one the player left stays to be continued.
fn rally_finished(finished: RallyFinishedIn) -> Result<Action, Failure> {
    match finished {
        RallyFinishedIn::Rally(rally) if rally.token == CHAMPIONSHIP_TOKEN => {
            guest::log(
                guest::Level::Info,
                &format!(
                    "a rally of the championship ended: {:?}, place {}",
                    rally.outcome, rally.position
                ),
            );
            Ok(Action::Nothing)
        }
        RallyFinishedIn::Championship(end) if end.token == CHAMPIONSHIP_TOKEN => {
            if end.outcome != Outcome::Finished {
                return Ok(Action::Nothing);
            }
            let Some(player) = end.players.first() else {
                return Ok(Action::Nothing);
            };
            if let Some(n) = saved::place_of(&player.name)? {
                saved::forget(n)?;
            }
            // `champion = "{0}: place {1} of your class, {2} points"`.
            Ok(Action::ShowMessage {
                text: format!(
                    "text:champion|{}|{}|{}",
                    player.name, player.position, player.stages[6]
                ),
                kind: MessageKind::Info,
            })
        }
        _ => Ok(Action::Nothing),
    }
}

rc2k_program::interface_program!(init);
