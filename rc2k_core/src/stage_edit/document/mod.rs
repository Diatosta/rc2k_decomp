//! The document of an editor mode: the entries a mod's file holds, kept by the game, not by the
//! mod's program. Entries have a kind, an id the game gives and a payload checked against the
//! kind's fields (`schema`); the program changes them only by ops (`apply`), each group of ops one
//! step of undo and redo (`history`). The document counts its changes (to rebuild what depends on
//! them), knows which of its files differ from what was saved, and checks that a file written from
//! the entries reads back as the same entries (`round_trip`).
//!
//! Where a saved document lives is a parameter (`Home`): the mod's own folder for its author, the
//! mod's store for a player. The document itself does not touch a file.

mod apply;
mod history;
pub mod schema;
pub mod text;

pub use apply::Applied;
pub use history::Touched;
pub use schema::{CourseFacts, DocumentInfo, Schema};
