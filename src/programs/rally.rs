//! A program's whole rally on the championship's flow (`rc2k_core::menu::championship::run_rally`):
//! the championship's drivers are replaced by the program's field for the rally and given back
//! after it, the field's times on each stage are the ones its splits are ranked against
//! (`rc2k_core::programs::race_setup::rival_times`), and the rally's end is told to the programs.

use crate::errors::{BadInput, Refused};
use crate::game_data::drivers_store::{END, IN_EVENT};
use crate::menu::owner::Screens;
use crate::menu::standings::player;
use crate::owners::Owners;
use crate::system::owner::System;
use rc2k_core::programs::race_setup::rival_times;

/// The rally's field made the championship's drivers: the first of them, one for each rival, in
/// the player's class with the rival's car, and the table ended after them. What they replace is
/// kept (`race_setup::keep_drivers`) to be given back by `restore`.
pub(crate) fn install(o: Owners<'static>) -> Result<(), Refused> {
    let field = super::race_setup::rally_field()
        .ok_or(BadInput("a program's rally has no field of opponents"))?;
    let drivers = &o.data.cars.drivers;
    let own_class = player(&o.data.slots, 0).get().class;
    super::race_setup::keep_drivers(drivers.to_bytes(), own_class);
    // The championship's overall results are of the classes from the first: the lowest class's
    // cars (the 90 drivers of class 0 that no player races against) race in the first class.
    let class = rally_class(own_class);
    player(&o.data.slots, 0).update(|p| p.class = class);
    let mut table = drivers.write();
    let rivals = field.cars.len();
    if rivals == 0 || rivals + 1 >= table.drivers.len() {
        return Err(BadInput("a field of no rivals or more than the table holds").into());
    }
    // One driver more than the rivals: the standings put each player in the place of the last
    // driver of its class, so the player's entry takes this one's.
    let cars = field.cars.iter().copied().chain([0]);
    for (driver, car) in table.drivers.iter_mut().zip(cars) {
        driver.class = class;
        driver.car = car;
        driver.in_event = IN_EVENT;
        driver.time = 0;
        driver.total = 0;
    }
    table.drivers[rivals + 1].name_entry = END;
    Ok(())
}

/// How many entries of a standings table the sorts order: the game's `all`, or in a program's
/// rally the field, the player and no empty entry (which would sort to the front of a table B).
pub(crate) fn sorted_entries(all: usize) -> usize {
    match super::race_setup::rally_field() {
        Some(field) => (field.cars.len() + 1).min(all),
        None => all,
    }
}

/// Where the standings put each class's players: in the place of the last driver of the class, or,
/// in a program's rally, of the driver after its field (all its drivers are of one class).
pub(crate) fn player_places(game: [usize; 4]) -> [usize; 4] {
    match super::race_setup::rally_field() {
        Some(field) => [field.cars.len(); 4],
        None => game,
    }
}

/// The class a player of `class` races in over a rally.
fn rally_class(class: u32) -> u32 {
    class.max(1)
}

/// The drivers as the championship had them before the rally, and the player's class as the car
/// gave it, if the rally changed them.
pub(crate) fn restore(o: Owners<'static>) -> Result<(), Refused> {
    if let Some((bytes, class)) = super::race_setup::end_rally() {
        o.data.cars.drivers.load_bytes(&bytes)?;
        player(&o.data.slots, 0).update(|p| p.class = class);
    }
    Ok(())
}

/// The field's times on the stage whose times the game has just made: each rival's own, as the
/// stage's splits rank against them, and added to its rally total in place of the championship's
/// drawn time.
pub(crate) fn set_times(
    cars: &crate::game_data::owner::Cars,
    screens: &Screens,
    system: &System,
    tables: &crate::saves::best_times::BestTables,
) -> Result<(), Refused> {
    let Some(field) = super::race_setup::rally_field() else {
        return Ok(());
    };
    let record = crate::menu::calc_cpu_times::record(screens, system, tables)?;
    let classes = record
        .record(&system.records().stage_tables())?
        .class_times();
    let mut table = cars.drivers.write();
    for (driver, time) in table.drivers.iter_mut().zip(rival_times(&field, classes)) {
        // The game's own draw made `driver.time` and added it to the total: the field's replaces it.
        driver.total = driver.total.wrapping_sub(driver.time).wrapping_add(time);
        driver.time = time;
    }
    Ok(())
}

/// The rally is over: the programs are told how it ended, by the player's total against the
/// field's totals.
pub(crate) fn over(o: Owners<'static>) {
    let Some(field) = super::race_setup::rally_field() else {
        return;
    };
    let total = player(&o.data.slots, 0).get().total;
    let totals: Vec<u32> = o.data.cars.drivers.read().drivers[..field.cars.len()]
        .iter()
        .map(|d| d.total)
        .collect();
    super::race_events::program_rally_ended(o, total, &totals);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowest_class_races_in_the_first_the_others_in_their_own() {
        assert_eq!([0, 1, 2, 3].map(rally_class), [1, 1, 2, 3]);
    }
}
