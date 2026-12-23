//! Writes what the game keeps between runs: `saves::save_options`, then `saves::save_best_times`.

use crate::errors::Refused;
use crate::game_data::owner::Cars;
use crate::owners::Owners;
use crate::saves::save_best_times::BestTimesSave;

/// The two parts, the second saying what became of its file. Returns what the second said.
pub fn save_game_data(
    cars: &Cars,
    save_options: &mut dyn FnMut() -> Result<(), Refused>,
    save_best_times: &mut dyn FnMut() -> Result<BestTimesSave, Refused>,
) -> Result<BestTimesSave, Refused> {
    // The front end fills these as it ends; closing the window before that saves too, and
    // lists never filled in the file would refuse every later start.
    crate::saves::list_car_numbers::list_car_numbers_in(cars)?;
    save_options()?;
    save_best_times()
}

/// The two parts on the game's files, then the mods' records: whether the best times were written
/// (no caller reads it). A file that cannot be written (a full disk, a folder that is read only)
/// is told to the player and does not keep the files after it from being saved; what is refused
/// is a state that cannot be gathered.
pub fn save_game_data_to_files(o: Owners<'static>) -> Result<BestTimesSave, Refused> {
    let written = save_game_data(
        &o.data.cars,
        &mut || crate::saves::options_files::save(o),
        &mut || crate::saves::save_best_times::in_game(o),
    )?;
    crate::saves::mod_records::save_going_on(o)?;
    Ok(written)
}

/// The records alone, once a page of best times or scores was shown: a time or a score just
/// entered is in its file from then on, not only when the game is left, so a crash or a power
/// cut later does not cost it. Nothing after "delete all saved data" or before the tables are
/// taken and filled; a file that cannot be written is told and the game goes on.
pub fn save_records_now(o: Owners<'static>) -> Result<(), Refused> {
    if crate::saves::delete_all::deleted() {
        return Ok(());
    }
    crate::saves::save_best_times::in_game(o)?;
    crate::saves::mod_records::save_going_on(o)
}

/// The options alone (the options files), written when a page that changes them is left. Not
/// before the game's data is loaded (a save then would write blanks); a failure is logged and
/// the game goes on, the exit save tries again.
pub fn save_options_when_left(o: Owners<'static>) {
    // After "delete all saved data" nothing is written back.
    if crate::saves::delete_all::deleted() {
        return;
    }
    let tables = &o.saves.best_times;
    if !tables.is_ready() {
        return;
    }
    let done = crate::saves::list_car_numbers::list_car_numbers_in(&o.data.cars)
        .map_err(Refused::from)
        .and_then(|()| crate::saves::options_files::save(o));
    if let Err(e) = done {
        crate::program_log::log(&format!(
            "saves: the settings were not saved on leaving a page: {e:?}"
        ));
    }
}
