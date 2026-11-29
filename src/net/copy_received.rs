//! Under the received messages' lock (the guard is passed in), copies each player's received
//! messages for `net::apply_received`, then resets the count and moves the newest sequence to
//! the oldest. The loop runs at least once. Refuses more than the 8 players there are blocks for.

use crate::errors::{BadInput, Refused};
use crate::net::owner::Net;
use crate::net::store::inbox_of;
use rc2k_core::net::inbox::{self, Inbox};

/// The blocks' room: 8 players.
pub const MOST_PLAYERS: u32 = rc2k_core::net::players::MOST;

/// A player's messages handed over: how many, and their records.
pub(super) struct Handed {
    pub count: u32,
    pub records: Vec<u8>,
}

/// Every player's messages handed over, in the players' order (a game without cars still hands
/// over the first player's inbox).
pub(super) fn copy_received(net: &Net, inboxes: &mut [Inbox; 8]) -> Result<Vec<Handed>, Refused> {
    let count = net.race_slot.cars();
    if count > MOST_PLAYERS {
        return Err(BadInput("more than the blocks' 8 players").into());
    }
    let mut handed = Vec::new();
    for player in 0..count.max(1) {
        // The logic is in `rc2k_core::net::inbox::hand_over`, on the inbox.
        let (count, records) = inbox::hand_over(inbox_of(inboxes, player)?);
        handed.push(Handed { count, records });
    }
    Ok(handed)
}
