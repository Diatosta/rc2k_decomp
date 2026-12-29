//! The camera's step. `physics::camera_low_switch` runs; the car's place goes into `camera_car`;
//! then the car kind's light record (`light_records`, 0x134 bytes each): places x 1/65536, two of
//! them less `camera_drop`, into the camera's light places; two words into the light colour figure;
//! one into the light strength; another x 1/65536, kept for the cars marked in `kind_has_views` (n
//! below 0x22), else the next, into the second strength. With no switch under way and a fixed mode
//! (0x2A .. 0x2D, 9, 10: `nearest_camera_2` / `replay_cameras_2` of the car's `checkpoint`; 0x2E ..
//! 0x31, 7, 8: the first two) the camera is put at that face's first scene point,
//! `physics::camera_height_bias` runs, and the camera is aimed at the car (arctangent heading and
//! pitch, x 65536 x `k4096` x `one_over_two_pi`, << 4, the pitch negated); the distance
//! (`physics::vector_length`) goes into `camera_distance`; the zoom `camera_zoom` is
//! `camera_zoom_kept`, or 0x180 x the distance / `five` held at least `k384` with the record's
//! `fixed_zoom`; the roll and turns are 0. Otherwise the camera is put at the car (also into
//! `place_x`, the heading into `place_heading`); a switch under way ends after
//! `camera_switch_length` steps (the mode back, `value_jump_steps` = 8, modes 7 on to 0) or its
//! share (held 0 ..= 1) goes into `camera_switch_share`; `physics::take_first_view` of the mode and
//! `take_second_view` of the mode before run; their figures are blended by the share into the turn
//! targets (`start_heading`), the offsets (`camera_offset_x`) and the turns (`camera_offset_turns`,
//! << 16); the shares (`view_blend_aux`); the zoom held at least `camera_zoom_hold`;
//! `physics::ease_view_angles`, `ease_view_blend` and `physics::camera_avoid_ground` run; the
//! offset's length goes into `flat_depth` and the first camera figure into `camera_first`.
//!
//! Refuses a mode past 0x33 on the blending path (past `view_records`), and what the ground checks
//! refuse; everything written is put back.

use crate::errors::Refused;
use crate::math::cell_x87::PlainX87;
use crate::math::matrix3::rounded_value;
use crate::math::x87_float::int;
use crate::math::x87_float::ld;
use crate::math::x87_float::to_int;
use crate::math::x87_float::{X, st, stf};
use crate::memory::plain_floats::FloatRow;
use crate::memory::plain_floats::FloatRowMut;
use crate::memory::session::DrawArc;
use crate::physics::camera_store::CameraWork;
use crate::physics::camera_view::record;
use crate::physics::car_store::Car;
use crate::physics::flow::{ZERO_BITS as ZERO, hold_high, hold_low, hold_low_bits};
use crate::physics::step_families::CameraInputs;
use crate::physics::tables_store::PhysicsTables;
use crate::race::active_cars::own_outside_eye;
use crate::race::groups_store::ViewAndRecords;
use crate::race::light_records_store::Eyes;
use crate::race::numbers_store::Numbers;
use crate::race::view_vars_store::ViewVars;

use rc2k_core::physics::camera_view::{self, OutsideView};

/// The fixed camera: `second` picks the second tables.
fn fixed_camera(
    c: &CameraInputs<'_>,
    second: bool,
    car: &mut Car,
) -> Result<(), crate::errors::BadInput> {
    let face = c.checkpoints.read(|tables| {
        let (nearest, replay) = if second {
            (&tables.nearest_camera_2, &tables.replay_cameras_2)
        } else {
            (&tables.nearest_camera_1, &tables.replay_cameras_1)
        };
        // The car's checkpoint is held to the line's count (`MOST_CHECKS` at most; the tables hold two more),
        // its nearest camera is a number of the list (the table holds as many as the course lists).
        let camera = *nearest
            .get(car.checkpoint as usize)
            .ok_or(crate::errors::BadInput(
                "a checkpoint past the nearest cameras",
            ))?;
        replay
            .get(camera as usize)
            .copied()
            .ok_or(crate::errors::BadInput("a camera past the replay cameras"))
    })?;
    let point = crate::race::course_places::face_field::<u32>(c.course.reads(), face, 4)
        .unwrap_or_else(|e| crate::fatal::raise::end("a checkpoint face", e));
    for k in 0..3 {
        car.camera_position.set_bits_at(
            k as usize,
            crate::race::scene_points::point_word(
                c.course.reads(),
                &crate::race::scene_points::no_own(),
                point,
                k,
            )
            .unwrap_or_else(|e| crate::fatal::raise::end("a scene point", e)),
        );
    }
    crate::physics::camera_height_bias::camera_height_bias(c.numbers, c.view_records, car)?;
    let d = |k: usize| {
        car.position
            .bits_at(k)
            .wrapping_sub(car.camera_position.bits_at(k))
    };
    let (dx, dy, dz) = (d(0), d(1), d(2));
    let v = [dx, dz, dy];
    set_camera_angles(car, c.numbers, v);
    car.camera_heading <<= 4;
    car.camera_pitch = (car.camera_pitch << 4).wrapping_neg();
    let w = [dx, dy, dz];
    set_camera_vector(c.numbers, c.view_records, w);
    let distance = rounded_value(crate::physics::vector_length::vector_length(
        &c.view_records.borrow().view_vars.camera_vector,
    ));
    c.view_records.borrow_mut().view_vars.camera_distance = distance;
    car.camera_zoom = c.camera.borrow().camera_zoom_kept;
    if record(c.view_records, car)?.fixed_zoom != 0 {
        set_camera_zoom(car, c.numbers, c.view_records, 0x180);
        hold_low(&mut car.camera_zoom, &c.numbers.k384);
    }
    car.camera_roll_turn = 0;
    car.camera_offset_turns = ([0; 3]).map(f32::from_bits);
    Ok(())
}

/// The steps.
// Core: `rc2k_core::physics::camera_view::{fixed_camera, keeps_light_figure, switch_over,
// mode_after_switch, check_modes}` (the x87 sums stay).
pub fn steps(c: &CameraInputs<'_>, car: &mut Car) -> Result<(), Refused> {
    crate::physics::camera_low_switch::camera_low_switch(&c.ground, car)?;
    for k in 0..3 {
        c.frame_work.borrow_mut().camera_car[k] = car.position.bits_at(k);
    }
    let kind = car.car_kind;
    // The light record of the car's model (a model one past the 34 would read on into the gear
    // figures: refused).
    let model = crate::race::active_cars::shape_of(kind);
    let eyes = c
        .light_records
        .read(|records| records.record(model).map(|record| record.eyes))
        .ok_or(crate::errors::BadInput(
            "a car kind past the 34 light records",
        ))?;
    set_view_focus_points(&c.tables.borrow(), c.numbers, c.view_records, &eyes);
    {
        let mut records = c.view_records.borrow_mut();
        // The first figure is written, then overwritten by the second, as in the original.
        ViewVars::record_mut(&mut records, 3).angles[0] = eyes.driver_tilt;
        ViewVars::record_mut(&mut records, 3).angles[0] = eyes.interior_tilt;
        if !camera_view::keeps_light_figure(
            c.kind_tables.kind_has_views.get(kind as usize).copied(),
        ) {
            ViewVars::record_mut(&mut records, 1).focus[2] = eyes.plain_bonnet_ahead.to_bits();
        }
    }
    if !car.camera_switch_active
        && let Some(second) = camera_view::fixed_camera(car.camera_view)
    {
        fixed_camera(c, second, car)?;
        return Ok(());
    }
    // The camera at the car, the views blended.
    let position = [0, 1, 2].map(|k| car.position.bits_at(k));
    for (k, v) in position.into_iter().enumerate() {
        car.camera_position.set_bits_at(k, v);
    }
    {
        let mut place = c.course.course.borrow_mut();
        place.place_x = position[0];
        place.place_y = position[1];
        place.place_z = position[2];
        place.place_heading = car.car_heading;
    }
    if car.camera_switch_active {
        if camera_view::switch_over(
            car.step_clock,
            car.camera_switch_clock,
            car.camera_switch_length,
        ) {
            car.camera_switch_active = false;
            car.camera_switch_share = 0.0;
            car.camera_view = car.camera_blend_view;
            car.value_jump_steps = camera_view::SWITCH_HOLD;
            let after = camera_view::mode_after_switch(car.camera_view);
            if after != car.camera_view {
                car.camera_view = after;
            }
        } else {
            set_switch_share(car);
            hold_high(&mut car.camera_switch_share, &c.numbers.one);
            hold_low_bits(&mut car.camera_switch_share, ZERO);
        }
    }
    let (mode, before) = (car.camera_view, car.camera_blend_view);
    camera_view::check_modes(mode, before)?;
    // The view's figures; the bumper's and the bonnet's eye may be the car's own.
    let camera_drop = c.tables.borrow().camera_drop;
    let view = |mode: u32| -> Result<_, crate::errors::BadInput> {
        let mut record = *ViewVars::record_of(&c.view_records.borrow(), mode as usize)?;
        let eye = OutsideView::of_mode(mode).and_then(|v| own_outside_eye(kind, v));
        if let Some(eye) = eye {
            record.focus = eye_as_focus(c.numbers, camera_drop, eye);
        }
        Ok(record)
    };
    let shake = *c.shared.line_and_shake();
    crate::physics::take_first_view::take_first_view(
        &mut c.camera.borrow_mut(),
        car,
        c.view_records,
        &view(mode)?,
        &shake,
    )?;
    crate::physics::take_second_view::take_second_view(
        &mut c.camera.borrow_mut(),
        car,
        &view(before)?,
        &shake,
    );
    {
        let mut work = c.camera.borrow_mut();
        blend_start_angles(&mut work, car);
        let switch_share = car.camera_switch_share;
        let offset_turns = &mut car.camera_offset_turns;
        // Each row: the blend of the second view's figure toward the first's, by the switch
        // share, times 65536 as a whole number.
        let blended = |from_b: f32, from_a: f32| {
            switch_blend_in_65536ths(switch_share, c.numbers, from_b, from_a)
        };
        work.camera_offset_x = blended(work.view_b_offset[0], work.view_a_offset[0]);
        work.camera_offset_y = blended(work.view_b_offset[1], work.view_a_offset[1]);
        work.camera_offset_z = blended(work.view_b_offset[2], work.view_a_offset[2]);
        work.view_turn_x = blended(work.view_b_turn[0], work.view_a_turn[0]);
        work.view_turn_y = blended(work.view_b_turn[1], work.view_a_turn[1]);
        work.view_turn_z = blended(work.view_b_turn[2], work.view_a_turn[2]);
        for k in 0..3 {
            offset_turns.set_bits_at(k, blended(work.view_b_point[k], work.view_a_point[k]));
        }
        for k in 0..3 {
            offset_turns.set_bits_at(k, offset_turns.bits_at(k) << 16);
        }
        work.view_share_pitch = work.view_a_shares[0];
        work.view_share_heading = work.view_a_shares[1];
        work.view_share_roll = work.view_a_shares[2];
        work.view_blend_aux_2 = work.view_a_aux_2;
        set_zoom_from_blend_word(&work, car);
    }
    let zoom_hold = c.view_records.borrow().view_vars.camera_zoom_hold;
    hold_low(&mut car.camera_zoom, &zoom_hold);
    crate::physics::ease_view_angles::ease_view_angles(c.numbers, c.shared, car, c.view_records)?;
    crate::physics::ease_view_blend::ease_view_blend(c, car)?;
    crate::physics::camera_avoid_ground::steps(c, car)?;
    let flat_depth = camera_offset_length(&c.camera.borrow());
    let camera_first = c.view_records.borrow().view_vars.view_angles[1];
    {
        let mut course = c.course.course.borrow_mut();
        course.flat_depth = flat_depth;
        course.camera_first = camera_first;
    }
    Ok(())
}

// ---- the x87 arithmetic ----

/// `angle` (radians) as the game's turn units: x 65536 x 4096 / 2 pi, to a whole number.
fn angle_in_turn_units(numbers: &Numbers, angle: X) -> u32 {
    let scaled = angle * numbers.k65536.ld() * numbers.k4096.ld() * numbers.one_over_two_pi.ld();
    to_int(scaled) as u32
}

/// The camera's heading (the angle of `v[0]` against `v[1]`) and pitch (the angle of `v[2]`
/// against the length of `v[0]` and `v[1]`), in turn units.
fn set_camera_angles(car: &mut Car, numbers: &Numbers, v: [u32; 3]) {
    let first = int(v[0] as i32);
    let second = int(v[1] as i32);
    car.camera_heading = angle_in_turn_units(numbers, first.atan2(second));
    let flat = int(v[0] as i32).root_of_squares(int(v[1] as i32));
    car.camera_pitch = angle_in_turn_units(numbers, int(v[2] as i32).atan2(flat));
}

/// The camera vector: the three whole-number parts over 65536, as floats.
fn set_camera_vector(numbers: &Numbers, view_records: &DrawArc<ViewAndRecords>, v: [u32; 3]) {
    for (axis, part) in v.into_iter().enumerate() {
        let share = stf(int(part as i32) / numbers.k65536.ld());
        view_records.borrow_mut().view_vars.camera_vector[axis] = share;
    }
}

/// The zoom: `zoom` x the camera distance, over `five`.
fn set_camera_zoom(
    car: &mut Car,
    numbers: &Numbers,
    view_records: &DrawArc<ViewAndRecords>,
    zoom: i32,
) {
    let distance = ld(view_records.borrow().view_vars.camera_distance);
    car.camera_zoom.st(int(zoom) * distance / numbers.five.ld());
}

/// Part `axis` of view record `record`'s focus point, stored as a float.
fn set_focus(view_records: &DrawArc<ViewAndRecords>, record: usize, axis: usize, value: X) {
    ViewVars::record_mut(&mut view_records.borrow_mut(), record).focus[axis] = st(value);
}

/// The focus points of the view records 1 to 3 (the bonnet's, the driver's and the interior view)
/// from the model's eyes, their heights less the camera drop but for the bonnet's.
fn set_view_focus_points(
    tables: &PhysicsTables,
    numbers: &Numbers,
    view_records: &DrawArc<ViewAndRecords>,
    eyes: &Eyes,
) {
    let over_65536 = |word: u32| int(word as i32) * numbers.one_over_65536.ld();
    set_focus(view_records, 2, 0, over_65536(eyes.driver[0]));
    set_focus(
        view_records,
        2,
        1,
        over_65536(eyes.driver[1]) - tables.camera_drop.ld(),
    );
    set_focus(view_records, 2, 2, over_65536(eyes.driver[2]));
    set_focus(view_records, 3, 0, over_65536(eyes.interior[0]));
    set_focus(
        view_records,
        3,
        1,
        over_65536(eyes.interior[1]) - tables.camera_drop.ld(),
    );
    set_focus(view_records, 3, 2, over_65536(eyes.interior[2]));
    set_focus(view_records, 1, 1, ld(eyes.bonnet_height));
    set_focus(view_records, 1, 2, over_65536(eyes.bonnet_ahead));
}

/// The eye `eye` (16.16, its height above the ground) as a view's focus: in metres, the height less the
/// camera drop.
fn eye_as_focus(numbers: &Numbers, camera_drop: f32, eye: [u32; 3]) -> [u32; 3] {
    let [across, height, ahead] = eye.map(|word| int(word as i32) * numbers.one_over_65536.ld());
    [across, height - camera_drop.ld(), ahead].map(st)
}

/// The camera switch's share: the clock's step into it over the switch's length.
fn set_switch_share(car: &mut Car) {
    let elapsed = int(car.step_clock as i32) - int(car.camera_switch_clock as i32);
    car.camera_switch_share
        .st(elapsed / int(car.camera_switch_length as i32));
}

/// The switch's start pitch, heading and roll: the first view's, moved toward the second's by the
/// switch share, to whole numbers.
fn blend_start_angles(camera: &mut CameraWork, car: &Car) {
    let blended = |from: X, to: X| to_int(from.blend_to(to, car.camera_switch_share.ld())) as u32;
    camera.start_pitch = blended(int(camera.view_a_pitch), int(camera.view_b_pitch));
    camera.start_heading = blended(
        int(camera.view_a_heading as i32),
        int(camera.view_b_heading as i32),
    );
    camera.start_roll = blended(int(camera.view_a_roll), int(camera.view_b_roll));
}

/// `from_a` moved toward `from_b` by `switch_share`, x 65536, to a whole number.
fn switch_blend_in_65536ths(switch_share: f32, numbers: &Numbers, from_b: f32, from_a: f32) -> u32 {
    let blended = ld(from_a).blend_to(ld(from_b), switch_share.ld());
    to_int(blended * numbers.k65536.ld()) as u32
}

/// The zoom from the second blend word.
fn set_zoom_from_blend_word(camera: &CameraWork, car: &mut Car) {
    car.camera_zoom.st(int(camera.view_blend_aux_2 as i32));
}

/// The camera offset's length, to a whole number.
fn camera_offset_length(camera: &CameraWork) -> u32 {
    let x = int(camera.camera_offset_x as i32);
    let y = int(camera.camera_offset_y as i32);
    let z = int(camera.camera_offset_z as i32);
    to_int((x * x + (y * y + z * z)).sqrt()) as u32
}

#[cfg(test)]
mod tests;
