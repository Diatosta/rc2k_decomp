//! Gives every stage of a record table a made-up best time and top speed.
//!
//! Nothing if the first record's holder already has a name. Else every record with tag 0, up to the
//! table's -1, gets two made-up holders from four random numbers under 0xAA: a random driver
//! (nationality, car and name, without a NUL) as the fastest holder with the second number + 1000
//! as its speed, and another driver as the time trial holder with the fourth + 1000. Refuses a null
//! table, a table without its end, and a name that does not fit.

use crate::errors::{BadInput, Refused};
use crate::math::next_random::Randoms;
use crate::records::stages_store::{HOLDER_NAME_LEN, Holder, HolderRow, RecordTable, StageTables};
use crate::saves::drivers::Driver;
use rc2k_core::files::records::RecordKind;

/// More records than any table has.
const MOST_RECORDS: usize = 0x1000;

/// How many records the table has before its -1 (the first is not looked at for the end).
fn records(stages: &StageTables, table: RecordTable) -> Result<usize, BadInput> {
    Ok(rc2k_core::files::records::record_count(
        &table.bytes(stages),
        MOST_RECORDS,
    )?)
}

/// A made-up record holder: a random driver's nationality, car and name.
fn holder(
    so: crate::strings::append_string_by_id::StringOwners<'_>,
    driver: Driver,
    speed: u32,
) -> Result<(HolderRow, Vec<u8>), Refused> {
    let row = HolderRow {
        nation: driver.nation(),
        car: driver.car(),
        speed,
    };
    Ok((row, driver.name(so)?.1))
}

pub fn default_stage_records(
    so: crate::strings::append_string_by_id::StringOwners<'_>,
    random: &Randoms,
    stages: &mut StageTables,
    table: RecordTable,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    if table
        .row(stages, 0)?
        .record(stages)?
        .holder_name(Holder::Fastest)[0]
        != 0
    {
        return Ok(());
    }
    let mut made = Vec::new();
    for n in 0..records(stages, table)? {
        let record = table.row(stages, n as u32)?.record(stages)?;
        if record.kind() != RecordKind::Stage {
            continue;
        }
        let first = Driver::of(&data.cars, random.random_below(0xAA)?)?;
        let time = random.random_below(0xAA)?.wrapping_add(1000);
        let time_trial = Driver::of(&data.cars, random.random_below(0xAA)?)?;
        let speed = random.random_below(0xAA)?.wrapping_add(1000);
        let both = [holder(so, first, time)?, holder(so, time_trial, speed)?];
        if both.iter().any(|(_, name)| name.len() > HOLDER_NAME_LEN) {
            return Err(BadInput("a driver's name past a record holder's 0x20 bytes").into());
        }
        made.push((n, both));
    }
    for (n, [(first, first_name), (time_trial, time_trial_name)]) in made {
        let record = &mut table.rows_mut(stages)?[n];
        record.set_holder(Holder::Fastest, &first, &first_name);
        record.set_holder(Holder::TimeTrial, &time_trial, &time_trial_name);
    }
    Ok(())
}
