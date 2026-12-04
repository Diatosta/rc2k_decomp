//! The ribbon blocks against the results recorded from the original's instructions.

use super::*;
use crate::effects::asm_layout::with_laid;
use crate::effects::asm_test::Kind::*;

use crate::effects::asm_test::{Op, Spec, recorded_writes};
use crate::effects::frame_state_store::DrawWork;
use crate::test_support::own::effects;

fn word(at: crate::effects::asm_test::Operand) -> u32 {
    // SAFETY: `at` checks that the four bytes lie in the operand's test buffer, which the
    // recorded run keeps alive and nothing else reaches meanwhile; unaligned, any bits a `u32`.
    unsafe { at.at(0, 4).cast::<u32>().read_unaligned() }
}

#[test]
fn first_frame_x87_matches() {
    let ring = &effects().ring;
    const SPEC: Spec = Spec {
        operands: &[
            Op::RaceBlock {
                reads: &[
                    (0x1EA2CC, F32),
                    (0x1EA2D0, F32),
                    (0x1EA2D4, F32),
                    (0x1EA2DC, F32),
                    (0x1EA2E0, F32),
                    (0x1EA2E4, F32),
                    (0x1EA2EC, F32),
                    (0x1EA2F0, F32),
                    (0x1EA2F4, F32),
                    (0x1EA2FC, F32),
                    (0x1EA300, F32),
                    (0x1EA304, F32),
                ],
                writes: &[],
            },
            Op::Base {
                lo: 0x90,
                hi: 0x94,
                reads: &[(0x90, I32)],
                writes: &[],
            },
            Op::Base {
                lo: 0x10,
                hi: 0x38,
                reads: &[
                    (0x10, F32),
                    (0x14, F32),
                    (0x18, F32),
                    (0x2C, F32),
                    (0x30, F32),
                    (0x34, F32),
                ],
                writes: &[
                    (0x10, F32),
                    (0x14, F32),
                    (0x18, F32),
                    (0x1C, F32),
                    (0x20, F32),
                    (0x24, F32),
                    (0x30, F32),
                ],
            },
            Op::Base {
                lo: 0x94,
                hi: 0x98,
                reads: &[(0x94, F32)],
                writes: &[],
            },
        ],
        sincos: false,
    };
    recorded_writes("effects.run_ribbons.first_frame_x87", &SPEC, |b| {
        crate::effects::ring_entries::with_entry_at(ring, b[2], 0x10, 0x38, |e| {
            first_frame_x87(
                &crate::test_support::own::race()
                    .frame
                    .view_kept
                    .borrow()
                    .view_matrix,
                ring,
                e,
                &crate::effects::asm_layout::copy_of::<
                    std::cell::RefCell<crate::effects::setup_store::MarksClock>,
                >(b[1])
                .borrow(),
                f32::from_bits(word(b[3] + 0x94)),
            );
        });
    });
}

#[test]
fn move_x87_matches() {
    let ring = &effects().ring;
    const SPEC: Spec = Spec {
        operands: &[
            Op::Base {
                lo: 0x90,
                hi: 0x94,
                reads: &[(0x90, I32)],
                writes: &[],
            },
            Op::Base {
                lo: 0x10,
                hi: 0x38,
                reads: &[
                    (0x10, F32),
                    (0x14, F32),
                    (0x18, F32),
                    (0x2C, F32),
                    (0x30, F32),
                    (0x34, F32),
                ],
                writes: &[(0x10, F32), (0x14, F32), (0x18, F32), (0x30, F32)],
            },
            Op::Base {
                lo: 0x98,
                hi: 0x9C,
                reads: &[(0x98, F32)],
                writes: &[],
            },
        ],
        sincos: false,
    };
    recorded_writes("effects.run_ribbons.move_x87", &SPEC, |b| {
        crate::effects::ring_entries::with_entry_at(ring, b[1], 0x10, 0x38, |e| {
            move_x87(
                ring,
                e,
                &crate::effects::asm_layout::copy_of::<
                    std::cell::RefCell<crate::effects::setup_store::MarksClock>,
                >(b[0])
                .borrow(),
                f32::from_bits(word(b[2] + 0x98)),
            );
        });
    });
}

#[test]
fn turn_place_x87_matches() {
    let ring = &effects().ring;
    const SPEC: Spec = Spec {
        operands: &[
            Op::RaceBlock {
                reads: &[
                    (0x1EA2CC, F32),
                    (0x1EA2D0, F32),
                    (0x1EA2D4, F32),
                    (0x1EA2DC, F32),
                    (0x1EA2E0, F32),
                    (0x1EA2E4, F32),
                    (0x1EA2EC, F32),
                    (0x1EA2F0, F32),
                    (0x1EA2F4, F32),
                    (0x1EA2FC, F32),
                    (0x1EA300, F32),
                    (0x1EA304, F32),
                ],
                writes: &[],
            },
            Op::Base {
                lo: 0x186931,
                hi: 0x186A31,
                reads: &[],
                writes: &[(0x186995, F32), (0x186999, F32), (0x18699D, F32)],
            },
            Op::Base {
                lo: 0x10,
                hi: 0x1C,
                reads: &[(0x10, F32), (0x14, F32), (0x18, F32)],
                writes: &[],
            },
        ],
        sincos: false,
    };
    recorded_writes("effects.run_ribbons.turn_place_x87", &SPEC, |b| {
        with_laid::<std::cell::RefCell<DrawWork>, _>(b[1], |dw| {
            crate::effects::ring_entries::with_entry_at(ring, b[2], 0x10, 0x1C, |e| {
                turn_place_x87(
                    &crate::test_support::own::race()
                        .frame
                        .view_kept
                        .borrow()
                        .view_matrix,
                    ring,
                    e,
                    &mut dw.borrow_mut(),
                );
            });
        });
    });
}
