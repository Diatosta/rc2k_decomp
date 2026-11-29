//! `effects::draw_plane`: a quad laid on the windscreen drops' frame (a reading: the ground glare).
//! The rate, the place and two axes come from the settings (`windscreen_flakes_rate_factor` and the
//! `light_point_a` / `light_point_b` points); the axes' lengths take their shares and the axes are
//! made one long and square (`scene::normalise_vector3`, `scene::cross_product3`) and scaled
//! (`effects::scale_axes`). Nothing more happens unless the place's way faces the third axis away,
//! or a frame switch is set. Then, with the depth test off (`scene::depth_test_off`), render states
//! 0x11 = 2, 0x12 = 2 and the effects' texture, the four corners are laid out; their texture places
//! come from the quad's corner in the mark corners table, then from the plane's `places`; the
//! colour is the view's light. Unless a corner's depth is at or below the nearest depth (signed
//! compares of the bits) the corners are projected (depth plus the kind float and the plane's
//! `lifts`, times the depth scale; rhw 1 over the depth times `rhw_k`), drawn with
//! `scene::draw_fan`, and the depth test is switched on again.
//!
//! The x87 runs are plain Rust on the x87 model (`math::x87_float`). Refuses null settings and a
//! corner past the mark corners table, before anything.

use crate::effects::kind_store::QuadWork;
use crate::effects::plain::ldi_word;
use crate::effects::turn_point::{corner_in_frame, project_corners};
use crate::effects::windscreen_drop_vars_store::WindscreenDrops;
use crate::effects::windscreen_flakes_store::WindscreenFlakes;
use crate::errors::{BadInput, Refused};
use crate::math::x87;
use crate::race::effects_settings_store::EffectsSettings;
use crate::scene::cross_product3::cross_plain;
use crate::scene::vector3::normalise;

/// Each vertex's texture place: the corner entry's word offsets (u, v).
const UV_WORDS: [(u32, u32); 4] = [(0xC, 0xE), (8, 0xA), (0, 2), (4, 6)];

/// The plane's constants. The offsets are from its start.
struct PlaneTuning {
    /// What the settings' rate is multiplied by into the first axis' scale
    pub rate_k: f32,
    /// What the two axes' lengths are divided by
    pub shares: [f32; 2],
    /// The four corners' texture places (u, v)
    pub places: [[f32; 2]; 4],
    /// What each corner's depth is raised by
    pub lifts: [f32; 4],
    /// What one over each corner's depth is multiplied by
    pub rhw_k: [f32; 4],
}

/// The plane's constants.
static PLANE_TUNING: PlaneTuning = PlaneTuning {
    rate_k: 1.0_f32,
    shares: [2048.0_f32, 1024.0_f32],
    places: [
        [0.0_f32, 0.5019531_f32],
        [0.9999_f32, 0.5019531_f32],
        [0.9999_f32; 2],
        [0.0_f32, 0.9999_f32],
    ],
    lifts: [500.0_f32; 4],
    rhw_k: [256.0_f32; 4],
};

/// The rate, the place and the first axis from the settings, and the first axis's length over
/// its divisor into the first of the flakes' `lengths`.
fn plane_axes(fl: &WindscreenFlakes, m: &EffectsSettings) {
    plane_axes_x87(
        m,
        &mut fl.timing.borrow_mut(),
        &mut fl.tables.borrow_mut(),
        &PLANE_TUNING,
    );
}

/// The second axis, its length over its divisor into the second of the flakes' `lengths`.
fn plane_up(fl: &WindscreenFlakes, m: &EffectsSettings) {
    plane_up_x87(m, &mut fl.tables.borrow_mut(), &PLANE_TUNING);
}

/// The place as floats into the drops' `place`.
fn plane_place(drops: &WindscreenDrops, m: &EffectsSettings) {
    plane_place_x87(drops, m);
}

/// The place's way dotted with the third axis into the drops' `facing`.
fn plane_facing(drops: &WindscreenDrops, fl: &WindscreenFlakes) {
    plane_facing_x87(drops, &mut fl.tables.borrow_mut());
}

/// The plane's centre and corners from the axes.
fn plane_corners(fl: &WindscreenFlakes, effects: &crate::effects::owner::Effects) {
    plane_corners_x87(
        &mut fl.tables.borrow_mut(),
        &mut effects.kinds.plane_quad.borrow_mut(),
    );
}

/// The four corners projected.
fn plane_projected(
    front: &crate::scene::polygon_work_store::PolygonWork,
    effects: &crate::effects::owner::Effects,
) {
    plane_projected_x87(front, &mut effects.kinds.plane_quad.borrow_mut());
}

pub fn draw_plane(
    ctx: &crate::race::view_scratch::DrawCtx<'_>,
    drops: &WindscreenDrops,
    fl: &WindscreenFlakes,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    let buffer = &ctx.part.vertices;
    let (race, scene) = (ctx.race, ctx.scene);
    use crate::scene::set_render_state::set_render_state;
    let m = effects.settings()?;
    let corner: u32 = effects.kinds.plane_quad.borrow().corner;
    plane_axes(fl, &m);
    {
        let mut tables = fl.tables.borrow_mut();
        normalise(&mut tables.axes[0]);
    }
    plane_up(fl, &m);
    {
        let mut tables = fl.tables.borrow_mut();
        let axes = &mut tables.axes;
        normalise(&mut axes[1]);
        axes[2] = cross_plain(&axes[1], &axes[0]);
        normalise(&mut axes[2]);
        axes[1] = cross_plain(&axes[0], &axes[2]);
    }
    crate::effects::scale_axes::scale_axes(fl);
    plane_place(drops, &m);
    normalise(&mut drops.hex.borrow_mut().place);
    plane_facing(drops, fl);
    if !drops.state.borrow().facing.is_sign_negative() {
        return Ok(());
    }
    if race.frame.frame_work.borrow().lead_kept[7] == 0 {
        return Ok(());
    }
    if corner >= 0x100 {
        return Err(BadInput("a plane corner past g_marksCorners").into());
    }
    crate::scene::depth_test_off::depth_test_off(ctx.part);
    for state in [0x11, 0x12] {
        set_render_state(ctx.part, 2, state);
    }
    crate::scene::set_texture::set_texture(
        ctx.part,
        scene,
        scene.textures.kinds.borrow().kind_first_slots[202],
    );
    plane_corners(fl, effects);
    let entry = &effects.blocks.corners.corners[corner as usize];
    let word = |off: u32| u32::from(entry.words[off as usize / 2].get());
    let uv_k = effects.frame.draw_work.borrow().uv_k;
    for (n, (u, v)) in UV_WORDS.into_iter().enumerate() {
        let mut vertices = buffer.write();
        let vertex = &mut vertices[n];
        vertex.u = x87::int_times(word(u) as i32, uv_k);
        vertex.v = x87::int_times(word(v) as i32, uv_k);
    }
    for n in 0..4 {
        let mut vertices = buffer.write();
        let vertex = &mut vertices[n];
        vertex.u = x87::loaded(PLANE_TUNING.places[n][0]);
        vertex.v = x87::loaded(PLANE_TUNING.places[n][1]);
    }
    let light: u32 = ctx.view.light.borrow().view_light;
    for item in buffer.write().iter_mut().take(4) {
        item.colour = light;
    }
    for item in effects.kinds.plane_quad.borrow().corners.iter().take(4) {
        if x87::bits_at_or_below(item[2], race.course.numbers.k4096_a.get()) {
            return Ok(());
        }
    }
    plane_projected(ctx.scene.scratch.front_end_polygon(), effects);
    let [kind, z_k] = [
        effects.setup.kind_floats.borrow().kind_float,
        effects.frame.draw_work.borrow().z_k,
    ];
    for n in 0..4 {
        let c = effects.kinds.plane_quad.borrow().corners[n];
        let mut vertices = buffer.write();
        let vertex = &mut vertices[n];
        vertex.x = c[0];
        vertex.y = c[1];
        let depth = c[2];
        vertex.z =
            bh::stf((bh::ld(depth) + bh::ld(kind) + bh::ld(PLANE_TUNING.lifts[n])) * bh::ld(z_k));
    }
    for (n, rhw_k) in PLANE_TUNING.rhw_k.into_iter().enumerate() {
        let depth = effects.kinds.plane_quad.borrow().corners[n][2];
        buffer.write()[n].rhw = x87::reciprocal_times(depth, rhw_k);
    }
    crate::effects::clip_quad::draw_fan(buffer, scene);
    crate::scene::depth_test_on::depth_test_on(ctx.part);
    Ok(())
}

use crate::effects::windscreen_flakes_store::{WindscreenFlakeTables, WindscreenFlakeTiming};
use crate::math::x87_float as bh;

/// `minuend` less `subtrahend`, a whole number a part, as floats.
fn differences(minuend: [u32; 3], subtrahend: [u32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| bh::stf(ldi_word(minuend[k]) - ldi_word(subtrahend[k])))
}

/// `plane_axes`'s arithmetic as plain Rust on the x87 model, in the same order.
fn plane_axes_x87(
    m: &EffectsSettings,
    sti: &mut WindscreenFlakeTiming,
    sq: &mut WindscreenFlakeTables,
    pt: &PlaneTuning,
) {
    sti.rate = bh::stf(ldi_word(m.windscreen_flakes_rate_factor) * bh::ld(pt.rate_k));
    sq.place = m.light_point_b_negated.map(|part| bh::stf(ldi_word(part)));
    sq.axes[0] = differences(m.light_point_b, m.light_point_b_negated);
    let length = bh::X::length_of(sq.axes[0].map(bh::ld));
    sq.lengths[0] = bh::stf(length / bh::ld(pt.shares[0]));
}

/// `plane_up`'s arithmetic as plain Rust on the x87 model, in the same order.
fn plane_up_x87(m: &EffectsSettings, sq: &mut WindscreenFlakeTables, pt: &PlaneTuning) {
    sq.axes[1] = differences(m.light_point_a_negated, m.light_point_b_negated);
    let length = bh::X::length_of(sq.axes[1].map(bh::ld));
    sq.lengths[1] = bh::stf(length / bh::ld(pt.shares[1]));
}

/// `plane_place`'s arithmetic as plain Rust on the x87 model, in the same order.
fn plane_place_x87(drops: &WindscreenDrops, m: &EffectsSettings) {
    drops.hex.borrow_mut().place = m.light_point_b_negated.map(|part| bh::stf(ldi_word(part)));
}

/// `plane_facing`'s arithmetic as plain Rust on the x87 model, in the same order.
fn plane_facing_x87(drops: &WindscreenDrops, sq: &mut WindscreenFlakeTables) {
    let place = drops.hex.borrow().place;
    drops.state.borrow_mut().facing = bh::stf(bh::dot3(place.map(bh::ld), sq.axes[2].map(bh::ld)));
}

/// `plane_corners`'s arithmetic as plain Rust on the x87 model, in the same order: the corner
/// at the plane's origin (no steps along either axis), then the other three from it by the
/// scaled axes (each step kept at full width, not stored between).
fn plane_corners_x87(sq: &mut WindscreenFlakeTables, q: &mut QuadWork) {
    q.corners[3] = corner_in_frame(sq, bh::X(0.0), bh::X(0.0));
    for k in 0..3 {
        let first = bh::ld(q.corners[3][k]) + bh::ld(sq.scaled_axes[1][k]);
        q.corners[0][k] = bh::stf(first);
        let second = first + bh::ld(sq.scaled_axes[0][k]);
        q.corners[1][k] = bh::stf(second);
        q.corners[2][k] = bh::stf(second - bh::ld(sq.scaled_axes[1][k]));
    }
}

/// `plane_projected`'s arithmetic as plain Rust on the x87 model, in the same order.
fn plane_projected_x87(front: &crate::scene::polygon_work_store::PolygonWork, q: &mut QuadWork) {
    project_corners(&front.window.borrow(), &mut q.corners);
}

#[cfg(test)]
mod tests;
