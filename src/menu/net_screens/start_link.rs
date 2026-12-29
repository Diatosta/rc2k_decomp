//! A network game from the menu's host (1) and join (2) items: the player's settings and
//! record are set up, connections listed, the saved or a chosen connection made, then the session
//! hosted, or sessions listed and one joined (failures show messages 0x154 / 0x155). Then the
//! chat is cleared and the lobby and the race run in turn until the lobby is left; the network is
//! then stopped.
//!
//! Escape on the sessions' list goes back to the menu without a message.

use crate::errors::Refused;
use crate::menu::net_screens::choose_session::Pick;
use crate::net::invite::Invite;
use crate::net::lobby::log_bytes;
use crate::owners::Owners;
use crate::race::viewer_screen_store::texts;
use rc2k_core::net::players::State;
use rc2k_core::net::screens::LinkMode;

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
    // No course of an earlier session is ordered, built or awaited in this one.
    crate::net::course::forget();
    use crate::menu::net_screens::*;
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
            let Some(chosen) = choose_connection::choose_connection(o)? else {
                return Ok(Way::End);
            };
            chosen
        }
    };
    keep_connection::keep_connection(net, connection)?;
    // Joining from the menu over TCP/IP begins with the host's address.
    if matches!(how, How::Menu)
        && net.lobby().mode.get() == LinkMode::Join
        && net.setup().saved_connection.read() == rc2k_core::net::address::SP_TCPIP
        && !address_prompt::ask(o)?
    {
        return Ok(Way::End);
    }
    if !connecting::connecting(o, lines, connection)? {
        why("the connection could not be made");
        return Ok(Way::Message(NO_CONNECTION));
    }
    if net.lobby().mode.get() == LinkMode::Host {
        vars.own.set_state(vars.own.state().with(State::HOST));
        return Ok(if hosting::hosting(o, lines)? {
            Way::On
        } else if let Some(port) = crate::net::transport::take_port_in_use() {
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
        // Escape goes back to the menu: nothing failed.
        let Some(session) = choose_session::choose_session(o, lines, pick)? else {
            why("no session was chosen");
            return Ok(Way::End);
        };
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

/// A network game in `mode` (host or join), as the menu's items start it.
pub fn start_link(o: crate::owners::Owners<'static>, mode: LinkMode) -> Result<(), Refused> {
    run(o, mode, How::Menu)
}

/// A network game from the command line (`menu::launch`): as the menu's, with the session
/// joined as soon as one is listed, instead of waiting for a choice from the sessions' list.
pub fn start_link_launched(
    o: crate::owners::Owners<'static>,
    mode: LinkMode,
) -> Result<(), Refused> {
    run(o, mode, How::Launched)
}

/// The network game an accepted invitation asks for: a join, as the menu's item makes it, with
/// the invitation's connection and session in place of the player's choices.
pub fn start_link_invited(
    o: crate::owners::Owners<'static>,
    invite: Invite,
) -> Result<(), Refused> {
    run(o, LinkMode::Join, How::Invited(invite))
}

/// The player's car made one the session can have. The session is played with the host's mods: a
/// hosting machine plays with its own, so its car is one of them, and a joining machine does not
/// know the host's mods yet, so a car a mod adds is put aside for the game's first car until the
/// host's mods are in force (`mods_join::joined`), when the car is looked at again.
fn use_a_car_the_session_has(
    o: crate::owners::Owners<'static>,
    mode: LinkMode,
) -> Result<(), Refused> {
    let limit = if mode == LinkMode::Join {
        rc2k_core::race::car_def::CARS as u32
    } else {
        crate::race::active_cars::count() as u32
    };
    crate::mods::reset_cars_past(o, limit)
}

/// The player's car looked at again once the session's mods are in force: a car that is not one
/// of them is the game's first, and the car the other players see is the player's now.
fn car_in_session(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    crate::mods::reset_stale_cars(o)?;
    let chosen = o.data.slots.records[0].get();
    o.net.vars.own.update(|r| {
        r.set_car(chosen.car_number);
        r.set_byte(rc2k_core::net::record::COLOURS, chosen.gearing as u8);
    });
    Ok(())
}

fn run(o: crate::owners::Owners<'static>, mode: LinkMode, how: How) -> Result<(), Refused> {
    let data = o.data;
    let (net, race) = (o.net, o.race);
    let vars = &net.vars;
    use crate::menu::net_screens::*;
    use crate::net::*;
    log_bytes(
        &crate::race::viewer_screen_store::NET_TEXTS.text(texts::NET_STARTING_LINK),
        true,
        2,
    );
    use_a_car_the_session_has(o, mode)?;
    net.lobby().mode.set(mode);
    let menus = o.menus;
    take_player_settings::take_player_settings(race, &data.slots);
    // The first car took the first player's controls.
    o.input.race_players[0].store(0, std::sync::atomic::Ordering::Relaxed);
    fill_own_player::fill_own_player(race, net, &data.slots, &menus.options.snapshot())?;
    show_background::show_background(o)?;
    match link(o, how)? {
        Way::Message(n) => show_message::show_message(o, n)?,
        Way::End => {}
        Way::PortInUse(port) => show_message::show_port_in_use(o, port)?,
        Way::On => {
            net.race_slot.begin();
            if mode == LinkMode::Join {
                take_messages::joined(net);
            }
            // The session is played with the host's mods: the machine that joined puts them in
            // force (taking from the host what it lacks, if the player agrees) and takes them
            // away again when the session ends.
            let in_force = if mode == LinkMode::Join {
                match crate::menu::net_screens::mods_join::joined(o)? {
                    Some(in_force) => {
                        car_in_session(o)?;
                        Some(in_force)
                    }
                    None => {
                        why("the host's mods could not be put in force");
                        None
                    }
                }
            } else {
                None
            };
            // Not joined (the player was told why): the link is closed at once.
            let go_on = mode != LinkMode::Join || in_force.is_some();
            if go_on {
                clear_chat::clear_chat(net);
                net.take_waiting_chat();
                vars.receiver.round.set(0);
                net.lobby().vals_mut().sequence = 0x80;
                net.lobby().vals_mut().after_race = false;
                net.lobby().vals_mut().replay_kept = false;
                loop {
                    vars.all_raced.set(false);
                    vars.race_over.set(false);
                    crate::sound::play_tune_4::play_tune_4(o);
                    if lobby_loop::lobby_loop(o)? == lobby_loop::LobbyEnd::Left {
                        break;
                    }
                    close_if_host::close_if_host(net, &crate::race::viewer_screen_store::NET_TEXTS);
                    if lets_rally::lets_rally(o)? {
                        break;
                    }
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
    crate::net::mods_online::forget_session_mods();
    crate::net::course::forget();
    Ok(())
}
