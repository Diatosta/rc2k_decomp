use crate::effects::asm_layout::with_laid;
use crate::effects::asm_test::Kind::*;
use crate::effects::asm_test::{Op, Spec, recorded_writes};
use crate::effects::frame_state_store::DrawWork;
use crate::effects::ring_store::RingWork;

/// The three ten-byte values at `at` of the test buffer.
fn values(at: crate::effects::asm_test::Operand) -> [[u8; 10]; 3] {
    // SAFETY: `host` checks that the byte lies in the operand's test buffer, which the recorded
    // run keeps alive and nothing else reaches meanwhile.
    std::array::from_fn(|n| std::array::from_fn(|i| unsafe { (at + 10 * n + i).host().read() }))
}

#[test]
fn turn_x87_cell_matches() {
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
                hi: 0x1D0826,
                reads: &[],
                writes: &[
                    (0x186995, F32),
                    (0x186999, F32),
                    (0x18699D, F32),
                    (0x1D0780, I32),
                ],
            },
            Op::Base {
                lo: 0x0,
                hi: 0x1E,
                reads: &[(0x0, F80), (0xA, F80), (0x14, F80)],
                writes: &[],
            },
        ],
        sincos: false,
    };
    recorded_writes("effects.draw_cell_sprite.turn_x87", &SPEC, |b| {
        with_laid::<std::cell::RefCell<RingWork>, _>(b[1], |w| {
            with_laid::<std::cell::RefCell<DrawWork>, _>(b[1], |dw| {
                super::turn_place_x87(
                    &crate::test_support::own::race()
                        .frame
                        .view_kept
                        .borrow()
                        .view_matrix,
                    &values(b[2]),
                    &mut w.borrow_mut(),
                    &mut dw.borrow_mut(),
                );
            });
        });
    });
}

#[test]
fn turn_x87_subcell_matches() {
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
                hi: 0x1D0826,
                reads: &[],
                writes: &[
                    (0x186995, F32),
                    (0x186999, F32),
                    (0x18699D, F32),
                    (0x1D0780, I32),
                ],
            },
            Op::Base {
                lo: 0x0,
                hi: 0x1E,
                reads: &[(0x0, F80), (0xA, F80), (0x14, F80)],
                writes: &[],
            },
        ],
        sincos: false,
    };
    recorded_writes("effects.draw_subcell_sprite.turn_x87", &SPEC, |b| {
        with_laid::<std::cell::RefCell<RingWork>, _>(b[1], |w| {
            with_laid::<std::cell::RefCell<DrawWork>, _>(b[1], |dw| {
                super::turn_place_x87(
                    &crate::test_support::own::race()
                        .frame
                        .view_kept
                        .borrow()
                        .view_matrix,
                    &values(b[2]),
                    &mut w.borrow_mut(),
                    &mut dw.borrow_mut(),
                );
            });
        });
    });
}
