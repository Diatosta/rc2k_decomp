//! `effects::draw_snow`: the snowflakes, `flakes` of them (also into `count_copy`; the walk's
//! `first` is 0, then plus the count; `drawn` counts the drawn). Each flake k: its place from
//! `randoms`[k], y plus the fall, x and z moved by `curve` at (the fall's bits 11 .. 19) plus
//! `remainders`[k], plus the view's place less the point (`view`), wrapped to 0x100000 and centred;
//! turned by `matrix_copy` plus `point` into `turned` (the depth also whole, in `depth`). Unless
//! the depth is at or below 0x10000 the flake is drawn as a square (side `side` over the depth,
//! depth times `inverse`, texture u `spreads`[k] plus `u_offset`, v `v`) through
//! `effects::clip_quad` and `scene::draw_fan`; with the light on its colour is `fade_colours`[the
//! square of the light's dot with the way from `light_place`, times the fade step, 0 when the dot
//! is below 0].
//!
//! The x87 blocks are plain Rust on the x87 model (`math::x87_float`). Refuses, before anything (a
//! dry pass, its scratch put back), more than 0x800 flakes, null marks settings with a flake, a
//! curve index past the 4095 entries and a fade index past the 17.

use crate::effects::clip_quad::{clip_quad, draw_fan};
use crate::effects::rain_store::Weather;
use crate::effects::snow_store::{SnowLight, SnowState, SnowTables};
use crate::effects::tuning_store::MarksFloats;
use crate::errors::{BadInput, Refused};

const MOST: i32 = 0x800;
const CURVE: u32 = 4095;
const FADES: u32 = 17;
/// The flake's whole-number place turned by the view.
fn turn(weather: &Weather, v: &[u32; 3]) {
    turn_x87(&v[..], &mut weather.snow.borrow_mut());
}

/// The light's dot and its fade index.
fn fade(weather: &Weather, effects: &crate::effects::owner::Effects) {
    fade_x87(
        &weather.snow.borrow(),
        &mut weather.snow_light.borrow_mut(),
        &effects.setup.floats,
    );
}

/// The projected square, its depth and u.
fn square(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    weather: &Weather,
    i: u32,
) {
    let mut w = [0u32; 32];
    square_x87(
        front,
        crate::math::x87_mem::cells(&mut w),
        i as usize,
        &weather.snow_tables.borrow(),
        &mut weather.snow.borrow_mut(),
        &weather.snow_light.borrow(),
    );
    // The scratch holds four vertices' records, eight dwords each.
    for (vertex, w) in buffer.write().iter_mut().zip(w.as_chunks::<8>().0) {
        let w = w.map(f32::from_bits);
        vertex.x = w[0];
        vertex.y = w[1];
        vertex.z = w[2];
        vertex.u = w[6];
    }
}

/// Flake k's whole-number place (x, y, z), the two curve indices (x, z) and the three
/// shifted values the indices are made from.
fn place(weather: &Weather, k: u32) -> ([u32; 3], [u32; 2], [u32; 3]) {
    {
        let t = weather.snow_tables.borrow();
        let mut x = t.randoms[0][k as usize];
        let mut y = t.randoms[1][k as usize].wrapping_add(weather.snow.borrow().fall);
        let mut z = t.randoms[2][k as usize];
        let f = (y & 0xF_FFFF) >> 11;
        let ix = f.wrapping_add(t.remainders[0][k as usize]);
        let iz = f.wrapping_add(t.remainders[1][k as usize]);
        let shift: [u32; 3] = weather.snow.borrow().view;
        let curve_table = weather.snow_curve.borrow();
        let curve = |i: u32| {
            if i < CURVE {
                curve_table.curve[i as usize]
            } else {
                0
            }
        };
        x = x.wrapping_add(curve(ix)).wrapping_add(shift[0]);
        z = z.wrapping_add(curve(iz)).wrapping_add(shift[2]);
        y = y.wrapping_add(shift[1]);
        let wrap = |v: u32| (v & 0xF_FFFF).wrapping_sub(0x7_FFFF);
        ([wrap(x), wrap(y), wrap(z)], [ix, iz], shift)
    }
}

/// Why it refuses before anything is drawn, if it does.
fn refusal(weather: &Weather, effects: &crate::effects::owner::Effects) -> Option<&'static str> {
    let n = weather.snow.borrow().flakes as i32;
    if n > MOST {
        return Some("more than 0x800 snowflakes");
    }
    if n > 0 && !effects.setup.settings.is_set.get() {
        return Some("no marks settings");
    }
    None
}

pub(super) fn draw_snow(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    weather: &Weather,
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    let (snow, snow_light) = (&weather.snow, &weather.snow_light);
    if let Some(why) = refusal(weather, effects) {
        return Err(BadInput(why).into());
    }
    {
        let n = snow.borrow().flakes as i32;
        snow.borrow_mut().count_copy = n as u32;
        weather.snow_vars.borrow_mut().first = 0;
        snow.borrow_mut().drawn = 0;
        weather.snow_vars.borrow_mut().first = n as u32;
        for k in 0..n.max(0) as u32 {
            let ([eax, ebx, ecx], curve_at, _) = place(weather, k);
            if curve_at.iter().any(|&i| i >= CURVE) {
                return Err(BadInput("a snow curve index past the table").into());
            }
            turn(weather, &[ebx, eax, ecx]);
            if snow.borrow().depth as i32 > 0x1_0000 {
                if effects.setup.kind_floats.borrow().fading != 0 {
                    fade(weather, effects);
                    let mut index = snow_light.borrow().fade_index;
                    if snow_light.borrow().dot.is_sign_negative() {
                        index = 0;
                    }
                    if index >= FADES {
                        return Err(BadInput("a snow fade index past the table").into());
                    }
                    let colour = snow_light.borrow().fade_colours[index as usize];
                    for item in buffer.write().iter_mut().take(4) {
                        item.colour = colour;
                    }
                }
                square(scene.scratch.front_end_polygon(), buffer, weather, 4 * k);
                let [top, bottom] = snow_light.borrow().v;
                for (n, vertex) in buffer.write().iter_mut().enumerate().take(4) {
                    vertex.v = if n < 2 { top } else { bottom };
                }
                if !clip_quad(buffer, scene, effects)? {
                    draw_fan(buffer, scene);
                    let drawn = snow.borrow().drawn;
                    snow.borrow_mut().drawn = drawn.wrapping_add(1);
                    scene
                        .scratch
                        .front_end_polygon()
                        .scalars
                        .borrow_mut()
                        .polygon_vertex_count = 4;
                }
            }
        }
    }
    Ok(())
}

use crate::effects::turn_point::{by_columns, on_screen};
use crate::math::x87_float as bh;
use crate::math::x87_mem::{Base, fild as ldi, fld as ld, fstp as st};

/// `turn`'s arithmetic as plain Rust on the x87 model, in the same order.
fn turn_x87(v: impl Base, s: &mut SnowState) {
    let [y, x, z] = [ldi(v, 0), ldi(v, 0x4), ldi(v, 0x8)];
    let [turned_x, turned_y, depth] = by_columns(&s.matrix_copy, [x, y, z], s.point);
    s.turned[0] = bh::stf(turned_x);
    s.turned[1] = bh::stf(turned_y);
    s.depth = bh::to_int(depth) as u32;
    s.turned[2] = bh::stf(depth);
}

/// `fade`'s arithmetic as plain Rust on the x87 model, in the same order.
fn fade_x87(s: &SnowState, l: &mut SnowLight, f: &MarksFloats) {
    let delta = [0, 1, 2].map(|axis| bh::ld(s.turned[axis]) - bh::ld(l.light_place[axis]));
    for (kept, d) in l.fade_delta.iter_mut().zip(delta) {
        *kept = bh::stf(d);
    }
    let distance = bh::X::length_of(delta);
    let inverse_distance = bh::ld(f.one) / distance;
    let unit_x = inverse_distance * bh::ld(l.fade_delta[0]);
    l.fade_unit[0] = bh::stf(unit_x);
    let along_x = unit_x * bh::ld(l.light_way[0]);
    let unit_y = inverse_distance * bh::ld(l.fade_delta[1]);
    l.fade_unit[1] = bh::stf(unit_y);
    let along_y = unit_y * bh::ld(l.light_way[1]);
    let unit_z = inverse_distance * bh::ld(l.fade_delta[2]);
    l.fade_unit[2] = bh::stf(unit_z);
    let along_z = unit_z * bh::ld(l.light_way[2]);
    let dot = along_y + (along_x + along_z);
    l.dot = bh::stf(dot);
    let dot_squared = dot * dot;
    l.fade_index = bh::to_int(dot_squared * bh::ld(f.sixteen)) as u32;
}

/// `square`'s arithmetic as plain Rust on the x87 model, in the same order.
fn square_x87(
    front: &crate::scene::polygon_work_store::PolygonWork,
    vt: impl Base,
    i: usize,
    t: &SnowTables,
    s: &mut SnowState,
    l: &SnowLight,
) {
    let window = *front.window.borrow();
    let screen = on_screen(
        &window,
        bh::ld(s.turned[0]),
        bh::ld(s.turned[1]),
        bh::ld(s.turned[2]),
    );
    s.depth = bh::st(screen.scale);
    st(vt, 0x4, screen.y);
    st(vt, 0x0, screen.x);
    let half_side = bh::ld(l.side) * bh::ld(s.depth);
    let right = ld(vt, 0x0) + half_side;
    st(vt, 0x20, right);
    st(vt, 0x40, right);
    let left = right - half_side;
    st(vt, 0x60, left);
    let top = ld(vt, 0x4);
    st(vt, 0x24, top);
    let bottom = half_side + top;
    st(vt, 0x44, bottom);
    st(vt, 0x64, bottom);
    let depth = bh::ld(s.turned[2]) * bh::ld(s.inverse);
    st(vt, 0x8, depth);
    st(vt, 0x28, depth);
    st(vt, 0x48, depth);
    st(vt, 0x68, depth);
    let spread = bh::ld(t.spreads[i / 4]);
    st(vt, 0x18, spread);
    st(vt, 0x78, spread);
    let spread_end = spread + bh::ld(l.u_offset);
    st(vt, 0x38, spread_end);
    st(vt, 0x58, spread_end);
}

#[cfg(test)]
mod tests;
