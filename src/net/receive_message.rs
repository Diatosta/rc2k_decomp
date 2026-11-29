//! Takes one message from the transport (room for 0x100 bytes). Returns the sender (none: a
//! system message) and the bytes, or nothing when none waits. No check for a missing transport:
//! the caller makes it.

use crate::net::owner::Net;
use rc2k_core::net::ids::PlayerId;

/// The room a message has.
pub const ROOM: u32 = 0x100;
const _: () = assert!(ROOM as usize == crate::net::dp_session::MESSAGE_MOST);

/// A message taken.
#[derive(Clone, Copy, Debug)]
pub struct Received {
    /// The sending player; none for a system message.
    pub from: Option<PlayerId>,
    /// The message's size.
    pub size: u32,
    /// The message's bytes, the rest of the room 0.
    pub data: [u8; ROOM as usize],
}

pub fn receive_message(net: &Net) -> Option<Received> {
    let packet = net.link.transport()?.receive()?;
    // Every message waiting fits the room (`dp_session` drops longer ones).
    let mut taken = Received {
        from: packet.from,
        size: packet.data.len().min(ROOM as usize) as u32,
        data: [0; ROOM as usize],
    };
    taken.data[..taken.size as usize].copy_from_slice(&packet.data[..taken.size as usize]);
    Some(taken)
}
