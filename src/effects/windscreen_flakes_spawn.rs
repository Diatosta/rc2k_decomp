//! `effects::windscreen_flakes_spawn`: new windscreen flakes this frame, under x87 chop rounding
//! (restored at the end). A spawn rate worked out from the spawn angle, the shape tilt and the
//! flakes' `rate` is kept; unless it is below a limit, its whole part (held to 0x80) of
//! `effects::pick_windscreen_flake`s are made, and one more when bits 8 .. 23 of the flakes' random
//! (times 0xC5 plus 0x5D) are at most its fraction times a constant. The x87 run is plain Rust on
//! the x87 model (`math::x87_float`).

use crate::effects::windscreen_drop_vars_store::WindscreenDrops;
use crate::effects::windscreen_flakes::pick_windscreen_flake;
use crate::effects::windscreen_flakes_store::WindscreenFlakes;
use crate::errors::Refused;
use crate::math::x87;
use crate::race::owner_shared::RaceShared;

const MOST: i32 = 0x80;

/// The rate, compared (its status word goes to the shared FPU status cell).
fn rate(drops: &WindscreenDrops, fl: &WindscreenFlakes, effects: &crate::effects::owner::Effects) {
    rate_x87(
        drops,
        &effects.frame.kept_view.borrow(),
        &mut fl.timing.borrow_mut(),
        &fl.state.borrow(),
        &effects.setup.work,
        least_lean(effects),
    );
}

pub(super) fn windscreen_flakes_spawn(
    shared: &RaceShared,
    drops: &WindscreenDrops,
    fl: &WindscreenFlakes,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    let setup = &effects.setup;
    {
        {
            let mut timing = fl.timing.borrow_mut();
            timing.frames = timing.frames.wrapping_add(1);
        }
        if !crate::effects::spawn_gate::FLAKES.due(setup.clock.borrow().now) {
            return Ok(());
        }
        let old = x87::set_chop();
        rate(drops, fl, effects);
        let status = setup.work.borrow().fpu_status & crate::effects::work_store::COMPARE_BITS;
        setup.work.borrow_mut().fpu_status = status;
        if status != crate::effects::work_store::COMPARE_BELOW {
            let v = fl.timing.borrow().spawn_rate;
            let n = x87::to_int(v).min(MOST);
            for _ in 0..n.max(0) {
                pick_windscreen_flake(shared, fl)?;
            }
            let share = x87::fraction_times_to_int(v, fl.state.borrow().share_k);
            let s = fl
                .state
                .borrow()
                .spawn_random
                .wrapping_mul(0xC5)
                .wrapping_add(0x5D);
            fl.state.borrow_mut().spawn_random = s;
            if ((s >> 8) & 0xFFFF) as i32 <= share {
                pick_windscreen_flake(shared, fl)?;
            }
        }
        x87::set_control(old);
    }
    Ok(())
}

use crate::effects::view_vectors_store::KeptView;
use crate::effects::windscreen_drops_spawn::{least_lean, spawn_rate_of};
use crate::effects::windscreen_flakes_store::{WindscreenFlakeState, WindscreenFlakeTiming};
use crate::math::x87_float as bh;

/// `rate`'s arithmetic as plain Rust on the x87 model, in the same order; the glass leans at least
/// `least_lean`.
fn rate_x87(
    drops: &WindscreenDrops,
    kv: &KeptView,
    sti: &mut WindscreenFlakeTiming,
    ss: &WindscreenFlakeState,
    work: &std::cell::RefCell<crate::effects::work_store::MarksWork>,
    least_lean: f32,
) {
    let tilt = drops.tilt.borrow();
    let tilted = bh::ld(kv.first_angle) + bh::ld(tilt.tilt.max(least_lean));
    sti.spawn_rate = spawn_rate_of(
        tilted,
        bh::ld(sti.rate),
        bh::ld(tilt.point[2]),
        bh::ld(ss.rate_constants[0]),
    );
    crate::effects::plain::set_status(
        work,
        bh::compare(bh::ld(sti.spawn_rate), bh::ld(ss.rate_constants[1])),
    );
}

#[cfg(test)]
mod tests;
