//! `scene::build_texture_catalogue`: gets memory for every texture that is needed, making the
//! textures smaller group by group until it is had.
//!
//! The listing is one list of 352 steps of a few kinds, which `scene/texture_steps.rs` holds
//! as a table: log a text or a number; count a reduction in
//! the counters (0x100 of them); raise the level a tag's textures are needed at
//! (`scene::raise_texture_needs`: a higher level is a smaller texture); try
//! (`scene::try_allocate_textures`), which ends the list when it succeeds; release what a
//! failed try took (`gfx::release_all_textures`); and a group of steps skipped when a flag is
//! set.
//!
//! Before the list the counters are zeroed and the eight step flags set: 1 for the first, 0 for the
//! others. So the list reads: try as things are; else your cars 2 .. 8 down from 256 to 128, try;
//! and so on through the other cars, the scenery, the sky, the front end, each time one group one
//! step smaller. After a successful try: "Allocated textures OK -", the needs counted once more for
//! the log, a rule. After the last failed one: "Cant allocate enough textures" and fatal error
//! 0x80600403.

use crate::errors::{BadInput, FatalError, Refused};
use crate::logfile::log_int::log_int;
use crate::scene::count_texture_needs::count_texture_needs;
use crate::scene::raise_texture_needs::raise_texture_needs;
use crate::scene::texture_steps::{DONE, FAILED, STEPS};
use crate::scene::try_allocate_textures::try_allocate_textures;
use rc2k_core::scene::textures::Memory;
use std::ffi::CStr;

// ---- game data ----

/// `TEXTURE_PLACES.counters` (0x100 dwords) and `step_flags` (which of the eight cars keep
/// their size).
const NOT_ENOUGH: FatalError = FatalError {
    code: 0x8060_0403,
    message: "",
};

/// A step of the list.
pub enum Step {
    Text(&'static CStr, bool),
    Number(u32, bool),
    Raise {
        level: u32,
        tag: u32,
    },
    /// One more reduction of this kind.
    Count(u32),
    Try,
    Release,
    CountNeeds,
    /// The steps, unless the flag (an index into `step_flags`) is set.
    Unless(usize, &'static [Step]),
}

/// What the function calls (all but the try, which `try_memory` answers).
pub enum Call {
    Text(&'static CStr, bool),
    Number(u32, bool),
    Raise { level: u32, tag: u32 },
    Release,
    CountNeeds,
}

/// What a try gets: the memory was had (which ends the list) or not.
type Try<'a> = &'a mut dyn FnMut() -> Result<Memory, Refused>;

/// Whether a try got the memory (`Memory::NotHad` for a list without one).
fn run(
    scene: &crate::scene::owner::Scene,
    steps: &'static [Step],
    call: &mut dyn FnMut(Call) -> Result<(), Refused>,
    try_memory: Try<'_>,
) -> Result<Memory, Refused> {
    for step in steps {
        match *step {
            Step::Text(text, newline) => {
                call(Call::Text(text, newline))?;
            }
            Step::Number(number, newline) => {
                call(Call::Number(number, newline))?;
            }
            Step::Raise { level, tag } => {
                call(Call::Raise { level, tag })?;
            }
            Step::Count(index) => {
                let mut places = scene.texture_places_mut();
                let counter = places
                    .counters
                    .get_mut(index as usize)
                    .ok_or(BadInput("a counter past the texture places' counters"))?;
                *counter = counter.wrapping_add(1);
            }
            Step::Try => {
                if try_memory()? == Memory::Had {
                    return Ok(Memory::Had);
                }
            }
            Step::Release => {
                call(Call::Release)?;
            }
            Step::CountNeeds => {
                call(Call::CountNeeds)?;
            }
            Step::Unless(flag, inner) => {
                let skipped = scene.texture_places().step_flags[flag] != 0;
                if !skipped && run(scene, inner, call, try_memory)? == Memory::Had {
                    return Ok(Memory::Had);
                }
            }
        }
    }
    Ok(Memory::NotHad)
}

pub fn build_texture_catalogue(
    call: &mut dyn FnMut(Call) -> Result<(), Refused>,
    try_memory: Try<'_>,
    scene: &crate::scene::owner::Scene,
) -> Result<(), Refused> {
    {
        let mut places = scene.texture_places_mut();
        places.counters.fill(0);
        for (n, flag) in places.step_flags.iter_mut().enumerate() {
            *flag = (n == 0) as u32;
        }
    }
    if run(scene, &STEPS, call, try_memory)? == Memory::Had {
        run(scene, &DONE, call, try_memory)?;
        return Ok(());
    }
    run(scene, &FAILED, call, try_memory)?;
    Err(NOT_ENOUGH.into())
}

/// With the game's log.
pub fn build_texture_catalogue_logged(
    shared: &crate::race::owner_shared::RaceShared,
    scene: &crate::scene::owner::Scene,
    gfx: &crate::gfx::owner::Gfx,
    draw_calls: &crate::draw_calls::owner::DrawCalls,
) -> Result<(), Refused> {
    build_texture_catalogue(
        &mut |call| {
            match call {
                Call::Text(text, newline) => crate::logfile::log_write::log_nul(&text, newline, 1),
                Call::Number(number, newline) => log_int(number as i32, newline, 1),
                Call::Raise { level, tag } => {
                    raise_texture_needs(level, tag, scene);
                }
                Call::Release => {
                    crate::draw_calls::texture_store::allocate::release_all_textures(gfx);
                }
                Call::CountNeeds => {
                    count_texture_needs(scene)?;
                }
            }
            Ok(())
        },
        &mut || Ok(try_allocate_textures(shared, scene, gfx, draw_calls)?),
        scene,
    )
}
