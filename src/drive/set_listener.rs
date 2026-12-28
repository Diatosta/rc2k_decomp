//! The state the sounds are placed by (by the look of it the listener for the 3D sounds, a
//! reading), from the viewed car, car block 0 and the view: the car's position, the view's place
//! and turn, the car's light record points turned by its matrix and the view's, the sound
//! switches from the mirror and surface noise, `listener_scale` from the visual steer angle plus
//! `camera_shake_listener`; with `still` set, the gear-change and handbrake sounds are off.
//! Refuses (before anything) a viewed car past the eight blocks or with a null block, a car file
//! number above 0x21, and a light record figure whose times 65536 over 1000 leaves 32 bits.

use crate::errors::Refused;
use crate::math::x87;
use crate::math::x87::{ext_to_int, int_80};
use crate::math::x87_float as bh;
use crate::physics::figures::GROUND_DROP;
use crate::race::mud::car_file_number;
use crate::race::owner::Race;
use crate::scene::matrix::{Matrix, product};
use rc2k_core::drive::listener;
use rc2k_core::net::net_race::NetRace;

/// The car file's six figures times 65536 over 1000, or the refusal (before anything).
fn figures(race: &Race, net_race: Option<NetRace>, viewed: u32) -> Result<[i32; 6], Refused> {
    let shared = &race.shared;
    listener::check_viewed(viewed, || shared.work().has_car_block(viewed as usize))?;
    let kind = shared.own_car(net_race).car_kind;
    let n = car_file_number(race.kind_tables(), kind);
    rc2k_core::drive::sharing::check_light_record(n)?;
    let shape = crate::race::active_cars::own_record_of(kind).unwrap_or(n);
    let windscreen = race
        .light_records()
        .of_model(shape, |record| record.windscreen)
        .ok_or(crate::errors::BadInput("a car's light record"))?;
    let mut out = [0i32; 6];
    for (o, &word) in out.iter_mut().zip(windscreen.as_flattened()) {
        *o = listener::light_figure(word)?;
    }
    Ok(out)
}

/// The view the listener is placed by: its number, its matrix, its turn and its place, as the
/// last view drawn left them.
#[derive(Clone, Copy)]
pub struct ListenerView<'a> {
    /// Which car's view (0 or 1).
    pub drawn_view: u32,
    pub view_matrix: Matrix,
    pub view_turn_matrix: Matrix,
    pub view_place: [u32; 3],
    /// The view's sun (its place and the view's value).
    pub sun: &'a crate::scene::polygon_work_store::ViewSun,
}

impl<'a> ListenerView<'a> {
    /// A view's own, from its overlays (`race::run_view_marks`).
    pub fn of(view: &'a crate::race::view_scratch::ViewScratch, race: &Race) -> Self {
        Self {
            drawn_view: view.drawn_view(race),
            view_matrix: view.matrices.borrow().view_matrix,
            view_turn_matrix: view.matrices.borrow().view_turn_matrix,
            view_place: view.state.borrow().view_place,
            sun: &view.polygon.sun,
        }
    }

    /// Before any view of the race (`drive::race_init`'s settling steps): what the last view
    /// drawn left; the sun the first player's view's (all 0 before a session's first race
    /// either way).
    pub fn before_any_view(race: &'a Race, scene: &'a crate::scene::owner::Scene) -> Self {
        let frame = &race.frame;
        let kept = *frame.view_kept.borrow();
        Self {
            drawn_view: race.shared.view().drawn_view,
            view_matrix: kept.view_matrix,
            view_turn_matrix: kept.view_turn_matrix,
            view_place: frame.view_and_records.borrow().view_vars.view_place,
            sun: &scene.scratch.main_view(0).polygon.sun,
        }
    }
}

pub fn set_listener(
    race: &Race,
    view: ListenerView<'_>,
    net_race: &rc2k_core::net::net_race::NetRaceSlot,
) -> Result<(), Refused> {
    let physics = &race.physics;
    let net_race = net_race.get();
    let f = figures(race, net_race, view.drawn_view)?;
    let car = race.shared.own_car(net_race);
    let s = race
        .shared
        .race_car_or(view.drawn_view as usize, "a car's block")?;
    let place: [u32; 3] = s.position.map(f32::to_bits);
    let strength: u32 = race
        .car_blocks()
        .parts_of(
            crate::memory::drawn_table::DrawnTable::Store(&race.shared.car_parts),
            &s,
        )
        .marks_count;
    drop(s);
    // The settings are written to from here to the end; nothing in between reads them.
    let mut guard = race.effects_settings_mut();
    let settings = &mut *guard;
    settings.listener_car_place[2] = x87::from_int(place[2] as i32);
    settings.listener_car_place[1] = x87::from_int(place[1] as i32);
    settings.listener_car_place[0] = x87::from_int(place[0] as i32);
    settings.listener_near = u32::from(listener::car_ahead(strength));
    for (cell, place) in settings.listener_place.iter_mut().zip(view.view_place) {
        *cell = place.wrapping_neg();
    }
    for (k, figure) in listener::TURN_FIGURES.into_iter().enumerate() {
        settings.listener_turn[k] = view.view_turn_matrix[figure];
    }
    let sun = *view.sun.borrow();
    settings.listener_figures[0] =
        listener::first_figure(race.shared.vars().graphics.lens_flare, || sun.view_out);
    settings.listener_figures[1] = sun.place[0];
    settings.listener_figures[2] = sun.place[1];
    let f = listener::listener_points(f, GROUND_DROP);
    for (k, &v) in f.iter().enumerate() {
        physics.camera_mut().listener_points[k] = v as u32;
    }
    // The car block 0's body matrix, turned by the car's turn and then by the view's matrix.
    let (turned, place_matrix) = {
        let own_parts = race.car_blocks().parts_of(
            crate::memory::drawn_table::DrawnTable::Store(&race.shared.car_parts),
            &car,
        );
        (own_parts.body_matrix, own_parts.place_matrix)
    };
    let view_matrix = view.view_matrix;
    let made = {
        let mut kept = race.frame.matrices.borrow_mut();
        kept.turned_matrix = turned;
        kept.lit_matrix = product(&turned, &place_matrix, kept.lit_matrix);
        kept.made_object_matrix = product(&kept.lit_matrix, &view_matrix, kept.made_object_matrix);
        kept.listener_matrix = kept.made_object_matrix;
        kept.made_object_matrix
    };
    for (first, out, negate) in [
        (0, &mut settings.light_point_a_negated, true),
        (0, &mut settings.light_point_a, false),
        (3, &mut settings.light_point_b_negated, true),
        (3, &mut settings.light_point_b, false),
    ] {
        let p = [
            int_80(f[first], negate),
            int_80(f[first + 1], false),
            int_80(f[first + 2], false),
        ];
        let r = crate::scene::rotate_point::rotate_point(&made, p);
        for (cell, e) in out.iter_mut().zip(r.iter()) {
            *cell = ext_to_int(*e) as u32;
        }
    }
    let switches = listener::switches(
        race.frame.frame_work.borrow().mirror_wanted,
        car.surface_noise_a,
        car.surface_noise_b,
    );
    for (cell, v) in [
        &mut settings.windscreen_drops_rate_factor,
        &mut settings.rain_drops,
        &mut settings.windscreen_drops_wanted,
        &mut settings.windscreen_flakes_rate_factor,
        &mut settings.snow_flakes,
        &mut settings.mask_rate_switch,
        &mut settings.windscreen_wet,
        &mut settings.mask_number,
    ]
    .into_iter()
    .zip(switches)
    {
        *cell = v;
    }
    let (old, handbrake, steer_angle_visual, engine_speed, engine_speed_scaled) = (
        car.gear_change_pending,
        car.handbrake,
        car.steer_angle_visual,
        car.engine_speed,
        car.engine_speed_scaled,
    );
    drop(car);
    if old {
        settings.spline_gear_changed = 1;
    }
    race.shared.own_car_mut(net_race).gear_change_pending = false;
    settings.spline_handbrake = u32::from(handbrake != 0);
    settings.listener_scale = bh::stf(
        bh::int(steer_angle_visual as i32) / bh::int(0x2000_0000)
            + bh::ld(race.shared.line_and_shake().camera_shake_listener),
    );
    settings.engine_speed_copy = x87::loaded(engine_speed);
    settings.engine_speed_scaled_copy = x87::loaded(engine_speed_scaled);
    if physics.split_tables().still {
        settings.spline_handbrake = 0;
        settings.spline_gear_changed = 0;
    }
    Ok(())
}
