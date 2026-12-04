//! What a mod's editor handler returns, checked before any other code sees it: the modes it
//! registers (`registration`), the ops it answers with (`ops`) and a document's entries and text
//! (`codec`). The same rules as the interface's: every count, text, number and code is held to its
//! limit (`rc2k_program::limits`) and refused with its reason, never clamped or skipped.

pub mod codec;
pub mod ops;
pub mod registration;
