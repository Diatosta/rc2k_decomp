//! Takes one message from DirectPlay (room for 0x100 bytes); the size is 0 if there is none
//! or it is too big. Returns the sender (0 a system message), the size and the bytes. No check
//! for a missing object: the caller makes it.

use crate::net::owner::Net;

/// The buffer's size.
pub const ROOM: u32 = 0x100;
const _: () = assert!(ROOM as usize == crate::net::dp_session::MESSAGE_MOST);

/// A message taken (`size` 0: none).
#[derive(Clone, Copy, Debug)]
pub struct Received {
    pub from: u32,
    pub size: u32,
    /// The message's bytes, the rest of the room 0.
    pub data: [u8; ROOM as usize],
}

pub fn receive_message(net: &Net) -> Received {
    let mut data = [0u8; ROOM as usize];
    let r = crate::net::dp_objects::receive(net.link.dplay(), &mut data);
    let mut taken = Received {
        from: r.from_to.map_or(0, |(from, _to)| from),
        size: r.size.unwrap_or(ROOM),
        data: [0; ROOM as usize],
    };
    if r.result == 0 {
        let size = (r.size.unwrap_or(0) as usize).min(data.len());
        taken.data[..size].copy_from_slice(&data[..size]);
    } else {
        taken.size = 0;
    }
    taken
}
