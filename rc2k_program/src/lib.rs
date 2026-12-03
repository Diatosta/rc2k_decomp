//! What a mod's program and the game say to each other (`rc2k_core::programs` is the game's side).
//!
//! A program is a WebAssembly module the game runs in a sandbox. It has five functions to call
//! (`api`), is started for one kind of job (`kind`) and takes its input and gives its output as one
//! self-describing block (`block`) whose records are named by tags (`tags`). No std beyond alloc and
//! no dependencies: a program's own crate uses this one as well.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod api;
pub mod block;
pub mod kind;
pub mod tags;
