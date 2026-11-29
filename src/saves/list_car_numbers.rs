//! Two lists of numbers from two lists of pointers, the other way round from
//! `saves::rebuild_car_lists`.
//!
//! 0x28 dwords of -1 in `first_numbers` and 0x28 in `second_numbers` (the second list has 0x14
//! entries in `var\ral.dat`; the rest of what is filled is whatever lies after it); then for each
//! entry of `cars_second` up to its -1 the first dword of what it points at goes to the first, and
//! likewise from `shown_cars` to the second. Refuses a list of pointers without its -1 within the
//! numbers' room, and a null entry.

use crate::errors::BadInput;
use crate::game_data::owner::Cars;
use crate::memory::session::CarEntries;
use crate::system::checked_reads::CheckedReads;

/// How many dwords of each list of numbers are filled.
const FILLED: usize = 0x28;
/// (the numbers, the pointers)
fn lists(cars: &Cars) -> [&dyn CarEntries; 2] {
    [&cars.lists.cars_second, &cars.lists.shown_cars]
}

pub fn list_car_numbers_in(cars: &Cars) -> Result<(), BadInput> {
    let lists = lists(cars);
    // Both lists are worked out before either is written.
    {
        let mut found = Vec::new();
        for pointers in lists {
            let list: Vec<u32> = (0..FILLED).map(|n| pointers.entry(n)).collect();
            let reads = CheckedReads::new();
            let answer = rc2k_core::saves::cars::numbers(&list, |car| {
                reads.value(
                    crate::game_data::cars_store::description(&cars.table, car).map(|d| d.car),
                )
            });
            found.push(reads.finish(answer)??);
        }
        let [first, second] = <[_; 2]>::try_from(found).expect("two lists");
        let mut numbers = cars.numbers.write();
        for (n, v) in first.into_iter().enumerate() {
            numbers.first_numbers[n] = v;
        }
        for (n, v) in second.into_iter().enumerate() {
            numbers.second_numbers[n] = v;
        }
        Ok(())
    }
}
