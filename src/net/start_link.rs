//! A network game from the menu's host (1) and join (2) items: the player's settings and
//! record are set up, connections listed, the saved or a chosen connection made, then the session
//! hosted, or sessions listed and one joined (failures show messages 0x154 / 0x155). Then the
//! chat is cleared and the lobby and the race run in turn until the lobby is left; the network is
//! then stopped.
//!
//! Escape on the sessions' list goes back to the menu without a message.

use crate::errors::Refused;
use crate::net::choose_session::Pick;
use crate::net::invite::Invite;
use crate::net::lobby::log_bytes;
use crate::owners::Owners;
use crate::race::viewer_screen_store::texts;
use rc2k_core::net::players::State;

const NO_CONNECTION: u32 = 0x154;
const NO_SESSION: u32 = 0x155;

/// How the link went.
enum Way {
    /// To the lobby.
    On,
    /// Message `n`, then the end.
    Message(u32),
    /// The end.
    End,
    /// Hosting failed: the port (the number) is held by another program, then the end.
    PortInUse(u16),
}

/// How the network game was asked for.
#[derive(Clone, Copy)]
enum How {
    /// By the menu's item: the player chooses the connection (unless one is saved) and session.
    Menu,
    /// By the command line: the first session listed is joined.
    Launched,
    /// By an invitation: its connection, and its session when it names one.
    Invited(Invite),
}

fn link(o: Owners<'static>, how: How) -> Result<Way, Refused> {
    let net = o.net;
    let lines = &crate::race::viewer_screen_store::NET_TEXTS;
    let vars = &net.vars;
    use crate::net::*;
    if !find_connections::find_connections(net, o.strings, lines)? {
        why("no network connection was found");
        return Ok(Way::Message(NO_CONNECTION));
    }
    let found = match how {
        How::Invited(invite) => {
            // The invitation's connection is made whatever the saved one is; when it is not
            // there (no Steam running) the invitation cannot be followed.
            let Some(connection) = find_saved_connection::find_connection(net, &invite.provider)?
            else {
                why("the invitation's connection is not available");
                return Ok(Way::End);
            };
            Some(connection)
        }
        _ => find_saved_connection::find_saved_connection(net)?,
    };
    let connection = match found {
        Some(saved) => saved,
        None => {
            let chosen = choose_connection::choose_connection(o)?;
            if (chosen as i32) < 0 {
                return Ok(Way::End);
            }
            chosen
        }
    };
    keep_connection::keep_connection(net, connection)?;
    if !connecting::connecting(o, lines, connection)? {
        why("the connection could not be made");
        return Ok(Way::Message(NO_CONNECTION));
    }
    if net.lobby().mode.get() == 1 {
        vars.own.set_state(vars.own.state().with(State::HOST));
        return Ok(if hosting::hosting(o, lines)? {
            Way::On
        } else if let Some(port) = crate::net::dp_objects::take_port_in_use() {
            Way::PortInUse(port)
        } else {
            why("the session could not be hosted (the lines above say why)");
            Way::Message(NO_SESSION)
        });
    }
    if !find_sessions::find_sessions(o, lines)? {
        why("no session was found to join");
        return Ok(Way::Message(NO_SESSION));
    }
    let mut pick = match how {
        How::Menu => Pick::List,
        How::Launched => Pick::First,
        How::Invited(invite) => invite.instance.map_or(Pick::First, Pick::Instance),
    };
    loop {
        let session = choose_session::choose_session(o, lines, pick)?;
        // Escape (a negative choice) goes back to the menu: nothing failed.
        if (session as i32) < 0 {
            why("no session was chosen");
            return Ok(Way::End);
        }
        if joining::joining(o, lines, session)? {
            return Ok(Way::On);
        }
        if password::cancelled() {
            // Back from a locked session's password question: to the list of sessions again
            // (a game started from the command line has no list to go back to; an invitation
            // goes to the list, where the player chooses).
            if matches!(how, How::Launched) {
                return Ok(Way::End);
            }
            pick = Pick::List;
            continue;
        }
        return Ok(if password::refused() {
            Way::Message(rc2k_core::strings::own::id::PASSWORD_REFUSED)
        } else {
            why("the session could not be joined (the lines above say why)");
            Way::Message(NO_SESSION)
        });
    }
}

/// Logs why the link ends with a failure message.
fn why(reason: &str) {
    crate::program_log::log(&format!("net: {reason}"));
}

/// A network game in `mode` (1 host, 2 join), as the menu's items start it.
pub fn start_link(o: crate::owners::Owners<'static>, mode: u32) -> Result<(), Refused> {
    run(o, mode, How::Menu)
}

/// A network game from the command line (`menu::launch`): as the menu's, with the session
/// joined as soon as one is listed, instead of waiting for a choice from the sessions' list.
pub fn start_link_launched(o: crate::owners::Owners<'static>, mode: u32) -> Result<(), Refused> {
    run(o, mode, How::Launched)
}

/// The network game an accepted invitation asks for: a join, as the menu's item makes it, with
/// the invitation's connection and session in place of the player's choices.
pub fn start_link_invited(
    o: crate::owners::Owners<'static>,
    invite: Invite,
) -> Result<(), Refused> {
    run(o, 2, How::Invited(invite))
}

/// Whether the player's car and the mods in force can take part in a network game: the other
/// machines have the game's own cars and play, so a car a mod adds is not taken as its model (the
/// player is told and chooses one of the game's), and mods that change play are named in a notice
/// and the game does not start. Nothing is joined or hosted when this says no.
fn fits_a_network_game(o: crate::owners::Owners<'static>) -> Result<bool, Refused> {
    let menus = o.menus;
    let car = menus.play.slots.records[0].get().car_number;
    if car >= rc2k_core::race::car_def::CARS as u32 {
        let name = crate::mods::text(crate::mods::car_name_id(car));
        crate::error_dialog::notice(&crate::error_dialog::text_with(
            rc2k_core::strings::own::id::NET_MOD_CAR,
            &String::from_utf8_lossy(&name),
        ));
        crate::net::choose_car::choose_car(o, &o.net.vars)?;
        if menus.play.slots.records[0].get().car_number >= rc2k_core::race::car_def::CARS as u32 {
            why("the car is a mod's and no car of the game was chosen");
            return Ok(false);
        }
    }
    let set = crate::mods::play_set();
    if !set.is_vanilla() {
        why(&format!("mods that change play are in force: {set}"));
        crate::error_dialog::notice(&crate::error_dialog::text_with(
            rc2k_core::strings::own::id::NET_MODS,
            &set.to_string(),
        ));
        return Ok(false);
    }
    Ok(true)
}

fn run(o: crate::owners::Owners<'static>, mode: u32, how: How) -> Result<(), Refused> {
    let (net, race) = (o.net, o.race);
    let vars = &net.vars;
    use crate::net::*;
    log_bytes(
        &crate::race::viewer_screen_store::NET_TEXTS.text(texts::NET_STARTING_LINK),
        true,
        2,
    );
    let menus = o.menus;
    if !fits_a_network_game(o)? {
        return Ok(());
    }
    net.lobby().mode.set(mode);
    take_player_settings::take_player_settings(race, &menus.play.slots);
    // The first car took the first player's controls.
    o.input.race_players[0].store(0, std::sync::atomic::Ordering::Relaxed);
    fill_own_player::fill_own_player(race, net, &menus.play.slots, &menus.options.snapshot())?;
    show_background::show_background(o)?;
    match link(o, how)? {
        Way::Message(n) => show_message::show_message(o, n)?,
        Way::End => {}
        Way::PortInUse(port) => show_message::show_port_in_use(o, port)?,
        Way::On => {
            net.race_slot.begin();
            if mode == 2 {
                take_messages::joined(net);
            }
            {
                let _received = net.lock_received();
                clear_chat::clear_chat(vars);
                net.take_waiting_chat();
            }
            vars.receiver.sync.set(0);
            net.lobby().sequence.set(0x80);
            net.lobby().after_race.set(0);
            net.lobby().replay_kept.set(0);
            loop {
                vars.all_raced.set(0);
                vars.race_over.set(0);
                crate::sound::play_tune_4::play_tune_4(o);
                if (lobby_loop::lobby_loop(o)? as i32) < 0 {
                    break;
                }
                close_if_host::close_if_host(net, &crate::race::viewer_screen_store::NET_TEXTS);
                if lets_rally::lets_rally(o)? {
                    break;
                }
            }
        }
    }
    log_bytes(
        &crate::race::viewer_screen_store::NET_TEXTS.text(texts::NET_STOPPING_LINK),
        true,
        2,
    );
    stopping::stopping(o, &crate::race::viewer_screen_store::NET_TEXTS)?;
    crate::sound::play_tune_3::play_tune_3(o);
    // An invitation accepted during the game is not followed after it.
    crate::net::invite::forget();
    Ok(())
}
