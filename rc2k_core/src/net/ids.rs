//! The numbers a network session hands out to its players and groups. Both come from one count
//! that starts above 0, so 0 is never an id: on the wire it stands for "everyone" (as an
//! addressee) or "the session itself" (as a sender), and in Rust those are `Target::Everyone`
//! and `None`.

use std::num::NonZeroU32;

/// A player of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerId(NonZeroU32);

impl PlayerId {
    /// The player a wire number names (`None` for 0).
    pub fn new(wire: u32) -> Option<Self> {
        NonZeroU32::new(wire).map(Self)
    }

    /// The wire number.
    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

/// A group of a session's players.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(NonZeroU32);

impl GroupId {
    /// The group a wire number names (`None` for 0).
    pub fn new(wire: u32) -> Option<Self> {
        NonZeroU32::new(wire).map(Self)
    }

    /// The wire number.
    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

/// Whom a message is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Every player but the sender.
    Everyone,
    Player(PlayerId),
    Group(GroupId),
}

impl Target {
    /// The number the wire carries (0 for everyone).
    pub const fn wire(self) -> u32 {
        match self {
            Target::Everyone => 0,
            Target::Player(player) => player.get(),
            Target::Group(group) => group.get(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0 is no id; any other number is one and reads back as it was.
    #[test]
    fn an_id_is_never_zero() {
        assert_eq!(PlayerId::new(0), None);
        assert_eq!(GroupId::new(0), None);
        assert_eq!(
            PlayerId::new(0x0010_0001).map(PlayerId::get),
            Some(0x0010_0001)
        );
        assert_eq!(GroupId::new(9).map(GroupId::get), Some(9));
    }

    /// Players are ordered by their numbers, and a missing one comes before any.
    #[test]
    fn players_sort_by_number_with_none_first() {
        let (a, b) = (PlayerId::new(3), PlayerId::new(10));
        assert!(a < b);
        assert!(None < a);
    }

    /// The wire number of each kind of addressee.
    #[test]
    fn a_target_has_its_wire_number() {
        let player = PlayerId::new(5).unwrap();
        let group = GroupId::new(6).unwrap();
        assert_eq!(Target::Everyone.wire(), 0);
        assert_eq!(Target::Player(player).wire(), 5);
        assert_eq!(Target::Group(group).wire(), 6);
    }
}
