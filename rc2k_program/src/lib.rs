//! What a mod's program and the game say to each other (`rc2k_core::programs` is the game's side).
//!
//! A program is a WebAssembly module the game runs in a sandbox. It has the functions of its API version to call
//! (`api`: five at version 1, six from version 2), is started for one kind of job (`kind`) and takes its input and gives its output as one
//! self-describing block (`block`) whose records are named by tags (`tags`). No std beyond alloc and
//! no dependencies: a program's own crate uses this one as well, with the `guest` feature: the
//! typed wrappers over the game's functions and the `program!` macro (`guest`).

#![cfg_attr(not(feature = "guest"), no_std)]
#![cfg_attr(not(feature = "guest"), forbid(unsafe_code))]
#![cfg_attr(feature = "guest", deny(unsafe_code))]

extern crate alloc;

pub mod action;
pub mod api;
pub mod block;
pub mod built;
pub mod course;
pub mod debug;
pub mod draw;
pub mod editor;
pub mod error;
pub mod event;
#[cfg(all(feature = "guest", target_arch = "wasm32"))]
pub mod guest;
pub mod hex;
pub mod hud;
pub mod kind;
pub mod limits;
pub mod menu;
pub mod page;
pub mod pairing;
pub mod picker;
pub mod query;
pub mod registration;
pub mod results;
pub mod service;
pub mod tags;
pub mod wire;
