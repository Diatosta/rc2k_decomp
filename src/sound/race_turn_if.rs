//! `sound::race_turn_if`: `sound::race_turn` while the race's sounds are on.

use crate::errors::Refused;

/// `sound::race_turn` while the race's sounds are on.
pub(super) fn race_turn_if(
    o: crate::owners::Owners<'static>,
    race: &crate::race::owner::Race,
) -> Result<(), Refused> {
    if o.sound.race.sounds_on {
        crate::sound::race_turn::race_turn(o, race)?;
    }
    Ok(())
}
