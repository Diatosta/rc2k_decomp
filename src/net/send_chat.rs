//! Sends this player's chat message. The host adds it to its chat and sends it on to everyone
//! with its number (`net::relay_chat`); a joiner sends it to the host alone as a chat message (`"`
//! and the text, no NUL) and shows it when the host's order brings it back, so the same lines
//! show in the same order on every machine. Refuses what `net::add_chat_line` refuses.

use crate::errors::Refused;
use crate::gfx::owner::Gfx;
use crate::net::add_chat_line::{add_chat_line, text_in};
use crate::net::owner::Net;
use crate::net::transport_send::transport_send;
use rc2k_core::net::ids::Target;
use rc2k_core::net::message::{CHAT_TEXT_MOST, Message};
pub(crate) fn send_chat(
    net: &Net,
    gfx: &'static Gfx,
    player: u32,
    message: &[u8],
) -> Result<(), Refused> {
    crate::net::drain_chat::drain_chat(net, gfx)?;
    let text = text_in(message)?;
    let text = &text[..text.len().min(CHAT_TEXT_MOST)];
    if net.vars.own.state().is_host() {
        add_chat_line(net, gfx, player, message)?;
        if !text.is_empty()
            && let Some(own) = net.link.own_player()
        {
            crate::net::relay_chat::relay_chat(net, own, text)?;
        }
        return Ok(());
    }
    let line = Message::Chat(text.to_vec()).encode();
    let host = net
        .link
        .transport()
        .and_then(|transport| transport.host_player())
        .map_or_else(|| net.link.send_target(), Target::Player);
    transport_send(&net.link, host, &line);
    Ok(())
}
