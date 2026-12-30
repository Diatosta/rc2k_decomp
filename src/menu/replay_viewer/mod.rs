//! `menu::replay_viewer`: the replay viewer, by mode: 1 the last race's replay (222); 2
//! a saved one chosen (`menu::replay_slot_loop` 0; none: nothing); 3 the last race's saved into a
//! slot chosen (`replay_slot_loop` 1, `race::save_last_replay`) and nothing else. `viewer_mode`
//! the mode, `viewer_slot` the replay, `hold_car_revs` 1 while it runs.
//!
//! Then the replay is opened (`race::open_viewed_replay`; failing: the end), with no camera edit,
//! `last_race_viewed` whether it is the last race's, the stage loaded (`load_stage`),
//! the replay mode put to playing (`replay_frames::VIEWER_MODE`, for the still frames), the list set up
//! (`viewer_list`: no sound, shown, not leaving, the clocks, item 6), the pending key dropped and
//! the items marked (`menu::replay_viewer::mark_items`). Each frame after (shown by `screens::run_frame`
//! with `menu::replay_viewer::frame`): the clocks, a key (`menu::list_take_key`); the game quitting ends
//! it; keys held after a play (`wait_key_release`, until `Devices.keys_down` and
//! `Devices.keys_down` are up) do nothing; Escape twice in a row ends it. Playing (`viewer_stopped`
//! 0): a frame on (`race::step_viewed_replay`); its end or any key stops. Stopped: the screenshot key
//! (Numpad 0) a screenshot (`gfx::take_screenshot`, with screenshots on); while a camera is edited left,
//! right, Escape, Enter step it back, on, undo and end the edit; else the arrows move the highlight
//! (`menu::replay_viewer::list_step`), Enter does the item's action (its byte 1), F1 and F2 play from here,
//! the developer's keys (`ViewerAndKinds.viewer_panel.untyped_tail[0]`) F5, F6, F7, F8
//! the picture-saving plays, and with editing (`viewer_editing`) the keys of `KEYS`. After an action
//! or a move the items are marked again and a highlight that cannot be chosen
//! (`menu::replay_viewer::list_item_unusable`) moved on the way it went, else back, else to item 6 (or 0x13 when
//! item 6 is marked); the menu sound asked (`viewer_sound`) played (`sound::play_menu_sound`);
//! `list_leave` set ends it. At the end the replay closed (`race::close_viewed_replay`), the front
//! end back (`tidy_stage`), `viewer_stopped` and `hold_car_revs` 0.
//!
//! A replay named when the program was started (`launched_replay`) is viewed as mode 2's, its
//! slot given instead of chosen on the loading screen, and it plays at once, as Enter on the
//! item the viewer opens on plays it.
//!
//! Takes the mode.
//!
//! The L key is in `KEYS` twice (the camera 2 edit, then the other replay never reached; a slip kept as is).

pub(crate) mod action;
pub(crate) mod choose_save_slot;
mod frame;
mod item;
mod list_clear_marks;
mod list_item_unusable;
mod list_step;
pub(crate) mod load_stage;
mod mark_items;
pub(crate) mod mods_window;
pub(crate) mod names_key;
mod palettes;
mod panel;
mod pictures_notice;
pub(crate) mod render_dialog;
mod render_progress;
pub(crate) mod render_row;
pub(crate) mod replay_mode;
pub(crate) mod replay_mode_2;
mod snapshot;
mod tidy_stage;
mod tip;
pub(crate) mod together;

use crate::errors::Refused;
use crate::owners::Owners;
use crate::race::owner::Race;
use crate::race::viewer::LAST_RACE;
use crate::race::viewer_list_store::ViewerList;
use crate::race::viewer_state_store::ReplayViewBlock;
use rc2k_core::input::scan_codes;
use rc2k_core::race::viewer::{Action, Goto};
use std::sync::atomic::Ordering::Relaxed;

/// (key, action) with editing on, in order (the L key twice: the first wins).
pub const KEYS: [(u8, Action); 30] = [
    (scan_codes::SPACE, Action::PlayHere),
    (scan_codes::RIGHT_ALT, Action::PlayMarked),
    (scan_codes::SLASH, Action::PlayAgain),
    (scan_codes::Z, Action::Undo { end_edit: false }),
    (scan_codes::X, Action::Cut),
    (scan_codes::C, Action::CopyMarked),
    (scan_codes::V, Action::Paste),
    (scan_codes::A, Action::MarkIn),
    (scan_codes::B, Action::MarkOut),
    (
        scan_codes::J,
        Action::EditAndStep {
            camera: 1,
            back: true,
        },
    ),
    (
        scan_codes::K,
        Action::EditAndStep {
            camera: 1,
            back: false,
        },
    ),
    (
        scan_codes::L,
        Action::EditAndStep {
            camera: 2,
            back: false,
        },
    ),
    (scan_codes::O, Action::Flip { byte: 2 }),
    (scan_codes::P, Action::Flip { byte: 3 }),
    (scan_codes::N, Action::Cycle { byte: 5 }),
    (scan_codes::M, Action::Cycle { byte: 4 }),
    (scan_codes::L, Action::AnotherReplay),
    (scan_codes::S, Action::Save { back: false }),
    (scan_codes::MINUS, Action::FrameBack),
    (scan_codes::EQUALS, Action::FrameOn),
    (scan_codes::COMMA, Action::Goto(Goto::Back(1))),
    (scan_codes::PERIOD, Action::Goto(Goto::On(1))),
    (scan_codes::LEFT_BRACKET, Action::MarkIn),
    (scan_codes::RIGHT_BRACKET, Action::MarkOut),
    (scan_codes::INSERT, Action::Paste),
    (scan_codes::DELETE, Action::Cut),
    (scan_codes::HOME, Action::Goto(Goto::Start)),
    (scan_codes::END, Action::Goto(Goto::End)),
    (scan_codes::PAGE_UP, Action::Goto(Goto::On(10))),
    (scan_codes::PAGE_DOWN, Action::Goto(Goto::Back(10))),
];
/// The developer's keys: the marked clip played saving a picture every so many milliseconds.
const DEVELOPER: [(u8, Action); 4] = [
    (scan_codes::F5, Action::Pictures { time: 0xA0 }),
    (scan_codes::F6, Action::Pictures { time: 0x50 }),
    (scan_codes::F7, Action::Pictures { time: 0x28 }),
    (scan_codes::F8, Action::Pictures { time: 0 }),
];

/// What the viewer is started for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The last race's replay.
    LastRace = 1,
    /// A saved replay, chosen on the loading screen.
    Saved = 2,
    /// The last race's replay saved into a slot chosen, and nothing else.
    SaveLast = 3,
}

/// Where the stopped viewer's key leads.
enum Next {
    /// The key does nothing here.
    Unused,
    Mark,
    Action(Action),
}

/// How the viewer comes by its replay and what it does with it first.
#[derive(Clone, Copy)]
enum Start {
    /// From a menu: the mode's replay, the viewer stopped until a key plays it.
    Menu(Mode),
    /// From the program's start: the saved replay `slot`, played at once; `leave_when_played`
    /// ends the viewer when that play stops.
    Launched { slot: u32, leave_when_played: bool },
}

/// How a view ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viewed {
    /// No replay was opened: none chosen, or its file could not be read.
    Nothing,
    /// A replay was to be saved into a slot and could not be (its recording cannot be read, or
    /// the file cannot be written).
    NotSaved,
    /// The viewer ran and was left.
    Left,
    /// The viewer ran and its first play stopped (a launch that leaves then).
    Played,
}

pub fn replay_viewer(
    race: &'static Race,
    o: Owners<'static>,
    mode: Mode,
) -> Result<Viewed, Refused> {
    let viewed = viewing(race, o, Start::Menu(mode))?;
    end(race, o)?;
    Ok(viewed)
}

/// The viewer on the saved replay `slot`, as mode 2 runs it on the slot its loading screen
/// leaves, playing at once; with `leave_when_played` it ends when that play stops (the replay's
/// end or a key) and the front end is not brought back: the caller ends the program.
pub fn launched_replay(
    race: &'static Race,
    o: Owners<'static>,
    slot: u32,
    leave_when_played: bool,
) -> Result<Viewed, Refused> {
    let start = Start::Launched {
        slot,
        leave_when_played,
    };
    let viewed = viewing(race, o, start)?;
    if viewed == Viewed::Played {
        crate::race::close_viewed_replay::close_viewed_replay(race)?;
    } else {
        end(race, o)?;
    }
    Ok(viewed)
}

/// `view`, with a trouble the game can go back from (a replay's data that cannot be used)
/// ending the viewer as leaving it does, then on up to the main menu.
fn viewing(race: &'static Race, o: Owners<'static>, start: Start) -> Result<Viewed, Refused> {
    // Data the viewer refuses while a replay plays is the replay's: a file that opened and is
    // damaged further in sends many different checks off, so any refusal here is the file's.
    let guarded = crate::race::dialogs::guarded(|| {
        view(race, o, start).map_err(|why| match why {
            Refused::BadInput(crate::errors::BadInput(reason)) => {
                crate::errors::Recover(reason).into()
            }
            other => other,
        })
    });
    match guarded {
        Ok(viewed) => viewed,
        Err(reason) => {
            if end(race, o).is_err() {
                crate::program_log::log("recover: the viewer could not be closed");
            }
            crate::race::dialogs::back(&reason)
        }
    }
}

/// The HUD pieces the viewer shows for the first two cars when their HUD is switched on: a render's
/// own (`--hud`), else those the last race took in, else (no race yet in this run, a replay
/// opened from the list) the players' own settings, as a race would take them in.
fn shown_hud(race: &Race, o: Owners<'static>) -> [u32; 2] {
    if let Some(given) = crate::video::hud_bits() {
        return given;
    }
    let view = race.shared.view();
    std::array::from_fn(|car| match view.player_options[car] {
        0 => crate::game_data::player::player(&o.data.slots, car as u32).map_or(0, |record| {
            crate::race::settings_copy::player_hud_bits(&record.get())
        }),
        bits => bits,
    })
}

/// The viewer's end: the replay closed, the front end back.
fn end(race: &'static Race, o: Owners<'static>) -> Result<(), Refused> {
    crate::drive::replay_cameras::set_shown_hud(None);
    crate::race::close_viewed_replay::close_viewed_replay(race)?;
    crate::menu::replay_viewer::tidy_stage::viewer_tidy_stage(race, o)?;
    race.shared.replay_file_mut().viewer_stopped = false;
    race.shared.replay_file_mut().hold_car_revs = false;
    Ok(())
}

/// Up to the end.
fn view(race: &'static Race, o: Owners<'static>, start: Start) -> Result<Viewed, Refused> {
    crate::drive::replay_cameras::set_shown_hud(Some(shown_hud(race, o)));
    let (system, list_state) = (o.system, &o.menus.list);
    let devices = &o.input.devices;
    let session = &system.session;
    let replay = &race.replay;
    use crate::race::{open_viewed_replay, save_last_replay, step_viewed_replay};
    use load_stage::viewer_load_stage;
    let (mode, launched) = match start {
        Start::Menu(mode) => (mode, None),
        Start::Launched { slot, .. } => (Mode::Saved, Some(slot)),
    };
    let leave_when_played = matches!(
        start,
        Start::Launched {
            leave_when_played: true,
            ..
        }
    );
    crate::race::render_row::select(race, false);
    crate::race::viewer_tip::reset(race);
    race.shared.replay_file_mut().viewer_mode = mode as u32;
    race.shared.replay_file_mut().hold_car_revs = true;
    replay.replay_view().viewer_only_shown.set(false);
    let slot = match (mode, launched) {
        (_, Some(slot)) => slot,
        (Mode::LastRace, None) => LAST_RACE,
        (Mode::Saved | Mode::SaveLast, None) => {
            let saving = mode == Mode::SaveLast;
            let Some(slot) = crate::menu::replay_slot_loop::replay_slot_loop(o, saving)? else {
                return Ok(Viewed::Nothing);
            };
            if saving {
                race.shared.replay_file_mut().viewer_slot = Some(slot);
                let saved = save_last_replay::save_last_replay(race, o.system, slot)?;
                return Ok(if saved {
                    Viewed::Nothing
                } else {
                    Viewed::NotSaved
                });
            }
            slot
        }
    };
    race.shared.replay_file_mut().viewer_slot = Some(slot);
    race.shared.replay_file_mut().viewer_stopped = true;
    let opened = open_viewed_replay::open_viewed_replay(race, o.system, slot)?;
    if opened.failed() {
        match &opened {
            open_viewed_replay::Opened::Damaged => tell_damaged(slot),
            open_viewed_replay::Opened::Refused(why) => tell_refused(why),
            _ => {}
        }
        return Ok(Viewed::Nothing);
    }
    race.viewer_buffers_mut().camera_edit = 0;
    replay.replay_view().last_race_viewed.set(slot == LAST_RACE);
    viewer_load_stage(race, o)?;
    // The replay is the race shown from here on, its still frames as well as its play: before it
    // is first played too, its cars are stepped as a playing replay's and the views laid out as its
    // blocks say (else as the race the game last held: the players' own views, whatever the
    // layout).
    race.course
        .set_replay_mode(rc2k_core::drive::replay_frames::VIEWER_MODE);
    let list = &o.race.replay.replay_view().viewer_list;
    race.shared.replay_file_mut().viewer_sound = 0;
    list_state.write().list_answer = 1;
    list_state.write().list_leave = false;
    let now = session.key_clock.ticks.load(Relaxed);
    list_state.write().move_clock = now;
    list_state.write().key_clock = now;
    list_state.write().choice = Some(6);
    // The pending key dropped.
    crate::input::take_key::take_key(o.input);
    o.input.take_names_press();
    mark_items::mark_viewer_items(race, list)?;
    // A launched replay, and a test run's picture check: the item chosen (play) at once, as
    // Return would.
    let play_at_once = launched.is_some() || crate::remote::shots_on();
    if play_at_once {
        if crate::video::active() {
            // A render from the command line plays the part it was given.
            let (from, to) = crate::video::range().unwrap_or((0, None));
            crate::race::render_row::play_range(race, from, to, o)?;
        } else {
            action_next(race, o, item_action(list, list_state.item()?))?;
        }
        // The play runs to its stop inside the action.
        if leave_when_played {
            return Ok(Viewed::Played);
        }
    }
    loop {
        // `screens::run_frame` with `menu::replay_viewer::frame`.
        if let Some(lost) = crate::shell::frame::run_frame_now(o, || frame::viewer_frame(o)) {
            lost?;
        }
        list_state.write().frame_clock = session.key_clock.ticks.load(Relaxed);
        let value = list_state.item()?;
        list_state.write().choice_before = value;
        let mut key = crate::menu::list_take_key::list_take_key(list_state, o.input);
        let names_pressed = o.input.take_names_press();
        if session.flags.quitting.is_set() {
            return Ok(Viewed::Left);
        }
        if replay.replay_view().wait_key_release.get() {
            if !devices.keys_down.is_down(usize::from(scan_codes::ESCAPE))
                && !devices.keys_down.is_down(usize::from(scan_codes::ENTER))
            {
                replay.replay_view().wait_key_release.set(false);
            }
            key = 0;
        }
        if key == scan_codes::ESCAPE {
            replay.replay_view().wait_key_release.set(true);
            replay
                .replay_view()
                .escape_count
                .set(replay.replay_view().escape_count.get().wrapping_add(1));
            if replay.replay_view().escape_count.get() == 2 {
                return Ok(Viewed::Left);
            }
            key = 0;
        }
        if key != 0 {
            replay.replay_view().escape_count.set(0);
        }
        if !race.shared.replay_file().viewer_stopped {
            let ended = step_viewed_replay::step_viewed_replay(race, system)?;
            if ended || key != 0 {
                race.shared.replay_file_mut().viewer_stopped = true;
            }
            continue;
        }
        let next = if (key as i8) <= 0 {
            Next::Unused
        } else {
            stopped_key(race, o, list, key)?
        };
        if names_pressed
            && rc2k_core::race::viewer_names::acts_on_still(key, !matches!(next, Next::Unused))
        {
            crate::net::car_names::turn();
        }
        let next = match next {
            Next::Action(action) => action_next(race, o, Some(action))?,
            other => other,
        };
        if key as i8 <= 0 || matches!(next, Next::Mark) {
            mark(race, list_state, list, key)?;
        }
        // The menu sound asked for.
        let sound = race.shared.replay_file().viewer_sound;
        race.shared.replay_file_mut().viewer_sound = 0;
        crate::sound::play_menu_sound::play_menu_sound(
            o.sound,
            o.audio,
            o.menus,
            &o.system.session.picture_clock,
            sound,
        );
        if list_state.read().list_leave {
            return Ok(Viewed::Left);
        }
        // A press in a window an action opened was not over the still picture.
        o.input.take_names_press();
    }
}

/// The action Enter does on list item `item` (none: its number names no action).
fn item_action(list: &ViewerList, item: u32) -> Option<Action> {
    Action::of(list.action(item))
}

/// An action done (none: the code of an item is no action): the items are marked again after one
/// that is an action.
fn action_next(
    race: &'static Race,
    o: Owners<'static>,
    action: Option<Action>,
) -> Result<Next, Refused> {
    Ok(match action {
        Some(action) => {
            crate::menu::replay_viewer::action::viewer_action(race, o, action)?;
            Next::Mark
        }
        None => Next::Unused,
    })
}

/// A key while stopped: where it leads.
fn stopped_key(
    race: &'static Race,
    o: Owners<'static>,
    list: &ViewerList,
    key: u8,
) -> Result<Next, Refused> {
    let list_state = &o.menus.list;
    crate::gfx::take_screenshot::take_screenshot_if_key(key, o)?;
    if race.viewer_buffers().camera_edit != 0 {
        return Ok(match key {
            scan_codes::LEFT => Next::Action(Action::Step { back: true }),
            scan_codes::RIGHT => Next::Action(Action::Step { back: false }),
            scan_codes::ESCAPE => Next::Action(Action::Undo { end_edit: true }),
            scan_codes::ENTER => Next::Action(Action::EndEdit),
            _ => Next::Unused,
        });
    }
    // The row under the buttons ("render to video", then "mods"): the down arrow from the lower row
    // reaches it, up leaves it, Enter does what the button does, the shortcut keys act as anywhere;
    // left and right lead to the camera buttons of the third and fourth part beside the render
    // button (items 0x1A and 0x1B), when the layout has them, and to the "mods" button after them.
    use crate::menu::replay_viewer::render_row::{BESIDE_RENDER, OFFERED};
    let row_here = race.shared.replay_file().index.block_count != 0;
    let render_here = OFFERED && row_here;
    let beside = |key: u8| {
        let item = BESIDE_RENDER[usize::from(key == scan_codes::RIGHT)];
        let first = list.item(item).first.get();
        (!rc2k_core::menu::list_menu::unusable(first)).then_some(item)
    };
    if crate::race::render_row::render_selected(race) {
        return Ok(match key {
            scan_codes::UP => {
                crate::race::render_row::select(race, false);
                Next::Mark
            }
            scan_codes::LEFT => match beside(key) {
                Some(item) => {
                    crate::race::render_row::select(race, false);
                    list_state.write().choice = Some(item);
                    Next::Mark
                }
                // Nothing beside it: left leaves it as up does.
                None => {
                    crate::race::render_row::select(race, false);
                    Next::Mark
                }
            },
            scan_codes::RIGHT => match beside(key) {
                Some(item) => {
                    crate::race::render_row::select(race, false);
                    list_state.write().choice = Some(item);
                    Next::Mark
                }
                None => {
                    crate::race::render_row::select_mods(race);
                    Next::Mark
                }
            },
            // The button stays chosen after the render: a key pressed then is not taken by the
            // button above it (undo, which would take back the last change).
            scan_codes::ENTER => {
                crate::race::render_row::select(race, false);
                crate::menu::replay_viewer::render_row::render(race, o)?;
                crate::race::render_row::select(race, true);
                Next::Mark
            }
            _ => shortcut(race, key),
        });
    }
    if crate::race::render_row::mods_selected(race) {
        return Ok(match key {
            scan_codes::UP => {
                crate::race::render_row::select(race, false);
                Next::Mark
            }
            scan_codes::LEFT => {
                match beside(scan_codes::RIGHT) {
                    // The camera button of the fourth part is between the two.
                    Some(item) if render_here => {
                        crate::race::render_row::select(race, false);
                        list_state.write().choice = Some(item);
                    }
                    _ => crate::race::render_row::select(race, OFFERED),
                }
                Next::Mark
            }
            scan_codes::ENTER => {
                crate::menu::replay_viewer::mods_window::show(race);
                Next::Mark
            }
            _ => shortcut(race, key),
        });
    }
    // From a camera button beside the render button, the way towards it (and, from the one
    // on the right, on to the "mods" button).
    let choice = list_state.item()?;
    if render_here
        && ((choice == BESIDE_RENDER[0] && key == scan_codes::RIGHT)
            || (choice == BESIDE_RENDER[1] && key == scan_codes::LEFT))
    {
        crate::race::render_row::select(race, true);
        return Ok(Next::Mark);
    }
    if row_here && choice == BESIDE_RENDER[1] && key == scan_codes::RIGHT {
        crate::race::render_row::select_mods(race);
        return Ok(Next::Mark);
    }
    // Down from a button of the rows whose way down is not open (the table has none, or the
    // button under it is absent or greyed): the row's first button, before the list moves the
    // highlight sideways to some other button.
    if key == scan_codes::DOWN
        && row_here
        && choice < rc2k_core::race::viewer::ROW_ITEMS
        && way_down_closed(list, choice)?
    {
        if OFFERED {
            crate::race::render_row::select(race, true);
        } else {
            crate::race::render_row::select_mods(race);
        }
        return Ok(Next::Mark);
    }
    let stepped = crate::menu::replay_viewer::list_step::list_step(
        list_state,
        key,
        Some(ReplayViewBlock::key_table()),
    )?;
    if stepped {
        return Ok(Next::Mark);
    }
    if key == scan_codes::ENTER
        && let Next::Mark = action_next(race, o, item_action(list, list_state.item()?))?
    {
        return Ok(Next::Mark);
    }
    Ok(shortcut(race, key))
}

/// A key that does its action wherever the highlight is: F1 and F2, the developer's keys when
/// they are on, and with editing the keys of `KEYS`.
fn shortcut(race: &Race, key: u8) -> Next {
    // F1 and F2 both play from here (the original has two action numbers for it).
    if key == scan_codes::F1 || key == scan_codes::F2 {
        return Next::Action(Action::PlayHere);
    }
    if race.viewer_panel().developer_keys() == 1
        && let Some(&(_, action)) = DEVELOPER.iter().find(|&&(k, _)| k == key)
    {
        return Next::Action(action);
    }
    if race.shared.replay_file().viewer_editing == 0 {
        return Next::Unused;
    }
    KEYS.iter()
        .find(|&&(k, _)| k == key)
        .map_or(Next::Unused, |&(_, action)| Next::Action(action))
}

/// Whether the down arrow from the item `from` of the rows leads nowhere: the key table has no
/// way down from it, or the item it leads to is greyed or absent.
fn way_down_closed(list: &ViewerList, from: u32) -> Result<bool, Refused> {
    let entry = ReplayViewBlock::key_table()
        .add(from.wrapping_mul(4) + 1)
        .read(1, "the viewer's key table")?[0];
    Ok((entry as i8) < 0
        || u32::from(entry) >= crate::race::viewer_list_store::ITEMS
        || rc2k_core::menu::list_menu::unusable(list.item(u32::from(entry)).first.get()))
}

/// After a move or an action: the items marked again, the highlight put where
/// it can be chosen, the key's clock.
fn mark(
    race: &Race,
    list_state: &crate::menu::list_state::ListState,
    list: &ViewerList,
    key: u8,
) -> Result<(), Refused> {
    use crate::menu::replay_viewer::list_item_unusable::list_item_unusable;
    crate::menu::replay_viewer::mark_items::mark_viewer_items(race, list)?;
    'tail: {
        if !list_item_unusable(list_state, list)? {
            break 'tail;
        }
        'reset: {
            if !rc2k_core::menu::list_menu::MOVES.contains(&key) {
                break 'reset;
            }
            // On the way it went while it cannot be chosen.
            loop {
                if !crate::menu::replay_viewer::list_step::list_step(
                    list_state,
                    key,
                    Some(ReplayViewBlock::key_table()),
                )? {
                    break;
                }
                if !list_item_unusable(list_state, list)? {
                    break 'tail;
                }
            }
            // Else back where it was.
            let value = list_state.read().choice_before;
            list_state.write().choice = Some(value);
            if !list_item_unusable(list_state, list)? {
                return Ok(());
            }
        }
        // Else item 6, or 0x13 when item 6 is marked.
        list_state.write().choice = Some(6);
        if list.item(6).first.get() & 0xC0 != 0 {
            list_state.write().choice = Some(0x13);
        }
    }
    if (key as i8) > 0 {
        let value = list_state.read().frame_clock;
        list_state.write().move_clock = value;
    }
    Ok(())
}

/// A replay that could not be opened is said so: it is skipped and the player stays in the
/// menu. The last race's slot is left out: no race may have been recorded.
pub(super) fn tell_damaged(slot: u32) {
    if slot < 100 {
        crate::race::dialogs::notice(
            rc2k_core::strings::own::id::DAMAGED_REPLAY,
            &(slot + 1).to_string(),
        );
    }
}

/// Tells the player why a replay cannot be played with the mods in force.
pub(super) fn tell_refused(why: &str) {
    crate::race::dialogs::notice(rc2k_core::strings::own::id::REPLAY_REFUSED, why);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys' actions are the ones their action numbers (the original's way of naming them)
    /// stand for.
    #[test]
    fn the_keys_do_the_actions_of_their_numbers() {
        let numbered: [(u8, u32); 30] = [
            (scan_codes::SPACE, 6),
            (scan_codes::RIGHT_ALT, 0x1A),
            (scan_codes::SLASH, 0x23),
            (scan_codes::Z, 0x13),
            (scan_codes::X, 0x11),
            (scan_codes::C, 0x1B),
            (scan_codes::V, 0x12),
            (scan_codes::A, 2),
            (scan_codes::B, 0xA),
            (scan_codes::J, 0x24),
            (scan_codes::K, 0x1C),
            (scan_codes::L, 0x1D),
            (scan_codes::O, 0xE),
            (scan_codes::P, 0x18),
            (scan_codes::N, 0xF),
            (scan_codes::M, 0x10),
            (scan_codes::L, 0x14),
            (scan_codes::S, 0x16),
            (scan_codes::MINUS, 5),
            (scan_codes::EQUALS, 7),
            (scan_codes::COMMA, 4),
            (scan_codes::PERIOD, 8),
            (scan_codes::LEFT_BRACKET, 2),
            (scan_codes::RIGHT_BRACKET, 0xA),
            (scan_codes::INSERT, 0x12),
            (scan_codes::DELETE, 0x11),
            (scan_codes::HOME, 0),
            (scan_codes::END, 0xC),
            (scan_codes::PAGE_UP, 9),
            (scan_codes::PAGE_DOWN, 3),
        ];
        for (&(key, action), (number_key, number)) in KEYS.iter().zip(numbered) {
            assert_eq!((key, Some(action)), (number_key, Action::of(number)));
        }
        let developer: [(u8, u32); 4] = [
            (scan_codes::F5, 0x26),
            (scan_codes::F6, 0x27),
            (scan_codes::F7, 0x28),
            (scan_codes::F8, 0x25),
        ];
        for (&(key, action), (number_key, number)) in DEVELOPER.iter().zip(developer) {
            assert_eq!((key, Some(action)), (number_key, Action::of(number)));
        }
        // The edited camera's keys and the two play keys.
        assert_eq!(Action::of(0x1E), Some(Action::Step { back: true }));
        assert_eq!(Action::of(0x1F), Some(Action::Step { back: false }));
        assert_eq!(Action::of(0x20), Some(Action::Undo { end_edit: true }));
        assert_eq!(Action::of(0x21), Some(Action::EndEdit));
        assert_eq!(Action::of(6), Some(Action::PlayHere));
        assert_eq!(Action::of(0x22), Some(Action::PlayHere));
    }
}
