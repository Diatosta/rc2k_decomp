//! `effects::windscreen_drops_top`: the windscreen drops' frame from the settings: the vertex ring
//! from its start, the ease and the rate, the place (the settings' `light_point_b_negated`) and two axes made
//! one long and square, then (only when the place's way faces away from the third axis) the 0x30
//! windscreen drop points scaled and turned onto the axes. Unless the rate is 0, the drops' frame
//! runs, the vertices left in the ring are drawn (`d3d::draw_marks_windscreen_drops`, the
//! platform's), and with the settings' `windscreen_wet` and the drift on the drops step. Finally the marks'
//! texture and a polygon vertex count of 4 are set.
//!
//! Screen: the rain drops on the windscreen in the in-car view (confirmed: gone with
//! `d3d::draw_marks_windscreen_drops` cut). Drawn as hexagons.
//!
//! Works on the effects settings.
//!
//! The x87 runs are plain Rust on the x87 model (`math::x87_float`). Refuses null settings, before
//! anything.

use crate::effects::mask_store::Masks;
use crate::effects::plain::ldi_word;
use crate::effects::setup_store::MarksClock;
use crate::effects::turn_point::length;
use crate::effects::windscreen_drop_state_store::WindscreenDropWork;
use crate::effects::windscreen_drop_vars_store::{WindscreenDropVars, WindscreenDrops};
use crate::errors::Refused;
use crate::math::x87;
use crate::math::x87_float::{self as bh, stf};
use crate::race::effects_settings_store::EffectsSettings;
use crate::race::owner_frame::Frame;
use crate::scene::cross_product3::cross_plain;
use crate::scene::vector3::normalise;

const POINTS: u32 = 0x30;

pub fn windscreen_drops_top(
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    frame: &Frame,
    masks: &Masks,
    drops: &WindscreenDrops,
    scene: &crate::scene::owner::Scene,
    gfx: &crate::gfx::owner::Gfx,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    let m = effects.settings()?;
    {
        let mut hex = drops.hex.borrow_mut();
        let mut work = drops.work.borrow_mut();
        hex.buffer = 0;
        // The ease (by the ticks), the rate, the place and the first axis from the settings,
        // and the first axis's length over its divisor into the first share.
        frame_axes_x87(
            &mut hex,
            &mut work,
            drops,
            &m,
            &effects.setup.clock.borrow(),
        );
        normalise_axis(&mut work.axes, 0);
        // The second axis, its length over its divisor into the second share.
        frame_up_x87(&hex, &mut work, &m);
        let axes = &mut work.axes;
        normalise_axis(axes, 1);
        put_axis(axes, 2, cross_plain(&axis_of(axes, 1), &axis_of(axes, 0)));
        normalise_axis(axes, 2);
        put_axis(axes, 1, cross_plain(&axis_of(axes, 0), &axis_of(axes, 2)));
        // The place again as floats into the drops' `place`, and its way dotted with the third
        // axis into `facing`.
        frame_place_x87(&mut hex, &m);
        normalise(&mut hex.place);
        frame_facing_x87(&hex, &work, drops);
    }
    if !drops.state.borrow().facing.is_sign_negative() {
        return Ok(());
    }
    {
        let mut work = drops.work.borrow_mut();
        let [kx, ky] = work.shares;
        for n in 0..POINTS as usize {
            let (p, o) = (3 * n, 3 * n);
            work.scaled[o] = x87::mul(work.points[p], kx);
            work.scaled[o + 1] = x87::mul(work.points[p + 1], ky);
            work.scaled[o + 2] = 0.0;
        }
        let axes = work.axes;
        for p in work.scaled.as_chunks_mut::<3>().0 {
            point_turned_x87(&axes, p);
        }
    }
    let rate = drops.state.borrow().rate;
    // Any rate but positive zero (the bits tested).
    if rate != 0.0 || rate.is_sign_negative() {
        crate::effects::windscreen_drops_frame::windscreen_drops_frame(
            buffer, frame, masks, drops, scene, gfx, effects,
        )?;
        let at_now: u32 = drops.hex.borrow().buffer;
        if at_now != 0 {
            let quads =
                x87::int_over_int_to_int(at_now as i32, drops.hex.borrow().per_vertex) as u32;
            drops.hex.borrow_mut().buffer = 0;
            gfx.card
                .windscreen_drop_batch
                .index_count
                .set(quads.wrapping_mul(12));
            gfx.card
                .windscreen_drop_batch
                .vertex_count
                .set(quads.wrapping_mul(6));
            crate::effects::windscreen_drops_frame::draw_batch(scene, gfx)?;
        }
        let marks = effects.settings()?;
        if marks.windscreen_wet != 0 && effects.setup.kind_floats.borrow().running != 0 {
            crate::effects::windscreen_drops::windscreen_drops_step(masks, drops)?;
        }
    }
    crate::scene::set_texture::set_texture(
        scene.scratch.game_scratch(),
        scene,
        scene.textures.kinds.borrow().kind_first_slots[202],
    );
    scene
        .scratch
        .front_end_polygon()
        .scalars
        .borrow_mut()
        .polygon_vertex_count = 4;
    Ok(())
}

/// Axis `n` (three floats) of the three axes.
fn axis_of(axes: &[f32; 9], n: usize) -> [f32; 3] {
    [axes[3 * n], axes[3 * n + 1], axes[3 * n + 2]]
}

/// `v` into axis `n` of the three axes.
fn put_axis(axes: &mut [f32; 9], n: usize, v: [f32; 3]) {
    axes[3 * n..3 * n + 3].copy_from_slice(&v);
}

/// Axis `n` normalised in place.
fn normalise_axis(axes: &mut [f32; 9], n: usize) {
    let mut v = axis_of(axes, n);
    normalise(&mut v);
    put_axis(axes, n, v);
}

/// `frame_axes`'s arithmetic as plain Rust on the x87 model, in the same order.
fn frame_axes_x87(
    hex: &mut WindscreenDropVars,
    work: &mut WindscreenDropWork,
    drops: &WindscreenDrops,
    m: &EffectsSettings,
    c: &MarksClock,
) {
    let ease = bh::ld(hex.top_k[0]) * bh::int(c.frame_ticks as i32);
    hex.ease = stf(ease);
    let rate = ldi_word(m.windscreen_drops_rate_factor) * bh::ld(hex.top_k[1]);
    drops.state.borrow_mut().rate = stf(rate);
    let place = [0, 1, 2].map(|axis| ldi_word(m.light_point_b_negated[axis]));
    for axis in (0..3).rev() {
        work.place[axis] = stf(place[axis]);
    }
    for axis in 0..3 {
        let along = ldi_word(m.light_point_b[axis]) - ldi_word(m.light_point_b_negated[axis]);
        work.axes[axis] = stf(along);
    }
    let first_axis = [0, 1, 2].map(|axis| bh::ld(work.axes[axis]));
    work.shares[0] = stf(length(first_axis) / bh::ld(hex.top_k[2]));
}

/// `frame_up`'s arithmetic as plain Rust on the x87 model, in the same order.
fn frame_up_x87(hex: &WindscreenDropVars, work: &mut WindscreenDropWork, m: &EffectsSettings) {
    for axis in 0..3 {
        let up = ldi_word(m.light_point_a_negated[axis]) - ldi_word(m.light_point_b_negated[axis]);
        work.axes[3 + axis] = stf(up);
    }
    let second_axis = [3, 4, 5].map(|axis| bh::ld(work.axes[axis]));
    work.shares[1] = stf(length(second_axis) / bh::ld(hex.top_k[3]));
}

/// `frame_place`'s arithmetic as plain Rust on the x87 model, in the same order.
fn frame_place_x87(hex: &mut WindscreenDropVars, m: &EffectsSettings) {
    for axis in 0..3 {
        hex.place[axis] = stf(ldi_word(m.light_point_b_negated[axis]));
    }
}

/// `frame_facing`'s arithmetic as plain Rust on the x87 model, in the same order.
fn frame_facing_x87(hex: &WindscreenDropVars, work: &WindscreenDropWork, drops: &WindscreenDrops) {
    let along_x = bh::ld(hex.place[0]) * bh::ld(work.axes[6]);
    let along_y = bh::ld(hex.place[1]) * bh::ld(work.axes[7]);
    let along_z = bh::ld(hex.place[2]) * bh::ld(work.axes[8]);
    drops.state.borrow_mut().facing = stf(along_x + (along_y + along_z));
}

/// `point_turned`'s arithmetic as plain Rust on the x87 model, in the same order.
fn point_turned_x87(axes: &[f32; 9], p: &mut [f32; 3]) {
    let (x, y) = (bh::ld(p[0]), bh::ld(p[1]));
    p[0] = stf(x * bh::ld(axes[0]) + y * bh::ld(axes[3]));
    p[1] = stf(x * bh::ld(axes[1]) + y * bh::ld(axes[4]));
    p[2] = stf(y * bh::ld(axes[5]) + x * bh::ld(axes[2]));
}

#[cfg(test)]
mod tests;
