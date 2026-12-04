//! The stage editor's extensions: what a mod's program registers (`mode`, `entry`, `keys`), the
//! events it is called for (`event`) and the ops it answers with (`ops`). The game checks every
//! byte (`rc2k_core::programs::editor`) and keeps the document itself
//! (`rc2k_core::stage_edit::document`); a program only asks.

pub mod entry;
pub mod event;
pub mod keys;
pub mod mode;
pub mod ops;
