//! `race::mud_frame`: each frame drawn, the mud's frame count `mud_frames` one more;
//! at 0xE it is 0 again and the next of the four mud textures is worked on (`mud_texture`, kept to
//! 0 .. 3: `race::mud_texture_turn`, then one more, `and 3`).
//!
//! See `race/mud.rs`. Refuses what `mud_texture_turn` refuses.

use crate::errors::Refused;
use crate::race::owner::Race;

pub(super) fn mud_frame(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<(), Refused> {
    // Logic in `rc2k_core::race::mud::{count_frame, texture_turn, next_texture}`.
    use crate::race::mud_texture_turn::mud_texture_turn;
    use rc2k_core::race::mud::{count_frame, next_texture, texture_turn};
    let (frames, due) = count_frame(race.shared.vars().mud_frames);
    race.shared.vars_mut().mud_frames = frames;
    if !due {
        return Ok(());
    }
    let texture = texture_turn(race.shared.vars().mud_texture);
    race.shared.vars_mut().mud_texture = texture;
    mud_texture_turn(race, scene, gfx, system)?;
    let texture = next_texture(race.shared.vars().mud_texture);
    race.shared.vars_mut().mud_texture = texture;
    Ok(())
}
