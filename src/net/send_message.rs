//! A race message to every player: the sequence byte (incremented, top bit set) and the payload
//! are sent with `net::transport_send`. Refuses a message over the 0x100 bytes a message has room
//! for.

use crate::errors::Refused;
use crate::net::owner::Net;
use crate::net::transport_send::transport_send;
use rc2k_core::net::inbox;
use rc2k_core::net::message::{Message, Payload};

/// Sends `payload` as the next race message.
pub(super) fn send_payload(net: &Net, payload: Payload) -> Result<(), Refused> {
    if crate::net::health::sends_stopped() {
        return Ok(());
    }
    let payload = crate::net::health::spoilt(payload);
    crate::net::health::sent(crate::net::health::counted(&payload));
    let sequence = inbox::next_sequence(net.lobby().vals().sequence);
    let message = Message::Race { sequence, payload }.encode_for_send()?;
    net.lobby().vals_mut().sequence = sequence;
    transport_send(&net.link, net.link.send_target(), &message);
    Ok(())
}

/// Sends `bytes` as the payload of the next race message (the framing tests' entry).
#[cfg(test)]
pub(super) fn send_message(net: &Net, bytes: &[u8]) -> Result<(), Refused> {
    send_payload(net, Payload::parse(bytes))
}
