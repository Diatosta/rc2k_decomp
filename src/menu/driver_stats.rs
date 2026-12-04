//! The current player's inspection figures from the car's table (the car table's row for the
//! player's car; car 0x21 counts as 0x17).
//! - For each of the fourteen parts: its repair time (`repair_times`) from the wear and the
//!   table's pair of low / high ends, its high end (`highs`) and its limit (`limits`).
//! - The high ends' total but part 4's goes into `total`; some of the table's and player's
//!   figures are copied beside it.
//! - For each inspected part (`menu::standings::INSPECTED`): its weight (`weights`) is its high
//!   end / the total times `steps`, logged as `DriverStats.<part>`; when the wear is at or past
//!   the limit its penalty (`penalties`) is the wear / `steps` times the weight.
//!
//! Refuses a current player past 3 or missing, a car past 0xFF or without its table, before
//! anything.
use crate::errors::Fault;
use crate::errors::{BadInput, Refused};
use crate::menu::owner::Screens;
use crate::menu::standings::*;

/// The parts' names in the log, by inspected part.
const NAMES: [&std::ffi::CStr; 13] = [
    c"DriverStats.Engine",
    c"DriverStats.Bodywork",
    c"DriverStats.Exhaust",
    c"DriverStats.Electrics",
    c"DriverStats.Lights",
    c"DriverStats.Cooling",
    c"DriverStats.Steering",
    c"DriverStats.Clutch",
    c"DriverStats.Suspension",
    c"DriverStats.Differential",
    c"DriverStats.Brakes",
    c"DriverStats.Gearbox",
    c"DriverStats.TyresWear",
];
/// The text logged after each part (one copy per part, all the same).
const EQUALS: [&std::ffi::CStr; 13] = [
    c"eax=", c"eax=", c"eax=", c"eax=", c"eax=", c"eax=", c"eax=", c"eax=", c"eax=", c"eax=",
    c"eax=", c"eax=", c"eax=",
];
const PARTS: u32 = 14;
/// The current player and its car's table.
fn player_and_table<'a>(
    screens: &Screens,
    data: &'a crate::game_data::owner::GameData,
) -> Result<
    (
        PlayerCell<'a>,
        crate::game_data::cars_store::DescriptionTable,
    ),
    BadInput,
> {
    let n: u32 = screens.event.read().current_player;
    if n >= 4 {
        return Err(BadInput("a current player past 3 or missing"));
    }
    let p = player(&data.slots, n);
    Ok((p, car_table(p, data)?))
}

/// The car number whose table is read as `SPECIAL_CAR_AS`'s.
const SPECIAL_CAR: u32 = 0x21;
/// The car number the table of `SPECIAL_CAR` is read as.
const SPECIAL_CAR_AS: u32 = 0x17;

/// The player `p`'s car's table (the car table's row for the car; the Clio, `SPECIAL_CAR`, as
/// `SPECIAL_CAR_AS`).
pub fn car_table(
    p: PlayerCell,
    data: &crate::game_data::owner::GameData,
) -> Result<crate::game_data::cars_store::DescriptionTable, BadInput> {
    // The Clio, and a car a mod makes from it, has the rally car's table.
    let car = p.get().car_number;
    let car = if crate::race::active_cars::model_of(car) == SPECIAL_CAR {
        SPECIAL_CAR_AS
    } else {
        car
    };
    // Entries up to 0xFF are possible, past the table's 34: refused there.
    crate::game_data::cars_store::description_table(
        &data.cars.table,
        crate::game_data::cars_store::car_entry(&data.cars.table, car)?,
    )
}

pub fn driver_stats(
    screens: &Screens,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    use crate::logfile::log_int::log_int;
    use rc2k_core::menu::driver_figures::{Car, Table, figures};
    let (p, t) = player_and_table(screens, data)?;
    let fault = Fault::default();
    let table = Table::read(|o| fault.ok(t.dword(&data.cars.table, o)));
    let car = Car {
        wear: std::array::from_fn(|k| p.get().damage[k]),
        fitted: p.get().state_flags,
        setup: [p.get().ride_height, p.get().suspension_stiffness],
    };
    fault.check()?;
    let f = figures(&table, &car);
    data.service.repair_times.set(f.values);
    {
        let mut state = screens.state.write();
        state.driver_stats.highs = f.highs;
        state.driver_stats.limits = f.limits;
        state.driver_stats.total = f.total;
    }
    let setups = &data.service.setups;
    for (cell, value) in [
        &setups[2].chosen,
        &setups[2].installed,
        &setups[3].chosen,
        &setups[3].installed,
    ]
    .into_iter()
    .zip(f.kept)
    {
        cell.set(value);
    }
    for k in 0..PARTS as usize {
        if let Some(w) = f.weights[k] {
            screens.state.write().driver_stats.weights[k] = w;
        }
        if let Some(v) = f.penalties[k] {
            screens.state.write().driver_stats.penalties[k] = v;
        }
    }
    for (slot, line) in f.logged.iter().enumerate() {
        crate::logfile::log_write::log_nul(&NAMES[slot], false, 1);
        log_int(line.wear as i32, false, 1);
        crate::logfile::log_write::log_nul(&EQUALS[slot], false, 1);
        log_int(line.limit as i32, true, 1);
    }
    Ok(())
}
