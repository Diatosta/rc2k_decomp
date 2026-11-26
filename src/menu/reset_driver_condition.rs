//! `menu::reset_driver_condition`: every driver's twelve `condition` figures
//! set to 100 (a reading: the cars' condition at an event's start).
//!
//! Refuses a table without its end entry, before anything.
use crate::errors::Refused;
use crate::game_data::drivers_store::Driver;
use crate::menu::standings::walked;

pub(super) fn reset_driver_condition(
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let count = walked(&data.cars)?;
    data.cars.drivers.each(count, Driver::reset_condition);
    Ok(())
}
