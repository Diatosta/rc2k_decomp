//! The host's ordering of the lobby chat: a line it has added to its own chat is numbered and
//! sent to every other machine's player, the author's included. TCP keeps each machine's lines
//! in the order sent, so every machine ends with the host's order; the number lets a machine
//! that took several at once keep them in it.

use crate::errors::Refused;
use crate::net::owner::Net;
use crate::net::transport_send::transport_send;
use rc2k_core::net::ids::{PlayerId, Target};
use rc2k_core::net::message::{CHAT_TEXT_MOST, Message};

/// `text` (without its NUL), written by the player `author`, sent to every player but this
/// machine's own.
pub(super) fn relay_chat(net: &Net, author: PlayerId, text: &[u8]) -> Result<(), Refused> {
    let line = Message::ChatRelayed {
        sequence: net.next_chat_sequence(),
        author: author.get(),
        text: text[..text.len().min(CHAT_TEXT_MOST)].to_vec(),
    }
    .encode();
    for n in 0..net.race_slot.players() {
        if let Some(id) = net.vars.player_block(n)?.id.get()
            && Some(id) != net.link.own_player()
        {
            transport_send(&net.link, Target::Player(id), &line);
        }
    }
    Ok(())
}
