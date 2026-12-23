//! The program of the mod `championship_sample`: a championship of the mod's own rallies, run as
//! the game runs its own championship, on the game's own screens.
//!
//! How the game and this program work together:
//!
//! 1. The game calls [`init`] once. `init` answers with the program's handlers.
//! 2. The rally modes menu asks [`rally_modes_entries`] for its entry: "Sample championship", or
//!    "Continue (names n/3)" when a championship is in progress. The mod's own page of the Mods
//!    list asks [`mods_page_entries`]: "New championship", and "Continue" and "Forget" for each
//!    group of players with a championship in progress. The load screen's Mods page asks
//!    [`saved_game_entries`]: a row for each championship in progress, with what its panel shows
//!    (the rally and stage it goes on with, the players with their cars and places, the date).
//! 3. The player picks one ([`entry_picked`]). A new championship asks how many players race on
//!    the game's own players screen, taking turns or together on one split screen;
//!    [`screen_closed`] is told the choice and opens the game's car choice with the cars of the
//!    file's `player_class`, once for each player; [`car_picked`] is told each car chosen and,
//!    with the last, starts the championship: the players drive each stage in turn, as in the
//!    game's own championship, or all at once on the split screen. A championship in progress starts at
//!    once, from its kept state.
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
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place, SavedGame};
use rc2k_program::picker::{CarOffer, CarPickedIn, CarPicker};
use rc2k_program::query::{CarRecord, QueryArgs};
use rc2k_program::registration::InitIn;
use rc2k_program::results::{Outcome, RallyFinishedIn, SeriesProgressIn};
use rc2k_program::screen::{GameScreen, PlayersScreen, ScreenAnswer, ScreenClosedIn, ScreenSpec};
use std::cell::RefCell;

/// The menu entry of the rally modes menu: a new championship, or the last one kept.
const RALLY_MODES_ENTRY: &str = "championship";
/// The entries of the mod's own page of the Mods list: a new championship, and for each group of
/// players with one in progress "continue" and "forget", with the group's place in the store's list
/// (`continue.0`, `forget.0`, ...).
const NEW_ENTRY: &str = "new";
const CONTINUE_ENTRY: &str = "continue.";
const FORGET_ENTRY: &str = "forget.";

/// The token of the car choices of a new championship, given back to `car_picked`.
const CAR_CHOICE_TOKEN: u64 = 0x4348_414D_0001;
/// The token of the championship the program starts, given back in its events.
const CHAMPIONSHIP_TOKEN: u64 = 0x4348_414D_0002;
/// The token of the players screen of a new championship, given back to `screen_closed`.
const PLAYERS_TOKEN: u64 = 0x4348_414D_0003;

/// The most players of a championship: the game's championship has one to four.
const MOST_PLAYERS: u8 = rc2k_program::limits::MAX_PLAYERS as u8;

/// A new championship being set up: how many players race and whether on one split screen, and
/// the cars chosen so far, the first player's first.
struct NewChampionship {
    players: usize,
    split_screen: bool,
    cars: Vec<String>,
}

thread_local! {
    /// The championship being set up between the players screen and the last car choice. The
    /// program's instance lives for the whole session, so this stays between the calls.
    static NEW_CHAMPIONSHIP: RefCell<Option<NewChampionship>> = const { RefCell::new(None) };
}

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
    // "When the load screen opens, call `saved_game_entries`: I list my kept championships on
    // its Mods page."
    handlers.menu_entries(Place::SavedGames, saved_game_entries);
    // "When the player picks one of my entries, call `entry_picked`."
    handlers.menu_pick(entry_picked);
    // "When the player leaves a game screen I showed (the players screen), call
    // `screen_closed`."
    handlers.screen_closed(screen_closed);
    // "When the player leaves a car choice screen I opened, call `car_picked`."
    handlers.car_picked(car_picked);
    // "Where the championship I started would be saved, call `series_progress` with its state."
    handlers.series_progress(Races::Own, series_progress);
    // "When a rally of my championship, or the championship itself, is over, call
    // `rally_finished`."
    handlers.rally_finished(Races::Own, rally_finished);
    Ok(handlers)
}

/// The handler of `Event::MenuEntries` for the rally modes menu: one entry. "Sample championship"
/// starts a new one; when a championship is in progress the entry is "Continue (names n/3)" and
/// goes on with the last one in the store's list (the last to begin). The mod's own page of the
/// Mods list has the others ([`mods_page_entries`]).
fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    let groups = saved::groups()?;
    let label = match groups.len().checked_sub(1).map(saved::about) {
        // `entry_continue = "Continue {0} ({1}/{2})"`: the players, the rally, how many.
        Some(Ok(Some(last))) => format!(
            "text:entry_continue|{}|{}|{}",
            last.label(),
            last.rally,
            last.rallies
        ),
        // `entry_new = "Sample championship"` of lang/en.toml.
        _ => "text:entry_new".to_owned(),
    };
    entries.add.push(Entry::new(RALLY_MODES_ENTRY, label));
    Ok(entries)
}

/// The handler of `Event::MenuEntries` for the mod's own page of the Mods list: "New
/// championship", then for each group of players with a championship in progress "Continue
/// (names n/3)" and "Forget (names)".
fn mods_page_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    // `page_new = "New championship"`.
    entries.add.push(Entry::new(NEW_ENTRY, "text:page_new"));
    for n in 0..saved::groups()?.len() {
        if let Some(saved) = saved::about(n)? {
            let label = format!(
                "text:entry_continue|{}|{}|{}",
                saved.label(),
                saved.rally,
                saved.rallies
            );
            entries
                .add
                .push(Entry::new(format!("{CONTINUE_ENTRY}{n}"), label));
            // `page_forget = "Forget {0}'s championship"`.
            let label = format!("text:page_forget|{}", saved.label());
            entries
                .add
                .push(Entry::new(format!("{FORGET_ENTRY}{n}"), label));
        }
    }
    Ok(entries)
}

/// The handler of `Event::MenuEntries` for the load screen's Mods page: a row for each group of
/// players with a championship in progress, "Ana (2/3)", picked as "Continue" is (its key is the
/// same). The panel under the list shows the rally and the stage it goes on with, the players
/// as the game kept them and when.
fn saved_game_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    let groups = saved::groups()?;
    if groups.is_empty() {
        return Ok(entries);
    }
    let file = championship::read()?;
    for n in 0..groups.len() {
        let Some(saved) = saved::about(n)? else {
            continue;
        };
        // How many stages the rally it goes on with has, and the one it goes on with.
        let stages = file
            .rallies
            .get(usize::from(saved.rally).saturating_sub(1))
            .map_or(0, |rally| {
                rally.legs.iter().filter(|l| l.stage.is_some()).count()
            });
        let stage = (usize::from(saved.stages_done) + 1).min(stages);
        // `saved_label = "{0} ({1}/{2})"`: the players, the rally, how many.
        let label = format!(
            "text:saved_label|{}|{}|{}",
            saved.label(),
            saved.rally,
            saved.rallies
        );
        let mut entry = Entry::new(format!("{CONTINUE_ENTRY}{n}"), label);
        // `saved_title = "Rally {0}/{1} - stage {2}/{3}"`.
        let mut panel = SavedGame::new(format!(
            "text:saved_title|{}|{}|{stage}|{stages}",
            saved.rally, saved.rallies
        ));
        panel.players = saved.players.clone();
        panel.kept = Some(saved.kept);
        entry.saved = Some(panel);
        entries.add.push(entry);
    }
    Ok(entries)
}

/// The handler of `Event::MenuPick`: the player picked one of the entries (on the rally modes
/// menu, the mod's page or the load screen).
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    let mut key = picked.pick.key.clone();

    // The rally modes' entry: the last championship kept goes on, else a new one begins.
    if key == RALLY_MODES_ENTRY {
        key = match saved::groups()?.len().checked_sub(1) {
            Some(last) => format!("{CONTINUE_ENTRY}{last}"),
            None => NEW_ENTRY.to_owned(),
        };
    }
    let key = key.as_str();

    // A championship let go: the page is asked for its entries again.
    if let Some(n) = key.strip_prefix(FORGET_ENTRY) {
        let n: usize = n
            .parse()
            .map_err(|_| Failure(format!("an entry {key} the program did not make")))?;
        saved::forget(n)?;
        return Ok(Action::Nothing);
    }

    // A new championship: the game's players screen asks how many race (one to four, taking
    // turns as in the game's championship, or two to four together on one split screen).
    if key == NEW_ENTRY {
        let mut players = PlayersScreen::new(1, MOST_PLAYERS);
        players.split_screen = true;
        // `players_title = "Players"` of lang/en.toml.
        players.title = "text:players_title".into();
        let spec = ScreenSpec::new(PLAYERS_TOKEN, GameScreen::Players(players));
        return Ok(Action::ShowScreen(Box::new(spec)));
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
        return Ok(start(series, &saved.cars(), saved.split_screen));
    }

    Ok(Action::Nothing)
}

/// The handler of `Event::ScreenClosed`: the players screen of a new championship closed. With a
/// number chosen (taking turns, or on one split screen), the first player's car choice opens;
/// with Esc, nothing begins.
fn screen_closed(closed: ScreenClosedIn) -> Result<Action, Failure> {
    if closed.token != PLAYERS_TOKEN {
        return Ok(Action::Nothing);
    }
    let (players, split_screen) = match closed.answer {
        ScreenAnswer::Count(players) => (players, false),
        ScreenAnswer::SplitScreen(players) => (players, true),
        _ => return Ok(Action::Nothing),
    };
    NEW_CHAMPIONSHIP.with_borrow_mut(|new| {
        *new = Some(NewChampionship {
            players: players as usize,
            split_screen,
            cars: Vec::new(),
        });
    });
    pick_car(1)
}

/// The game's car choice for player `player` (from 1), with the cars of the file's class only,
/// the game's secret cars left out.
fn pick_car(player: usize) -> Result<Action, Failure> {
    let file = championship::read()?;
    // Every car of the game (`CarRecord` asks for the cars); the championship takes those of its
    // class (`class3` is the A5 class) but not the secret ones the game hides from its own choices.
    let cars: Vec<CarRecord> = guest::query(&QueryArgs::none(), ANSWER_BYTES)?;
    let mut offers = Vec::new();
    for car in cars {
        if car.class == file.player_class && !car.secret {
            offers.push(CarOffer::new(car.id));
        }
    }
    if offers.is_empty() {
        NEW_CHAMPIONSHIP.with_borrow_mut(|new| *new = None);
        return Ok(Action::ShowMessage {
            text: "text:no_cars".into(),
            kind: MessageKind::Warning,
        });
    }
    let mut picker = CarPicker::new(CAR_CHOICE_TOKEN, offers);
    // The screen's own title names the player who chooses ("player two chooses car").
    picker.player = player as u8;
    // `car_title = "Your A5 car"` of lang/en.toml.
    picker.title = "text:car_title".into();
    Ok(Action::PickCar(Box::new(picker)))
}

/// The handler of `Event::CarPicked`: a player chose a car on the car choice (or left it with
/// none, which ends the new championship). The next player's choice opens; after the last
/// player's the championship starts with the cars chosen.
fn car_picked(picked: CarPickedIn) -> Result<Action, Failure> {
    if picked.token != CAR_CHOICE_TOKEN {
        return Ok(Action::Nothing);
    }
    let Some(car) = picked.car else {
        NEW_CHAMPIONSHIP.with_borrow_mut(|new| *new = None);
        return Ok(Action::Nothing);
    };
    // The cars chosen so far, and how many players race; none being set up: nothing to do.
    let Some((cars, players, split_screen)) = NEW_CHAMPIONSHIP.with_borrow_mut(|new| {
        let set_up = new.as_mut()?;
        set_up.cars.push(car);
        Some((set_up.cars.clone(), set_up.players, set_up.split_screen))
    }) else {
        return Ok(Action::Nothing);
    };
    if cars.len() < players {
        return pick_car(cars.len() + 1);
    }
    NEW_CHAMPIONSHIP.with_borrow_mut(|new| *new = None);
    let file = championship::read()?;
    let series = championship::series(&file, None)?;
    Ok(start(series, &cars, split_screen))
}

/// The answer that starts `series` with one player for each car of `cars` (the first player's
/// first; they drive each stage in turn, or all at once on one split screen when
/// `split_screen`): the game's rally mode, the game's own drivers as the field (no opponents of
/// the program's), no records key.
fn start(mut series: rc2k_program::action::Series, cars: &[String], split_screen: bool) -> Action {
    series.split_screen = split_screen;
    let course = CourseRef::Series(Box::new(series));
    let first = cars.first().map_or("", String::as_str);
    let mut race = StartSpec::new(Mode::SingleRally, course, PlayerSpec::new(first));
    race.players = cars.iter().map(PlayerSpec::new).collect();
    // The token says which race this is when its events come back.
    race.token = CHAMPIONSHIP_TOKEN;
    Action::StartRace(Box::new(race))
}

/// The handler of `Event::SeriesProgress`: where the game's championship would save, the program
/// keeps the state for the players, to be continued from the menu.
fn series_progress(progress: SeriesProgressIn) -> Result<Action, Failure> {
    if progress.token != CHAMPIONSHIP_TOKEN {
        return Ok(Action::Nothing);
    }
    let saved = saved::Saved {
        players: progress.players.clone(),
        rally: progress.rally,
        rallies: progress.rallies,
        stages_done: progress.stages_done,
        split_screen: progress.split_screen,
        kept: progress.kept,
    };
    saved::keep(&saved, &progress.state)?;
    guest::log(
        guest::Level::Info,
        &format!(
            "kept {}'s championship at rally {} of {} ({} stages done)",
            saved.label(),
            progress.rally,
            progress.rallies,
            progress.stages_done
        ),
    );
    // The player picked "save rally": say it was kept (`kept = "Championship kept: {0}"`). Where
    // the game saves on its own, nothing is said.
    if progress.asked {
        return Ok(Action::ShowMessage {
            text: format!("text:kept|{}", saved.label()),
            kind: MessageKind::Info,
        });
    }
    Ok(Action::Nothing)
}

/// The handler of `Event::RallyFinished`. For each rally of the championship it is told the first
/// player's place over the rally; at the championship's end, the players' final standings. A
/// finished championship is let go; one the players left stays to be continued.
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
            let names: Vec<String> = end.players.iter().map(|p| p.name.clone()).collect();
            if let Some(n) = saved::place_of(&names)? {
                saved::forget(n)?;
            }
            // The players' rows come in the standings' order: the first is the best placed.
            let Some(player) = end.players.first() else {
                return Ok(Action::Nothing);
            };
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
