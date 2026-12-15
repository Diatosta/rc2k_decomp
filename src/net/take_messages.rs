//! The receiving thread's turn: while a transport exists and a message comes, it is
//! counted and handled by sender and first byte:
//! - no sender: a system message;
//! - a sender not among the players: dropped (the first player is compared even with none);
//! - 0x22: a chat line (the text after the byte): the host takes it and orders it, others drop it;
//! - 0x23: a chat line in the host's order (its number, the author's id, the text), taken by a
//!   machine that is not the host;
//! - 0x40 / 0x50 (a sync round, on a machine that is not the host): answered 0x41 / 0x51 and the
//!   race flags set; a machine that has just joined takes the round of the host's first call;
//! - 0x60: the sender's stage load's percentage, noted for the loading screen's list
//!   (`net::loading`);
//! - 0x61: the sender's progress through its stage in percent, noted by its id for the lobby
//!   (`net::progress`);
//! - 0x41 / 0x51 (on the host): the player's synced byte is set;
//! - 0x62: the host's race message for a computer driver's car, in that car's inbox;
//! - bit 0x80 (a race message, 1 to 0xFF bytes): the bytes after the first stored with the time
//!   in the player's inbox under the lock;
//! - others dropped.
//!
//! Refuses more than 16 players (the blocks' room).

use crate::errors::{BadInput, Refused};
use crate::net::owner::Net;
use crate::net::receive_message::ROOM;
use crate::net::receive_message::receive_message;
use crate::net::store::{inbox_of, take_flag};
use crate::net::store_received::store_received;
use crate::net::system_message::system_message;
use crate::net::transport_send::transport_send;
use rc2k_core::net::ids::{PlayerId, Target};
use rc2k_core::net::message::{CHAT_TEXT_MOST, Message};
use rc2k_core::net::messages;

/// The players the blocks have room for.
pub const MOST_PLAYERS: u32 = rc2k_core::net::players::MOST;

/// A session joined (`menu::net_screens::start_link`): the round is taken from the host's first call.
pub fn joined(net: &Net) {
    net.vars.receiver.round_unknown.set(true);
}

pub(super) fn take_messages(
    net: &Net,
    lines: &crate::race::viewer_screen_store::NetTexts,
    clock: &crate::clock::tick_count::PictureClock,
) -> Result<(), Refused> {
    if net.race_slot.players() > MOST_PLAYERS {
        return Err(BadInput("take_messages: more than 8 players").into());
    }
    while net.link.has_transport() {
        // A message with no bytes ends the turn as no message does.
        let Some(m) = receive_message(net).filter(|m| m.size != 0) else {
            break;
        };
        let Some(sender) = m.from else {
            system_message(net, &m.data, lines)?;
            continue;
        };
        // The players' list is not rewritten while the message is handled.
        let _roster = net.lock_roster();
        // The sender among the players (the first compared even with none).
        let mut player = 0;
        let found = loop {
            if Some(sender) == net.vars.player_block(player)?.id.get() {
                break true;
            }
            player += 1;
            if player >= net.race_slot.players() {
                break false;
            }
        };
        if !found {
            continue;
        }
        let bytes = &m.data[..(m.size as usize).min(ROOM as usize)];
        let own_state = net.vars.own.state();
        // The host's own kinds of message are taken from its player only (a sender's player
        // data, which a machine writes as it likes, could say it is the host).
        let from_host = messages::from_host(
            sender,
            net.link
                .transport()
                .and_then(|transport| transport.host_player()),
        );
        // The rules of each kind are in `rc2k_core::net::messages` (`this_round`,
        // `answers_call`, `notes_answer`, `answer`).
        let parsed = Message::parse(bytes);
        if !from_host && parsed.host_only() {
            crate::net::bad_peer::dropped_message(Some(player), "a message only the host sends");
            continue;
        }
        crate::net::health::received(
            player,
            match &parsed {
                Message::Race { payload, .. } | Message::BotRace { payload, .. } => {
                    crate::net::health::counted(payload)
                }
                _ => rc2k_core::net::health::Counted::Other,
            },
            bytes.len(),
        );
        match parsed {
            // A joiner's line goes to the host, which orders it; a machine that is not the host
            // takes no such line.
            Message::Chat(_) if !own_state.is_host() => {}
            Message::Chat(mut text) => {
                // A message that fills the buffer gives up its last byte to the NUL (fixed: "A
                // full-length chat message writes past its buffer" in `wiki/Fixed-bugs.md`).
                text.truncate((ROOM as usize - 2).min(CHAT_TEXT_MOST));
                text.push(0);
                // Added to the chat by the game's thread (`net::drain_chat`), which owns the fonts.
                net.queue_chat(sender, text, None);
            }
            // The host's order for a line: its author found by id. The host takes none.
            Message::ChatRelayed {
                sequence,
                author,
                mut text,
            } => {
                // The line is kept under the author's id: the player list may be sorted again
                // before the game's thread adds it.
                let Some(author) = PlayerId::new(author) else {
                    continue;
                };
                let author_known = net.place_of(author)?.is_some();
                if own_state.is_host() || !author_known {
                    continue;
                }
                text.truncate(ROOM as usize - 2);
                text.push(0);
                net.queue_chat(author, text, Some(sequence));
            }
            Message::Loading { share } => crate::net::loading::note(sender, share),
            Message::Progress { share } => crate::net::progress::note(sender, share),
            Message::Call { ready, round } => {
                if !own_state.is_host() && take_flag(&net.vars.receiver.round_unknown) {
                    net.vars.receiver.round.set(round);
                }
                let this_round = messages::this_round(2, || (round, net.vars.receiver.round.get()));
                if !messages::answers_call(this_round, own_state) {
                    continue;
                }
                // A player who took the ready back since the host's call does not answer it.
                if ready && !own_state.is_ready() {
                    continue;
                }
                let round = net.vars.receiver.round.get();
                transport_send(
                    &net.link,
                    Target::Player(sender),
                    &Message::Answer { ready, round }.encode(),
                );
                (if ready {
                    &net.vars.all_raced
                } else {
                    &net.vars.race_over
                })
                .set(true);
            }
            Message::Answer { round, .. } => {
                let this_round = messages::this_round(2, || (round, net.vars.receiver.round.get()));
                if !messages::notes_answer(this_round, own_state) {
                    continue;
                }
                net.vars.set_synced(player as usize, true)?;
            }
            Message::Race { sequence, payload } => {
                let time = crate::clock::tick_count::tick_count(clock).get();
                let mut inboxes = net.lock_received();
                store_received(
                    sequence,
                    inbox_of(&mut inboxes, player)?,
                    time,
                    &payload.encode(),
                )?;
            }
            // The bots' authority's message for a computer driver's car (the host's, or, once it
            // has finished, the player's who took over: `net::bot_authority`): filed in that
            // car's inbox. Only for the race's bot cars, and from a player other than the host
            // only in a race being played.
            Message::BotRace { .. } if !from_host && !crate::net::left::racing() => {}
            Message::BotRace {
                car,
                sequence,
                payload,
            } => {
                if !net.race_slot.is_bot(u32::from(car)) {
                    continue;
                }
                crate::net::bots::note_sequence(sequence);
                if !from_host {
                    crate::net::bot_authority::note_sender(player);
                }
                let time = crate::clock::tick_count::tick_count(clock).get();
                let mut inboxes = net.lock_received();
                store_received(
                    sequence,
                    inbox_of(&mut inboxes, u32::from(car))?,
                    time,
                    &payload.encode(),
                )?;
            }
            Message::Malformed(_) | Message::Unknown(_) => {}
        }
    }
    Ok(())
}
