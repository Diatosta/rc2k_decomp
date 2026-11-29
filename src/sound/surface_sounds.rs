//! `sound::surface_sounds`: a car's two sounds of what its wheels run on.
//!
//! Takes the car's sound object and the request. The four wheels are records of five dwords (two
//! floats, then the surface). From the second float of each: `SurfaceSounds.across` (front less
//! back, by the signs), `SurfaceSounds.along` (left less right), the first wheel sum (the sum of
//! the four first floats x 0.4) and the second (the sum of the second floats x 64),
//! `SurfaceSounds.volume` = the products' sum x 0.1: a reading. The wheel whose surface counts is
//! the front or back pair by the sign bit of the first (negative: the first or third), then the
//! second of the pair when the other is negative; its surface goes to `surface`; on 7 and 8 the
//! volume (`SurfaceSounds.volume`) x 0.25. The surface's sound set is the first sound sets' pair at
//! 2 x `StageSounds.surface_sets[surface]`, and `sound::surface_sound` plays it (with the set and
//! the other wheel of the pair). Then the same from the first floats (the third wheel sum = their
//! sum x 64, the volume their sum x 0.1, x 0.1 on 7 and 8) with the second sound sets. The x87 code
//! is plain Rust over `X` (`math/x87_float.rs`; checked in the tests' `reference_vectors`;
//! `Machine.scratch` is the scratch dword for the constants). Refuses a null object, a surface past
//! the 16 of `StageSounds.surface_sets` and a set past the seven pairs: what was written is put
//! back (a sound already sent stays).

use crate::errors::{BadInput, Refused};
use crate::math::x87_float::X;
use crate::math::x87_float::{ld, stf, to_int};
use crate::math::x87_mem::{Base, fld, mov};
use crate::sound::sets_store::SoundRequest;
use crate::sound::store::SoundObjectCell;
use crate::system::owner::System;
use rc2k_core::sound::surfaces;

/// The surface of the wheel picked (of object `so`), its set and `sound::surface_sound`
/// (the other wheel of the pair is not needed there).
fn one(
    o: &SoundObjectCell,
    request: &mut SoundRequest,
    second: usize,
    sound: &crate::sound::owner::Sound,
    system: &System,
    audio: &crate::audio::owner::Audio,
) -> Result<(), Refused> {
    // The logic is `rc2k_core::sound::surfaces` (`wheel`, `quieter`, `set_pair`).
    let (first, _) = {
        let work = sound.race.surface.get().work.borrow();
        surfaces::wheel(work.across, work.along)
    };
    let surface = o.borrow().voices[first].surface;
    if second == 0 {
        o.borrow_mut().surface = surface;
    }
    if surfaces::quieter(surface) {
        if second == 0 {
            x87_1(sound.race.surface.get(), &system.machine().scratch);
        } else {
            x87_2(sound.race.surface.get(), &system.machine().scratch);
        }
    }
    let pair = surfaces::set_pair(surface, |n| {
        sound.race.stage.get().borrow().surface_sets[n as usize]
    })
    .map_err(BadInput::from)?;
    let set = sound
        .race
        .surface_sets
        .get()
        .set(second + 2 * pair as usize)?;
    crate::sound::surface_sound::surface_sound(o, set, request, sound, audio)
}

/// The wheels' surface sounds of object `so`, through `request`.
pub(super) fn surface_sounds(
    so: &crate::sound::store::SoundObjectCell,
    request: &mut SoundRequest,
    sound: &crate::sound::owner::Sound,
    system: &System,
    audio: &crate::audio::owner::Audio,
) -> Result<(), Refused> {
    x87_3(so, sound.race.surface.get());
    one(so, request, 0, sound, system, audio)?;
    x87_4(so, sound.race.surface.get());
    one(so, request, 1, sound, system, audio)
}

// ---- the x87-precision arithmetic ----

/// `volume = volume * scale`, the constant (as bits) stored in the scratch cell `scratch` and
/// loaded from there.
fn scale_volume(sf: &crate::sound::store::SurfaceSounds, scratch: impl Base, scale_bits: u32) {
    let mut work = sf.work.borrow_mut();
    let volume = ld(work.volume);
    mov(scratch, 0, scale_bits);
    let scale = fld(scratch, 0);
    work.volume = stf(volume * scale);
}

/// `volume = volume * 0.25` (the constant 0x3E800000 stored in the scratch cell `t`).
fn x87_1(sf: &crate::sound::store::SurfaceSounds, t: impl Base) {
    scale_volume(sf, t, 0x3E800000);
}

/// `volume = volume * 0.1` (the constant 0x3DCCCCCD stored in the scratch cell `t`).
fn x87_2(sf: &crate::sound::store::SurfaceSounds, t: impl Base) {
    scale_volume(sf, t, 0x3DCCCCCD);
}

/// The four voices' values of one share, loaded.
fn loaded_shares(
    object: &crate::sound::store::SoundObjectCell,
    share: impl Fn(&crate::sound::store::EngineVoice) -> f32,
) -> [X; 4] {
    let object = object.borrow();
    std::array::from_fn(|n| ld(share(&object.voices[n])))
}

/// `(((0 - s0) + s1) - s2) + s3`
fn across_of([s0, s1, s2, s3]: [X; 4]) -> X {
    (((X(0.0) - s0) + s1) - s2) + s3
}

/// `(((0 + s0) + s1) - s2) - s3`
fn along_of([s0, s1, s2, s3]: [X; 4]) -> X {
    (((X(0.0) + s0) + s1) - s2) - s3
}

/// `((s0 + s1) + s2) + s3`
fn sum_of([s0, s1, s2, s3]: [X; 4]) -> X {
    ((s0 + s1) + s2) + s3
}

/// `(((0 + a0 * b0) + a1 * b1) + a2 * b2) + a3 * b3`
fn products_sum_of(a: [X; 4], b: [X; 4]) -> X {
    (0..4).fold(X(0.0), |sum, n| sum + a[n] * b[n])
}

/// With `a`, `b` the four voices' `share_a`, `share_b`:
/// `across = (((0 - b0) + b1) - b2) + b3`
/// `along = (((0 + b0) + b1) - b2) - b3`
/// `sum_a = (a0 + a1 + a2 + a3) * across_scale` (a whole number)
/// `sum_b = (b0 + b1 + b2 + b3) * along_scale` (a whole number)
/// `volume = (a0 * b0 + a1 * b1 + a2 * b2 + a3 * b3) * volume_scale`
/// (a long formula: checked by the tests' `reference_vectors`)
fn x87_3(bx: &crate::sound::store::SoundObjectCell, sf: &crate::sound::store::SurfaceSounds) {
    let mut work = sf.work.borrow_mut();
    let shares_a = loaded_shares(bx, |voice| voice.share_a);
    let shares_b = loaded_shares(bx, |voice| voice.share_b);
    work.across = stf(across_of(shares_b));
    work.along = stf(along_of(shares_b));
    let sum_a = sum_of(shares_a) * ld(sf.constants.across_scale);
    bx.borrow_mut().sum_a = to_int(sum_a) as u32;
    let sum_b = sum_of(shares_b) * ld(sf.constants.along_scale);
    bx.borrow_mut().sum_b = to_int(sum_b) as u32;
    work.volume = stf(products_sum_of(shares_a, shares_b) * ld(sf.constants.volume_scale));
}

/// With `c` the four voices' `share_c`:
/// `across = (((0 - c0) + c1) - c2) + c3`
/// `along = (((0 + c0) + c1) - c2) - c3`
/// `sum_c = (c0 + c1 + c2 + c3) * along_scale` (a whole number)
/// `volume = (c0 + c1 + c2 + c3) * volume_scale`
fn x87_4(bx: &crate::sound::store::SoundObjectCell, sf: &crate::sound::store::SurfaceSounds) {
    let mut work = sf.work.borrow_mut();
    let shares_c = loaded_shares(bx, |voice| voice.share_c);
    work.across = stf(across_of(shares_c));
    work.along = stf(along_of(shares_c));
    let sum_c = sum_of(shares_c) * ld(sf.constants.along_scale);
    bx.borrow_mut().sum_c = to_int(sum_c) as u32;
    work.volume = stf(sum_of(shares_c) * ld(sf.constants.volume_scale));
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::sound::asm_layout::{OBJECT_EXTENT, SURFACE_EXTENT, with_object, with_surface};
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    fn blocks() -> Vec<Block> {
        vec![
            Block {
                name: "surface_sounds line 62",
                operands: vec![
                    Operand::Sized {
                        len: SURFACE_EXTENT,
                        reads: &[(0x40, In::F)],
                        writes: &[(0x40, Out::F)],
                    },
                    Operand::Buffer {
                        reads: &[(0, In::F)],
                        writes: &[(0, Out::I)],
                    },
                ],
                ulps: 0,
                plain: |a| {
                    with_surface(a[0], |sf| x87_1(sf, a[1]));
                },
            },
            Block {
                name: "surface_sounds line 70",
                operands: vec![
                    Operand::Sized {
                        len: SURFACE_EXTENT,
                        reads: &[(0x40, In::F)],
                        writes: &[(0x40, Out::F)],
                    },
                    Operand::Buffer {
                        reads: &[(0, In::F)],
                        writes: &[(0, Out::I)],
                    },
                ],
                ulps: 0,
                plain: |a| {
                    with_surface(a[0], |sf| x87_2(sf, a[1]));
                },
            },
            Block {
                name: "surface_sounds line 92",
                operands: vec![
                    Operand::Sized {
                        len: OBJECT_EXTENT,
                        reads: &[
                            (0x44, In::F),
                            (0x4C, In::F),
                            (0x58, In::F),
                            (0x60, In::F),
                            (0x6C, In::F),
                            (0x74, In::F),
                            (0x80, In::F),
                            (0x88, In::F),
                        ],
                        writes: &[(0x284, Out::I), (0x28C, Out::I)],
                    },
                    Operand::Sized {
                        len: SURFACE_EXTENT,
                        reads: &[(4, In::F), (0xC, In::F), (0x10, In::F)],
                        writes: &[(0x34, Out::F), (0x3C, Out::F), (0x40, Out::F)],
                    },
                ],
                ulps: 0,
                plain: |a| {
                    with_object(a[0], |so| {
                        with_surface(a[1], |sf| x87_3(so, sf));
                    });
                },
            },
            Block {
                name: "surface_sounds line 135",
                operands: vec![
                    Operand::Sized {
                        len: OBJECT_EXTENT,
                        reads: &[(0x50, In::F), (0x64, In::F), (0x78, In::F), (0x8C, In::F)],
                        writes: &[(0x290, Out::I)],
                    },
                    Operand::Sized {
                        len: SURFACE_EXTENT,
                        reads: &[(4, In::F), (0x10, In::F)],
                        writes: &[(0x34, Out::F), (0x3C, Out::F), (0x40, Out::F)],
                    },
                ],
                ulps: 0,
                plain: |a| {
                    with_object(a[0], |so| {
                        with_surface(a[1], |sf| x87_4(so, sf));
                    });
                },
            },
        ]
    }

    #[test]
    fn x87_blocks_matches_the_assembly() {
        sparse("sound.surface_sounds", &blocks(), 1200, 100);
    }
}
