//! The four players' names and the players that keep a copy of them.

use crate::game_data::players_store::{PlayerRecord, PlayerSlots};

pub const PLAYERS: usize = 4;
pub const NAME_LEN: usize = 0x20;

/// Whose name the player record `player` has; refused for a record without a name.
pub fn name_of(player: &rc2k_core::menu::player::Player) -> Result<usize, crate::errors::BadInput> {
    player
        .name_player()
        .ok_or(crate::errors::BadInput("a player without a name"))
}

/// A place in the names' area (the four names, then what follows them): a name's start, or
/// a byte on in it. Reads run to the area's end, as a name that lacks its end is read on past
/// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameAt(usize);

impl NameAt {
    /// Player `player`'s name.
    pub fn of(player: usize) -> Self {
        Self(player * NAME_LEN)
    }

    /// `n` bytes on.
    pub fn add(self, n: u32) -> Self {
        Self(self.0.wrapping_add(n as usize))
    }

    /// The bytes from here to the end of the area (none past it).
    pub fn tail(self, slots: &PlayerSlots) -> Vec<u8> {
        let names = &slots.names;
        (self.0..crate::memory::place::Run::len(names))
            .map(|n| crate::memory::place::Run::get(names, n))
            .collect()
    }
}

impl NameAt {
    /// The place in the players' names' area.
    pub fn place(self, slots: &'static PlayerSlots) -> crate::memory::place::BytePlace {
        crate::memory::place::BytePlace::In(&slots.names, self.0)
    }
}

/// Player `player`'s name replaced.
pub fn set_name_bytes(slots: &PlayerSlots, player: usize, name: &[u8; NAME_LEN]) {
    for (i, &b) in name.iter().enumerate() {
        slots.names.player_names.set(player * NAME_LEN + i, b);
    }
}

/// Player `player`'s name, the whole 0x20 bytes.
pub fn name_bytes(slots: &PlayerSlots, player: usize) -> [u8; NAME_LEN] {
    std::array::from_fn(|i| slots.names.player_names.get(player * NAME_LEN + i))
}

/// The four players' records.
pub fn cars(slots: &PlayerSlots) -> &[PlayerRecord; 4] {
    &slots.records
}
