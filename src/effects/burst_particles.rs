//! `effects::burst_particles`: up to 0x100 entries of the effects' ring started at the place of the
//! record (its three place coordinates), each in a random direction on a sphere of a random radius:
//! a burst flag is set; the radius (the effects' random's low word times a constant, plus a base,
//! times a scale) is kept, and so are a kind ((its low 3 bits) times 0x400) and ((its bit 16) + 8);
//! then each entry taken from the ring's first free one (its link to the next, while the used count
//! is not 0xFFF): the kind the first kept value, the colours' place the second, the place, the
//! motion a direction by two angles of the next random (the sine and cosine tables) times the
//! radius with the lift 0, the size 0x10000, the colour 0xFF000000, the life 3000 and the colour's
//! step the life factor / 3000.
//!
//! Refuses a null record or ring entry (when an entry is to be taken). The entries are worked on
//! in place under one lock of the ring.

use crate::effects::blocks::slot;
use crate::effects::particles_store::Particles;
use crate::effects::ring_store::Ring;
use crate::errors::{BadInput, Refused};
use crate::math::x87;
use crate::math::x87_float as bh;
use crate::sound::owner::Sound;

const ENTRIES: u32 = 0x100;
const FULL: u32 = 0xFFF;
const LIFE: u32 = 0xBB8;

/// `record` is the particle it bursts from.
pub(super) fn burst_particles(
    engine_tables: crate::math::engine_tables::EngineTablesRef,
    particles: &Particles,
    ring: &Ring,
    record: u32,
    effects: &crate::effects::owner::Effects,
    sound: &Sound,
) -> Result<(), Refused> {
    {
        sound.race.stage.get().borrow_mut().random[1] = true;
        let s = effects.setup.work.borrow_mut().draw_seed();
        let r = s & 0xFFFF;
        let m = effects.frame.draw_work.borrow().uv_k;
        let [c, k] = effects.kinds.particle_tuning.burst_scale;
        let radius = bh::stf((bh::int(r as i32) * bh::ld(m) + bh::ld(c)) * bh::ld(k));
        ring.pool.burst_radius.set(radius);
        ring.pool.kind.set((s & 7) * 0x400);
        ring.pool.nine.set((s.rotate_right(16) & 1) + 8);
        let sine = |n: u32| crate::math::engine_tables::sine(engine_tables, n as usize);
        let cosine = |n: u32| crate::math::engine_tables::cosine(engine_tables, n as usize);
        particles.ring.with(|list| -> Result<(), BadInput> {
            for _ in 0..ENTRIES {
                let used: u32 = ring.pool.used.get();
                if used == FULL {
                    continue;
                }
                let e = list[slot(list, ring.pool.free.get())?].before;
                ring.pool.free.set(e);
                ring.pool.used.set(used.wrapping_add(1));
                let taken = slot(list, e)?;
                list[taken].kind = ring.pool.nine.get();
                list[taken].colours_place = ring.pool.kind.get();
                let source = slot(list, record)?;
                for axis in 0..3 {
                    let from = x87::loaded(list[source].place(axis)).to_bits();
                    list[taken].set_place(axis, from);
                }
                let s = effects.setup.work.borrow_mut().draw_seed();
                let a = s.rotate_right(16) & 0xFFF;
                let b = s & 0xFFF;
                let radius = ring.pool.burst_radius.get();
                let motion_z = x87::mul(sine(a), radius).to_bits();
                let motion_x =
                    x87::zero_times_plus_times(cosine(a), cosine(b), sine(b), radius, false)
                        .to_bits();
                let motion_y =
                    x87::zero_times_plus_times(cosine(a), sine(b), cosine(b), radius, true)
                        .to_bits();
                let colour_step =
                    x87::over_int(effects.kinds.particle_tuning.burst_life, LIFE as i32).to_bits();
                let p = &mut list[taken];
                p.motion_z = motion_z;
                p.motion_x = motion_x;
                p.motion_y = motion_y;
                p.lift = 0;
                p.size = 0x1_0000;
                p.colour = 0xFF00_0000;
                p.life = LIFE;
                p.colour_step = colour_step;
            }
            Ok(())
        })??;
    }
    Ok(())
}
