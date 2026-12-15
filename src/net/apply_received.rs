//! Applies, player by player, the messages copied by `net::copy_received` since the last step.
//! Refuses no players and more than 8.

use crate::errors::{BadInput, Refused};
use crate::net::apply_message::apply_message;
use crate::net::copy_received::{Handed, MOST_PLAYERS, copy_received};
use crate::net::owner::Net;
use crate::race::owner::Race;
pub(super) fn apply_received(race: &Race, net: &Net) -> Result<(), Refused> {
    let count = || net.race_slot.cars();
    if count() == 0 || count() > MOST_PLAYERS {
        return Err(BadInput("no players, or more than the blocks' 8").into());
    }
    crate::net::bot_authority::apply_staged(race, net)?;
    let handed = copy_received(net, &mut net.lock_received())?;
    let mut player = 0;
    loop {
        let Handed {
            count: handed_count,
            records,
        } = handed
            .get(player as usize)
            .ok_or(BadInput("no messages handed over for a player"))?;
        let mut left = *handed_count;
        if left != 0 {
            let mut at = 0;
            loop {
                // The inbox records are 0x100 bytes each, the length at +1, message bytes from +2.
                let record = records
                    .get(at..at + 0x100)
                    .ok_or(BadInput("a received message past the records"))?;
                let message = rc2k_core::net::inbox::record_message(record);
                // A message that is cut short is the sender's doing: it is dropped and the
                // player is told once; the session goes on.
                if let Err(why) = apply_message(race, net, player, message) {
                    crate::net::bad_peer::dropped_message(Some(player), why.0);
                }
                at += 0x100;
                left = left.wrapping_sub(1);
                if left == 0 {
                    break;
                }
            }
        }
        player += 1;
        if player == count() {
            return Ok(());
        }
    }
}
