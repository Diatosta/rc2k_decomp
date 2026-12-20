//! Mods' programs, the game's side that is pure rules: the limits a run is held to (`limits`), the
//! keys a built result is cached by (`key`), the answers to a program's calls (`host`) with the files it may read (`reads`) and what it shares with the game (`control`), and the checks every byte a program returns passes
//! before any other code sees it (`course`, `output`). A program is a sandboxed WebAssembly
//! module; nothing it returns is trusted. Running one is the program's (`rc2k_decomp::programs`);
//! what the two sides say to each other is `rc2k_program`.

pub mod answers;
pub mod cache;
pub mod control;
pub mod course;
pub mod editor;
pub mod edits;
pub mod game_options;
pub mod game_tables;
pub mod host;
pub mod hud;
pub mod interface;
pub mod key;
pub mod limits;
#[cfg(feature = "module-tools")]
pub mod metering;
#[cfg(feature = "module-tools")]
pub mod module_check;
pub mod output;
pub mod pictures;
pub mod pieces;
pub mod prepared;
pub mod race_events;
pub mod race_setup;
pub mod reads;
pub mod record;
pub mod route_fit;
pub mod route_picture;
pub mod route_resample;
pub mod save_pace;
pub mod service_tables;
pub mod sheets;
pub mod store;

use std::fmt;

/// Why what a program returned is refused: a reason that fits after "returned a course that" or
/// "returned a result that" (it starts with a verb: "has", "names", "is").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal(pub String);

impl Refusal {
    pub(crate) fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
