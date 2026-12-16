//! What a mod's program and the game say to each other.
//!
//! A program has the functions of the API to call (`api`), is started for one kind of job (`kind`) and takes its input and gives its output as one
//! self-describing block (`block`) whose records are named by tags (`tags`). No std beyond alloc and
//! no dependencies. A program's own crate uses this one with the `guest` feature: the typed
//! wrappers over the game's functions and the macros `program!` and `interface_program!`
//! (`guest`).
//!
//! What the documentation does not show (the records' own readers and writers, the game's half of
//! each call) is the game's plumbing: it is not part of what the crate promises to programs.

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
#[cfg(feature = "guest")]
pub mod guest;
#[doc(hidden)]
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
#[doc(hidden)]
pub mod wire;

/// This crate's version (`0.1.0`), as its `Cargo.toml` has it: what the game writes into the
/// `Cargo.toml` of a mod project it makes.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
