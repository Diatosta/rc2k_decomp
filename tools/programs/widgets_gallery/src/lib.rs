//! Widgets gallery: a sample mod whose one page shows every widget a program's page can draw
//! (see the wiki's Program interface page), so each can be looked at beside the game's own page
//! that has the same element.
#![deny(unsafe_code)]

// The program is the only user of the API crate, and it builds only as WebAssembly.
#[cfg(not(target_arch = "wasm32"))]
use rc2k_program as _;

#[cfg(target_arch = "wasm32")]
mod program;
