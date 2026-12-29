//! One tick of the race. Fatal error 0x80600655 when the first car block's `probe_count`
//! is 0. Else the tick count `race_ticks` + 1 and `drive::replay_step` every tick, or with `after_credits` set every
//! second tick, and past 1 every fourth.

use crate::errors::{FatalError, Refused};
use crate::race::owner::Race;

pub fn race_tick(o: crate::owners::Owners<'static>, race: &Race) -> Result<(), Refused> {
    if race.car_blocks().cars[0].probe_count == 0 {
        return Err(FatalError {
            code: rc2k_core::drive::race_ticks::NO_CAR_FATAL,
            message: "The first car's model has no points that touch the ground.",
        }
        .into());
    }
    let ticks = race.shared.vars().race_ticks.wrapping_add(1);
    race.shared.vars_mut().race_ticks = ticks;
    if !rc2k_core::drive::race_ticks::tick_runs(
        race.shared.vars().race_ticks,
        race.shared.view().after_credits,
    ) {
        return Ok(());
    }
    // A course made of sections: the look for the first player's place, before the tick that
    // reads it, and the ends of sections the cars crossed after it.
    crate::race::section_files::look_again(race, o.net.race_slot.is_on());
    crate::race::sections::apply_look(race, o.scene)?;
    crate::drive::replay_step::replay_step(o, race)?;
    crate::race::sections::after_tick(race)?;
    crate::race::course_rules::after_tick(race)?;
    // Only a tick that moved the cars (a credits race's skipped ticks did not) is a state to
    // blend from.
    crate::race::blend::note_tick(race);
    Ok(())
}
