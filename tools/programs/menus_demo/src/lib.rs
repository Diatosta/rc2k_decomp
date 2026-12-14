//! Menus demo: a sample mod that rebuilds the game's menus and results screens as program pages
//! from the game's own data (the wiki's Sample menus demo page), to look at beside the vanilla ones.
#![deny(unsafe_code)]

// The program is the only user of the API crate, and it builds only as WebAssembly.
#[cfg(not(target_arch = "wasm32"))]
use rc2k_program as _;

#[cfg(target_arch = "wasm32")]
mod program;
