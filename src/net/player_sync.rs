//! The players' states and the sync between the machines: the lobby's wait for everyone to be
//! ready, and the race's wait for everyone to be waiting.

use crate::errors::Refused;
use crate::net::owner::Net;
use crate::net::store::NetShared;
use rc2k_core::net::message::Message;
use rc2k_core::net::players::State;

/// The players' states and-ed together (those with bit 0x80 left out), starting from `bits`,
/// over `count` players (at least one turn: `count` > 0).
pub fn all_states(vars: &NetShared, bits: State, count: u32) -> State {
    let state = |n: u32| vars.player_block_or_end(n).record.state();
    // The logic is in `rc2k_core::net::players::all_in_state`.
    rc2k_core::net::players::all_in_state(bits, count, state)
}

/// The sync with the other players (the host's): the table cleared the first time (this
/// player answered), once a second the host's call (`ready`: everyone ready, else everyone
/// done) with the sync counter sent to each player that has not answered; true when all have.
/// Used by the lobby and by `net::race_wait`.
pub fn sync(
    net: &Net,
    clock: &crate::clock::tick_count::PictureClock,
    ready: bool,
) -> Result<bool, Refused> {
    let first = net.vars.sync_first.get();
    net.vars.sync_first.set(0);
    if first != 0 {
        net.vars.clear_synced();
        net.vars.set_synced(net.race_slot.player() as usize, true)?;
    }
    let now = crate::clock::tick_count::tick_count(clock);
    if (now
        .wrapping_sub(net.lobby().vals().sync_clock)
        .wrapping_sub(1000) as i32)
        >= 0
    {
        net.lobby().vals_mut().sync_clock = now;
        // Counted up with `jb` at the end: at least one turn.
        let mut n = 0;
        loop {
            if !net.vars.synced(n as usize)? {
                let id = net.vars.player_block(n)?.id.get();
                let call = Message::Call {
                    ready,
                    round: net.vars.receiver.sync.get(),
                }
                .encode();
                net.lobby()
                    .send_buffer
                    .write_at(0, &call, "the send buffer")?;
                crate::net::dplay_send::dplay_send(&net.link, id, &call);
            }
            n += 1;
            if n >= net.race_slot.players() {
                break;
            }
        }
    }
    // Every listed player answered (a lobby with none still looks at the first).
    let mut all_answered = true;
    let mut n = 0u32;
    loop {
        all_answered &= net.vars.synced(n as usize)?;
        n += 1;
        if n >= net.race_slot.players() {
            break;
        }
    }
    Ok(all_answered)
}
