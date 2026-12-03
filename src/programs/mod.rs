//! Running a mod's program: a WebAssembly module in a sandbox that the game calls, never the other
//! way round. The rules of what a program may do and what it may give back are `rc2k_core::programs`
//! (the limits, the answers to its calls, the files it may read, the checks of its output); what
//! the two sides say is `rc2k_program`. This is the runtime (`runtime`, with one interpreter behind
//! it in `interpreter`), the files it reads from (`game_files`) and the thread it runs on
//! (`worker`).
//!
//! An instance of a program lives as long as the session: it is made once, its `rc2k_init` names the
//! handlers it registers, and the game calls those as often as it has a moment for them. Each call
//! has its own budget of instructions and of time; the player's cancel ends the call that is running.
//! Nothing of a program runs during a race.

#![allow(dead_code, reason = "the program host is not wired into the game yet")]

pub(crate) mod answers;
pub(crate) mod content;
pub(crate) mod game_files;
pub(crate) mod interpreter;
pub(crate) mod runtime;
#[cfg(test)]
mod tests;
pub(crate) mod worker;
