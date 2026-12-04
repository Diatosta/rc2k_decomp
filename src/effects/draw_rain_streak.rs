//! `effects::draw_rain_streak`: a streak (a point and where it was) drawn as a quad facing the
//! viewer. The point (its three values, scaled by `point_scale` into `second`) turned by
//! `matrix_copy` plus the whole numbers in `point` into `turned` (its depth also `depth`); the
//! point less `motion` turned the same into `second`. Unless the first depth is at or below 0x20000
//! or the second at or below 0x48000000 (signed compares of the bits), or `drawn` is 0: both
//! projected (the view scale over the depth; scales `view_scale`, the view's centre) into `ends`,
//! the half width over the screen length across the line, the four vertices' x, y and depth (times
//! `depth_scale`), `effects::clip_quad`, and unless all is outside `scene::draw_fan` and the
//! polygon's vertex count 4.
//!
//! The arithmetic is plain Rust on the x87 model (`math::x87_float`). Refuses null marks settings
//! (`clip_quad`'s refusal), before anything.

use crate::effects::clip_quad::{clip_quad, draw_fan};
use crate::effects::rain_store::{RainRules, RainState, Weather};
use crate::errors::{BadInput, Refused};
use crate::math::x87;

/// The point scaled and turned, and the last place.
fn turn(weather: &Weather, p: &[[u8; 10]; 3]) {
    turn_x87(p, &mut weather.rain.borrow_mut());
}

/// Both ends projected and the quad's x, y and depth.
fn project(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    weather: &Weather,
) {
    project_x87(
        front,
        buffer,
        &mut weather.rain.borrow_mut(),
        &weather.rain_rules,
    );
}

pub(super) fn draw_rain_streak(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    weather: &Weather,
    place: [[u8; 10]; 3],
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    {
        if !effects.setup.settings.is_set.get() {
            return Err(BadInput("no marks settings").into());
        }
        turn(weather, &place);
        // The depths compared by their bits: 0x20000 is a tiny subnormal (the whole
        // number as a float), 0x48000000 is 131072.
        let (depth, drawn, second_depth) = {
            let rain = weather.rain.borrow();
            (rain.depth, rain.drawn, rain.second[2])
        };
        if x87::bits_at_or_below(depth, f32::from_bits(0x2_0000))
            || drawn == 0
            || x87::bits_at_or_below(second_depth, 131_072.0)
        {
            return Ok(());
        }
        project(scene.scratch.front_end_polygon(), buffer, weather);
        if clip_quad(buffer, scene, effects)? {
            return Ok(());
        }
        draw_fan(buffer, scene);
        scene
            .scratch
            .front_end_polygon()
            .scalars
            .borrow_mut()
            .polygon_vertex_count = 4;
    }
    Ok(())
}

use crate::effects::turn_point::{by_columns, on_screen};
use crate::math::x87_float as bh;

/// `turn`'s arithmetic as plain Rust on the x87 model, in the same order.
fn turn_x87(p: &[[u8; 10]; 3], r: &mut RainState) {
    let [from_z, from_y, from_x] = [p[2], p[1], p[0]].map(bh::from_f80);
    let scaled = [
        from_z * bh::ld(r.point_scale[0]),
        from_y * bh::ld(r.point_scale[1]),
        from_x * bh::ld(r.point_scale[2]),
    ];
    for (kept, value) in r.second.iter_mut().zip(scaled) {
        *kept = bh::stf(value);
    }
    let [turned_x, turned_y, depth] = by_columns(&r.matrix_copy, scaled, r.point);
    r.turned[0] = bh::stf(turned_x);
    r.turned[1] = bh::stf(turned_y);
    r.depth = bh::stf(depth);
    r.turned[2] = bh::stf(depth);
    let moved = [0, 1, 2].map(|axis| bh::ld(r.second[axis]) - bh::ld(r.motion[axis]));
    let [second_x, second_y, second_z] = by_columns(&r.matrix_copy, moved, r.point);
    r.second[0] = bh::stf(second_x);
    r.second[1] = bh::stf(second_y);
    r.second[2] = bh::stf(second_z);
}

/// `project`'s arithmetic as plain Rust on the x87 model, in the same order.
fn project_x87(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    r: &mut RainState,
    k: &RainRules,
) {
    let window = *front.window.borrow();
    let second = on_screen(
        &window,
        bh::ld(r.second[0]),
        bh::ld(r.second[1]),
        bh::ld(r.second[2]),
    );
    let turned = on_screen(
        &window,
        bh::ld(r.turned[0]),
        bh::ld(r.turned[1]),
        bh::ld(r.turned[2]),
    );
    let second_rim = second.scale * bh::ld(k.view_scale[0]);
    let turned_rim = turned.scale * bh::ld(k.view_scale[1]);
    r.ends[0][0] = bh::stf(second.x);
    r.ends[0][1] = bh::stf(second.y);
    r.ends[1][0] = bh::stf(turned.x);
    r.ends[1][1] = bh::stf(turned.y);
    r.ends[0][2] = bh::stf(second_rim);
    r.ends[1][2] = bh::stf(turned_rim);
    let depth_scale = bh::ONE / bh::ld(front.window.borrow().farthest);
    let run_x = bh::ld(r.ends[1][0]) - bh::ld(r.ends[0][0]);
    r.edge_a[1] = bh::stf(run_x);
    let run_x_squared = run_x * run_x;
    let rise_y = -(bh::ld(r.ends[1][1]) - bh::ld(r.ends[0][1]));
    r.edge_a[0] = bh::stf(rise_y);
    let rise_y_squared = rise_y * rise_y;
    let length = (run_x_squared + rise_y_squared).sqrt();
    let width_per_length = bh::ld(k.half_width) / length;
    let across_x = width_per_length * bh::ld(r.edge_a[0]);
    r.edge_a[0] = bh::stf(across_x * bh::ld(r.ends[0][2]));
    r.edge_b[0] = bh::stf(across_x * bh::ld(r.ends[1][2]));
    let across_y = width_per_length * bh::ld(r.edge_a[1]);
    r.edge_a[1] = bh::stf(across_y * bh::ld(r.ends[0][2]));
    r.edge_b[1] = bh::stf(across_y * bh::ld(r.ends[1][2]));
    r.depth_scale = bh::stf(depth_scale);
    let depth = bh::ld(r.second[2]) * bh::ld(r.depth_scale);
    for corner in 0..4 {
        buffer.write()[corner].z = bh::stf(depth);
    }
    let second_end_x = bh::ld(r.ends[0][0]);
    buffer.write()[0].x = bh::stf(second_end_x);
    buffer.write()[1].x = bh::stf(second_end_x - bh::ld(r.edge_a[0]));
    let turned_end_x = bh::ld(r.ends[1][0]);
    buffer.write()[3].x = bh::stf(turned_end_x);
    buffer.write()[2].x = bh::stf(turned_end_x - bh::ld(r.edge_b[0]));
    let second_end_y = bh::ld(r.ends[0][1]);
    buffer.write()[0].y = bh::stf(second_end_y);
    buffer.write()[1].y = bh::stf(second_end_y - bh::ld(r.edge_a[1]));
    let turned_end_y = bh::ld(r.ends[1][1]);
    buffer.write()[3].y = bh::stf(turned_end_y);
    buffer.write()[2].y = bh::stf(turned_end_y - bh::ld(r.edge_b[1]));
}

#[cfg(test)]
mod tests;
