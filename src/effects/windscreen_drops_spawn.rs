//! `effects::windscreen_drops_spawn`: new windscreen drops this frame, under x87 chop rounding
//! (restored at the end). A spawn rate worked out from the spawn angle, the shape tilt and the
//! drops' `rate` is kept; unless it is below a limit, its whole part (held to 0x80) of
//! `effects::pick_windscreen_drop`s are made, and one more when the effects' random's bits 8 .. 23
//! are at most its fraction times a constant.
//!
//! The x87 run is plain Rust on the x87 model (`math::x87_float`); the picks run under the same
//! rounding.

use crate::effects::windscreen_drop_vars_store::WindscreenDrops;
use crate::effects::windscreen_drops::pick_windscreen_drop;
use crate::errors::Refused;
use crate::math::x87;

const MOST: i32 = 0x80;

/// The least the glass leans back in the rain and the snow: an own model's may be upright
/// (`LEAST_LEAN_IN_RAIN`), the game's cars' stand as they are.
pub(super) fn least_lean(effects: &crate::effects::owner::Effects) -> f32 {
    if effects.kinds.own_model.get().is_some() {
        rc2k_core::race::car_windscreen::LEAST_LEAN_IN_RAIN
    } else {
        f32::NEG_INFINITY
    }
}

/// The rate, compared (its status word goes to the shared FPU status cell).
fn rate(drops: &WindscreenDrops, effects: &crate::effects::owner::Effects) {
    rate_x87(
        drops,
        &effects.frame.kept_view.borrow(),
        &effects.setup.work,
        least_lean(effects),
    );
}

pub(super) fn windscreen_drops_spawn(
    drops: &WindscreenDrops,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    let setup = &effects.setup;
    {
        {
            let mut state = drops.state.borrow_mut();
            state.frames = state.frames.wrapping_add(1);
        }
        if !crate::effects::spawn_gate::DROPS.due(setup.clock.borrow().now) {
            return Ok(());
        }
        let old = x87::set_chop();
        rate(drops, effects);
        let status = setup.work.borrow().fpu_status & crate::effects::work_store::COMPARE_BITS;
        setup.work.borrow_mut().fpu_status = status;
        if status != crate::effects::work_store::COMPARE_BELOW {
            let v = drops.state.borrow().spawn_rate;
            let n = x87::to_int(v).min(MOST);
            for _ in 0..n.max(0) {
                pick_windscreen_drop(drops, effects)?;
            }
            let share = x87::fraction_times_to_int(v, drops.hex.borrow().share_k);
            let s = setup.work.borrow_mut().draw_seed();
            if ((s >> 8) & 0xFFFF) as i32 <= share {
                pick_windscreen_drop(drops, effects)?;
            }
        }
        x87::set_control(old);
    }
    Ok(())
}

use crate::effects::view_vectors_store::KeptView;
use crate::math::x87_float as bh;

/// How fast drops (or flakes) spawn: the rate times the tilted angle's sine (stored as a float),
/// plus the rate times the tilt point's depth, negated, times the cosine and `constant`.
pub(super) fn spawn_rate_of(
    tilted: bh::X,
    rate: bh::X,
    point_depth: bh::X,
    constant: bh::X,
) -> f32 {
    let by_sine = bh::stf(tilted.sin() * rate);
    bh::stf(-(rate * point_depth) * tilted.cos() * constant + bh::ld(by_sine))
}

/// `rate`'s arithmetic as plain Rust on the x87 model, in the same order; the glass leans at least
/// `least_lean`.
fn rate_x87(
    drops: &WindscreenDrops,
    kv: &KeptView,
    work: &std::cell::RefCell<crate::effects::work_store::MarksWork>,
    least_lean: f32,
) {
    let tilt = drops.tilt.borrow();
    let tilted = bh::ld(kv.first_angle) + bh::ld(tilt.tilt.max(least_lean));
    let spawn_k = drops.hex.borrow().spawn_k;
    let mut state = drops.state.borrow_mut();
    state.spawn_rate = spawn_rate_of(
        tilted,
        bh::ld(state.rate),
        bh::ld(tilt.point[2]),
        bh::ld(spawn_k[0]),
    );
    crate::effects::plain::set_status(
        work,
        bh::compare(bh::ld(state.spawn_rate), bh::ld(spawn_k[1])),
    );
}

#[cfg(test)]
mod reference_vectors {
    use crate::effects::asm_layout::with_laid;
    use crate::effects::asm_test::Kind::*;

    use crate::effects::asm_test::{Op, Spec, recorded_writes};

    use crate::effects::typed_sync::{overlay_laid, with_overlays};
    use crate::effects::view_vectors_store::KeptView;

    #[test]
    fn rate_x87_matches() {
        const SPEC: Spec = Spec {
            operands: &[
                Op::RaceBlock {
                    reads: &[],
                    writes: &[(0x31C814, Status)],
                },
                Op::Base {
                    lo: 0x42F6,
                    hi: 0xC9402,
                    reads: &[
                        (0x42FE, F32),
                        (0xACC83, F32),
                        (0xACCA7, F32),
                        (0xAF7E8, F32),
                        (0xAF7EC, F32),
                        (0xC936A, F32),
                        (0xC936E, F32),
                    ],
                    writes: &[(0xAF7EC, F32)],
                },
            ],
            sincos: true,
        };
        recorded_writes("effects.windscreen_drops_spawn.rate_x87", &SPEC, |b| {
            with_laid::<std::cell::RefCell<KeptView>, _>(b[1], |kv| {
                with_overlays(
                    b[1],
                    &[
                        overlay_laid(&crate::test_support::own::effects().windscreen_drops.tilt),
                        overlay_laid(&crate::test_support::own::effects().windscreen_drops.state),
                        overlay_laid(&crate::test_support::own::effects().windscreen_drops.hex),
                    ],
                    || {
                        super::rate_x87(
                            &crate::test_support::own::effects().windscreen_drops,
                            &kv.borrow(),
                            &crate::test_support::own::effects().setup.work,
                            f32::NEG_INFINITY,
                        );
                    },
                );
            });
        });
    }
}
