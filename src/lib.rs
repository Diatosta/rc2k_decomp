// `unsafe` only where a file says it may, each at the top of the file: the platform's edge
// and the few primitives the game logic stands on. `tools/count_unsafe.py` counts them.
#![cfg_attr(not(test), deny(unsafe_code))]
// Every `unsafe` block and impl says why it is sound (`// SAFETY:`), every `unsafe fn` and
// trait what its callers promise (`# Safety`), the tests' own too.
#![deny(clippy::undocumented_unsafe_blocks, clippy::missing_safety_doc)]

// The foundation is its own crate (`rc2k_base`); its modules keep their paths here.
use rc2k_base::{errors, math, memory, program_log, strings};
// The platform is its own crate too; its modules keep their paths here.
use rc2k_platform as platform;
// The JPEG reader serves the editors' reference pictures alone: a build without the editors has it
// as a dependency all the same.
#[cfg(not(debug_ui))]
use zune_jpeg as _;

mod audio;
mod clock;
mod debug;
mod draw_calls;
mod drive;
mod editor;
mod effects;
mod error_dialog;
mod fatal;
mod files;
mod first_run;
mod game_data;
mod gfx;
mod hud;
mod input;
mod install;
mod language;
mod logfile;
#[cfg(test)]
mod made_text_tests;
mod measure;
mod menu;
mod mods;
mod net;
mod notices;
mod owners;
mod physics;
mod platform_link;
mod programs;
mod race;
mod records;
mod remote;
mod render;
mod save_code;
mod saves;
mod scene;
mod screens;
mod service;
mod settings;
mod shell;
mod single_copy;
mod sound;
pub mod standalone;
mod system;
#[cfg(test)]
mod test_support;
mod text;
mod threading;
mod video;
#[cfg(web)]
pub use platform::ffi::web;
#[cfg(target_os = "android")]
pub use shell::android;
