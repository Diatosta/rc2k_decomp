//! The tyre-change screen while a tyre change is under way (the first block's `tyre_change_state` not 0 or
//! -1): `drive::tyre_screen` for the mode `split`, car 0.

use crate::errors::Refused;
use crate::race::owner::Race;

pub fn tyre_change_screen(
    race: &Race,
    input: &crate::input::owner::Input,
    system: &crate::system::owner::System,
    scene: &crate::scene::owner::Scene,
) -> Result<(), Refused> {
    if !rc2k_core::drive::race_ticks::tyre_change_shown(
        race.frame.cars.car(0)?.tyre_change_state.get(),
    ) {
        return Ok(());
    }
    // Read on its own: the screen draws race frames, which write the race's variables.
    let split = race.shared.vars().split;
    crate::drive::tyre_screen::tyre_screen(race, split, 0, input, system, scene)
}
