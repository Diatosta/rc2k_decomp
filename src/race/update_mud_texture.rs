//! `race::update_mud_texture`: puts the mud thrown and splashed since the last turn onto the
//! texture worked on (`mud_texture`, number `n`). The texture's slot (kind 0x100's first slot +
//! `n`) is forgotten (`scene::forget_slot_texture`), `texture_changes` goes up by 0x10000, and
//! the texture (kind 0x100's first texture + `n`, kept in `mud_locked`; none: nothing more) is
//! locked (`draw_calls::texture_store::lock_texture`; a failed lock: nothing more). Then:
//! - the throws: `mud_thrown_in[n]` (the wheels' thrown mud, a float) is rounded into
//!   `mud_throws`, which is then read back as a float and, when below 0.0, becomes 0.0's bits
//!   (negative counts are 0). Unless the texture's count `mud_thrown_counts[n]` is past 0x60000,
//!   the throws are held so that its low word plus the throws stays below 0x1000000, taken off
//!   `mud_thrown_in[n]`, and when above 0 that many `race::throw_mud_texel` run;
//! - the splashes: the same from `mud_splashes_in[n]` into `mud_splashes`, unless the count
//!   `mud_splash_counts[n]` has reached 0x1000 (also checked before each): `race::splash_mud`.
//!
//! Then the texture is unlocked (`draw_calls::texture_store::unlock_texture`).
//!
//! See `race/mud.rs`. Refuses (before anything) a texture past 3 and no mud, and its callees'
//! refusals (the counts, the throws and the random state are put back).

use crate::errors::Refused;
use crate::math::cell_x87::PlainX87;
use crate::math::x87_float::{int, to_int};
use crate::physics::flow::c0;
use crate::race::muddy_texel::texture_and_mud;
use crate::race::owner::Race;
use crate::race::owner_course::Course;
use crate::race::splash_mud::{LAST_SPLASHED, splash_mud};
use crate::race::throw_mud_texel::{LAST_THROWN, throw_mud_texel};

/// `f` rounded to a whole number.
fn round_units(f: f32) -> u32 {
    to_int(f.ld()) as u32
}

/// The units of a float count: `from` rounded to a whole number, read back as a float and set
/// to 0 when negative.
fn whole_units(course: &Course, from: f32) -> u32 {
    let units = round_units(from);
    let zero = course.numbers.zero.get();
    if c0(units, zero) {
        zero.to_bits()
    } else {
        units
    }
}

/// `units` whole units taken off the float `at`.
fn take_units(at: &mut f32, units: u32) {
    at.st(at.ld() - int(units as i32));
}

pub fn update_mud_texture(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<(), Refused> {
    let textures = &scene.textures;
    let frame = &race.frame;
    let n = texture_and_mud(&race.shared, &race.course.stage.mud)?;
    let k = n as usize;
    let slot = textures.kinds.borrow().kind_first_slots[256].wrapping_add(n);
    crate::scene::forget_slot_texture::forget_slot_texture(slot, scene)?;
    let value = frame.panel.borrow().texture_changes.wrapping_add(0x1_0000);
    frame.panel.borrow_mut().texture_changes = value;
    let texture = textures.first_textures()[256].wrapping_add(n);
    race.shared.vars_mut().mud_locked = texture;
    if texture == 0 {
        return Ok(());
    }
    if !crate::draw_calls::texture_store::lock_texture::lock_texture_in(gfx, texture)? {
        return Ok(());
    }
    // A big picture of the texture shows the mud as specks.
    if let Some(level) = crate::draw_calls::texture_store::levels::system_level_id(texture) {
        crate::render::hires::paints_a_tint(level);
    }
    // The throws.
    let thrown = race.shared.vars().mud_thrown_in[k];
    let throws = whole_units(&race.course, thrown);
    race.shared.vars_mut().mud_throws = throws;
    let throws = throws as i32;
    let count: u32 = race.shared.vars().mud_thrown_counts[k];
    if count <= LAST_THROWN {
        let over = (count & 0xFFFF).wrapping_add(throws as u32);
        if (over.wrapping_sub(0x100_0000) as i32) >= 0 {
            let over = over.wrapping_sub(0x100_0000);
            race.shared.vars_mut().mud_throws = (throws as u32).wrapping_sub(over);
        }
        {
            let mut vars = race.shared.vars_mut();
            let units = vars.mud_throws;
            take_units(&mut vars.mud_thrown_in[k], units);
        }
        let throws = race.shared.vars().mud_throws as i32;
        if throws > 0 {
            // Nothing in the loop changes the count.
            for _ in 0..throws as u32 {
                throw_mud_texel(race, scene, gfx, system)?;
            }
        }
    }
    // The splashes.
    let splashed = race.shared.vars().mud_splashes_in[k];
    race.shared.vars_mut().mud_splashes = whole_units(&race.course, splashed);
    if race.shared.vars().mud_splash_counts[k] < LAST_SPLASHED {
        {
            let mut vars = race.shared.vars_mut();
            let units = vars.mud_splashes;
            take_units(&mut vars.mud_splashes_in[k], units);
        }
        let splashes = race.shared.vars().mud_splashes as i32;
        if splashes > 0 {
            // Nothing in the loop changes the count.
            for _ in 0..splashes as u32 {
                if race.shared.vars().mud_splash_counts[k] >= LAST_SPLASHED {
                    break;
                }
                splash_mud(&race.shared, &race.course.stage.mud, scene, gfx, system)?;
            }
        }
    }
    crate::draw_calls::texture_store::unlock_texture::unlock_texture(
        gfx,
        race.shared.vars().mud_locked,
    )?;
    Ok(())
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::math::x87_mem::HostCell;
    use crate::memory::session::Cell32;
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    #[test]
    fn mud_texture_matches_the_assembly() {
        let blocks = vec![
            Block {
                name: "whole_units",
                operands: vec![
                    Operand::Buffer {
                        reads: &[(0, In::F)],
                        writes: &[],
                    },
                    Operand::Buffer {
                        reads: &[],
                        writes: &[(0, Out::I)],
                    },
                ],
                ulps: 0,
                plain: |a| {
                    let from = f32::from_bits(HostCell(a[0]).bits());
                    HostCell(a[1]).set_bits(round_units(from));
                },
            },
            Block {
                name: "take_units",
                operands: vec![
                    Operand::Buffer {
                        reads: &[(0, In::F)],
                        writes: &[(0, Out::F)],
                    },
                    Operand::Buffer {
                        reads: &[(0, In::I)],
                        writes: &[],
                    },
                ],
                ulps: 0,
                plain: |a| {
                    let mut at = f32::from_bits(HostCell(a[0]).bits());
                    take_units(&mut at, HostCell(a[1]).bits());
                    HostCell(a[0]).set_bits(at.to_bits());
                },
            },
        ];
        sparse("race.update_mud_texture", &blocks, 5000, 207);
    }
}
