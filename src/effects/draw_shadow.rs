//! `effects::draw_shadow`: the car's ground shadow (probably: the quad is drawn flat on the ground
//! under the car), unless the quad's `corner` is -1. The depth buffer and test are switched on
//! (`scene::depth_buffer_on`, `scene::depth_test_on`) with render states 0x15 = 4, 0x13 = 5, 0x14 =
//! 6, 0x1C = 0, 0x1B = 1. The quad's two `sides` are made one long and square
//! (`scene::cross_product3`, `scene::normalise_vector3`); its `matrix` is turned about z by an
//! angle from the settings' engine speed copy (two lines, by the quad's `ratio`) and the light's
//! way turned by it; the quad's `corners` about its `place` (the `frame`) are drawn in a little and
//! turned to the view (`scene::rotate_point`); the texture places come from the mark corner the
//! quad's `corner` names and the colour is the shadow colour | 0xFF000000 brought halfway to white.
//! Unless a corner's depth is at or below the nearest depth (signed compares of the bits) the
//! corners are projected, their depths less the quad's lift times a depth scale, and drawn with
//! `scene::draw_fan`.
//!
//! The long x87 runs are plain Rust on the x87 model (`math::x87_float`); the vector helpers are
//! Rust too. Refuses, before anything, a corner past the mark corners table and an angle with no
//! sine and cosine.

use crate::effects::kind_store::{CONSTS_1, CONSTS_2, KindConsts, QuadWork};
use crate::effects::mask_store::Masks;
use crate::effects::owner::Effects;
use crate::errors::{BadInput, Refused};
use crate::math::matrix3::{Axis, extended, rounded_value, turn_matrix3_plain, turnable};
use crate::math::x87;
use crate::scene::cross_product3::cross_plain;
use crate::scene::rotate_point::rotate_point;
use crate::scene::vector3::normalise;

/// A shadow's variables (the typed statics of `effects::kind_store`: the second shadow's,
/// `effects::draw_overlays`'s, are set 1's, the first's set 2's) and its x87 blocks.
pub struct Shadow<'a> {
    pub quad: &'a core::cell::RefCell<QuadWork>,
    pub consts: &'a KindConsts,
    /// The quad is lifted along it.
    pub up: &'a core::cell::Cell<f32>,
    /// The settings' field the angle comes from.
    pub field: fn(&EffectsSettings) -> f32,
}

/// `draw_shadow`'s.
pub fn first(effects: &Effects) -> Shadow<'_> {
    Shadow {
        quad: &effects.kinds.shadow_quad,
        consts: &CONSTS_2,
        up: &effects.kinds.shadow_extra.extra,
        field: |marks| marks.engine_speed_scaled_copy,
    }
}

/// `effects::draw_overlays`'s.
pub fn second(effects: &Effects) -> Shadow<'_> {
    Shadow {
        quad: &effects.kinds.overlay_quad,
        consts: &CONSTS_1,
        up: &effects.kinds.overlay_extras.extra,
        field: |marks| marks.engine_speed_copy,
    }
}

/// Each vertex's texture place: the corner entry's word offsets (u, v).
const UV_WORDS: [(u32, u32); 4] = [(0xC, 0xE), (8, 0xA), (0, 2), (4, 6)];
const STATES: [(u32, u32); 5] = [(4, 0x15), (5, 0x13), (6, 0x14), (0, 0x1C), (1, 0x1B)];

/// The z turn's angle (see the header), 80 bits.
fn angle(sh: &Shadow, effects: &crate::effects::owner::Effects) -> Result<[u8; 10], Refused> {
    Ok({
        let marks = effects.settings()?;
        let q = sh.quad.borrow();
        let split = q.low;
        let v = (sh.field)(&marks);
        if x87::bits_at_or_below(split, v) {
            x87::less_times_plus_negated_80(v, split, q.slope, q.middle)
        } else {
            x87::times_plus_negated_80(v, q.step, q.start)
        }
    })
}

pub fn draw_shadow(
    ctx: &crate::race::view_scratch::DrawCtx<'_>,
    masks: &Masks,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    draw_shadow_with(ctx, masks, &first(effects), true, effects)
}

impl Shadow<'_> {
    /// The corner (-1: no shadow).
    pub fn corner(&self) -> u32 {
        self.quad.borrow().corner
    }

    /// The angle's refusal, if any (for a caller that checks before drawing).
    pub fn angle_refuses(&self, effects: &crate::effects::owner::Effects) -> Option<Refused> {
        match angle(self, effects) {
            Err(e) => Some(e),
            Ok(a) => { turnable(&a) }.err(),
        }
    }
}

/// A shadow (see the header) on `sh`'s variables; `depth` the two depth calls first.
pub(super) fn draw_shadow_with(
    ctx: &crate::race::view_scratch::DrawCtx<'_>,
    masks: &Masks,
    sh: &Shadow,
    depth: bool,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    let buffer = &ctx.part.vertices;
    let race = ctx.race;
    use crate::scene::set_render_state::set_render_state;
    let corner: u32 = sh.quad.borrow().corner;
    if corner == 0xFFFF_FFFF {
        return Ok(());
    }
    if corner >= 0x100 {
        return Err(BadInput("a shadow corner past g_marksCorners").into());
    }
    effects.settings()?;
    turnable(&angle(sh, effects)?)?;
    let mut temps = [0.0f32; 2];

    if depth {
        crate::scene::depth_buffer_on::depth_buffer(ctx.part, true);
        crate::scene::depth_test_on::depth_test_on(ctx.part);
    }
    for (value, state) in STATES {
        set_render_state(ctx.part, value, state);
    }
    {
        let mut q = sh.quad.borrow_mut();
        let q = &mut *q;
        for n in 0..2 {
            q.frame[n] = q.sides[n];
        }
        normalise(&mut q.frame[0]);
        normalise(&mut q.frame[1]);
        q.frame[2] = cross_plain(&q.frame[0], &q.frame[1]);
        q.frame[1] = cross_plain(&q.frame[2], &q.frame[0]);
        normalise(&mut q.frame[1]);
        normalise(&mut q.frame[2]);
    }
    let a = angle(sh, effects)?;
    {
        let mut q = sh.quad.borrow_mut();
        turn_matrix3_plain(Axis::Z, &mut q.matrix, a)?;
    }
    let matrix = sh.quad.borrow().matrix;
    light_turned_x87(sh, &matrix, &mut temps);
    {
        let mut q = sh.quad.borrow_mut();
        let q = &mut *q;
        for n in 0..3 {
            for k in 0..3 {
                q.matrix[n + 3 * k] = q.frame[n][k];
            }
        }
    }
    let matrix = sh.quad.borrow().matrix;
    second_turned_x87(sh, &matrix, &mut temps);
    {
        let mut q = sh.quad.borrow_mut();
        let q = &mut *q;
        q.frame[0] = cross_plain(&q.frame[2], &q.frame[1]);
        q.frame[1] = cross_plain(&q.frame[2], &q.frame[0]);
    }
    corners_x87(sh);
    {
        let mut q = sh.quad.borrow_mut();
        normalise(&mut q.way);
    }
    corners_in_x87(sh);
    let view = race.frame.matrices.borrow().listener_matrix;
    {
        let mut q = sh.quad.borrow_mut();
        for item in q.corners.iter_mut().take(4) {
            let turned = rotate_point(&view, (*item).map(extended));
            for (k, v) in turned.into_iter().enumerate() {
                item[k] = rounded_value(v);
            }
        }
    }
    let entry = &effects.blocks.corners.corners[corner as usize]; // under 0x100, checked before
    let word = |off: u32| u32::from(entry.words[off as usize / 2].get());
    let uv_k = effects.frame.draw_work.borrow().uv_k;
    for (n, (u, v)) in UV_WORDS.into_iter().enumerate() {
        let mut vertices = buffer.write();
        let vertex = &mut vertices[n];
        vertex.u = x87::int_times(word(u) as i32, uv_k);
        vertex.v = x87::int_times(word(v) as i32, uv_k);
    }
    let mut c = masks.surface.borrow().lives_by_level[8] | 0xFF00_0000;
    let half = |shift: u32| ((!(c >> shift) & 0xFF) >> 1) << shift;
    let (r, gr, bl) = (half(16), half(8), half(0));
    c = c.wrapping_add(r).wrapping_add(gr).wrapping_add(bl);
    for item in buffer.write().iter_mut().take(4) {
        item.colour = c;
    }
    let q = sh.quad.borrow();
    for item in q.corners.iter().take(4) {
        if x87::bits_at_or_below(item[2], race.course.numbers.k4096_a.get()) {
            return Ok(());
        }
    }
    drop(q);
    projected_x87(ctx.scene.scratch.front_end_polygon(), sh);
    let q = sh.quad.borrow();
    let z_k = effects.frame.draw_work.borrow().z_k;
    for n in 0..4 {
        let mut vertices = buffer.write();
        let vertex = &mut vertices[n];
        vertex.x = q.corners[n][0];
        vertex.y = q.corners[n][1];
        let depth = x87::sub_mul(q.corners[n][2], sh.consts.lifts[n], z_k);
        vertex.z = depth;
    }
    crate::effects::clip_quad::draw_fan(buffer, ctx.scene);
    Ok(())
}

use crate::effects::turn_point::{by_rows, project_corners};
use crate::math::x87_float::{ld, stf};
use crate::race::effects_settings_store::EffectsSettings;

/// `vector` with its parts last to first.
fn reversed([x, y, z]: [f32; 3]) -> [f32; 3] {
    [z, y, x]
}

/// The light's way turned by the quad's matrix; `turned` keeps the first two results (the
/// scratch the caller passes).
fn light_turned_x87(s: &Shadow, m: &[f32; 9], turned: &mut [f32; 2]) {
    let mut q = s.quad.borrow_mut();
    let result = by_rows(m, reversed(s.consts.light));
    turned.copy_from_slice(&result[..2]);
    q.light_turned = result;
}

/// The light's turned way turned once more, by the same matrix, into the quad's second frame
/// axis; `turned` keeps the first two results.
fn second_turned_x87(s: &Shadow, m: &[f32; 9], turned: &mut [f32; 2]) {
    let mut q = s.quad.borrow_mut();
    let result = by_rows(m, q.light_turned);
    turned.copy_from_slice(&result[..2]);
    q.frame[1] = result;
}

/// The quad's four corners about its place (the first frame axis scaled by the ratio, the second
/// by the size), each lifted along the matrix's up column, and the way from the second corner to
/// the third.
fn corners_x87(s: &Shadow) {
    let up = ld(s.up.get());
    let mut q = s.quad.borrow_mut();
    for k in 0..3 {
        q.frame[0][k] = stf(ld(q.frame[0][k]) * ld(q.ratio));
    }
    for k in 0..3 {
        q.frame[1][k] = stf(ld(q.frame[1][k]) * ld(q.size));
    }
    for k in 0..3 {
        let place = ld(q.place[k]);
        let across = ld(q.frame[0][k]);
        let along = ld(q.frame[1][k]);
        q.corners[0][k] = stf(place - across);
        q.corners[1][k] = stf(place + across);
        q.corners[2][k] = stf(place + across + along);
        q.corners[3][k] = stf(place - across + along);
    }
    for corner in 0..4 {
        for k in 0..3 {
            q.corners[corner][k] = stf(ld(q.matrix[1 + 3 * k]) * up + ld(q.corners[corner][k]));
        }
    }
    for k in 0..3 {
        q.way[k] = stf(ld(q.corners[2][k]) - ld(q.corners[1][k]));
    }
}

/// The way scaled by the spread (it was normalised first) and every corner moved back along it.
fn corners_in_x87(s: &Shadow) {
    let mut q = s.quad.borrow_mut();
    for k in 0..3 {
        q.way[k] = stf(ld(q.way[k]) * ld(q.spread));
    }
    for corner in 0..4 {
        for k in 0..3 {
            q.corners[corner][k] = stf(ld(q.corners[corner][k]) - ld(q.way[k]));
        }
    }
}

/// Each corner's x and y on the screen (its z, the depth, is kept).
fn projected_x87(front: &crate::scene::polygon_work_store::PolygonWork, s: &Shadow) {
    project_corners(&front.window.borrow(), &mut s.quad.borrow_mut().corners);
}

#[cfg(test)]
mod tests;
