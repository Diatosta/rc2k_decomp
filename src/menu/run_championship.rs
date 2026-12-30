//! A whole championship (event type 4), from its start or from a saved game (`CONTINUING` set,
//! which also makes `STAGES_DONE` 2), to its end.
//!
//! Start: unless continuing, the event, drivers and players are set up; with no section to
//! start at the welcome is shown. Then, per section, each record is run by its kind: 3 the
//! championship's end (standings), 5 a welcome, 4 the section's end (standings, points, review),
//! 1 a service due, 0 a stage (stages, service, races, results, record bests, inspection,
//! review); any other kind is fatal error 0x8070DBA0 "Invalid Level Type". A yes to leaving on
//! most screens ends it at once. The end shows the finish, the best scores and the end review,
//! then `menu::show_in_game_options`.
//!
//! `run_event` is shared with `menu::run_a8_championship` (`a8`: its differences). The calls go
//! through `event_flow::Call`; `menu::load_savegame` and the five starters
//! (`menu::start_championship_*`) run it. Refuses what its callees refuse.

use crate::errors::Refused;
use crate::menu::flow_game::Game;

/// The two championships' driver: `a8` for `menu::run_a8_championship`'s differences.
pub(super) fn run_event(o: crate::owners::Owners<'static>, a8: bool) -> Result<(), Refused> {
    Game::new(o).run(|g| rc2k_core::menu::championship::run(g, a8))
}

pub fn run_championship_in(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    // A program's series is the whole championship's flow, a section for each of its rallies.
    if crate::programs::series::runs() {
        // A series that goes on from a kept state has it put back first, as a saved game is.
        if let Err(why) = crate::programs::series::resume(o)? {
            crate::program_log::log(&format!("mods: series: cannot go on: {why}"));
            crate::race::dialogs::notice(rc2k_core::strings::own::id::SERIES_REFUSED, &why);
            crate::programs::series::over(o);
            return Ok(());
        }
        return Game::new(o).run(rc2k_core::menu::championship::run_series);
    }
    // A program's rally is one section of the championship, run with the program's field.
    match crate::programs::race_setup::rally_section() {
        Some(section) => Game::new(o).run(|g| rc2k_core::menu::championship::run_rally(g, section)),
        None => run_event(o, false),
    }
}
