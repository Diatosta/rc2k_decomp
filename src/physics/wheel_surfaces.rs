//! The surface under each of the five ground points (`probe_point_face[c]`, their faces) and the
//! grip figures from it.
//!
//! For each point c: the face and its texture's record (the texture info records, by the face's
//! texture byte); the cell (the point's shares `probe_share_v[c]` / `probe_share_u[c]` x 65536,
//! rounded, bit 15, flipped with `probe_face_flip[c]` 1) turned by the face's two flip bytes
//! (`physics::flip_cell_index`) into `surface_firsts[c]` / `surface_seconds[c]`; the two textures'
//! surface kinds and two more bytes by those cells into the `wheel_surface_a` / `wheel_cell_a_*`
//! and `wheel_surface_b` / `wheel_cell_b_*` fields; the blend `wheel_surface_blend[c]` 0, or
//! (unless the second texture's kind (`surface_kinds`) is 4 or 5, its surface 0, or the face's
//! second texture number 0) the face's three blend bytes by the shares / 256; with bit 0x1000 of
//! the face's switches both surfaces 5 (wet, by the look) and the bytes 0x3C, 0. Then each figure
//! is blended between the two surface records (`surfaces`, 0x30 each): grip, two more, the record's
//! scaled tables by the car's `tyre_kind` and `surface_blend`, into `point_grips`,
//! `point_wear_factor`, `wheel_loads`, `wheel_grips`, `wheel_grips_b`, `surface_blends` (the last
//! four only for the centre point, the only one read).
//!
//! After the five: `wheel_load` = (the first four `wheel_loads`) x `wheel_load_scale`; the count of
//! points on hard surfaces (1, 2, 3, 0xC) into `hard_ground_count` (`hard_ground`);
//! `ground_bump_scale` the least of the four grips x `handling[6]`; `surface_softness` by
//! `surface_blend` and `suspension_stiffness`; four figures copied on.
//!
//! The x87 runs are plain Rust over `X` (`math/x87_float.rs`); the integer steps are Rust.
//!
//! Refuses no faces, a tyre kind unset or past 5 (before anything) and a surface past 15
//! (what was written by then is put back).

use crate::errors::{BadInput, Refused};
use crate::math::cell_x87::PlainX87;
use crate::math::x87_float::to_int;
use crate::math::x87_float::{int, ld, st};
use crate::physics::car_store::Car;
use crate::physics::contact_store::ProbeLists;
use crate::physics::figures::SURFACE_TABLES;
use crate::physics::flip_cell_index::flip_cell_index;
use crate::physics::step_families::WheelInputs;
use crate::physics::tables_store::Surface;
use crate::race::numbers_store::Numbers;
use crate::race::owner_course::Course;
use crate::race::owner_shared::RaceShared;
use std::cmp::Ordering;

/// Byte `offset` of texture info `n`.
fn info_byte(
    tables: crate::scene::polygon_store::PolygonTablesRef,
    n: u32,
    offset: u32,
) -> Result<u32, Refused> {
    Ok(u32::from(crate::scene::polygon::texture_info_byte(
        tables, n, offset,
    )?))
}

/// Everything the function reads that the checks need, refused as said; the car's row of the
/// surface tables.
fn check(course: &Course, car: &Car) -> Result<usize, Refused> {
    if !crate::race::course_places::held(&course.stage.course) {
        return Err(BadInput("no course faces").into());
    }
    match car.tyre_kind {
        Some(kind @ 0..=5) => Ok(kind as usize),
        _ => Err(BadInput("a surface table index past 5").into()),
    }
}

/// The steps (a refusal may come after some are written: `wheel_surfaces` puts them
/// back).
fn steps(c: &WheelInputs<'_>, car: &mut Car) -> Result<(), Refused> {
    let tyre_row = check(c.course, car)?;
    for point in 0..5u32 {
        let cc = point as usize;
        let f = car.probe_point_face[cc];
        let face_byte = |offset| -> Result<u32, Refused> {
            Ok(u32::from(crate::race::course_places::face_field::<u8>(
                c.course.reads(),
                f,
                offset,
            )?))
        };
        let (first_texture, second_texture) =
            crate::race::course_places::face_textures(c.course.reads(), f)?;
        let probes = c.probes.borrow();
        let mut share_v =
            share_in_65536ths(&c.course.numbers, &probes.probe_share_v, point as usize);
        let mut share_u =
            share_in_65536ths(&c.course.numbers, &probes.probe_share_u, point as usize);
        share_v = (share_v >> 15) & 1;
        share_u = (share_u >> 15) & 1;
        if probes.probe_face_flip[cc] {
            share_v ^= 1;
            share_u ^= 1;
        }
        let (_, _, d1) = flip_cell_index(face_byte(0)?, share_u, share_v);
        c.tables.borrow_mut().surface_firsts[cc] = d1;
        let (_, _, d2) = flip_cell_index(face_byte(0x20)?, share_u, share_v);
        c.tables.borrow_mut().surface_seconds[cc] = d2;
        {
            let e = c.tables.borrow().surface_firsts[cc];
            car.wheel_surface_a[cc] = info_byte(
                c.shared.buffers.polygon_tables(),
                first_texture,
                e.wrapping_add(0x10),
            )?;
            car.wheel_cell_a_byte18[cc] = info_byte(
                c.shared.buffers.polygon_tables(),
                first_texture,
                e.wrapping_add(0x18),
            )?;
            car.wheel_cell_a_byte14[cc] = info_byte(
                c.shared.buffers.polygon_tables(),
                first_texture,
                e.wrapping_add(0x14),
            )?;
            let e2 = c.tables.borrow().surface_seconds[cc];
            car.wheel_surface_b[cc] = info_byte(
                c.shared.buffers.polygon_tables(),
                second_texture,
                e2.wrapping_add(0x10),
            )?;
            car.wheel_cell_b_byte18[cc] = info_byte(
                c.shared.buffers.polygon_tables(),
                second_texture,
                e2.wrapping_add(0x18),
            )?;
            car.wheel_cell_b_byte14[cc] = info_byte(
                c.shared.buffers.polygon_tables(),
                second_texture,
                e2.wrapping_add(0x14),
            )?;
            car.wheel_surface_blend[cc] = 0.0;
            let kind_index = info_byte(c.shared.buffers.polygon_tables(), second_texture, 0x2C)?;
            // The index is a byte: past the four kinds it reads on (a slip kept as is).
            let kind = c.view.borrow().surface_kind(kind_index as usize)?;
            if kind != 5 && kind != 4 && car.wheel_surface_b[cc] != 0 && second_texture != 0 {
                let (x, y, z) = if probes.probe_face_flip[cc] {
                    (face_byte(0x25)?, face_byte(0x24)?, face_byte(0x23)?)
                } else {
                    (face_byte(0x22)?, face_byte(0x23)?, face_byte(0x24)?)
                };
                let point = [x, y.wrapping_sub(x), z.wrapping_sub(x)];
                set_wheel_surface_blend(&probes, c.numbers, car, cc, &point);
            }
            if crate::race::course_places::face_number(c.course.reads(), f)?.switches() & 0x1000
                != 0
            {
                car.wheel_surface_a[cc] = 5;
                car.wheel_surface_b[cc] = 5;
                car.wheel_cell_a_byte18[cc] = 0x3C;
                car.wheel_cell_b_byte18[cc] = 0x3C;
                car.wheel_cell_a_byte14[cc] = 0;
                car.wheel_cell_b_byte14[cc] = 0;
            }
            let (s1, s2) = (car.wheel_surface_a[cc], car.wheel_surface_b[cc]);
            if s1 > 15 || s2 > 15 {
                return Err(BadInput("a surface past 15").into());
            }
            // Copies: the figures are blended into the tables' other fields.
            let (esi, edi) = {
                let tables = c.tables.borrow();
                (
                    tables.surfaces[s1 as usize].clone(),
                    tables.surfaces[s2 as usize].clone(),
                )
            };
            blend_point_grip_and_wear(c.shared, car, &esi, &edi, cc);
            let (ps, pd) = (
                c.tables.borrow().surface_table_index(s1)?,
                c.tables.borrow().surface_table_index(s2)?,
            );
            scale_surface_tables(
                c.shared,
                car,
                c.numbers,
                &SURFACE_TABLES[ps..],
                &SURFACE_TABLES[pd..],
                tyre_row,
            );
            blend_point_grips(c.shared, car, &esi, &edi, cc);
            // Only the centre point's (4) drag, minimum speed and mud blends are read (`settle_ground_figures`).
            if cc == 4 {
                blend_point_drag_and_mud(c.shared, car, &esi, &edi, cc);
            }
        }
    }
    sum_wheel_loads(c.numbers, c.shared);
    for point in 0..5usize {
        let hard = |s: u32| matches!(s, 1 | 2 | 3 | 0xC);
        let on = hard(car.wheel_surface_a[point]) || hard(car.wheel_surface_b[point]);
        c.tables.borrow_mut().hard_ground[point] = on as u32;
    }
    let hard = {
        let tables = c.tables.borrow();
        tables.hard_ground[0]
            .wrapping_add(tables.hard_ground[1])
            .wrapping_add(tables.hard_ground[2])
            .wrapping_add(tables.hard_ground[3])
    };
    car.hard_ground_count = hard;
    let below =
        |a: f32, b: f32| !matches!(a.partial_cmp(&b), Some(Ordering::Greater | Ordering::Equal));
    let grips = c.tables.borrow().point_grips;
    let mut least = if below(grips[0], grips[1]) {
        grips[0]
    } else {
        grips[1]
    };
    car.ground_bump_scale = crate::math::x87::loaded(least);
    let grips = c.tables.borrow().point_grips;
    for &k in &grips[2..5] {
        least = if below(car.ground_bump_scale, k) {
            car.ground_bump_scale
        } else {
            k
        };
        car.ground_bump_scale = crate::math::x87::loaded(least);
    }
    settle_ground_figures(c, car, &mut [0; 3]);
    Ok(())
}

/// What was written is put back on a refusal.
pub fn wheel_surfaces(c: &WheelInputs<'_>, car: &mut Car) -> Result<(), Refused> {
    steps(c, car)
}

// ---- the x87 arithmetic ----

/// `shares[point]` x 65536 rounded to a whole number (`shares` one of the probe shares).
fn share_in_65536ths(numbers: &Numbers, shares: &[f32; 64], point: usize) -> u32 {
    to_int(ld(shares[point]) * numbers.k65536.ld()) as u32
}

/// The point's blend between its two surfaces, from the face's three blend bytes
/// (`point`: the first, then the other two less the first) by the point's shares, over 256.
fn set_wheel_surface_blend(
    probes: &ProbeLists,
    numbers: &Numbers,
    car: &mut Car,
    c: usize,
    point: &[u32; 3],
) {
    let along_u = int(point[1] as i32) * ld(probes.probe_share_u[c]);
    let along_v = int(point[2] as i32) * ld(probes.probe_share_v[c]);
    let sum = along_u + (along_v + int(point[0] as i32));
    car.wheel_surface_blend[c].st(sum / numbers.k256.ld());
}

/// The point's grip and wear factor: the first surface `s` moved toward the second `d` by the
/// point's blend.
fn blend_point_grip_and_wear(
    shared: &RaceShared,
    car: &mut Car,
    s: &Surface,
    d: &Surface,
    c: usize,
) {
    let weight = car.wheel_surface_blend[c].ld();
    let grip = s.grip.ld().blend_to(d.grip.ld(), weight);
    shared.physics_tables_mut().point_grips[c].st(grip);
    let wear = s.wear_factor.ld().blend_to(d.wear_factor.ld(), weight);
    car.point_wear_factor[c].st(wear);
}

/// The two surfaces' scaled tables (`record[k + 1]` toward `record[k + 7]` by the car's
/// `surface_blend`, x `hundredth_a`) into the two `surface_scales`.
fn scale_surface_tables(
    shared: &RaceShared,
    car: &Car,
    numbers: &Numbers,
    s: &[u32],
    d: &[u32],
    k: usize,
) {
    let scaled = |record: &[u32]| {
        let blend = car.surface_blend.ld();
        int(record[k + 1] as i32).blend_to(int(record[k + 7] as i32), blend)
            * numbers.hundredth_a.ld()
    };
    let first = scaled(s);
    shared.physics_tables_mut().surface_scales[0].st(first);
    let second = scaled(d);
    shared.physics_tables_mut().surface_scales[1].st(second);
}

/// Both of a point's figure groups (the grips and the drag and mud blends).
#[cfg(test)]
fn blend_point_figures(shared: &RaceShared, car: &Car, s: &Surface, d: &Surface, c: usize) {
    blend_point_grips(shared, car, s, d, c);
    blend_point_drag_and_mud(shared, car, s, d, c);
}

/// The point's three grip figures (`wheel_loads`, `wheel_grips`, `wheel_grips_b`: the slide, the
/// acceleration and the brake grip), needed for every point: each surface's grip x its
/// `surface_scales`, the first moved toward the second by the point's blend, x its `spec_surface`.
fn blend_point_grips(shared: &RaceShared, car: &Car, s: &Surface, d: &Surface, c: usize) {
    let weight = car.wheel_surface_blend[c].ld();
    let (scale_s, scale_d, specs) = {
        let tables = shared.physics_tables();
        (
            tables.surface_scales[0].ld(),
            tables.surface_scales[1].ld(),
            tables.spec_surface,
        )
    };
    let grip = |from: f32, to: f32, spec: f32| {
        (from.ld() * scale_s).blend_to(to.ld() * scale_d, weight) * spec.ld()
    };
    let slide = grip(s.slide_grip, d.slide_grip, specs[2]);
    shared.physics_tables_mut().wheel_loads[c].st(slide);
    let accel = grip(s.accel_grip, d.accel_grip, specs[0]);
    shared.physics_tables_mut().wheel_grips[c].st(accel);
    let brake = grip(s.brake_grip, d.brake_grip, specs[1]);
    shared.physics_tables_mut().wheel_grips_b[c].st(brake);
}

/// The point's drag, minimum speed and two mud rates, the first surface moved toward the second
/// by the point's blend, into `surface_blends` (five to a figure); read only for the centre
/// point (4) by `settle_ground_figures`, so the other points' are not computed.
fn blend_point_drag_and_mud(shared: &RaceShared, car: &Car, s: &Surface, d: &Surface, c: usize) {
    let weight = car.wheel_surface_blend[c].ld();
    let figures = [
        (s.drag.ld(), d.drag.ld()),
        (s.rolling_drag_min_speed.ld(), d.rolling_drag_min_speed.ld()),
        (s.mud_rates[1].ld(), d.mud_rates[1].ld()),
        (s.mud_rates[0].ld(), d.mud_rates[0].ld()),
    ];
    for (figure, (from, to)) in figures.into_iter().enumerate() {
        let blended = from.blend_to(to, weight);
        shared.physics_tables_mut().surface_blends[SURFACE_BLEND_POINTS * figure + c].st(blended);
    }
}

/// The points in one figure's row of `surface_blends`.
const SURFACE_BLEND_POINTS: usize = 5;

/// `wheel_load`: the first four wheel loads' sum x `wheel_load_scale`.
fn sum_wheel_loads(numbers: &Numbers, shared: &RaceShared) {
    let total = shared.physics_tables().total_wheel_load();
    shared
        .physics_tables_mut()
        .wheel_load
        .st(total * numbers.wheel_load_scale.ld());
}

/// The figures taken from the centre point: the bump scale x `handling[6]`; `point` the two
/// blends of the `surface_blend` between the numbers' four softness figures, and the softness
/// between them by `suspension_stiffness`; the centre point's drag and mud rates copied on.
fn settle_ground_figures(c: &WheelInputs<'_>, car: &mut Car, point: &mut [u32; 3]) {
    let handling = c.tables.borrow().handling[6].ld();
    let bump_scale = car.ground_bump_scale.ld() * handling;
    car.ground_bump_scale.st(bump_scale);
    let surface_blend = car.surface_blend.ld();
    let blend = &c.numbers.surface_blend;
    point[0] = st(blend[2].ld().blend_to(blend[0].ld(), surface_blend));
    point[1] = st(blend[3].ld().blend_to(blend[1].ld(), surface_blend));
    let stiffness = int(car.suspension_stiffness as i32) / c.numbers.k256.ld();
    let softness = ld(point[0]).blend_to(ld(point[1]), stiffness);
    c.tables.borrow_mut().surface_softness.st(softness);
    let drag_a = c.tables.borrow().surface_blends[4].ld();
    c.tables.borrow_mut().wheel_drag[0].st(drag_a);
    let drag_b = c.tables.borrow().surface_blends[9].ld();
    c.tables.borrow_mut().wheel_drag[1].st(drag_b);
    let mud_a = c.tables.borrow().surface_blends[14].ld();
    c.vars.borrow_mut().mud_scale_a[0].st(mud_a);
    let mud_b = c.tables.borrow().surface_blends[19].ld();
    c.vars.borrow_mut().mud_scale_a[1].st(mud_b);
}

#[cfg(test)]
mod tests;
