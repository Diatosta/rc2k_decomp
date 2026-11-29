//! How far through the stage each racing player is, in percent: the racing machine tells the
//! others as its car passes checkpoints (and now and then again, in case a message was lost) and
//! the others note it by the sender's id; the lobby shows it in the stage time's place
//! for a player still racing. Cleared when the lobby comes up, so one race's figures never show
//! in the next. A copy that does not know the message drops it.

use crate::net::owner::Net;
use crate::race::owner::Race;
use rc2k_core::net::ids::PlayerId;
use rc2k_core::net::message::Message;
use rc2k_core::net::players::stage_share;
use rc2k_core::net::shares::Shares;
use std::sync::Mutex;

/// The shares heard of (`rc2k_core::net::shares`).
static SHARES: Mutex<Shares> = Mutex::new(Shares::new());

fn shares() -> std::sync::MutexGuard<'static, Shares> {
    SHARES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What this machine last sent (none: nothing in this race).
static SENT: Mutex<Option<u8>> = Mutex::new(None);

/// The car's steps between two sends of an unchanged share.
const REPEAT_MASK: u32 = 0x7F;

/// Forgets every player's share.
pub fn clear() {
    shares().clear();
    *SENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// Notes the share of the player with id `id` (held to 100).
pub fn note(id: PlayerId, share: u8) {
    shares().note(id, share);
}

/// The share heard of the player with id `id`.
pub(crate) fn share_of(id: PlayerId) -> Option<u8> {
    shares().of(id)
}

/// The text a racing player's share is shown as, ended by no NUL.
pub fn text(share: u8) -> Vec<u8> {
    let mut text = crate::strings::format_u32::format_u32(
        u32::from(share),
        rc2k_core::strings::format::Pad::None,
    );
    text.push(b'%');
    text
}

/// The own car's step: its share is sent when it has changed since the last, and again every
/// 128th step.
pub fn send(race: &Race, net: &Net) {
    let car = race.shared.car();
    let share = stage_share(car.checkpoint, race.shared.vars().checkpoint_count);
    let changed = SENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .replace(share)
        != Some(share);
    if changed || car.step_clock & REPEAT_MASK == 3 {
        crate::net::transport_send::transport_send(
            &net.link,
            net.link.send_target(),
            &Message::Progress { share }.encode(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_shows_as_a_percentage() {
        assert_eq!(text(0), b"0%".to_vec());
        assert_eq!(text(57), b"57%".to_vec());
        assert_eq!(text(100), b"100%".to_vec());
    }
}
