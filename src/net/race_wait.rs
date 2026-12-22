//! One turn of waiting for the race to start: this player's state becomes "waiting" and its
//! time -1; once a second the players are listed; on the host, with every player waiting, the
//! sync with 'P' messages runs and when all have answered `race_over` is set. Returns `race_over`.

use crate::errors::Refused;
use crate::net::owner::Net;
use crate::net::player_sync::{all_states, sync};
use rc2k_core::net::course::Verdict;
use rc2k_core::net::players::State;
use rc2k_core::net::screens::LIST_REFRESH_MS;
use rc2k_core::system::time::Millis;
pub(super) fn race_wait(
    net: &Net,
    clock: &crate::clock::tick_count::PictureClock,
) -> Result<bool, Refused> {
    let vars = &net.vars;
    vars.own.set_state(vars.own.state().waiting());
    vars.own.update(|r| r.set_race_time(u32::MAX));
    let now = crate::clock::tick_count::tick_count(clock);
    if now.has_reached(Millis::new(net.lobby().vals().listed_at).after(LIST_REFRESH_MS)) {
        net.lobby().vals_mut().listed_at = now.get();
        crate::net::list_players::refresh_players(net)?;
    }
    if vars.own.state().is_host() {
        if net.race_slot.players() == 0 {
            return Ok(vars.race_over.is_set());
        }
        if all_states(&net.vars, State::WAITING, net.race_slot.players()) == State::WAITING {
            // On a course a program builds, only once every player built the host's.
            match crate::net::course::host_verdict(net)? {
                Verdict::Go => {
                    if sync(net, clock, false)? {
                        vars.race_over.set(true);
                    }
                }
                Verdict::Wait => {}
                Verdict::Refuse(refusal) => crate::net::course::call_off(net, refusal),
            }
        }
    }
    Ok(vars.race_over.is_set())
}
