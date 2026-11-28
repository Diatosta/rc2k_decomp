//! The lobby: players listed once a second, keys to the chat message while one is typed, else
//! left and right move over the items (ready, car, stage, chat, and after a race the one that saves its replay), Enter acts on one, 0x0F toggles
//! the gaps' display, Escape leaves. On the host, once two or more players are all ready, each is
//! sent "@" with the sync counter until all have answered; then everyone races and the loop ends
//! with 1. After a race, the "after a race" state ends when no player is still racing (a player
//! who joined since never has the raced bit), and the host opens the session again
//! (`net::enable_new_players`). Returns 1 (the race) or -1 (left).

use crate::errors::Refused;
use crate::menu::net_screens::screen_calls::{list_key, other_key};
use crate::net::lobby::run_frame;
use crate::net::owner::Net;
use crate::net::player_sync::{all_states, sync};
use crate::net::store::NetShared;
use crate::owners::Owners;
use rc2k_core::input::scan_codes;
use rc2k_core::net::players::State;
use rc2k_core::net::screens;
use rc2k_core::net::screens::LIST_REFRESH_MS;
use rc2k_core::system::time::Millis;

/// The lobby's own background back in the picture buffer, after a screen of another (the replay
/// slots', the options') drew its own into it.
fn restore_background(o: Owners<'static>) -> Result<(), Refused> {
    crate::menu::net_screens::show_background::show_background(o)
}

/// An item move: from the highlight by `step` while it lands on an item that is off.
fn step_item(
    list_state: &crate::menu::list_state::ListState,
    net: &Net,
    vars: &NetShared,
    step: u32,
) {
    loop {
        let value = list_state.read().choice.wrapping_add(step);
        list_state.write().choice = value;
        let c = list_state.read().choice;
        if c == 1 && !net.lobby().vals().car_item {
            continue;
        }
        if c == 2 && !vars.stage_item.is_set() {
            continue;
        }
        break;
    }
}

/// Takes the keys that come in the next moments and drops them: a key held down from the screen
/// before (a race's results) repeats for a while.
fn settle_keys(input: &crate::input::owner::Input) {
    let until = std::time::Instant::now() + std::time::Duration::from_millis(400);
    while std::time::Instant::now() < until {
        if crate::input::take_key::take_key(input) == 0 {
            crate::clock::sleep::sleep(5);
        }
    }
}

/// How the lobby ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LobbyEnd {
    /// Everyone is ready: the race is on.
    Race,
    /// The lobby was left.
    Left,
}

pub(super) fn lobby_loop(o: Owners<'static>) -> Result<LobbyEnd, Refused> {
    let (net, system) = (o.net, o.system);
    let list_state = &o.menus.list;
    net.race_slot.set_players(0);
    net.race_slot.set_bots(0);
    net.lobby().vals_mut().racing = false;
    // The last race's loading figures do not show in the next.
    crate::net::loading::clear();
    crate::net::progress::clear();
    crate::menu::net_screens::show_background::show_background(o)?;
    let now = system.session.key_clock.ticks.get();
    list_state.write().move_clock = now;
    list_state.write().key_clock = now;
    net.lobby().edit.vals_mut().edited = None;
    // A key still held from the race's last screen (Enter) is not an Enter on the chat item,
    // which would open the chat before anyone asked for it.
    settle_keys(o.input);
    list_state.write().choice = 3;
    let tick = crate::clock::tick_count::tick_count(&system.session.picture_clock).get();
    net.lobby().vals_mut().listed_at = tick;
    net.lobby().vals_mut().sync_clock = tick;
    net.vars.sync_first.set(true);
    net.vars
        .receiver
        .round
        .set(net.vars.receiver.round.get().wrapping_add(1));
    net.lobby().vals_mut().car_item = true;
    net.vars.stage_item.set(net.vars.own.state().is_host());
    let mut syncing = false;
    loop {
        run_frame(o, || crate::menu::net_screens::lobby_frame::lobby_frame(o))?;
        // The session is gone (the host left or put this machine out): the lobby ends.
        if !net.link.has_transport() {
            break;
        }
        let tick = crate::clock::tick_count::tick_count(&system.session.picture_clock);
        if tick.has_reached(Millis::new(net.lobby().vals().listed_at).after(LIST_REFRESH_MS)) {
            net.lobby().vals_mut().listed_at = tick.get();
            // A failed listing is never reported here (`refresh_players` drops the result;
            // kept as is).
            crate::net::list_players::refresh_players(net)?;
        }
        list_state.write().frame_clock = system.session.key_clock.ticks.get();
        let key = list_key(list_state, o.input)?;
        let mut moved = false;
        if net.lobby().edit.vals().edited.is_some() {
            crate::menu::net_screens::chat_key::chat_key(o.strings, net, key, o.gfx)?;
        } else {
            let ready = net.vars.own.state().is_ready();
            let replay_kept = net.lobby().vals().replay_kept;
            let choice = list_state.read().choice;
            if !ready && (key == scan_codes::UP || key == scan_codes::DOWN) {
                // Up and down change between the bottom row and the one above it.
                let to = screens::other_row_item(choice, key == scan_codes::UP);
                if to != choice {
                    list_state.write().choice = to;
                    moved = true;
                }
            } else if !ready
                && (key == scan_codes::RIGHT || key == scan_codes::LEFT)
                && choice >= screens::UPPER_ROW_FIRST
            {
                // Within the upper row.
                let to = screens::upper_row_step(
                    choice,
                    key == scan_codes::LEFT,
                    replay_kept,
                    net.vars.own.state().is_host(),
                );
                list_state.write().choice = to;
                moved = true;
            } else if !ready && key == scan_codes::RIGHT {
                step_item(list_state, net, &net.vars, u32::MAX);
                if net.lobby().vals().after_race && (list_state.read().choice as i32) < 1 {
                    list_state.write().choice = 1;
                }
                if (list_state.read().choice as i32) < 0 {
                    list_state.write().choice = 0;
                }
                moved = true;
            } else if !ready && key == scan_codes::LEFT {
                step_item(list_state, net, &net.vars, 1);
                if list_state.read().choice > 3 {
                    list_state.write().choice = 3;
                }
                moved = true;
            } else if ready && (key == scan_codes::RIGHT || key == scan_codes::LEFT) {
                // While ready the highlight moves only between the chat and the ready button,
                // which takes the ready back.
                list_state.write().choice = if key == scan_codes::RIGHT { 0 } else { 3 };
                moved = true;
            } else if key == scan_codes::ENTER {
                match list_state.read().choice {
                    0 => {
                        let state = net.vars.own.state();
                        // Pressed again, "ready" is taken back, and the others hear of it at
                        // once.
                        net.vars.own.set_state(if state.is_ready() {
                            state.made_not_ready()
                        } else {
                            state.made_ready()
                        });
                        if state.is_ready() {
                            crate::net::list_players::refresh_players(net)?;
                        }
                        list_state.write().choice = 3;
                        moved = true;
                    }
                    1 | 2 => {
                        if list_state.read().choice == 1 {
                            crate::menu::net_screens::choose_car::choose_car(o, &net.vars)?;
                        } else {
                            crate::menu::net_screens::choose_stage::choose_stage(o, &net.vars)?;
                        }
                        crate::net::list_players::refresh_players(net)?;
                        moved = true;
                    }
                    3 => {
                        crate::menu::net_screens::begin_chat::begin_chat(net, list_state)?;
                        moved = true;
                    }
                    screens::SETTINGS_ITEM => {
                        // The options of the menu after a stage: audio, display, the advanced
                        // page and the players' details; the lobby has its own car button, so
                        // the cars' specifications are left out.
                        crate::menu::in_game_options_items::show_in_game_options(o.menus)?;
                        crate::menu::in_game_options_items::hide_car_specs(o.menus)?;
                        crate::menu::in_game_options_loop::run(o)?;
                        restore_background(o)?;
                        moved = true;
                    }
                    // The host's switch for the computer drivers; the others only see it.
                    screens::BOTS_ITEM if net.vars.own.state().is_host() => {
                        crate::net::bots::cycle_own_setting(net)?;
                        moved = true;
                    }
                    screens::START_ITEM if net.vars.own.state().is_host() => {
                        crate::net::bots::toggle_own_start(net)?;
                        moved = true;
                    }
                    screens::SAVE_REPLAY_ITEM if net.lobby().vals().replay_kept => {
                        // The last race's replay into a slot chosen (the viewer's screens).
                        let viewed = crate::menu::replay_viewer::replay_mode::replay_mode(
                            o.race,
                            o,
                            crate::menu::replay_viewer::Mode::SaveLast,
                        )?;
                        restore_background(o)?;
                        if viewed == crate::menu::replay_viewer::Viewed::NotSaved {
                            crate::menu::net_screens::show_message::show_own_text(
                                o,
                                rc2k_core::strings::own::id::REPLAY_NOT_SAVED,
                            )?;
                            restore_background(o)?;
                        }
                        moved = true;
                    }
                    _ => {}
                }
            } else if key == scan_codes::TAB {
                let show_gaps = !net.lobby().vals().show_gaps;
                net.lobby().vals_mut().show_gaps = show_gaps;
                moved = true;
            } else if key == scan_codes::ESCAPE {
                list_state.write().choice = u32::MAX;
                return Ok(LobbyEnd::Left);
            } else {
                other_key(o, key)?;
            }
        }
        if moved {
            let value = list_state.read().frame_clock;
            list_state.write().move_clock = value;
        }
        let everyone_ready = net.vars.own.state().is_host()
            && net.race_slot.players() >= 2
            && all_states(&net.vars, State::READY, net.race_slot.players()) == State::READY;
        if everyone_ready {
            syncing = true;
            if sync(net, &system.session.picture_clock, true)? {
                net.vars.all_raced.set(true);
            }
        } else if syncing {
            // A player took the ready back: the answers heard so far are of a round that
            // does not count any more.
            syncing = false;
            net.vars.sync_first.set(true);
            net.vars
                .receiver
                .round
                .set(net.vars.receiver.round.get().wrapping_add(1));
        }
        if net.vars.all_raced.is_set() {
            list_state.write().choice = 1;
            return Ok(LobbyEnd::Race);
        }
        // Waits for no player to be still racing: a player who joined since the race never has
        // the raced bit.
        if net.race_slot.players() >= 1
            && rc2k_core::net::players::none_racing(net.race_slot.players(), |n| {
                net.vars.player_block_or_end(n).record.state()
            })
        {
            net.lobby().vals_mut().after_race = false;
            crate::net::disable_new_players::enable_new_players(net);
        }
        if system.session.flags.quitting.is_set() {
            break;
        }
    }
    list_state.write().choice = u32::MAX;
    Ok(LobbyEnd::Left)
}
