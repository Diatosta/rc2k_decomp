//! Running a mod's program: a WebAssembly module in a sandbox that the game calls, never the other
//! way round. The rules of what a program may do and what it may give back are `rc2k_core::programs`
//! (the limits, the answers to its calls, the files it may read, the checks of its output); what
//! the two sides say is `rc2k_program`. This is the runtime (`runtime`, with the interpreter behind
//! it in `interpreter` and, where the build has it, a compiling engine in `compiled`), the files it reads from (`game_files`) and the thread it runs on
//! (`worker`).
//!
//! An instance of a program lives as long as the session: it is made once, its `rc2k_init` names the
//! handlers it registers, and the game calls those as often as it has a moment for them. Each call
//! has its own budget of instructions and of time (the processor time of the thread that runs it,
//! `call_clock`); the player's cancel ends the call that is running.
//! A program's calls run on the worker thread, also during a race (the mods' HUD pieces, `hud`).

pub(crate) mod answers;
pub(crate) mod cache;
mod call_clock;
pub(crate) mod car_picker;
#[cfg(compiled_programs)]
pub(crate) mod compiled;
pub(crate) mod content;
#[cfg(test)]
mod dash_hud_cost;
// Golden tests of the connected mod, kept in its folder (they use the host's internals).
pub(crate) mod course_build;
#[cfg(debug_ui)]
pub(crate) mod debug_section;
pub(crate) mod game_files;
pub(crate) mod game_options;
pub(crate) mod game_tables;
#[cfg(test)]
mod hostile_tests;
pub(crate) mod hud;
pub(crate) mod interface;
#[cfg(test)]
mod interface_tests;
pub(crate) mod interpreter;
pub(crate) mod made_rally;
pub(crate) mod menus;
#[cfg(test)]
#[path = "../../tools/programs/connected_goldens/mod.rs"]
mod mod_goldens;
pub(crate) mod mode_documents;
pub(crate) mod pages;
pub(crate) mod pictures;
pub(crate) mod race_events;
pub(crate) mod race_setup;
pub(crate) mod rally;
#[cfg(test)]
mod rebuild_test;
pub(crate) mod runtime;
pub(crate) mod saved_games;
pub(crate) mod screens;
pub(crate) mod series;
pub(crate) mod series_scores;
pub(crate) mod session;
pub(crate) mod slots;
pub(crate) mod speech;
pub(crate) mod store_file;
#[cfg(test)]
mod template_tests;
#[cfg(test)]
mod tests;
pub(crate) mod worker;
