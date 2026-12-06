//! The stage editor's extensions: what a mod's program registers (`mode`, `entry`, `keys`), the
//! events it is called for (`event`), the ops it answers with (`ops`), what it may ask of the open
//! course (`query`) and the world drawing it returns (`overlay3`). The game checks every
//! byte (`rc2k_core::programs::editor`) and keeps the document itself
//! (`rc2k_core::stage_edit::document`); a program only asks.

pub mod build_in;
pub mod calls;
pub mod circle;
pub mod entry;
pub mod event;
pub mod fade;
pub mod keys;
pub mod mode;
pub mod ops;
pub mod overlay3;
pub mod query;
