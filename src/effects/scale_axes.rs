//! `effects::scale_axes`: the two axes at `WindscreenFlakeTables.axes[0][0]` and
//! `WindscreenFlakeTables.axes[1][0]` scaled: by `WindscreenFlakeTables.radii[0]` into
//! `WindscreenFlakeTables.scaled_by_radius[0][0]` / `WindscreenFlakeTables.scaled_by_radius[1][0]`,
//! by `WindscreenFlakeTables.lengths[0]` / `WindscreenFlakeTables.lengths[1]` and the per-part
//! factors `WindscreenFlakeState.axis_factors[0]` .. into `WindscreenFlakeTables.scaled_axes[0][0]`
//! / `WindscreenFlakeTables.scaled_axes[1][0]`, and the first two times
//! `WindscreenFlakeState.halves[0]` .. into `WindscreenFlakeTables.half_axes[0][0]` /
//! `WindscreenFlakeTables.half_axes[1][0]`.
//!
//! The arithmetic is plain Rust on the x87 model (`math::x87_float`), over the game's variables.

pub fn scale_axes(fl: &WindscreenFlakes) {
    scale_axes_x87(&mut fl.tables.borrow_mut(), &fl.state.borrow());
}

use crate::effects::windscreen_flakes_store::WindscreenFlakes;
use crate::effects::windscreen_flakes_store::{WindscreenFlakeState, WindscreenFlakeTables};
use crate::math::x87_float as bh;

/// `scale_axes`'s arithmetic as plain Rust on the x87 model, in the same order: all six
/// components by the radius, then each by its axis's length and factor, then the radius-scaled
/// ones by the halves.
fn scale_axes_x87(tables: &mut WindscreenFlakeTables, state: &WindscreenFlakeState) {
    for axis in 0..2 {
        for part in 0..3 {
            let scaled = bh::ld(tables.axes[axis][part]) * bh::ld(tables.radii[0]);
            tables.scaled_by_radius[axis][part] = bh::stf(scaled);
        }
    }
    for axis in 0..2 {
        for part in 0..3 {
            let by_length = bh::ld(tables.axes[axis][part]) * bh::ld(tables.lengths[axis]);
            let scaled = by_length * bh::ld(state.axis_factors[3 * axis + part]);
            tables.scaled_axes[axis][part] = bh::stf(scaled);
        }
    }
    for axis in 0..2 {
        for part in 0..3 {
            let halved =
                bh::ld(tables.scaled_by_radius[axis][part]) * bh::ld(state.halves[3 * axis + part]);
            tables.half_axes[axis][part] = bh::stf(halved);
        }
    }
}

#[cfg(test)]
mod tests;
