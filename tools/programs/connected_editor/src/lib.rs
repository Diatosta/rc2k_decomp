//! The connected rally's join editor, as a mode of the stage editor. The player picks faces and
//! corner places with the editor's own tools; this program turns what is picked into entries of the
//! rally's document (`rc2k_joined::doc_entries`: hide a face, move a corner, lay a face, take a
//! picture, merge corners, and the four kinds that shape the road's land), and draws where entries
//! are. The course builder next to it applies the entries; the game keeps the document, its undo and
//! redo, and saves it.
//!
//! The program never holds the document. It is called with an event, asks the game what it needs
//! (queries) and answers with ops, which the game checks and applies.
//!
//! The mod's files this program works with, in mods/connected/: `mod.toml` names it and its HUD
//! piece `route_bar`; a drive's document is `programs/joins/<target>.toml` (`wales_fwd.toml`,
//! `wales_back.toml`, ...), whose name `rallies/connected.toml` gives (`document = "wales"`, the
//! way added). The words the editor and the mods page show are plain words in the code: the mod
//! has no language files.
#![deny(unsafe_code)]
// The tests build the API with its `host` feature (to make the course's places), which makes its
// enums exhaustive: the catch-all arms the program needs are then unreachable.
#![cfg_attr(test, allow(unreachable_patterns))]

mod cheap_hash;
mod merge;
mod program;
mod route;
