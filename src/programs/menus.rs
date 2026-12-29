//! The mods' menu entries: what the game asks the interface programs of the mods in force for a
//! place (`menu.entries`), the pick of an entry (`menu.pick`) and the action the program answers
//! it with, run only after the game has looked at it again.
//!
//! A place's rows are `rc2k_core::menu::places::resolve` of the game's own rows and the programs'
//! answers. A program is asked when a menu opens, not for every frame; an answer that cannot be
//! put on the list is left out and the program is told off (stopped, with a notice) as for any
//! reply the checks refuse.

use super::interface::{CallResult, EventCall};
use crate::errors::{BadInput, Refused};
use crate::owners::Owners;
use rc2k_core::menu::places::{Contribution, Origin, Resolved, Row, resolve};
use rc2k_core::programs::interface::draw::DrawContext;
use rc2k_core::programs::interface::reply::{Decoded, ReplyContext};
use rc2k_program::action::Action;
use rc2k_program::event::Event;
use rc2k_program::menu::{BaseEntry, EntriesIn, Pick, PickIn, Place};
use rc2k_program::registration::Param;
use rc2k_program::results::RaceRefusedIn;

fn log(text: &str) {
    crate::program_log::log(&format!("mods: menus: {text}"));
}

/// Why a program is stopped when one of its entries is picked and it has no handler for picks.
pub(crate) const NO_PICK_HANDLER: &str = "added a menu entry but registered no menu.pick handler";

/// What the game does with a program's answer to the pick of one of its entries.
#[derive(Debug, PartialEq)]
enum AfterPick {
    /// The program's action is run.
    Run(Action),
    /// The program is stopped, for this reason.
    Stop(&'static str),
    /// The program is off or its answer was refused (it was told off already): nothing happens.
    Nothing,
}

/// An entry the player can pick needs the handler that says what the pick does, as a page needs
/// its handlers and a car choice its own: a program with none is stopped.
fn after_pick(answer: CallResult) -> AfterPick {
    match answer {
        CallResult::Reply(Decoded::Action(action)) => AfterPick::Run(action),
        CallResult::NoHandler => AfterPick::Stop(NO_PICK_HANDLER),
        _ => AfterPick::Nothing,
    }
}

pub(super) fn context() -> ReplyContext {
    ReplyContext {
        draw: DrawContext {
            fonts: 1,
            inputs: rc2k_program::hud::HudInputs::ALL,
        },
    }
}

/// The mods in force that have an interface program, as `(id, name)`.
pub(super) fn programs_in_force() -> Vec<(String, String)> {
    crate::mods::rows()
        .into_iter()
        .filter(|row| row.in_force && matches!(row.status, crate::mods::Status::On))
        .filter(|row| super::session::has_interface(&row.id))
        .map(|row| (row.id, row.name))
        .collect()
}

/// What the mod's program answers to `menu.entries` for `place`: nothing for a mod with no
/// handler for it or none that runs.
pub(super) fn ask_entries(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    place: Place,
    base: &[BaseEntry],
) -> Option<Contribution> {
    let input = EntriesIn {
        place,
        base: base.to_vec(),
        drive_documents: crate::mods::drive_documents(mod_id)
            .into_iter()
            .map(|d| rc2k_program::menu::DriveDocument {
                target: d.document.target,
                title: d.document.title,
            })
            .collect(),
    }
    .block()
    .ok()?;
    let result = super::session::call(
        o,
        mod_id,
        &EventCall {
            event: Event::MenuEntries,
            param: Param::Place(place),
            input: &input,
            context: context(),
        },
    );
    match result {
        CallResult::Reply(Decoded::Entries(out)) => Some(Contribution {
            mod_id: mod_id.to_owned(),
            mod_name: mod_name.to_owned(),
            out,
        }),
        _ => None,
    }
}

/// Tells the programs whose answer was left out, and puts the list right.
pub(super) fn report(place: Place, resolved: &Resolved) {
    for problem in &resolved.problems {
        let why = format!("its menu.entries for {} {}", place.name(), problem.reason);
        log(&format!("{}: {why}", problem.mod_id));
        super::session::refuse(&problem.mod_id, &why);
    }
}

/// The entries the mod `mod_id` has in `place`, with no other mod's and none of the game's: what
/// a mod's own page lists (the Mods page lets no program touch the game's rows, so this is the
/// whole of what a mod puts there).
pub(crate) fn entries_of(o: Owners<'static>, mod_id: &str, place: Place) -> Vec<Row> {
    let Some((id, name)) = programs_in_force().into_iter().find(|(id, _)| id == mod_id) else {
        return Vec::new();
    };
    let Some(contribution) = ask_entries(o, &id, &name, place, &[]) else {
        return Vec::new();
    };
    let resolved = resolve(place, &[], &[contribution]);
    report(place, &resolved);
    resolved.rows
}

/// The entries the mods' programs add to the rally modes menu, in the mods' order: every program
/// in force is asked once, with the game's own rows (`labels`, one for each of
/// `places::RALLY_MODES`, as the player reads them) to order its entries against. The game's own
/// rows are not in the answer: the menu has them already.
pub(crate) fn rally_mode_rows(o: Owners<'static>, labels: &[String]) -> Vec<Row> {
    let base: Vec<BaseEntry> = rc2k_core::menu::places::base_keys(Place::RallyModes)
        .iter()
        .zip(labels)
        .map(|(key, label)| BaseEntry {
            key: (*key).to_owned(),
            label: label.clone(),
        })
        .collect();
    let contributions: Vec<Contribution> = programs_in_force()
        .into_iter()
        .filter_map(|(id, name)| ask_entries(o, &id, &name, Place::RallyModes, &base))
        .collect();
    let resolved = resolve(Place::RallyModes, &base, &contributions);
    report(Place::RallyModes, &resolved);
    let rows = resolved
        .rows
        .into_iter()
        .filter(|row| row.origin != Origin::Base)
        .collect();
    with_objects_that_can_be_shown(o, rows)
}

/// The mod of a program's row.
fn mod_of(row: &Row) -> Option<&str> {
    match &row.origin {
        Origin::Mod { mod_id, .. } => Some(mod_id),
        Origin::Base => None,
    }
}

/// Why the object the entry of `row` chose cannot be shown on the ring, if it cannot: a car that
/// is not in force, a picture that is not in the mod or does not read, objects that together
/// need more pictures than the menu holds. `taken` is the menu pictures the rows before need.
fn object_problem(o: Owners<'static>, row: &Row, taken: &mut Vec<u32>) -> Option<String> {
    use rc2k_program::menu::MenuObject;
    let key = row.id.as_str();
    match row.object.as_ref()? {
        MenuObject::Car(car) => {
            let cars = crate::race::active_cars::count();
            (usize::from(*car) >= cars).then(|| {
                format!(
                    "its entry {key} shows car {car}, and the cars in force are 0 to {}",
                    cars.saturating_sub(1)
                )
            })
        }
        MenuObject::Picture(file) => {
            let source = rc2k_program::page::PictureSource::Own(file.clone());
            crate::menu::page_pictures::read(mod_of(row)?, &source)
                .err()
                .map(|why| format!("its entry {key}: {why}"))
        }
        MenuObject::Game(number) => {
            let wanted = match crate::menu::rally_mode_ring::pictures_of_object(o, *number) {
                Ok(wanted) => wanted,
                Err(why) => return Some(format!("its entry {key}: {why}")),
            };
            let mut all = taken.clone();
            for picture in wanted {
                if !all.contains(&picture) {
                    all.push(picture);
                }
            }
            if all.len() > crate::menu::rally_mode_ring::PICTURE_ROOM {
                return Some(format!(
                    "its entry {key} shows the game's menu object {number}, and the objects of the menu's entries need more pictures than the menu has room for"
                ));
            }
            *taken = all;
            None
        }
        MenuObject::Model(id) => crate::menu::ring_models::check(mod_of(row)?, id)
            .err()
            .map(|why| format!("its entry {key} {why}")),
        // An object of a later version of the API than this game's.
        #[allow(unreachable_patterns, reason = "the list is closed for the game")]
        _ => Some(format!(
            "its entry {key} shows an object this game does not know"
        )),
    }
}

/// Why the ring cannot show the objects of a program's own ring (`rows`, the items of one mod's
/// `GameScreen::Ring`), if it cannot: the first object that cannot be shown, checked as an entry's
/// of the rally modes menu is.
pub(crate) fn ring_problem(o: Owners<'static>, rows: &[Row]) -> Option<String> {
    let mut taken = crate::menu::rally_mode_ring::own_pictures();
    crate::menu::ring_models::begin_checks();
    rows.iter()
        .find_map(|row| object_problem(o, row, &mut taken))
}

/// The rows whose objects the ring can show: a program whose entry names an object that cannot be
/// shown is stopped with the reason, as one whose page names a missing picture or car is, and
/// its rows are left out.
fn with_objects_that_can_be_shown(o: Owners<'static>, rows: Vec<Row>) -> Vec<Row> {
    let mut taken = crate::menu::rally_mode_ring::own_pictures();
    crate::menu::ring_models::begin_checks();
    let mut refused: Vec<String> = Vec::new();
    for row in &rows {
        let Some(mod_id) = mod_of(row) else {
            continue;
        };
        if refused.iter().any(|id| id == mod_id) {
            continue;
        }
        if let Some(why) = object_problem(o, row, &mut taken) {
            log(&format!("{mod_id}: {why}"));
            super::session::refuse(mod_id, &why);
            refused.push(mod_id.to_owned());
        }
    }
    rows.into_iter()
        .filter(|row| !mod_of(row).is_some_and(|id| refused.iter().any(|r| r == id)))
        .collect()
}

/// The entries the programs have in the rally modes menu now (`rally_mode_rows` of the menu's last
/// opening), kept for the screen that draws them and the carousel that has an object for each.
static RALLY_MODE_ROWS: std::sync::Mutex<Vec<Row>> = std::sync::Mutex::new(Vec::new());

fn kept_rally_mode_rows() -> std::sync::MutexGuard<'static, Vec<Row>> {
    RALLY_MODE_ROWS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The rally modes menu opens: its entries are asked for and kept.
pub(crate) fn ask_rally_modes(o: Owners<'static>, labels: &[String]) {
    let rows = rally_mode_rows(o, labels);
    *kept_rally_mode_rows() = rows;
}

/// The rally modes menu's rows made `rows` (a program's own ring, and back); the rows it had.
pub(crate) fn swap_rally_mode_rows(rows: Vec<Row>) -> Vec<Row> {
    std::mem::replace(&mut *kept_rally_mode_rows(), rows)
}

/// How many entries the programs have in the rally modes menu.
pub(crate) fn rally_mode_count() -> usize {
    kept_rally_mode_rows().len()
}

/// The entry `at` (from 0) of the rally modes menu, if there is one.
pub(crate) fn rally_mode_row(at: usize) -> Option<Row> {
    kept_rally_mode_rows().get(at).cloned()
}

/// The object each entry the programs have in the rally modes menu chose for the ring, in the
/// entries' order (none: the game's own object for a program's entry).
pub(crate) fn rally_mode_objects() -> Vec<Option<rc2k_program::menu::MenuObject>> {
    use rc2k_program::menu::MenuObject;
    kept_rally_mode_rows()
        .iter()
        .map(|row| match (&row.object, mod_of(row)) {
            // A model is named by the full id from here on: a bare name was the mod's own.
            (Some(MenuObject::Model(id)), Some(mod_id)) => Some(MenuObject::Model(
                crate::menu::ring_models::full_id(mod_id, id),
            )),
            (object, _) => object.clone(),
        })
        .collect()
}

/// How many races the programs' answers have run: a caller tells by it whether an answer it ran
/// started one.
static RACES_RUN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// How many races the programs' answers have run so far.
pub(crate) fn races_run() -> u32 {
    RACES_RUN.load(std::sync::atomic::Ordering::Relaxed)
}

/// What picking a row came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Picked {
    /// The row is the game's own (or the program is off, or gave no verb): the caller does what
    /// the game does for it.
    NotAnEntry,
    /// The program's action was run; the row list may have changed.
    Done,
    /// The program asked to open its own settings: the caller shows them.
    OpenSettings,
    /// The program asked to open its page `n`: the caller shows it.
    OpenPage(u32),
    /// The program asked to close the page it answered from (a pick from a menu has none open).
    ClosePage,
}

/// The player picked `row` of `place` on screen `page` of its rows: the mod's program is asked what to do and
/// its action is run. The action is checked once more here: a message gets the mod's name, a
/// setting must be the mod's own and the number one of its values; anything else stops the program.
pub(crate) fn pick(
    o: Owners<'static>,
    place: Place,
    row: &Row,
    page: u32,
) -> Result<Picked, Refused> {
    let Origin::Mod {
        mod_id,
        mod_name,
        key,
        ..
    } = &row.origin
    else {
        return Ok(Picked::NotAnEntry);
    };
    if !row.pickable() {
        return Ok(Picked::NotAnEntry);
    }
    let input = PickIn {
        pick: Pick {
            place,
            key: key.clone(),
            page,
        },
    }
    .block()
    .map_err(|_| BadInput("a menu pick whose input does not fit its block"))?;
    let result = super::session::call(
        o,
        mod_id,
        &EventCall {
            event: Event::MenuPick,
            param: Param::None,
            input: &input,
            context: context(),
        },
    );
    let action = match after_pick(result) {
        AfterPick::Run(action) => action,
        AfterPick::Stop(why) => {
            log(&format!("{mod_id}: {why}"));
            super::session::refuse(mod_id, why);
            return Ok(Picked::Done);
        }
        AfterPick::Nothing => return Ok(Picked::NotAnEntry),
    };
    let picked = run(o, mod_id, mod_name, action)?;
    // The mod's settings are shown by the Mods page, which only its own list opens.
    if picked == Picked::OpenSettings && place != Place::ModsPages {
        let why = format!(
            "asked to open its settings from {}, which only the Mods page does",
            place.name()
        );
        log(&format!("{mod_id}: {why}"));
        super::session::refuse(mod_id, &why);
        return Ok(Picked::Done);
    }
    Ok(picked)
}

/// Runs the action a program answered a pick (or a page's event) with. A page is the caller's to
/// show or close: it is only said which.
pub(super) fn run(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    action: Action,
) -> Result<Picked, Refused> {
    match action {
        Action::Nothing => Ok(Picked::Done),
        Action::ClosePage => Ok(Picked::ClosePage),
        Action::OpenPage(page) => Ok(Picked::OpenPage(page)),
        Action::ShowMessage { text, .. } => {
            crate::notices::notice(&format!("{mod_name}: {text}"));
            Ok(Picked::Done)
        }
        Action::OpenModSettings => {
            if crate::mods::setting_count(mod_id) == 0 {
                let why = "asked to open its settings, which it has none of";
                log(&format!("{mod_id}: {why}"));
                super::session::refuse(mod_id, why);
                return Ok(Picked::Done);
            }
            Ok(Picked::OpenSettings)
        }
        Action::SetOwnSetting { id: name, value } => {
            match crate::mods::set_own_setting(mod_id, &name, value) {
                Ok(()) => crate::mods::apply_values(o)?,
                Err(why) => {
                    let why = format!("asked for a setting change the game cannot make: {why}");
                    log(&format!("{mod_id}: {why}"));
                    super::session::refuse(mod_id, &why);
                }
            }
            Ok(Picked::Done)
        }
        Action::OpenEditor { mode, target } => {
            // Only the mod's own mode (a mode's id starts with its mod's) that its program
            // registered now; the editor opens at the menu's next frame. A pick only comes from
            // the menus, never from a race, a replay or a network game, whose screens have no
            // menu entries.
            let own = mode.starts_with(&format!("{mod_id}:"))
                && super::session::editor_modes(o)
                    .iter()
                    .any(|(id, spec)| id == mod_id && spec.id == mode);
            if !own {
                let why =
                    format!("asked to open the editor on {mode:?}, which is not a mode of its own");
                log(&format!("{mod_id}: {why}"));
                super::session::refuse(mod_id, &why);
                return Ok(Picked::Done);
            }
            if let Err(why) = crate::editor::open_program_mode(mod_id, &mode, &target) {
                log(&format!("{mod_id}: {why}"));
                crate::notices::notice(&format!("{mod_name}: {why}"));
            } else {
                log(&format!("{mod_id}: opens the editor on {mode} ({target})"));
            }
            Ok(Picked::Done)
        }
        Action::RepairParts(parts) => {
            super::rally::repair_parts(o, mod_id, parts);
            Ok(Picked::Done)
        }
        Action::SetSetup { setup, value } => {
            super::rally::set_setup(o, mod_id, setup, value);
            Ok(Picked::Done)
        }
        Action::PickCar(picker) => super::car_picker::run(o, mod_id, mod_name, &picker),
        Action::ShowScreen(spec) => super::screens::run(o, mod_id, mod_name, &spec),
        Action::SetGameOption { name, value } => {
            let done = super::game_options::set(o, &name, value);
            asked_or_refused(mod_id, mod_name, done)
        }
        Action::CaptureKey { action } => {
            let begun = crate::menu::program_page::begin_capture(o, mod_id, &action);
            asked_or_refused(mod_id, mod_name, begun)
        }
        Action::LoadSlot { slot } => {
            let done = super::slots::load_game(o, slot);
            asked_or_refused(mod_id, mod_name, done)
        }
        Action::PlayReplay { slot } => {
            let done = super::slots::play_replay(o, slot);
            asked_or_refused(mod_id, mod_name, done)
        }
        Action::SaveSlot { kind, slot, name } => {
            let done = match kind {
                rc2k_program::action::SlotKind::SavedGame => super::slots::save_game(o, slot),
                rc2k_program::action::SlotKind::Replay => super::slots::save_replay(o, slot, &name),
            };
            asked_or_refused(mod_id, mod_name, done)
        }
        Action::StartRace(spec) => {
            // Every id and number is looked up again now; a description the game cannot start as
            // it says is refused with the reason, and the program is told off.
            let started = super::content::registry(o)
                .and_then(|registry| {
                    rc2k_core::programs::interface::start::launch_of(&spec, &registry)
                })
                .and_then(|(launch, setup)| {
                    // A rally made of the program's list has its table from now to the run's end:
                    // the checks and the launch find its stages in it.
                    if let Some(made) = &setup.made {
                        // A series' rally is named by the series; any other by the mod.
                        let name = setup
                            .series
                            .as_ref()
                            .and_then(|series| series.rallies.first())
                            .map_or(mod_name, |rally| rally.name.as_str());
                        super::made_rally::install(o, mod_id, name, made)?;
                    }
                    match crate::menu::launch::stage_record_problem(o, &launch)
                        .or_else(|| crate::menu::launch::arcade_problem(o, &launch))
                        .or_else(|| rally_problem(o, &setup))
                    {
                        Some(why) => {
                            super::made_rally::remove(o);
                            Err(why)
                        }
                        None => Ok((launch, setup)),
                    }
                });
            // The look it asks for is read now, so that a file that is not there refuses the race
            // before anything starts (the rally made for the race goes with it, as above).
            let started = started.and_then(|(launch, setup)| {
                let look = setup
                    .conditions
                    .look
                    .as_ref()
                    .map(|look| crate::race::given_look::read_asked(look, mod_id))
                    .transpose();
                match look {
                    Ok(look) => Ok((launch, setup, look)),
                    Err(why) => {
                        super::made_rally::remove(o);
                        Err(why)
                    }
                }
            });
            // A series reads its pictures and checks its state to go on from now.
            let started = started.and_then(|(launch, setup, look)| {
                if let Some(plan) = &setup.series
                    && let Err(why) = super::series::begin(mod_id, mod_name, spec.token, plan)
                {
                    super::made_rally::remove(o);
                    return Err(why);
                }
                Ok((launch, setup, look))
            });
            let (launch, setup, look) = match started {
                Ok(started) => started,
                // A race the game cannot start as described is no misbehaviour: the program is
                // told why and goes on.
                Err(why) => return race_refused(o, mod_id, mod_name, spec.token, &why),
            };
            // A course a builder makes is built before the race is started, so that a builder
            // that fails refuses the race the program asked for.
            if setup
                .made
                .as_ref()
                .is_some_and(|made| made.course.is_some())
            {
                match super::made_rally::build_course(o) {
                    Ok(Ok(())) => {}
                    Ok(Err(why)) => {
                        super::made_rally::remove(o);
                        return race_refused(o, mod_id, mod_name, spec.token, &why);
                    }
                    Err(e) => {
                        super::made_rally::remove(o);
                        return Err(e);
                    }
                }
            }
            log(&format!("{mod_id}: starts a race ({})", spec.token));
            // The stage choice is answered with the made rally's stage, which is gone after the
            // run: the choice the menus had is theirs again then.
            let chosen_before = setup.made.as_ref().map(|_| {
                let event = o.menus.screens.event.read();
                (event.stage.group, event.stage.sub, event.stage.number)
            });
            {
                // The race that the menus' flow makes first is this one; one the player makes
                // after it, or none if the flow ends before, is the game's own.
                let whole_rally = setup.rally.is_some();
                if whole_rally {
                    super::race_setup::begin_rally(setup, look, mod_id);
                } else {
                    super::race_setup::wait_for_start(setup, look, mod_id);
                }
                RACES_RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let ran = crate::menu::launch::run_asked(o, &launch);
                super::race_setup::stop_waiting();
                // A series that did not reach its end (refused on the way) leaves nothing.
                super::series::end();
                // The championship's drivers are theirs again, whatever the flow ended with.
                let restored = super::rally::restore(o);
                if let Some((group, sub, number)) = chosen_before {
                    super::made_rally::remove(o);
                    let mut event = o.menus.screens.event.write();
                    event.stage.group = group;
                    event.stage.sub = sub;
                    event.stage.number = number;
                }
                ran?;
                restored?;
            }
            Ok(Picked::Done)
        }
    }
}

/// A race the program asked for cannot be started: the reason is logged and told to the program
/// (`race.refused`), which answers with one verb. Its answer may not start a race again (it
/// would be refused the same way, without end): the program is stopped for that.
fn race_refused(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    token: u64,
    why: &str,
) -> Result<Picked, Refused> {
    log(&format!(
        "{mod_id}: asked for a race the game cannot start: {why}"
    ));
    let Ok(input) = (RaceRefusedIn {
        token,
        reason: why.to_owned(),
    })
    .block() else {
        return Ok(Picked::Done);
    };
    let result = super::session::call(
        o,
        mod_id,
        &EventCall {
            event: Event::RaceRefused,
            param: Param::None,
            input: &input,
            context: context(),
        },
    );
    match after_refusal(result) {
        AfterRefusal::Run(action) => run(o, mod_id, mod_name, action),
        AfterRefusal::Stop(why) => {
            log(&format!("{mod_id}: {why}"));
            super::session::refuse(mod_id, why);
            Ok(Picked::Done)
        }
        // No handler: the player is told, as the program cannot.
        AfterRefusal::Notice => {
            crate::notices::notice(&format!("{mod_name}: {why}"));
            Ok(Picked::Done)
        }
        AfterRefusal::Nothing => Ok(Picked::Done),
    }
}

/// What is done after the program was told its race was refused.
#[derive(Debug)]
enum AfterRefusal {
    /// The verb it answered with.
    Run(Action),
    /// Misbehaviour: the program is stopped, for this reason.
    Stop(&'static str),
    /// It has no handler: the player is told the reason.
    Notice,
    /// Its answer did not come (the program goes on all the same).
    Nothing,
}

/// The answer of the program to `race.refused`. Only another start is misbehaviour (it would be
/// refused the same way, without end); a refusal itself never stops the program.
fn after_refusal(result: CallResult) -> AfterRefusal {
    match result {
        CallResult::Reply(Decoded::Action(Action::StartRace(_))) => {
            AfterRefusal::Stop("answered a refused race with another race")
        }
        CallResult::Reply(Decoded::Action(action)) => AfterRefusal::Run(action),
        CallResult::NoHandler => AfterRefusal::Notice,
        _ => AfterRefusal::Nothing,
    }
}

#[cfg(test)]
mod pick_tests {
    use super::*;

    #[test]
    fn a_pick_runs_the_programs_action_and_a_program_with_no_pick_handler_is_stopped() {
        assert_eq!(
            after_pick(CallResult::Reply(Decoded::Action(Action::ClosePage))),
            AfterPick::Run(Action::ClosePage)
        );
        let AfterPick::Stop(why) = after_pick(CallResult::NoHandler) else {
            panic!("an entry with no pick handler does nothing");
        };
        assert!(why.contains("no menu.pick handler"), "{why}");
        for answer in [CallResult::Off, CallResult::Skipped] {
            assert_eq!(after_pick(answer), AfterPick::Nothing);
        }
    }
}

#[cfg(test)]
mod refusal_tests {
    use super::*;
    use rc2k_program::action::{MessageKind, StartSpec};

    fn start() -> Action {
        Action::StartRace(Box::new(StartSpec {
            mode: rc2k_program::action::Mode::SingleRally,
            course: rc2k_program::action::CourseRef::Rally("game:1".into()),
            players: Vec::new(),
            environment: Default::default(),
            opponents: None,
            records_key: String::new(),
            token: 1,
        }))
    }

    #[test]
    fn a_refused_race_gives_the_reason_back_and_the_program_goes_on() {
        // The reason is what the program is given.
        let given = RaceRefusedIn {
            token: 7,
            reason: "the rally is not there".into(),
        };
        assert_eq!(RaceRefusedIn::parse(&given.block().unwrap()), Some(given));
        // Whatever the program answers but another start, it is not stopped (a stop is the only
        // thing that takes its menu entries).
        let say = Action::ShowMessage {
            text: "no".into(),
            kind: MessageKind::Info,
        };
        for answer in [
            CallResult::Reply(Decoded::Action(say)),
            CallResult::Reply(Decoded::Action(Action::Nothing)),
            CallResult::NoHandler,
            CallResult::Reply(Decoded::Nothing),
        ] {
            assert!(
                !matches!(after_refusal(answer), AfterRefusal::Stop(_)),
                "stopped"
            );
        }
        assert!(matches!(
            after_refusal(CallResult::NoHandler),
            AfterRefusal::Notice
        ));
        // Another start would be refused again and again: that is misbehaviour.
        assert!(matches!(
            after_refusal(CallResult::Reply(Decoded::Action(start()))),
            AfterRefusal::Stop(_)
        ));
    }
}

/// Why a verb that changes what the player owns was not carried out.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unable {
    /// The program asked for what the game has not or may not give (an option, a slot, a name that is
    /// none): the program is stopped for it, with a notice, as for any verb the game cannot
    /// carry out.
    Asked(String),
    /// What the game holds now does not allow it (no race to save a replay of, a file that could
    /// not be written): the player is told, and the program goes on.
    Now(String),
}

/// What a verb that changes what the player owns came to.
fn asked_or_refused(
    mod_id: &str,
    mod_name: &str,
    done: Result<(), Unable>,
) -> Result<Picked, Refused> {
    match done {
        Ok(()) => {}
        Err(Unable::Asked(why)) => {
            let why = format!("asked to do what the game cannot: it {why}");
            log(&format!("{mod_id}: {why}"));
            super::session::refuse(mod_id, &why);
        }
        Err(Unable::Now(why)) => {
            log(&format!("{mod_id}: not done: {why}"));
            crate::notices::notice(&format!("{mod_name}: {why}"));
        }
    }
    Ok(Picked::Done)
}

/// Why the championship's records cannot run the rally a program asked for whole, if they cannot.
fn rally_problem(
    o: Owners<'static>,
    setup: &rc2k_core::programs::race_setup::RaceSetup,
) -> Option<String> {
    let plan = setup.rally?;
    let stages = o.system.records().stage_tables();
    let found =
        crate::records::find_record::has_section(&stages, stages.championship(), plan.section, 600);
    match found {
        Ok(true) => None,
        _ => Some(format!(
            "the championship has no section {} for the rally's stages and services",
            plan.section
        )),
    }
}
