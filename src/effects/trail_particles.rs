//! `effects::trail_particles`: eight kind-4 entries of the effects' particle ring (taken from the
//! ring's first free entry while the used count is not 0xFFF), started along the way the particle
//! came: each place is the particle's place moved a random share toward its last place, its motion
//! the (last - place) and the particle's own motion times the trail's factors, moved by
//! `effects::jitter_point`; size from the particle's motion y, life 300.
//!
//! Refuses a null particle or ring entry (when an entry is to be taken). The entries are worked on
//! in place under one lock of the ring.

use crate::effects::blocks::slot;
use crate::effects::blocks_store::ParticleKind;
use crate::effects::jitter_point::jitter_point;
use crate::effects::particles_store::Particles;
use crate::effects::ring_store::Ring;
use crate::errors::{BadInput, Refused};
use crate::math::matrix3::{extended, rounded};
use crate::math::x87;
use crate::math::x87_float as bh;
use crate::race::owner_frame::Frame;

const FULL: u32 = 0xFFF;
const COUNT: u32 = 8;
/// The three axes (x, y, z); axis `n`'s two factors are `PARTICLE_TUNING.trail_axes[2 n]` and
/// `[2 n + 1]`.
const AXES: [usize; 3] = [0, 1, 2];
const LIFE: u32 = 300;

/// `p` is the particle it trails.
pub(super) fn trail_particles(
    frame: &Frame,
    particles: &Particles,
    ring: &Ring,
    p: u32,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    {
        particles.ring.with(|list| -> Result<(), BadInput> {
            for _ in 0..COUNT {
                let used: u32 = ring.pool.used.get();
                if used == FULL {
                    continue;
                }
                let e = list[slot(list, ring.pool.free.get())?].before;
                ring.pool.free.set(e);
                ring.pool.used.set(used.wrapping_add(1));
                let taken = slot(list, e)?;
                list[taken].kind = ParticleKind::Trail as u32;
                let s = effects.setup.work.borrow_mut().draw_seed();
                let k1 = effects.frame.draw_work.borrow().uv_k;
                let k2 = effects.kinds.particle_tuning.trail_random_k;
                ring.pool.burst_radius.set(bh::stf(
                    bh::int((s & 0xFFFF) as i32) * bh::ld(k1) * bh::ld(k2),
                ));
                let radius = ring.pool.burst_radius.get();
                let trailed = slot(list, p)?;
                for axis in AXES {
                    let toward = x87::toward(
                        list[trailed].place(axis),
                        list[trailed].last_place(axis),
                        radius,
                    )
                    .to_bits();
                    list[taken].set_place(axis, toward);
                }
                for axis in AXES {
                    let tuning = &effects.kinds.particle_tuning;
                    let motion = bh::st(
                        (bh::ld(list[trailed].last_place(axis))
                            - bh::ld(list[trailed].place(axis)))
                            * bh::ld(tuning.trail_axes[2 * axis])
                            + bh::ld(list[trailed].motion(axis))
                                * bh::ld(tuning.trail_axes[2 * axis + 1]),
                    );
                    list[taken].set_motion(axis, motion);
                }
                let own = &list[taken];
                let (moved, _) = jitter_point(
                    [
                        extended(effects.kinds.particle_tuning.trail_spread),
                        extended(own.motion_z),
                        extended(own.motion_y),
                        extended(own.motion_x),
                    ],
                    effects,
                );
                let q = &mut list[taken];
                q.motion_z = rounded(moved[0]);
                q.motion_y = rounded(moved[1]);
                q.motion_x = rounded(moved[2]);
                let [a, b] = effects.kinds.particle_tuning.trail_size_k;
                let size = x87::times_plus_to_int(a, list[trailed].motion_y, b) as u32;
                let colour_step =
                    x87::over_int(effects.kinds.particle_tuning.trail_life_k, LIFE as i32)
                        .to_bits();
                let ground = x87::loaded(frame.view_kept.borrow().view_place[13]).to_bits();
                let q = &mut list[taken];
                q.size = size;
                q.colour = 0xFF00_0000;
                q.life = LIFE;
                q.colour_step = colour_step;
                q.ground = ground;
            }
            Ok(())
        })??;
    }
    Ok(())
}
