//! `effects::windscreen_flakes_frame`: the windscreen flakes' frame (as `effects::draw_plane`'s,
//! with the rate times one constant and the lengths over two more): the rate, the place and two
//! axes from the settings, made one long and square, scaled (`effects::scale_axes`). Nothing more
//! happens unless the place's way faces away from the third axis; then `effects::run_pong` runs;
//! unless the rate times a constant comes to 0 (rounded as the x87 is set),
//! `effects::run_windscreen_flakes` runs, and with the settings' `windscreen_wet` and the drift switch
//! `effects::windscreen_flakes_step`.
//!
//! Screen: the snow settling on the windscreen in the in-car view (confirmed: gone with
//! `draw_windscreen_flake` cut). Drawn as squares.
//!
//! Works on the effects settings. The x87 runs are plain Rust on the x87 model
//! (`math::x87_float`). Refuses null settings and `windscreen_flakes_step`'s refusals.

use crate::effects::mask_store::Masks;
use crate::effects::plain::ldi_word;
use crate::effects::windscreen_drop_vars_store::WindscreenDrops;
use crate::effects::windscreen_flakes::windscreen_flakes_step;
use crate::effects::windscreen_flakes_store::WindscreenFlakes;
use crate::errors::Refused;
use crate::math::x87;
use crate::race::effects_settings_store::EffectsSettings;
use crate::scene::cross_product3::cross_plain;
use crate::scene::vector3::normalise;

/// The rate (`WindscreenFlakeTiming.rate`), the place and the first axis from the settings, its
/// length over `WindscreenFlakeState.length_divisors[0]` into `WindscreenFlakeTables.lengths[0]`.
fn frame_axes(fl: &WindscreenFlakes, m: &EffectsSettings) {
    frame_axes_x87(
        m,
        &mut fl.timing.borrow_mut(),
        &mut fl.tables.borrow_mut(),
        &fl.state.borrow(),
    );
}

/// The second axis, its length over `WindscreenFlakeState.length_divisors[1]` into
/// `WindscreenFlakeTables.lengths[1]`.
fn frame_up(fl: &WindscreenFlakes, m: &EffectsSettings) {
    frame_up_x87(m, &mut fl.tables.borrow_mut(), &fl.state.borrow());
}

/// The place as floats into `WindscreenDropVars.place[0]` ...
fn frame_place(drops: &WindscreenDrops, m: &EffectsSettings) {
    frame_place_x87(drops, m);
}

/// The place's way dotted with the third axis into `WindscreenDropState.facing`.
fn frame_facing(drops: &WindscreenDrops, fl: &WindscreenFlakes) {
    frame_facing_x87(drops, &mut fl.tables.borrow_mut());
}

/// The flakes are tinted by `ctx`'s view's light.
pub fn windscreen_flakes_frame(
    ctx: &crate::race::view_scratch::DrawCtx<'_>,
    masks: &Masks,
    drops: &WindscreenDrops,
    pong: &crate::effects::pong_store::Pong,
    fl: &WindscreenFlakes,
    cheats: &crate::menu::cheats_store::Cheats,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    let buffer = &ctx.part.vertices;
    let scene = ctx.scene;
    let m = effects.settings()?;
    frame_axes(fl, &m);
    {
        let mut tables = fl.tables.borrow_mut();
        normalise(&mut tables.axes[0]);
    }
    frame_up(fl, &m);
    {
        let mut tables = fl.tables.borrow_mut();
        let axes = &mut tables.axes;
        normalise(&mut axes[1]);
        axes[2] = cross_plain(&axes[1], &axes[0]);
        normalise(&mut axes[2]);
        axes[1] = cross_plain(&axes[0], &axes[2]);
    }
    crate::effects::scale_axes::scale_axes(fl);
    frame_place(drops, &m);
    normalise(&mut drops.hex.borrow_mut().place);
    frame_facing(drops, fl);
    if !drops.state.borrow().facing.is_sign_negative() {
        return Ok(());
    }
    crate::effects::run_pong::run_pong(buffer, ctx.race, pong, fl, scene, cheats, effects)?;
    if x87::mul_to_int(fl.timing.borrow().rate, fl.state.borrow().share) == 0 {
        return Ok(());
    }
    crate::effects::run_windscreen_flakes::run_windscreen_flakes(
        buffer,
        masks,
        drops,
        fl,
        ctx.view.light.borrow().view_light,
        effects,
        scene,
        &ctx.race.shared,
    )?;
    let marks = effects.settings()?;
    if marks.windscreen_wet == 0 {
        return Ok(());
    }
    if effects.setup.kind_floats.borrow().running == 0 {
        return Ok(());
    }
    windscreen_flakes_step(masks, drops, fl)?;
    Ok(())
}

use crate::effects::turn_point::length;
use crate::effects::windscreen_flakes_store::{
    WindscreenFlakeState, WindscreenFlakeTables, WindscreenFlakeTiming,
};
use crate::math::x87_float as bh;

/// `frame_axes`'s arithmetic as plain Rust on the x87 model, in the same order.
fn frame_axes_x87(
    m: &EffectsSettings,
    timing: &mut WindscreenFlakeTiming,
    tables: &mut WindscreenFlakeTables,
    state: &WindscreenFlakeState,
) {
    let rate = ldi_word(m.windscreen_flakes_rate_factor) * bh::ld(state.rate_share);
    timing.rate = bh::stf(rate);
    let place = [0, 1, 2].map(|axis| ldi_word(m.light_point_b_negated[axis]));
    for axis in (0..3).rev() {
        tables.place[axis] = bh::stf(place[axis]);
    }
    for axis in 0..3 {
        let along = ldi_word(m.light_point_b[axis]) - ldi_word(m.light_point_b_negated[axis]);
        tables.axes[0][axis] = bh::stf(along);
    }
    let first_axis = tables.axes[0].map(bh::ld);
    tables.lengths[0] = bh::stf(length(first_axis) / bh::ld(state.length_divisors[0]));
}

/// `frame_up`'s arithmetic as plain Rust on the x87 model, in the same order.
fn frame_up_x87(
    m: &EffectsSettings,
    tables: &mut WindscreenFlakeTables,
    state: &WindscreenFlakeState,
) {
    for axis in 0..3 {
        let up = ldi_word(m.light_point_a_negated[axis]) - ldi_word(m.light_point_b_negated[axis]);
        tables.axes[1][axis] = bh::stf(up);
    }
    let second_axis = tables.axes[1].map(bh::ld);
    tables.lengths[1] = bh::stf(length(second_axis) / bh::ld(state.length_divisors[1]));
}

/// `frame_place`'s arithmetic as plain Rust on the x87 model, in the same order.
fn frame_place_x87(drops: &WindscreenDrops, m: &EffectsSettings) {
    for (kept, negated) in drops
        .hex
        .borrow_mut()
        .place
        .iter_mut()
        .zip(m.light_point_b_negated)
    {
        *kept = bh::stf(ldi_word(negated));
    }
}

/// `frame_facing`'s arithmetic as plain Rust on the x87 model, in the same order.
fn frame_facing_x87(drops: &WindscreenDrops, tables: &mut WindscreenFlakeTables) {
    let place = drops.hex.borrow().place;
    let along_x = bh::ld(place[0]) * bh::ld(tables.axes[2][0]);
    let along_y = bh::ld(place[1]) * bh::ld(tables.axes[2][1]);
    let along_z = bh::ld(place[2]) * bh::ld(tables.axes[2][2]);
    drops.state.borrow_mut().facing = bh::stf(along_x + (along_y + along_z));
}

#[cfg(test)]
mod tests;
