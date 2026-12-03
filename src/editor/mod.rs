//! The stage editor: a stage opened with its car on the start line and a free camera, its faces
//! picked and described, taken away or put back, and the edits saved into a mod as an edit
//! list (`rc2k_core::stage_edit`). `load` applies a stage's edit list as the stage loads (all
//! builds); the rest needs the debug UI's window.

#[cfg(debug_ui)]
mod boxsel;
#[cfg(debug_ui)]
mod list;
pub mod load;
#[cfg(debug_ui)]
mod overview;
#[cfg(debug_ui)]
mod panel;
#[cfg(debug_ui)]
mod run;
#[cfg(debug_ui)]
mod save;
#[cfg(debug_ui)]
mod state;

#[cfg(debug_ui)]
pub use panel::build as build_panel;
#[cfg(debug_ui)]
pub use run::{ask, serve};
#[cfg(debug_ui)]
pub use state::active;
