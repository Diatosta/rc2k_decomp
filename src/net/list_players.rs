//! Sends this machine's record to the others as its player data; unless a race is on, lists
//! the players afresh, reads each one's record into its block, sorts the blocks by id and finds
//! this machine's player among them. Returns true when found; false for no transport, a
//! failed listing or a missing player. More than eight players (possible only during a race) are
//! refused.

use crate::errors::{BadInput, Refused};
use crate::net::owner::Net;
use crate::net::sort_players::{bubble_blocks, swap_blocks};
use rc2k_core::net::lists::Flow;
use rc2k_core::net::players;

/// The bytes of a player's record.
const RECORD_ROOM: usize = rc2k_core::net::record::LEN;
pub(super) fn list_players(net: &Net) -> Result<bool, Refused> {
    let (vars, link) = (&net.vars, &net.link);
    let Some(transport) = link.transport() else {
        return Ok(false);
    };
    if let Some(own) = link.own_player() {
        // A record that cannot be set (the session is lost) is told by the session's own
        // messages.
        let _ = transport.set_player_data(own, &vars.own.bytes());
    }
    // The list is made aside and published at once, under the roster's lock, which the
    // receiving thread holds while it handles a message of a player.
    let mut listed = None;
    if !net.lobby().vals().racing {
        let found = std::cell::RefCell::new(crate::net::player_found::Found::new());
        let result = transport.players().map(|players| {
            for player in &players {
                if crate::net::player_found::callback(&found, player) == Flow::Stop {
                    break;
                }
            }
        });
        listed = Some((result, found.into_inner()));
    }
    let _roster = net.lock_roster();
    if let Some((result, found)) = listed {
        crate::net::player_found::publish(net, &found)?;
        if result.is_err() {
            return Ok(false);
        }
    }
    let players = net.race_slot.players();
    if players > players::MOST {
        return Err(BadInput("more than eight players").into());
    }
    for n in 0..players {
        let player = vars.player_block(n)?;
        // A player gone since the listing, or one whose data is longer than the record, is
        // passed over.
        if let Some(id) = player.id.get()
            && let Ok(data) = transport.player_data(id)
            && data.len() <= RECORD_ROOM
        {
            player.record.set_bytes(&data);
            keep_to_tables(n, &player.record);
            // Who the host is, is the transport's word, never a player's own record.
            if transport.on_host(id) == Some(false) {
                keep_a_guest(n, &player.record);
            }
        }
    }
    // The logic is in `rc2k_core::net::players` (`bubble` by the ids, `find_own`).
    let id = |n: u32| vars.player_block_or_end(n).id.get();
    bubble_blocks(
        players,
        |k| id(k) > id(k + 1),
        |k| swap_blocks(vars.player_block(k)?, vars.player_block(k + 1)?),
    )?;
    match players::find_own(link.own_player(), net.race_slot.players(), |n| {
        vars.player_block_or_end(n).id.get()
    }) {
        Ok(n) => {
            net.race_slot.set_player(n);
            Ok(true)
        }
        Err(_) => Ok(false),
    }
}

/// The record of player `n` put back where a peer sent a car or nationality past what the lobby
/// and the race set-up have tables for (it would end the game of every other machine), told
/// once in the log.
fn keep_to_tables(n: u32, record: &crate::net::store::SharedRecord) {
    static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let (held, changed) = record
        .get()
        .get()
        .sanitised(crate::race::active_cars::count());
    if !changed {
        return;
    }
    record.update(|r| r.set_bytes(&held.to_bytes()));
    if !TOLD.swap(true, std::sync::atomic::Ordering::Relaxed) {
        crate::program_log::log(&format!(
            "net: player {}'s record names a car or flag that does not exist: set to the first",
            n + 1
        ));
    }
}

/// The record of player `n`, who is not the session's host, with the host's mark taken off when a
/// peer set it on itself (it would set the stage and the opponents for every machine), told once
/// in the log.
fn keep_a_guest(n: u32, record: &crate::net::store::SharedRecord) {
    static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let (held, changed) = record.get().get().as_guest();
    if !changed {
        return;
    }
    record.update(|r| r.set_bytes(&held.to_bytes()));
    if !TOLD.swap(true, std::sync::atomic::Ordering::Relaxed) {
        crate::program_log::log(&format!(
            "net: player {} is not the host but its record says so: the mark is taken off",
            n + 1
        ));
    }
}

/// `net::list_players` with its result dropped, so a failed listing is never reported to the
/// caller (as the game does).
pub(crate) fn refresh_players(net: &Net) -> Result<(), Refused> {
    list_players(net)?;
    Ok(())
}
