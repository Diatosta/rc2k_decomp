//! `sound::spot_voice_distances`: each voice heard this turn: its distance, the distance's change
//! and the pitch and volume factors, as `sound::car_engine_state` does for a car.
//!
//! For each voice `heard`: `distance` the root of the squared `place`, `distance_change` its
//! change x the turns a second (`RaceClock.turns_a_second`); `volume_factor` 0 and `pitch_factor`
//! 1.0, then unless the voice is `new` `pitch_factor` eased from 1.0 toward
//! (`distance_change` + 337.52) x 0.00296; `volume_factor` 1.0, or 1 / the distance when that is
//! over 1 (compared as integers); `new` cleared. See `sound/spot_voices.rs`.

use crate::math::x87_float::X;
use crate::math::x87_float::{dot3, ld, stf};
use crate::sound::spot_voices::VOICE_COUNT;

/// The distance, as the float's bits compared as whole numbers: over 1.0 (a negative or a
/// not-a-number distance counts as the integer compare has it).
pub(super) fn over_one(distance: f32) -> bool {
    distance.to_bits() as i32 > ONE_BITS
}

/// 1.0's bits as a whole number.
const ONE_BITS: i32 = 1.0f32.to_bits() as i32;

pub(super) fn spot_voice_distances(sound: &crate::sound::owner::Sound) {
    let voices = &sound.race.spot_voices.get().voices;
    for n in 0..VOICE_COUNT as usize {
        let mut v = voices.borrow_mut()[n];
        if !v.heard {
            continue;
        }
        let (distance, change) = distance_and_change(
            v.place.map(f32::from_bits),
            v.distance,
            sound.race.clock.get().borrow().turns_a_second,
        );
        v.distance = distance;
        v.change = change;
        v.loudness = 0.0;
        v.pitch = 1.0;
        if !v.new {
            v.pitch = eased_pitch_factor(
                v.change,
                v.pitch,
                &sound.race.clock.get().borrow(),
                sound.race.surface.get(),
            );
        }
        v.loudness = 1.0;
        if over_one(v.distance) {
            v.loudness = inverse(v.distance);
        }
        v.new = false;
        voices.borrow_mut()[n] = v;
    }
}

// ---- the x87-precision arithmetic ----

/// An x87-precision run in plain Rust over `X`: the new distance and its change a
/// second:
/// `distance = sqrt(((x * x) + ((y * y) + (z * z))))`
/// `change = (old_distance - distance) * turns_a_second`
fn distance_and_change(place: [f32; 3], old_distance: f32, turns_a_second: f32) -> (f32, f32) {
    let old_distance = ld(old_distance);
    let place = place.map(ld);
    let distance = dot3(place, place).sqrt();
    let change = (old_distance - distance) * ld(turns_a_second);
    (stf(distance), stf(change))
}

/// An x87-precision run in plain Rust over `X`: the pitch factor eased toward the
/// change's pitch:
/// `factor = (((change + sound_speed) * over_sound_speed) - factor) * pitch_blend + factor`
fn eased_pitch_factor(
    change: f32,
    factor: f32,
    ck: &crate::sound::store::RaceClock,
    sf: &crate::sound::store::SurfaceSounds,
) -> f32 {
    let target = (ld(change) + ld(ck.sound_speed)) * ld(ck.over_sound_speed);
    let blended = (target - ld(factor)) * ld(sf.constants.pitch_blend);
    stf(blended + ld(factor))
}

/// An x87-precision run in plain Rust over `X`: `1 / distance`.
fn inverse(distance: f32) -> f32 {
    stf(X(1.0) / ld(distance))
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::math::x87_mem::{HostCell, view};
    use crate::memory::session::Cell32;
    use crate::sound::asm_layout::{SURFACE_EXTENT, with_surface};
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    /// The float at byte `offset` of the test buffer at `at`.
    fn float_at(at: usize, offset: usize) -> f32 {
        f32::from_bits(HostCell(at + offset).bits())
    }

    /// Stores `value` at byte `offset` of the test buffer at `at`.
    fn put_float(at: usize, offset: usize, value: f32) {
        HostCell(at + offset).set_bits(value.to_bits());
    }

    fn blocks() -> Vec<Block> {
        vec![
            Block {
                name: "spot_voice_distances line 27",
                operands: vec![
                    Operand::Buffer {
                        reads: &[(8, In::F), (0xC, In::F), (0x10, In::F), (0x40, In::F)],
                        writes: &[(0x40, Out::F), (0x44, Out::F)],
                    },
                    Operand::Buffer {
                        reads: &[(8, In::F)],
                        writes: &[],
                    },
                ],
                ulps: 0,
                plain: |a| {
                    let clock = view::<crate::sound::store::RaceClock>(a[1], 0);
                    let place = [float_at(a[0], 8), float_at(a[0], 0xC), float_at(a[0], 0x10)];
                    let (distance, change) =
                        distance_and_change(place, float_at(a[0], 0x40), clock.turns_a_second);
                    put_float(a[0], 0x40, distance);
                    put_float(a[0], 0x44, change);
                },
            },
            Block {
                name: "spot_voice_distances line 47",
                operands: vec![
                    Operand::Buffer {
                        reads: &[(0x44, In::F), (0x48, In::F)],
                        writes: &[(0x48, Out::F)],
                    },
                    Operand::Buffer {
                        reads: &[(0x14, In::F), (0x18, In::F)],
                        writes: &[],
                    },
                    Operand::Sized {
                        len: SURFACE_EXTENT,
                        reads: &[(8, In::F)],
                        writes: &[],
                    },
                ],
                ulps: 0,
                plain: |a| {
                    let clock = view::<crate::sound::store::RaceClock>(a[1], 0);
                    with_surface(a[2], |sf| {
                        let factor = eased_pitch_factor(
                            float_at(a[0], 0x44),
                            float_at(a[0], 0x48),
                            clock,
                            sf,
                        );
                        put_float(a[0], 0x48, factor);
                    });
                },
            },
            Block {
                name: "spot_voice_distances line 60",
                operands: vec![Operand::Buffer {
                    reads: &[(0x40, In::F)],
                    writes: &[(0x4C, Out::F)],
                }],
                ulps: 0,
                plain: |a| put_float(a[0], 0x4C, inverse(float_at(a[0], 0x40))),
            },
        ]
    }

    #[test]
    fn x87_blocks_matches_the_assembly() {
        sparse("sound.spot_voice_distances", &blocks(), 1200, 100);
    }
}
