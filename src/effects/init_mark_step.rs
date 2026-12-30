//! `effects::init_mark_step`: the stage loading's "init mark" step: the race's cars go into the
//! effects settings' car list, the own car's object (0x50 but in a network race), a switch 1, and
//! the work car's file number (`race::car_file_number` of the work car's kind); for each of the
//! player-count cars (in a network race every car) its record's `object` (0x50 + 0x14 a car) and
//! `second_object` (0xA more), the slot kinds from its kind's row of the light records (the kind of
//! its block held to 0 .. 0x16) and the seventeen fixed `kinds`; then `effects::init_marks` with
//! the settings.
//!
//! The file number is worked out by `race::car_file_number` and is also `init_marks`' seed. Refuses
//! a car count of 0 or past 8 and a missing block or record, before anything.

use crate::effects::owner::Effects;
use crate::errors::BadInput;
use crate::errors::Refused;
use crate::race::light_records_store::LightRecordsRef;
use crate::race::owner::Race;
use rc2k_core::race::car_model::GroupWord;
/// Group word `group` of the row of record `place`: a row starts at the record's night lamps, so the
/// words asked (up to the spoiler's) fall inside the record's groups.
fn row_word(records: LightRecordsRef<'_>, place: u32, group: usize) -> Result<u32, BadInput> {
    const FIRST: usize = GroupWord::NightLamps as usize;
    records
        .of_model(place, |record| record.groups.get(FIRST + group).copied())
        .ok_or(BadInput("a kind's row past the light records"))?
        .ok_or(BadInput("a kind's row field past the groups"))
}

/// The record a car's row is read from: that of its own model, or its kind's, held to the 23 records of
/// the cars with parts.
fn row_place(own_record: Option<u32>, kind: i32) -> u32 {
    use rc2k_core::effects::race;
    own_record.unwrap_or((race::kind_row(kind) / race::ROW_LEN) as u32)
}

// The logic is in `rc2k_core::effects::race::{check_cars, kind_row, car_fields}`
pub fn init_mark_step(
    race: &'static Race,
    effects: &Effects,
    scene: &crate::scene::owner::Scene,
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
    net: &crate::net::owner::Net,
) -> Result<(), Refused> {
    use rc2k_core::effects::race;
    {
        // In a network race the session's car count is 1 but this machine's car may be any:
        // every car's record is needed, or a joined machine's own has no marks.
        let count: u32 = if net.race_slot.is_on() {
            race.shared.view().race_cars
        } else {
            race.shared.view().players
        };
        crate::logfile::load_times::mark("car fields");
        let records = race.car_record_indices()?;
        // `check_cars` holds the count to 8 before `record` is asked.
        let record = |n: u32| records[n as usize];
        race::check_cars(count, |n| race.shared.work().has_car_block(n as usize))?;
        // The one object the effects' shapes are made from: the player's car (the first car,
        // not a joined machine's).
        let own = race.shared.own_car_number(net.race_slot.get()) as u32;
        let own_kind = race.shared.own_car(net.race_slot.get()).car_kind;
        let file = rc2k_core::race::cars::windscreen_number(crate::race::mud::car_file_number(
            race.kind_tables(),
            own_kind,
        ));
        effects
            .kinds
            .own_model
            .set(crate::race::active_cars::own_model_of(own_kind));
        {
            let mut settings = race.effects_settings_mut();
            settings.cars_copy = race.shared.view().race_cars;
            settings.first_object = 0x50 + 0x14 * own;
            settings.object_count = 1;
            settings.mark_car_file_number = file;
        }
        for n in 0..count {
            let kind = race.shared.race_car_or_end(n as usize).car_kind;
            let place = row_place(
                crate::race::active_cars::own_record_of(kind),
                crate::race::active_cars::model_of(kind) as i32,
            );
            let bad = crate::effects::Sticky::default();
            let fields = race::car_fields(n, |group| {
                bad.take(row_word(race.light_records(), place, group))
            });
            bad.done()?;
            let mut settings = race.effects_settings_mut();
            let car = &mut settings.cars[record(n)];
            car.object = fields.object;
            car.second_object = fields.second_object;
            for (cell, v) in car.slot_kinds.iter_mut().zip(fields.slot_kinds) {
                *cell = v;
            }
            for (cell, v) in car.kinds.iter_mut().zip(fields.kinds) {
                *cell = v;
            }
        }
        // The file number is also `init_marks`' seed.
        crate::logfile::load_times::mark("init_marks");
        crate::effects::init_marks::init_marks(race, effects, file, scene, gfx, system)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::light_records_store::LightRecords;
    use rc2k_core::effects::race::{self, SLOT_KIND_GROUPS};

    /// A model of its own has its own record's parts, not those of the last car with parts.
    #[test]
    fn an_own_models_parts_are_its_own() {
        let mut records = Box::new(LightRecords::new());
        let record = rc2k_core::race::car_def::FIRST_REPLACED_RECORD;
        records
            .own
            .push(crate::race::light_records_store::LightRecord {
                groups: rc2k_core::race::car_model::group_words(false),
                ..crate::race::light_records_store::LightRecord::EMPTY
            });
        let bonnet = GroupWord::Bonnet as usize - GroupWord::NightLamps as usize;
        let place = row_place(Some(record), 3);
        assert_eq!(
            row_word(LightRecordsRef::Copy(&records), place, bonnet),
            Ok(rc2k_core::race::car_model::Role::Bonnet.group())
        );
    }

    /// Each field of each kind's row is the dword the row's byte offset names.
    #[test]
    fn row_words_as_the_old_read() {
        let mut records = Box::new(LightRecords::new());
        for (k, record) in records.records.iter_mut().enumerate() {
            for (g, word) in record.groups.iter_mut().enumerate() {
                *word = 0x1000 * k as u32 + g as u32;
            }
        }
        // The records' words in their layout: what comes before the groups (0x58 bytes), the groups, the
        // lights.
        let laid: Vec<u8> = records
            .records
            .iter()
            .flat_map(|r| [0; 0x58 / 4].iter().chain(&r.groups).chain(&r.lights))
            .flat_map(|word| word.to_le_bytes())
            .collect();
        for kind in -3..40 {
            let row = (0x6C + race::kind_row(kind)) as u32 as usize;
            for group in SLOT_KIND_GROUPS {
                let offset = 4 * group;
                let old = laid
                    .get(row + offset..)
                    .and_then(|rest| rest.first_chunk::<4>())
                    .map(|bytes| u32::from_le_bytes(*bytes))
                    .ok_or(crate::errors::BadInput("past the end of a record"));
                assert_eq!(
                    row_word(
                        LightRecordsRef::Copy(&records),
                        row_place(None, kind),
                        group
                    ),
                    old,
                    "{kind} {offset}"
                );
            }
        }
    }
}
