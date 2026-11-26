//! The foundation the game stands on: the typed cells and stores (`memory`), the x87-exact
//! arithmetic and the random streams (`math`), the text building and lookup (`strings`), the
//! refusal types (`errors`) and the program's log (`program_log`). Nothing here knows the game's
//! objects or the platform, which the compiler now keeps true: this crate depends on nothing but
//! `rc2k_core` and `rc2k_derive`.

// `unsafe` only where a file says it may, each at the top of the file: the typed cells and the
// x87 operand views, and the shared test parts. `tools/count_unsafe.py` counts them.
#![cfg_attr(not(any(test, feature = "test-support")), deny(unsafe_code))]
// Every `unsafe` block and impl says why it is sound (`// SAFETY:`), every `unsafe fn` and
// trait what its callers promise (`# Safety`), the tests' own too.
#![deny(clippy::undocumented_unsafe_blocks, clippy::missing_safety_doc)]

pub mod errors;
pub mod math;
pub mod memory;
pub mod program_log;
pub mod strings;
/// What the tests of this crate and of the game share: the lock of the process-wide statics,
/// the frozen results and the recorded vectors.
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
