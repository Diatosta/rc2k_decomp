//! `menu::reset_drivers`: every driver back in the event (`in_event` set to 1) with no stage or
//! total time (`time`, `total` set to 0): `Driver::reset`.
//!
//! Refuses a table without its end entry, before anything.

use crate::errors::Refused;
use crate::game_data::drivers_store::Driver;
use crate::menu::standings::walked;

pub(super) fn reset_drivers(data: &crate::game_data::owner::GameData) -> Result<(), Refused> {
    let count = walked(&data.cars)?;
    data.cars.drivers.each(count, Driver::reset);
    Ok(())
}
