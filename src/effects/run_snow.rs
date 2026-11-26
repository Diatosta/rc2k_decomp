//! `effects::run_snow`: the snow's frame. The light's place and way are turned by the view into the
//! snow's light, then the fade colours are made. The flakes (the settings' `snow_flakes`, held to 0x800;
//! none leaves `flag` 0) are drawn by `effects::draw_snow` from the view's place and matrix (the
//! settings' `listener_place` and `listener_turn`), with the four vertices' rhw, the view's light as colour and the
//! texture places from `uv`. When the settings' `other_marks_shown` is set the fall gains the clock's step times
//! `fall_k`, kept to 28 bits.
//!
//! Works on the effects settings.
//!
//! The two turns are plain Rust on the x87 model (`math::x87_float`), over the game's variables.
//! Refuses null settings, before anything.

use crate::effects::rain_store::Weather;
use crate::effects::snow_store::SnowLight;
use crate::effects::turn_point::{by_view_matrix, by_view_rotation};
use crate::errors::Refused;
use crate::math::x87;
use crate::math::x87_float as bh;
use crate::race::owner::Race;
use crate::race::owner_frame::Frame;

const MOST: i32 = 0x800;
/// The render states set (value, state).
const STATES: [(u32, u32); 5] = [(4, 0x15), (5, 0x13), (6, 0x14), (0, 0x1C), (1, 0x1B)];

/// The light's place and way turned by the view.
fn turn_light(frame: &Frame, view_matrix: &crate::scene::matrix::Matrix, weather: &Weather) {
    turn_light_x87(frame, view_matrix, &mut weather.snow_light.borrow_mut());
}

pub fn run_snow(
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    race: &Race,
    weather: &Weather,
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
    view: crate::effects::run_frame::EffectsView<'_>,
) -> Result<(), Refused> {
    let part = scene.scratch.game_scratch();
    let frame = &race.frame;
    use crate::scene::set_render_state::set_render_state;
    let (snow, l) = (&weather.snow, &weather.snow_light);
    {
        let marks = effects.settings()?;
        l.borrow_mut().kept = marks.snow_light_words[1];
        turn_light(frame, &view.view_matrix, weather);
        crate::effects::make_fade_colours::make_fade_colours(view.light, weather, effects);
        let mut flakes = marks.snow_flakes as i32;
        snow.borrow_mut().flakes = flakes as u32;
        if flakes == 0 {
            snow.borrow_mut().flag = 0;
            return Ok(());
        }
        if flakes > MOST {
            flakes = MOST;
            snow.borrow_mut().flakes = flakes as u32;
        }
        {
            let mut s = snow.borrow_mut();
            for n in 0..9 {
                s.view_matrix[n] = marks.listener_turn[n];
            }
            for n in 0..3 {
                s.view_place[n] = marks.listener_place[n];
            }
        }
        crate::effects::place_snow_view::place_snow_view(weather);
        crate::scene::set_texture::set_texture(
            part,
            scene,
            scene.textures.kinds.borrow().kind_first_slots[202],
        );
        crate::scene::depth_buffer_on::depth_buffer(part, true);
        crate::scene::depth_test_off::depth_test_off(part);
        for (value, state) in STATES {
            set_render_state(part, value, state);
        }
        let rhw = l.borrow().rhw;
        let light = view.light | 0xFF00_0000;
        let [u0, v0, u1, v1] = l.borrow().uv;
        let uv = [(u0, v0), (u1, v0), (u1, v1), (u0, v1)];
        for (n, (u, v)) in uv.into_iter().enumerate() {
            let mut vertices = buffer.write();
            let at = &mut vertices[n];
            at.rhw = rhw;
            at.colour = light;
            at.specular = 0u32;
            at.u = u;
            at.v = v;
        }
        scene
            .scratch
            .front_end_polygon()
            .scalars
            .borrow_mut()
            .polygon_vertex_count = 4;
        let inverse = x87::reciprocal(scene.scratch.front_end_polygon().window.borrow().farthest);
        snow.borrow_mut().inverses = [inverse; 4];
        snow.borrow_mut().inverse = inverse;
        let marks = effects.settings()?;
        let clock = race.shared.run().scene_clock;
        if marks.other_marks_shown != 0 {
            let (last_clock, fall) = {
                let s = snow.borrow();
                (s.last_clock, s.fall)
            };
            let ticks = clock.wrapping_sub(last_clock);
            let fall = x87::int_times_plus_int_to_int(ticks as i32, l.borrow().fall_k, fall as i32);
            snow.borrow_mut().fall = fall as u32;
        }
        {
            let mut s = snow.borrow_mut();
            s.fall &= 0x0FFF_FFFF;
            s.last_clock = clock;
            s.wide_turn = s.matrix_copy.map(|v| [v; 4]);
            s.wide_focal = [scene.scratch.front_end_polygon().window.borrow().view_scale; 4];
        }
        crate::effects::draw_snow::draw_snow(buffer, weather, scene, effects)?;
        crate::scene::depth_test_on::depth_test_on(part);
    }
    Ok(())
}

/// `turn_light`'s arithmetic as plain Rust on the x87 model, in the same order: the light's place
/// and way (their parts taken last to first) turned by the kept view place, then by the view
/// matrix; the place gets both translations, the way none.
fn turn_light_x87(frame: &Frame, view_matrix: &crate::scene::matrix::Matrix, l: &mut SnowLight) {
    let view_place = frame.view_kept.borrow().view_place;
    let last_to_first = |v: [f32; 3]| [v[2], v[1], v[0]].map(bh::ld);
    let place = by_view_matrix(
        view_matrix,
        by_view_matrix(&view_place, last_to_first(l.light_source)),
    );
    l.light_place = place.map(|part| f32::from_bits(bh::st(part)));
    let way = by_view_rotation(
        view_matrix,
        by_view_rotation(&view_place, last_to_first(l.light_source_way)),
    );
    l.light_way = way.map(|part| f32::from_bits(bh::st(part)));
}

#[cfg(test)]
mod tests;
