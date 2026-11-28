//! `effects::run_ring`: the emitters' ring's frame. Each entry from the ring's cursor along its
//! links is stepped by its kind: the life runs down by the frame's ticks (dead when it borrows, or
//! below the ground), kinds are drawn as cell or subcell sprites when the settings' flag for the
//! entry's car is set, then the angle, place, motion, dampings, size and alpha are advanced (kinds
//! differ in their gains and in how the size is pulled toward the object). A dead entry is moved to
//! just before the cursor.
//!
//! The longer x87 runs are plain Rust on the x87 model (`math::x87_float`), over the entries and
//! the game's variables. Refuses, before anything, null settings, a null entry or link on the way,
//! a null object where one is read, and the draws' own refusals for an entry that may be drawn.

use crate::effects::emitters::matrix_float;
use crate::effects::entry_kind;
use crate::effects::mask_store::Masks;
use crate::effects::ring_entries::walk_ring_copies;
use crate::effects::ring_store::Ring;
use crate::effects::ring_store::RingWork;
use crate::effects::ring_store::{Entry, RingKinds};
use crate::effects::setup_store::MarksClock;
use crate::effects::tuning_store::MarksFloats;
use crate::errors::{BadInput, Refused};
use crate::math::matrix3::extended;
use crate::math::x87;
use crate::race::effects_settings_store::{CarEffects, EffectsSettings};

/// The settings' flag for a ring entry's tag (its `emitter_tag`, a car's number times the car
/// record's length, as `cars_particles` makes it): that car's `streaks_on`.
fn entry_flag(marks: &EffectsSettings, tag: u32) -> Result<u32, BadInput> {
    let record = crate::race::effects_settings_store::CAR_LEN as u32;
    if !tag.is_multiple_of(record) {
        return Err(BadInput("a ring entry's tag that is no car's"));
    }
    marks
        .cars
        .get((tag / record) as usize)
        .map(|car| car.streaks_on)
        .ok_or(BadInput("a ring entry's tag past the cars"))
}

fn k(cell: &f32) -> u32 {
    cell.to_bits()
}

/// The car a ring entry is on (its `car`, a `effects_settings_store::car_handle`).
fn entry_car(
    en: &Entry,
    effects: &crate::effects::owner::Effects,
) -> Result<std::cell::Ref<'static, CarEffects>, Refused> {
    effects
        .car_record(en.car)
        .ok_or_else(|| BadInput("a ring entry without its car").into())
}

/// The place less the object's (the translation of the whole matrix) into `RingWork.away[0]` ..,
/// turned by the object's matrix (`m`), |x| and |z| rounded into `RingWork.extent[0]` / `RingWork.extent[1]`.
fn box_(ring: &Ring, en: &Entry, whole: &[f32; 16], car: &CarEffects) {
    box_x87(
        en,
        &mut ring.work.borrow_mut(),
        &whole.map(f32::to_bits),
        car,
    );
}

/// The car's whole matrix (its block's); refused when there is none.
fn whole_of(
    car: &CarEffects,
    effects: &crate::effects::owner::Effects,
) -> Result<[f32; 16], BadInput> {
    effects
        .car_parts()
        .ok()
        .and_then(|blocks| blocks.of(car.whole_block).map(|b| b.whole_matrix))
        .ok_or(BadInput("a ring entry without its object"))
}

/// That way made one long (`MarksFloats.one` over its length), dotted with the object's `motion`
/// into `RingWork.facing`.
fn facing(ring: &Ring, car: &CarEffects, effects: &crate::effects::owner::Effects) {
    facing_x87(car, &effects.setup.floats, &mut ring.work.borrow_mut());
}

/// The place less the object's into `RingWork.away[0]` .., its length (kept, 80 bits, at `l`)
/// less a constant into `RingWork.near`.
fn pull_length(ring: &Ring, en: &Entry, whole: &[f32; 16], length: &mut [u8; 10]) {
    pull_length_x87(
        en,
        &whole.map(f32::to_bits),
        length,
        &mut ring.work.borrow_mut(),
        &ring.kinds,
    );
}

/// The way made one long by the kept length, the object's `motion` over its `pace`, minus their dot
/// into `RingWork.facing`.
fn pull_facing(
    ring: &Ring,
    car: &CarEffects,
    length: &[u8; 10],
    effects: &crate::effects::owner::Effects,
) {
    pull_facing_x87(
        car,
        length,
        &effects.setup.floats,
        &mut ring.work.borrow_mut(),
    );
}

/// The entry's `size_factor` pulled toward `MarksFloats.fixed_16_scale` (rounded into
/// `RingWork.whole`).
fn pull_strength(
    ring: &Ring,
    en: &mut Entry,
    car: &CarEffects,
    effects: &crate::effects::owner::Effects,
) {
    let setup = &effects.setup;
    pull_strength_x87(
        en,
        car,
        &setup.clock.borrow(),
        &setup.floats,
        &mut ring.work.borrow_mut(),
        &ring.kinds,
    );
}

/// The place turned by the object's matrix (`m`), |x| and |z| into `RingWork.extent[0]` /
/// `RingWork.extent[1]`.
fn box_place(ring: &Ring, en: &Entry, car: &CarEffects) {
    box_place_x87(en, &mut ring.work.borrow_mut(), car);
}

/// The kinds' constants: (the y gain, the three dampings, the size's rate).
struct Kind<'a> {
    gain: Option<&'a f32>,
    damp: [&'a f32; 3],
    pull: Option<&'a f32>,
}

impl<'a> Kind<'a> {
    /// The size's rate (the kinds that pull the size have one); refused for one that has none.
    fn pull(&self) -> Result<&'a f32, BadInput> {
        self.pull
            .ok_or(BadInput("a ring kind that pulls the size without a rate"))
    }

    /// The y gain (the kinds that gain have one; as `pull`).
    fn gain(&self) -> Result<&'a f32, BadInput> {
        self.gain
            .ok_or(BadInput("a ring kind that gains without a gain"))
    }
}

fn k6(rk: &RingKinds) -> Kind<'_> {
    Kind {
        gain: None,
        damp: [&rk.k6_damp[0], &rk.k6_damp[1], &rk.k6_damp[2]],
        pull: Some(&rk.k6_pull),
    }
}
fn k15(rk: &RingKinds) -> Kind<'_> {
    Kind {
        gain: None,
        damp: [&rk.k15_damp[0], &rk.k15_damp[1], &rk.k15_damp[2]],
        pull: Some(&rk.k15_pull),
    }
}
fn k1(rk: &RingKinds) -> Kind<'_> {
    Kind {
        gain: None,
        damp: [&rk.k1_damp[0], &rk.k1_damp[1], &rk.k1_damp[2]],
        pull: Some(&rk.k1_pull),
    }
}
fn kd(rk: &RingKinds) -> Kind<'_> {
    Kind {
        gain: Some(&rk.kd_gain),
        damp: [&rk.kd_damp[0], &rk.kd_damp[1], &rk.kd_damp[2]],
        pull: Some(&rk.kd_pull),
    }
}
fn k13(rk: &RingKinds) -> Kind<'_> {
    Kind {
        gain: Some(&rk.k13_gain),
        damp: [&rk.k13_damp[0], &rk.k13_damp[1], &rk.k13_damp[2]],
        pull: None,
    }
}
fn k16(rk: &RingKinds) -> Kind<'_> {
    Kind {
        gain: Some(&rk.k16_gain),
        damp: [&rk.k16_damp[0], &rk.k16_damp[1], &rk.k16_damp[2]],
        pull: None,
    }
}

/// The life and the ground: whether the entry dies.
fn aged(
    en: &mut Entry,
    ground: bool,
    effects: &crate::effects::owner::Effects,
) -> Result<bool, Refused> {
    Ok({
        let t: u32 = effects.setup.clock.borrow().frame_ticks;
        let life = en.life;
        en.life = life.wrapping_sub(t);
        if life < t {
            return Ok(true);
        }
        ground && x87::compare_status(en.place[1], en.ground_y) == x87::C0
    })
}

/// The place on the object's (unrounded sums).
fn on_object(
    en: &Entry,
    effects: &crate::effects::owner::Effects,
) -> Result<[[u8; 10]; 3], Refused> {
    Ok({
        let m = &entry_car(en, effects)?.whole(&*effects.car_parts()?)?;
        [
            x87::add_80(en.place[0], matrix_float(m, 0x30)?),
            x87::add_80(en.place[1], matrix_float(m, 0x34)?),
            x87::add_80(en.place[2], matrix_float(m, 0x38)?),
        ]
    })
}

fn at_place(en: &Entry) -> Result<[[u8; 10]; 3], Refused> {
    Ok({
        [
            extended(en.place[0]),
            extended(en.place[1]),
            extended(en.place[2]),
        ]
    })
}

/// The settings' flag for the entry.
fn shown(effects: &crate::effects::owner::Effects, en: &Entry) -> Result<bool, Refused> {
    let marks = effects.settings()?;
    Ok(entry_flag(&marks, en.emitter_tag)? != 0)
}

/// The alpha (top byte) as a whole number (through `RingWork.whole`).
fn whole_alpha(ring: &Ring, en: &Entry) -> Result<u32, Refused> {
    Ok({
        let a = x87::to_int(en.alpha);
        ring.work.borrow_mut().whole = a as u32;
        (a as u32) << 24
    })
}

/// The size as a whole number (through `RingWork.whole`).
fn whole(ring: &Ring, v: i32) -> u32 {
    ring.work.borrow_mut().whole = v as u32;
    v as u32
}

/// The angle on and the place moved.
fn spin_and_move(
    en: &mut Entry,
    spin: bool,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    let setup = &effects.setup;
    {
        let t: i32 = setup.clock.borrow().frame_ticks as i32;
        if spin {
            let turn =
                x87::int_times_to_int(en.angle_rate as i32, setup.clock.borrow().ticks_scaled)
                    as u32;
            en.angle = en.angle.wrapping_add(turn) & 0xFFF;
        }
        for axis in 0..3 {
            // The place plus the motion times the ticks.
            en.place[axis] = x87::plus_times_int(en.place[axis], en.motion[axis], t);
        }
    }
    Ok(())
}

fn gain_y(
    en: &mut Entry,
    k_addr: &f32,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    {
        let t: i32 = effects.setup.clock.borrow().frame_ticks as i32;
        en.motion[1] = x87::plus_times_int(en.motion[1], k(k_addr), t);
    }
    Ok(())
}

/// The three dampings (a part that changes sign stops at 0).
fn damp3(
    ring: &Ring,
    en: &mut Entry,
    ks: [&f32; 3],
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    {
        let t: i32 = effects.setup.clock.borrow().frame_ticks as i32;
        for (axis, kk) in ks.into_iter().enumerate() {
            let old = en.motion[axis];
            ring.work.borrow_mut().whole = old.to_bits();
            let new = f32::from_bits(bh::st(
                bh::ld(old) - bh::ld(old) * bh::ld(k(kk)) * bh::int(t),
            ));
            en.motion[axis] = new;
            if (old.to_bits() ^ new.to_bits()) & 0x8000_0000 != 0 {
                en.motion[axis] = 0.0;
            }
        }
    }
    Ok(())
}

/// The size pulled toward `size_goal`.
fn pull_size(
    ring: &Ring,
    en: &mut Entry,
    k_addr: &f32,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    {
        let t: i32 = effects.setup.clock.borrow().frame_ticks as i32;
        let (w, f) = x87::approach(en.size_goal as i32, en.size, k(k_addr), t);
        ring.work.borrow_mut().whole = w as u32;
        en.size = f.to_bits();
        if w > en.size_goal as i32 {
            en.size = x87::from_int(en.size_goal as i32).to_bits();
        }
    }
    Ok(())
}

fn fade(en: &mut Entry, effects: &crate::effects::owner::Effects) -> Result<(), Refused> {
    {
        let t: i32 = effects.setup.clock.borrow().frame_ticks as i32;
        en.alpha = bh::st(bh::ld(en.alpha) - bh::ld(en.alpha_fade.to_bits()) * bh::int(t));
    }
    Ok(())
}

/// The box test of kinds 6 and 0x15: whether the size is pulled.
fn outside_and_away(
    ring: &Ring,
    en: &Entry,
    effects: &crate::effects::owner::Effects,
) -> Result<bool, Refused> {
    Ok({
        let car = entry_car(en, effects)?;
        box_(ring, en, &whole_of(&car, effects)?, &car);
        let outside = (en.box_limit[0] as i32) < (ring.work.borrow().extent[0] as i32)
            || (en.box_limit[1] as i32) < (ring.work.borrow().extent[1] as i32);
        if !outside {
            return Ok(false);
        }
        facing(ring, &car, effects);
        crate::math::x87::bits_at_or_below(ring.work.borrow().facing, 0.0)
    })
}

/// What a draw shows: the (sub)cell, its turn, alpha and size.
struct Sprite {
    cell: u32,
    angle: u32,
    alpha: u32,
    size: u32,
}

/// The draws: 1 `draw_cell_sprite`, 2 its twin (the same Rust version), 3
/// `draw_subcell_sprite`; `cell` is the (sub)cell, `size` the size.
#[allow(
    clippy::too_many_arguments,
    reason = "the original's registers, the effects' groups and the owners"
)]
fn draw(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    masks: &Masks,
    ring: &Ring,
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
    place: u32,
    sprite: Sprite,
    e: u32,
    p: [[u8; 10]; 3],
    view: crate::effects::run_frame::EffectsView<'_>,
) -> Result<(), Refused> {
    use crate::effects::{draw_cell_sprite, draw_subcell_sprite};
    let Sprite {
        cell,
        angle,
        alpha,
        size,
    } = sprite;
    {
        match place {
            3 => draw_subcell_sprite::draw_subcell_sprite(
                buffer, masks, ring, scene, effects, cell, size, e, p, view,
            ),
            _ => draw_cell_sprite::draw_cell_sprite(
                buffer, masks, ring, scene, effects, cell, angle, alpha, size, e, p, view,
            ),
        }
    }
}

/// Kinds 5 and 0xB (draw 1 or 2; their y gain, size and alpha gains): whether it dies.
#[allow(
    clippy::too_many_arguments,
    reason = "the effects' groups, the owners and the view's fog"
)]
fn drift_kind(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    masks: &Masks,
    ring: &Ring,
    e: u32,
    en: &mut Entry,
    place: u32,
    ks: [&f32; 3],
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
    view: crate::effects::run_frame::EffectsView<'_>,
) -> Result<bool, Refused> {
    {
        if aged(en, true, effects)? {
            return Ok(true);
        }
        if shown(effects, en)? {
            let p = on_object(en, effects)?;
            let [cell, angle, alpha, size] = [en.cell, en.angle, en.alpha, en.size];
            draw(
                buffer,
                masks,
                ring,
                scene,
                effects,
                place,
                Sprite {
                    cell,
                    angle,
                    alpha,
                    size,
                },
                e,
                p,
                view,
            )?;
        }
        spin_and_move(en, true, effects)?;
        gain_y(en, ks[0], effects)?;
        let t: i32 = effects.setup.clock.borrow().frame_ticks as i32;
        en.size = bh::to_int(bh::ld(k(ks[1])) * bh::int(t) + bh::int(en.size as i32)) as u32;
        en.alpha = x87::int_times_int_plus_int(k(ks[2]) as i32, t, en.alpha as i32) as u32;
    }
    Ok(false)
}

/// Kinds 6, 0x15, 1, 0xD, 0x13, 0x16 (draw 1): whether it dies.
#[allow(
    clippy::too_many_arguments,
    reason = "the effects' groups, the owners and the view's fog"
)]
fn fading_kind(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    masks: &Masks,
    ring: &Ring,
    e: u32,
    en: &mut Entry,
    kind: u32,
    c: &Kind<'_>,
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
    view: crate::effects::run_frame::EffectsView<'_>,
) -> Result<bool, Refused> {
    {
        if aged(en, true, effects)? {
            return Ok(true);
        }
        if (en.alpha as i32) < 0 {
            en.alpha = 0;
        }
        if shown(effects, en)? {
            let p = if kind == entry_kind::EXHAUST_SMOKE {
                on_object(en, effects)?
            } else {
                at_place(en)?
            };
            let [cell, angle] = [en.cell, en.angle];
            let alpha = whole_alpha(ring, en)?;
            let size = if kind == entry_kind::ROLLING_DUST {
                bh::to_int(
                    bh::ld(en.size) + bh::ld(en.size_factor) * bh::ld(k(&ring.kinds.k1_size)),
                )
            } else {
                x87::to_int(en.size)
            };
            let size = whole(ring, size);
            draw(
                buffer,
                masks,
                ring,
                scene,
                effects,
                1,
                Sprite {
                    cell,
                    angle,
                    alpha,
                    size,
                },
                e,
                p,
                view,
            )?;
        }
        spin_and_move(en, true, effects)?;
        if c.gain.is_some() && kind == entry_kind::EXHAUST_SMOKE {
            gain_y(en, c.gain()?, effects)?;
        }
        damp3(ring, en, c.damp, effects)?;
        match kind {
            entry_kind::WHEEL_DUST_CLOUD | entry_kind::ROLLING_RATED => {
                if outside_and_away(ring, en, effects)? {
                    pull_size(ring, en, c.pull()?, effects)?;
                }
                fade(en, effects)?;
            }
            entry_kind::ROLLING_DUST => {
                pull_size(ring, en, c.pull()?, effects)?;
                fade(en, effects)?;
                pull_toward(ring, en, effects)?;
            }
            entry_kind::EXHAUST_SMOKE => {
                pull_size(ring, en, c.pull()?, effects)?;
                fade(en, effects)?;
            }
            _ => {
                fade(en, effects)?;
                let t: i32 = effects.setup.clock.borrow().frame_ticks as i32;
                en.size = x87::plus_times_int(en.size, k(c.gain()?), t).to_bits();
            }
        }
    }
    Ok(false)
}

/// Kind 1's pull of its `size_factor` when near and facing.
fn pull_toward(
    ring: &Ring,
    en: &mut Entry,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    let setup = &effects.setup;
    {
        let car = entry_car(en, effects)?;
        let mut length = [0u8; 10];
        pull_length(ring, en, &whole_of(&car, effects)?, &mut length);
        if ring.work.borrow().near.is_sign_negative() {
            return Ok(());
        }
        pull_facing(ring, &car, &length, effects);
        if crate::math::x87::bits_at_or_below(ring.work.borrow().facing, 0.0) {
            return Ok(());
        }
        pull_strength(ring, en, &car, effects);
        if (ring.work.borrow().whole as i32) > (setup.floats.pull_limit) {
            en.size_factor = x87::loaded(setup.floats.fixed_16_scale);
        }
    }
    Ok(())
}

/// Kinds 0x10, 0x11 (draw 3): boxed, no ground test of their own first. Whether it dies.
#[allow(
    clippy::too_many_arguments,
    reason = "the effects' groups, the owners and the view's fog"
)]
fn boxed_kind(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    masks: &Masks,
    ring: &Ring,
    e: u32,
    en: &mut Entry,
    gain: &f32,
    both: bool,
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
    view: crate::effects::run_frame::EffectsView<'_>,
) -> Result<bool, Refused> {
    if aged(en, true, effects)? {
        return Ok(true);
    }
    spin_and_move(en, false, effects)?;
    gain_y(en, gain, effects)?;
    if shown(effects, en)? {
        let p = on_object(en, effects)?;
        let size = en.size;
        let f = bh::to_int(
            bh::int(en.life as i32)
                * bh::ld(effects.setup.floats.twentieth)
                * bh::ld(en.cell_rate.to_bits()),
        );
        ring.work.borrow_mut().whole = f as u32;
        let subcell = ((f as u32) & 3).wrapping_add(en.cell);
        draw(
            buffer,
            masks,
            ring,
            scene,
            effects,
            3,
            Sprite {
                cell: subcell,
                angle: 0,
                alpha: 0,
                size,
            },
            e,
            p,
            view,
        )?;
    }
    let car = entry_car(en, effects)?;
    box_place(ring, en, &car);
    let mut outside = (en.box_limit[0] as i32) < (ring.work.borrow().extent[0] as i32);
    if !outside && both {
        outside = (en.box_limit[1] as i32) < (ring.work.borrow().extent[1] as i32);
    }
    if !outside && x87::compare_status(en.place[1], ring.work.borrow().top) == 0 {
        return Ok(true);
    }
    Ok(x87::compare_status(en.place[1], en.ground_y) == x87::C0)
}

pub(super) fn run_ring(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    masks: &Masks,
    ring: &Ring,
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
    view: crate::effects::run_frame::EffectsView<'_>,
) -> Result<(), Refused> {
    if effects.settings().is_err() {
        return Err(BadInput("no marks settings").into());
    }
    walk_ring_copies(ring, |e, en| {
        Ok(match en.kind {
            entry_kind::SLIP_SPRAY => drift_kind(
                buffer,
                masks,
                ring,
                e,
                en,
                1,
                [
                    &ring.kinds.drift5[0],
                    &ring.kinds.drift5[1],
                    &ring.kinds.drift5[2],
                ],
                scene,
                effects,
                view,
            )?,
            entry_kind::SLIP_SNOW_CLOUD => drift_kind(
                buffer,
                masks,
                ring,
                e,
                en,
                2,
                [
                    &ring.kinds.drift_b[0],
                    &ring.kinds.drift_b[1],
                    &ring.kinds.drift_b[2],
                ],
                scene,
                effects,
                view,
            )?,
            entry_kind::WHEEL_DUST_CLOUD => fading_kind(
                buffer,
                masks,
                ring,
                e,
                en,
                entry_kind::WHEEL_DUST_CLOUD,
                &k6(&ring.kinds),
                scene,
                effects,
                view,
            )?,
            entry_kind::ROLLING_RATED => fading_kind(
                buffer,
                masks,
                ring,
                e,
                en,
                entry_kind::ROLLING_RATED,
                &k15(&ring.kinds),
                scene,
                effects,
                view,
            )?,
            entry_kind::ROLLING_DUST => fading_kind(
                buffer,
                masks,
                ring,
                e,
                en,
                entry_kind::ROLLING_DUST,
                &k1(&ring.kinds),
                scene,
                effects,
                view,
            )?,
            entry_kind::EXHAUST_SMOKE => fading_kind(
                buffer,
                masks,
                ring,
                e,
                en,
                entry_kind::EXHAUST_SMOKE,
                &kd(&ring.kinds),
                scene,
                effects,
                view,
            )?,
            entry_kind::TWIN_FIRST => fading_kind(
                buffer,
                masks,
                ring,
                e,
                en,
                entry_kind::TWIN_FIRST,
                &k13(&ring.kinds),
                scene,
                effects,
                view,
            )?,
            entry_kind::TWIN_SECOND => fading_kind(
                buffer,
                masks,
                ring,
                e,
                en,
                entry_kind::TWIN_SECOND,
                &k16(&ring.kinds),
                scene,
                effects,
                view,
            )?,
            entry_kind::GRIT_BURST_SECOND => boxed_kind(
                buffer,
                masks,
                ring,
                e,
                en,
                &ring.kinds.k10_gain,
                true,
                scene,
                effects,
                view,
            )?,
            entry_kind::GRIT_BURST_FIRST => boxed_kind(
                buffer,
                masks,
                ring,
                e,
                en,
                &ring.kinds.k11_gain,
                false,
                scene,
                effects,
                view,
            )?,
            _ => false,
        })
    })
}

use crate::effects::plain::ldi_word;
use crate::math::x87_float as bh;

/// The car's 3 x 3 turning matrix (the record's `matrix`, 4 floats a row): cell `n`.
fn turn(car: &CarEffects, n: usize) -> bh::X {
    bh::ld(car.matrix[n])
}

/// The ring entry's place less the car's place (words 12 to 14 of `whole`), kept in `w.away`.
fn set_away(en: &Entry, w: &mut RingWork, whole: &[u32; 16]) {
    for k in 0..3 {
        w.away[k] = bh::stf(bh::ld(en.place[k]) - bh::ld(whole[12 + k]));
    }
}

/// How far the point `p` reaches along the car's first and third turning columns, each as a
/// whole number of its magnitude (the second column's result is never used).
fn extent_of(car: &CarEffects, p: [bh::X; 3]) -> [u32; 2] {
    let [x, y, z] = p;
    let first = turn(car, 0) * x + (turn(car, 4) * y + turn(car, 8) * z);
    let third = x * turn(car, 2) + (z * turn(car, 10) + y * turn(car, 6));
    [first, third].map(|part| bh::to_int(part.abs()) as u32)
}

/// `box_`'s arithmetic as plain Rust on the x87 model, in the same order.
fn box_x87(en: &Entry, w: &mut RingWork, whole: &[u32; 16], car: &CarEffects) {
    set_away(en, w, whole);
    w.extent = extent_of(car, w.away.map(bh::ld));
}

/// `facing`'s arithmetic as plain Rust on the x87 model, in the same order.
fn facing_x87(car: &CarEffects, f: &MarksFloats, w: &mut RingWork) {
    let length = bh::X::length_of(w.away.map(bh::ld));
    let inverse = bh::ld(f.one) / length;
    for away in &mut w.away {
        *away = bh::stf(bh::ld(*away) * inverse);
    }
    w.facing = bh::stf(bh::dot3(w.away.map(bh::ld), car.motion.map(bh::ld)));
}

/// `pull_length`'s arithmetic as plain Rust on the x87 model, in the same order.
/// `rk` the ring kinds' constants (`RingKinds`).
fn pull_length_x87(
    en: &Entry,
    whole: &[u32; 16],
    l: &mut [u8; 10],
    w: &mut RingWork,
    rk: &RingKinds,
) {
    set_away(en, w, whole);
    let length = bh::X::length_of(w.away.map(bh::ld));
    w.near = bh::stf(length - bh::ld(rk.near_less));
    *l = bh::f80(length);
}

/// `pull_facing`'s arithmetic as plain Rust on the x87 model, in the same order.
fn pull_facing_x87(car: &CarEffects, l: &[u8; 10], f: &MarksFloats, w: &mut RingWork) {
    let inverse = bh::ld(f.one) / bh::from_f80(*l);
    for away in &mut w.away {
        *away = bh::stf(bh::ld(*away) * inverse);
    }
    let inverse_pace = bh::ld(f.one) / ldi_word(car.pace);
    for k in 0..3 {
        w.turned[k] = bh::stf(bh::ld(car.motion[k]) * inverse_pace);
    }
    w.facing = bh::stf(-bh::dot3(w.away.map(bh::ld), w.turned.map(bh::ld)));
}

/// `pull_strength`'s arithmetic as plain Rust on the x87 model, in the same order.
/// `rk` the ring kinds' constants (`RingKinds`).
fn pull_strength_x87(
    en: &mut Entry,
    car: &CarEffects,
    c: &MarksClock,
    f: &MarksFloats,
    w: &mut RingWork,
    rk: &RingKinds,
) {
    let nearness = ldi_word(car.pace) * bh::ld(rk.near_scale) + bh::ld(f.one);
    let closeness = bh::ld(f.one) - bh::ld(f.one) / nearness;
    w.whole = bh::st(closeness);
    let remaining = bh::ld(f.fixed_16_scale) - bh::ld(en.size_factor);
    let rate = bh::ld(rk.near_rate) * bh::ld(w.whole);
    let grown = remaining * rate * bh::int(c.frame_ticks as i32) + bh::ld(en.size_factor);
    w.whole = bh::to_int(grown) as u32;
    en.size_factor = <f32 as bh::Stored>::stored(grown);
}

/// `box_place`'s arithmetic as plain Rust on the x87 model, in the same order.
fn box_place_x87(en: &Entry, w: &mut RingWork, car: &CarEffects) {
    w.extent = extent_of(car, en.place.map(bh::ld));
}

#[cfg(test)]
mod tests;
