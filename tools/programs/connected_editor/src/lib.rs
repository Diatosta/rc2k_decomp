//! The connected rally's join editor, as a mode of the stage editor. The player picks faces and
//! corner places with the editor's own tools; this program turns what is picked into entries of the
//! rally's document (`rc2k_joined::doc_entries`: hide a face, move a corner, lay a face, take a
//! picture, merge corners, and the four kinds that shape the road's land), and draws where entries
//! are. The course builder next to it applies the entries; the game keeps the document, its undo and
//! redo, and saves it.
//!
//! The program never holds the document. It is called with an event, asks the game what it needs
//! (queries) and answers with ops, which the game checks and applies.
#![deny(unsafe_code)]

// The program itself calls the game through the guest imports, which exist only in the
// WebAssembly build; the plain helpers below build natively so `cargo test` runs their tests.
#[cfg(any(test, target_arch = "wasm32"))]
mod cheap_hash;
#[cfg(any(test, target_arch = "wasm32"))]
mod merge;
#[cfg(target_arch = "wasm32")]
mod program;
#[cfg(any(test, target_arch = "wasm32"))]
mod ranges;
#[cfg(target_arch = "wasm32")]
mod route;
