//! Each player's share of something (percent, held to 100) as last heard of, kept by the
//! player's id: an id stays the same when the list of players is sorted again or
//! another player leaves, a place in the list does not.

use crate::net::ids::PlayerId;

/// A player's share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Share {
    /// The player's id.
    id: PlayerId,
    /// Percent, 0 ..= 100.
    percent: u8,
}

/// The shares heard of.
#[derive(Debug, Default)]
pub struct Shares(Vec<Share>);

/// The most a share is held to.
const WHOLE: u8 = 100;

impl Shares {
    pub const fn new() -> Self {
        Shares(Vec::new())
    }

    /// Every share forgotten.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The share of player `id` noted (held to 100); true when it is new or moved.
    pub fn note(&mut self, id: PlayerId, percent: u8) -> bool {
        let percent = percent.min(WHOLE);
        match self.0.iter_mut().find(|share| share.id == id) {
            Some(share) => std::mem::replace(&mut share.percent, percent) != percent,
            None => {
                self.0.push(Share { id, percent });
                true
            }
        }
    }

    /// The share last heard of player `id`.
    pub fn of(&self, id: PlayerId) -> Option<u8> {
        self.0
            .iter()
            .find(|share| share.id == id)
            .map(|share| share.percent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_kept_by_id_held_to_100_and_forgotten_on_clear() {
        let (seven, nine) = (PlayerId::new(7).unwrap(), PlayerId::new(9).unwrap());
        let mut shares = Shares::new();
        assert_eq!(shares.of(seven), None);
        shares.note(seven, 40);
        shares.note(nine, 250);
        shares.note(seven, 41);
        assert_eq!(shares.of(seven), Some(41));
        assert_eq!(shares.of(nine), Some(100));
        shares.clear();
        assert_eq!(shares.of(seven), None);
    }

    #[test]
    fn a_share_noted_says_whether_it_is_new_or_moved() {
        let seven = PlayerId::new(7).unwrap();
        let mut shares = Shares::new();
        assert!(shares.note(seven, 40));
        assert!(!shares.note(seven, 40));
        assert!(shares.note(seven, 41));
        // Held to 100: a second share past it is no move.
        assert!(shares.note(seven, 120));
        assert!(!shares.note(seven, 200));
    }
}
