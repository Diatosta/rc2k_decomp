//! The four player slots: each player's `Player` record of 0x28C bytes and the players' names, the one value
//! the front end edits of the players and lends to the net, save and race code. (The cars are in `CarTable`.)

use crate::game_data::names_store::Names;
use crate::memory::session::GameThread;
use rc2k_core::menu::player::{
    ALL_HUD_BITS, ALL_STATE_BITS, ControlsBlock, NOT_NUMBERED, Participation, Player,
};
use rc2k_core::menu::points::NOT_SCORED;
use std::cell::RefCell;

/// One player's record: plain fields behind one cell the game's thread alone reaches. It is read by
/// copy and written through `set` or `update`, each borrow lasting one call.
pub struct PlayerRecord(GameThread<RefCell<Player>>);

impl PlayerRecord {
    pub const fn new(value: Player) -> Self {
        Self(GameThread::new(RefCell::new(value)))
    }

    /// A copy of the record.
    pub fn get(&self) -> Player {
        *self.0.get().borrow()
    }

    pub fn set(&self, value: Player) {
        *self.0.get().borrow_mut() = value;
    }

    /// The record changed by `change` (the closure works on a copy, so it may read the same
    /// record through `get`).
    pub fn update(&self, change: impl FnOnce(&mut Player)) {
        let mut record = self.get();
        change(&mut record);
        self.set(record);
    }
}

impl crate::memory::session::PlayerSlot for PlayerRecord {
    fn get(&self) -> Player {
        PlayerRecord::get(self)
    }

    fn set(&self, value: Player) {
        PlayerRecord::set(self, value);
    }
}

/// A player's record, typed.
pub type PlayerCell<'a> = &'a PlayerRecord;

/// The four players: records and names.
pub struct PlayerSlots {
    /// The players' records (settings, and the state of each player's car).
    pub records: [PlayerRecord; 4],
    /// The players' names, and the other texts kept with them.
    pub names: Names,
}

/// The scan codes of the first key layout: the player's twelve keys, in the order of
/// `Player::keys`.
const KEYS_FIRST_LAYOUT: [u8; 12] = [
    0x2c, 0x2d, 0x66, 0x6b, 0x39, 0x69, 0x68, 0x26, 0x27, 0x2e, 0x19, 0x28,
];

/// The second layout, the second player's.
const KEYS_SECOND_LAYOUT: [u8; 12] = [
    0x4f, 0x50, 0x4d, 0x51, 0x52, 0x4e, 0x53, 0x4a, 0x48, 0x49, 0x4c, 0x4b,
];

/// Each player's starting keys: the second player has a layout of its own.
const START_KEYS: [[u8; 12]; 4] = [
    KEYS_FIRST_LAYOUT,
    KEYS_SECOND_LAYOUT,
    KEYS_FIRST_LAYOUT,
    KEYS_FIRST_LAYOUT,
];

/// The controller bindings' eleven dwords at the start, one per control.
const START_BINDINGS: [u32; 11] = [0x200, 0x100, 0x400, 0x800, 1, 2, 3, 4, 0, 0, 0];

/// The bindings' bytes, the dwords little-endian.
const fn bindings_of(words: [u32; 11]) -> ControlsBlock {
    let mut bytes = [0u8; 0x2C];
    let mut n = 0;
    while n < words.len() {
        let word = words[n].to_le_bytes();
        let mut i = 0;
        while i < 4 {
            bytes[4 * n + i] = word[i];
            i += 1;
        }
        n += 1;
    }
    ControlsBlock::from_bytes(bytes)
}

/// The record of player `index` (0 ..= 3) at the start of the game: what the settings pages
/// show before anything is chosen, and no event under way.
const fn starting_player(index: usize) -> Player {
    let number = index as u32 + 1;
    let mut player = Player::from_le_bytes([0; 0x28C]);
    player.index_at_start = index as u32;
    player.car_number = 0x11;
    player.view = 4;
    player.second_view = 1;
    player.name_number = number;
    player.keys = START_KEYS[index];
    player.race_number = number;
    player.gearing = 1;
    player.sensitivity_level = 2;
    player.axis_codes = [0, 0x10, 1, 2];
    player.centre_dead_zone_pct = 6;
    player.bindings = bindings_of(START_BINDINGS);
    player.stage_points = [
        NOT_SCORED, NOT_SCORED, NOT_SCORED, NOT_SCORED, NOT_SCORED, NOT_SCORED, 0,
    ];
    player.overall_points = player.stage_points;
    player.set_participation(Participation::TakesPart);
    player.damage = [1; 14];
    player.tyre = 3;
    player.brake_balance = 50;
    player.ride_height = 50;
    player.suspension_stiffness = 50;
    player.steering_sensitivity = 50;
    player.gear_ratio = 1;
    player.number_standings_b = NOT_NUMBERED;
    player.number_all_b = NOT_NUMBERED;
    player.number_standings_a = NOT_NUMBERED;
    player.number_all_a = NOT_NUMBERED;
    player.map_area = 1;
    player.rev_counter = 1;
    player.car_info = 1;
    player.message_display = 1;
    player.progress_bar = 1;
    player.driver_info = 1;
    player.pace_notes = 1;
    player.state_flags = ALL_STATE_BITS;
    player.controller_sensitivity = 50;
    player.hud_bits = ALL_HUD_BITS;
    player
}

impl PlayerSlots {
    pub const fn new() -> Self {
        PlayerSlots {
            records: [
                PlayerRecord::new(starting_player(0)),
                PlayerRecord::new(starting_player(1)),
                PlayerRecord::new(starting_player(2)),
                PlayerRecord::new(starting_player(3)),
            ],
            names: Names::new(),
        }
    }
}

/// Links each player's name to its player (players are reached by number).
pub fn point_players(slots: &PlayerSlots) {
    for (n, player) in slots.records.iter().enumerate() {
        player.update(|p| p.set_name_player(n));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The four records' whole bytes, as a checksum: a wrong field in a start record shows here.
    #[test]
    fn the_players_keep_the_bytes_of_the_image() {
        let bytes: Vec<u8> = PlayerSlots::new()
            .records
            .iter()
            .flat_map(|record| record.get().to_le_bytes())
            .collect();
        let hash = rc2k_core::checksum::fnv1a(&bytes);
        assert_eq!(bytes.len(), 4 * 0x28C);
        assert_eq!(hash, 0x6100_758a_8ff8_51f7);
    }

    #[test]
    fn a_player_keeps_its_number_where_the_name_pointer_was() {
        let players = &crate::test_support::own::data().slots.records;
        for (n, player) in players.iter().enumerate() {
            let at = 0x18;
            let word = |bytes: &[u8]| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
            assert_eq!(word(&player.get().to_le_bytes()), n as u32 + 1);
            // The best-times entries carry the player's name id.
            assert_eq!(player.get().name_player(), Some(n),);
        }
        assert_eq!(size_of::<Player>(), 0x28c);
    }
}
