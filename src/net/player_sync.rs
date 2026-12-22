//! The players' states and the sync between the machines: the lobby's wait for everyone to be
//! ready, and the race's wait for everyone to be waiting.

use crate::errors::Refused;
use crate::net::owner::Net;
use crate::net::store::{NetShared, take_flag};
use rc2k_core::net::ids::Target;
use rc2k_core::net::message::Message;
use rc2k_core::net::players::State;
use rc2k_core::net::screens::SYNC_RESEND_MS;
use rc2k_core::system::time::Millis;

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
    if take_flag(&net.vars.sync_first) {
        net.vars.clear_synced();
        net.vars.set_synced(net.race_slot.player() as usize, true)?;
    }
    let now = crate::clock::tick_count::tick_count(clock);
    if now.has_reached(Millis::new(net.lobby().vals().sync_clock).after(SYNC_RESEND_MS)) {
        net.lobby().vals_mut().sync_clock = now.get();
        // A lobby with no players still sends to the first.
        for n in 0..net.race_slot.players().max(1) {
            if !net.vars.synced(n as usize)? && !left_out(net, n)? {
                let to = net
                    .vars
                    .player_block(n)?
                    .id
                    .get()
                    .map_or(Target::Everyone, Target::Player);
                let call = Message::Call {
                    ready,
                    round: net.vars.receiver.round.get(),
                }
                .encode();
                crate::net::transport_send::transport_send(&net.link, to, &call);
            }
        }
    }
    // Every listed player answered (a lobby with none still looks at the first); a player who
    // left is not waited for.
    let mut all_answered = true;
    for n in 0..net.race_slot.players().max(1) {
        all_answered &= net.vars.synced(n as usize)? || left_out(net, n)?;
    }
    Ok(all_answered)
}

/// Whether player `n` left the session after the race's players were listed (`net::left`).
fn left_out(net: &Net, n: u32) -> Result<bool, Refused> {
    Ok(net
        .vars
        .player_block(n)?
        .record
        .state()
        .has(State::LEFT_OUT))
}
