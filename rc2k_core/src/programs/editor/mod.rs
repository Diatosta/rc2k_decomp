//! What a mod's editor handler returns, checked before any other code sees it: the modes it
//! registers (`registration`), the ops it answers with (`ops`), a document's entries and text
//! (`codec`), the world drawing it returns (`overlay3`) and the places it lists (`places`); and what it may ask of the open course
//! (`queries`). The same rules as the interface's: every count, text, number and code is held to its
//! limit (`rc2k_program::limits`) and refused with its reason, never clamped or skipped.

pub mod ops;
pub mod overlay3;
pub mod places;
pub mod queries;
pub mod registration;
pub mod ui;
pub mod waiting;
