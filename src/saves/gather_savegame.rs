//! Copies the state a saved game holds into a buffer.
//!
//! In this order:
//! - seven dwords (`head`): the event's player count, stages done, stage index and
//!   section, event kind, event mode, and the class mode;
//! - the four players, 0x28C bytes each;
//! - 180 records of 0x94 bytes from the drivers' table.
//!
//! Before the cars are copied it also changes them: car 0 gets the two start sections
//! (`flow.start_section` and `start_section_a8`, into `saved_start_section` and
//! `saved_start_section_a8` of its record), and every car gets the 0x20 bytes of its name's
//! buffer (the pointer in `name_number`) copied to +0x124 of its saved record, so that the
//! saved copy carries them.
//! Refuses, before anything is written: a missing player or a car without that pointer.

use crate::errors::BadInput;
use crate::game_data::players_store::PlayerSlots;
use crate::memory::plain_buffer::PlainBuffer;
use crate::menu::owner::Menus;
use crate::saves::write_savegame_slot::FILE_LEN;
use rc2k_core::menu::event::EventKind;
use rc2k_core::menu::modes::{ClassMode, EventMode};

/// The seven variables at the start, in the order they are saved.
#[derive(Clone, Copy)]
pub enum Head {
    PlayerCount,
    StagesDone,
    StageInSection,
    Section,
    EventKind,
    EventMode,
    ClassMode,
}

impl Head {
    /// The variables in the order they are saved.
    pub const ALL: [Head; 7] = [
        Head::PlayerCount,
        Head::StagesDone,
        Head::StageInSection,
        Head::Section,
        Head::EventKind,
        Head::EventMode,
        Head::ClassMode,
    ];

    /// The variable's place among the head's dwords.
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// One of the head's variables in the menus' state.
#[derive(Clone, Copy)]
pub struct HeadWord<'a> {
    menus: &'a Menus,
    which: Head,
}

impl HeadWord<'_> {
    pub fn get(&self) -> u32 {
        let m = self.menus;
        match self.which {
            Head::PlayerCount => m.screens.event.read().player_count,
            Head::StagesDone => m.screens.event.read().stages_done,
            Head::StageInSection => m.screens.event.read().stage_in_section,
            Head::Section => m.screens.event.read().section,
            Head::EventKind => m.screens.event.read().event_kind.word(),
            Head::EventMode => m.play.champ_view.read().event_mode.word(),
            Head::ClassMode => m.screens.state.read().menus.class_mode.word(),
        }
    }

    /// Puts a word read from a file into the variable. Refused: an event or class mode that is
    /// none of the known ones.
    pub fn set(&self, value: u32) -> Result<(), BadInput> {
        let m = self.menus;
        match self.which {
            Head::PlayerCount => m.screens.event.write().player_count = value,
            Head::StagesDone => m.screens.event.write().stages_done = value,
            Head::StageInSection => m.screens.event.write().stage_in_section = value,
            Head::Section => m.screens.event.write().section = value,
            Head::EventKind => {
                m.screens.event.write().event_kind = EventKind::from_word(value);
            }
            Head::EventMode => m.play.champ_view.write().event_mode = EventMode::from_word(value)?,
            Head::ClassMode => {
                m.screens.state.write().menus.class_mode = ClassMode::from_word(value)?;
            }
        }
        Ok(())
    }
}

/// The seven variables at the start, in the order they are saved.
pub fn head(menus: &Menus) -> [HeadWord<'_>; 7] {
    Head::ALL.map(|which| HeadWord { menus, which })
}

pub use rc2k_core::saves::savegame::{CAR_LEN, CARS, RECORDS_LEN};

/// The four players, if every one has its name pointer in `name_number`.
pub fn cars(
    slots: &PlayerSlots,
) -> Result<[&dyn crate::memory::session::PlayerSlot; CARS], BadInput> {
    if slots
        .records
        .iter()
        .any(|p| p.get().name_player().is_none())
    {
        return Err(BadInput(
            "a car has no pointer at +0x18: the original reads through null",
        ));
    }
    Ok(slots
        .records
        .each_ref()
        .map(|record| record as &dyn crate::memory::session::PlayerSlot))
}

/// The saved game's bytes put into `file` from byte `base` on.
pub fn gather_savegame(
    menus: &Menus,
    file: &PlainBuffer<FILE_LEN>,
    base: usize,
    data: &crate::game_data::owner::GameData,
) -> Result<(), BadInput> {
    use rc2k_core::saves::savegame::{RECORDS_AT, car_at};
    let cars = cars(&data.slots)?;
    for (n, at) in head(menus).into_iter().enumerate() {
        // The savegame is a file's bytes.
        file.write_at(base + 4 * n, &at.get().to_le_bytes(), "the savegame's head")?;
    }
    let (start_section, start_section_a8) = {
        let flow = menus.screens.flow.read();
        (flow.start_section, flow.start_section_a8)
    };
    let mut first = cars[0].get();
    first.saved_start_section = start_section;
    first.saved_start_section_a8 = start_section_a8;
    cars[0].set(first);
    for (n, car) in cars.iter().enumerate() {
        let name = crate::game_data::player_names::name_bytes(
            &data.slots,
            crate::game_data::player_names::name_of(&car.get())?,
        );
        car.update(|p| p.name_copy = name);
        file.write_at(base + car_at(n), &car.get().to_file_bytes(), "a saved car")?;
    }
    let records = data.cars.drivers.to_bytes();
    debug_assert_eq!(records.len(), RECORDS_LEN);
    file.write_at(base + RECORDS_AT, &records, "the saved drivers")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::menu::player::Player;
    use rc2k_core::saves::name_id::NameId;
    use rc2k_core::saves::savegame::{LEN, car_at};

    /// The head's variables are listed in the order they are saved in, which is each one's place.
    #[test]
    fn the_head_is_in_the_order_of_its_places() {
        for (place, variable) in Head::ALL.into_iter().enumerate() {
            assert_eq!(variable.index(), place);
        }
    }

    /// The saved game's cars are each record as it is in memory, with the address of its
    /// name's buffer in `name_number`.
    #[test]
    fn the_saved_cars_carry_the_names_addresses() {
        let data = crate::test_support::own::data();
        let slots = &crate::test_support::own::data().slots;
        let _guard = crate::test_support::test_lock();
        let buffer = &crate::test_support::own::saves().save_games.file;
        let file_before = buffer.read_at(0, LEN, "the file").unwrap();
        let players_before = slots
            .records
            .each_ref()
            .map(crate::memory::session::PlayerSlot::get);
        let original_names = std::array::from_fn::<_, 4, _>(|i| {
            crate::game_data::player_names::name_bytes(slots, i)
        });
        // Distinct names and a distinct byte in every dword of every record.
        for (n, car) in slots.records.iter().enumerate() {
            let mut bytes = car.get().to_le_bytes();
            for (k, b) in bytes.iter_mut().enumerate().skip(0x28) {
                *b = (k + 7 * n) as u8;
            }
            let mut record = Player::from_le_bytes(bytes);
            record.set_name_player(n);
            car.set(record);
            crate::game_data::player_names::set_name_bytes(slots, n, &[b'a' + n as u8; 0x20]);
        }
        let names_before = std::array::from_fn::<_, 4, _>(|i| {
            crate::game_data::player_names::name_bytes(slots, i)
        });
        gather_savegame(crate::test_support::own::menus(), buffer, 0, data).unwrap();
        let file = buffer.read_at(0, LEN, "the file").unwrap();
        for (n, car) in slots.records.iter().enumerate() {
            // The record, its name address in place of the number.
            let mut expected = car.get();
            expected.name_number = NameId::of_player(n).to_file();
            let at = car_at(n);
            assert_eq!(
                &file[at..at + 0x28c],
                &expected.to_le_bytes()[..],
                "car {n}"
            );
            let address = u32::from_le_bytes(file[at + 0x18..at + 0x1c].try_into().unwrap());
            assert_eq!(address, NameId::of_player(n).to_file());
            assert_eq!(&file[at + 0x124..at + 0x144], &names_before[n][..]);
        }
        buffer.write_at(0, &file_before, "the file").unwrap();
        for (car, before) in slots.records.iter().zip(players_before) {
            car.set(before);
        }
        for (n, name) in original_names.iter().enumerate() {
            crate::game_data::player_names::set_name_bytes(slots, n, name);
        }
    }

    /// A saved game's bytes read back into the menus' state (the way a load does it: the head
    /// dwords, each car with the game's name pointer kept, the driver records) and gathered
    /// again are the same bytes; the first gathering of a varied state is frozen by checksum.
    #[test]
    fn a_savegame_loaded_and_saved_again_is_the_same_bytes() {
        let data = crate::test_support::own::data();
        use rc2k_core::saves::savegame::RECORDS_AT;
        let _guard = crate::test_support::test_lock();
        let menus = crate::test_support::own::menus();
        let buffer = &crate::test_support::own::saves().save_games.file;
        let file_before = buffer.read_at(0, LEN, "the file").unwrap();
        let heads_before: Vec<u32> = head(menus).iter().map(super::HeadWord::get).collect();
        let players_before = data
            .slots
            .records
            .each_ref()
            .map(crate::memory::session::PlayerSlot::get);
        let names_before: [_; 4] =
            std::array::from_fn(|i| crate::game_data::player_names::name_bytes(&data.slots, i));
        let records_before = data.cars.drivers.to_bytes();
        let start_before = [
            menus.screens.flow.read().start_section,
            menus.screens.flow.read().start_section_a8,
        ];
        // A varied state: head values, cars, names, driver records.
        for (n, d) in head(menus).into_iter().enumerate() {
            d.set(match d.which {
                Head::EventMode => EventMode::A8.word(),
                Head::ClassMode => ClassMode::A8.word(),
                _ => 0x11 * (n as u32 + 1),
            })
            .unwrap();
        }
        for (n, car) in data.slots.records.iter().enumerate() {
            let mut bytes = car.get().to_le_bytes();
            for (k, b) in bytes.iter_mut().enumerate().skip(0x28) {
                *b = (k * 5 + 3 * n) as u8;
            }
            let mut record = Player::from_le_bytes(bytes);
            record.set_name_player(n);
            car.set(record);
            crate::game_data::player_names::set_name_bytes(&data.slots, n, &[b'A' + n as u8; 0x20]);
        }
        let varied_records: Vec<u8> = (0..records_before.len())
            .map(|k| (k.wrapping_mul(2_654_435_761) >> 9) as u8)
            .collect();
        data.cars.drivers.load_bytes(&varied_records).unwrap();
        let wrote = records_to_vec(data);

        gather_savegame(menus, buffer, 0, data).unwrap();
        let first = buffer.read_at(0, LEN, "the file").unwrap();
        let sum = crate::test_support::hash(&first[..LEN]);

        // The load half.
        let mut cursor = 0;
        for d in head(menus) {
            d.set(u32::from_le_bytes(
                first[cursor..cursor + 4].try_into().unwrap(),
            ))
            .unwrap();
            cursor += 4;
        }
        for (n, car) in data.slots.records.iter().enumerate() {
            let name = car.get().name_number;
            let at = car_at(n);
            let saved: [u8; CAR_LEN] = first[at..at + CAR_LEN].try_into().unwrap();
            car.set(Player::from_file_bytes(saved));
            car.update(|p| p.name_number = name);
            crate::game_data::player_names::set_name_bytes(
                &data.slots,
                crate::game_data::player_names::name_of(&car.get()).unwrap(),
                &car.get().name_copy,
            );
        }
        data.cars
            .drivers
            .load_bytes(&first[RECORDS_AT..RECORDS_AT + RECORDS_LEN])
            .unwrap();
        gather_savegame(menus, buffer, 0, data).unwrap();
        let second = buffer.read_at(0, LEN, "the file").unwrap();
        assert_eq!(records_to_vec(data), wrote);

        buffer.write_at(0, &file_before, "the file").unwrap();
        for (d, v) in head(menus).into_iter().zip(heads_before) {
            d.set(v).unwrap();
        }
        for (car, before) in data.slots.records.iter().zip(players_before) {
            car.set(before);
        }
        for (n, name) in names_before.iter().enumerate() {
            crate::game_data::player_names::set_name_bytes(&data.slots, n, name);
        }
        data.cars.drivers.load_bytes(&records_before).unwrap();
        menus.screens.flow.write().start_section = start_before[0];
        menus.screens.flow.write().start_section_a8 = start_before[1];

        assert!(second == first, "the saved game changed through a load");
        assert_eq!((first.len(), sum), (29_276, 7_227_219_340_362_638_413));
    }

    fn records_to_vec(data: &crate::game_data::owner::GameData) -> Vec<u8> {
        data.cars.drivers.to_bytes()
    }
}
