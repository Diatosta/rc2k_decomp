//! The API of the programs that mods bring to the game Rally Championship (`rc2k`).
//!
//! A mod can hold a **program**: a WebAssembly module that the game runs in a sandbox, to do
//! what the mod's files alone cannot. A program adds entries to the game's menus, shows pages
//! of its own, draws pieces of the HUD over the race, starts races and is told how they ended,
//! or builds a whole course. This crate is what such a program is written with.
//!
//! # How a program works
//!
//! A program never runs on its own. The game calls it:
//!
//! 1. Its `init` function, once, when the game starts the program. It makes the program's
//!    [`Handlers`](handlers::Handlers): which function of the program the game calls for which
//!    event.
//! 2. Those functions, each time their event happens. A function is given the event's record
//!    and returns the event's answer. The crate does the rest: it numbers the handlers, finds
//!    the function for each call, reads the game's input and writes the answer.
//!
//! An **event** is a moment in the game: a menu opens, the player picks an entry, a frame of
//! the race is drawn, a race ends. [`event::Event`] lists them all and says, for each, when it
//! happens, what the program is given and what it must answer.
//!
//! # A whole program
//!
//! This program adds the entry "Hello" to the rally modes menu, and shows a message when the
//! player picks it.
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::action::{Action, MessageKind};
//! use rc2k_program::guest::Failure;
//! use rc2k_program::handlers::Handlers;
//! use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
//! use rc2k_program::registration::InitIn;
//!
//! /// Called once, when the game starts the program: which functions it wants called.
//! fn init(_game: InitIn) -> Result<Handlers, Failure> {
//!     let mut handlers = Handlers::new();
//!     // "Call `rally_modes_entries` each time the rally modes menu opens: I add entries to it."
//!     handlers.menu_entries(Place::RallyModes, rally_modes_entries);
//!     // "Call `entry_picked` when the player picks one of my entries."
//!     handlers.menu_pick(entry_picked);
//!     Ok(handlers)
//! }
//!
//! /// The handler of `Event::MenuEntries`: the entries this mod adds to the menu.
//! fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
//!     let mut answer = EntriesOut::new();
//!     // The key "hello" is the program's name for the entry; the player reads "Hello".
//!     answer.add.push(Entry::new("hello", "Hello"));
//!     Ok(answer)
//! }
//!
//! /// The handler of `Event::MenuPick`: what the entry does.
//! fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
//!     Ok(Action::ShowMessage {
//!         text: "Hello from a mod.".into(),
//!         kind: MessageKind::Info,
//!     })
//! }
//!
//! // Connects `init` to the game.
//! rc2k_program::interface_program!(init);
//! # }
//! ```
//!
//! The mod's manifest (`mod.toml`) names the built module:
//!
//! ```toml
//! [[programs]]
//! file = "programs/hello.wasm"
//! api = 1
//! kind = "interface"
//! ```
//!
//! # The program's crate
//!
//! A program is a library crate of the type `cdylib`, built for the target
//! `wasm32-unknown-unknown` with `panic = "abort"`. It uses this crate with its default
//! features, which add the modules [`guest`] (the game's functions a program may call, and the
//! macros that make a program of its functions) and [`handlers`] (the program's handlers).
//!
//! ```toml
//! [lib]
//! crate-type = ["cdylib"]
//!
//! [dependencies]
//! rc2k_program = "0.1"
//!
//! [profile.release]
//! panic = "abort"
//! ```
//!
//! The game itself uses the crate with `default-features = false, features = ["host"]`. That is
//! not for programs.
//!
//! The crate builds for the developer's own machine too, so a program's `cargo test` runs
//! there. No game answers then: see [`guest`].
//!
//! # The two kinds of program
//!
//! | Kind | Made with | Does |
//! | --- | --- | --- |
//! | Interface program ([`kind::Kind::Interface`]) | [`interface_program!`] | menu entries, pages, HUD pieces, races, modes of the stage editor |
//! | Course builder ([`kind::Kind::CourseBuilder`]) | [`course_builder!`] | builds the course a race is driven on, from stages' files ([`event::Event::CourseBuild`]) |
//!
//! # Where to read next
//!
//! 1. [`docs::glossary`]: the words used everywhere here (handler, block, verb, place, page,
//!    token, ...), each explained once.
//! 2. [`handlers`]: the program's handlers, one method for each event, and how they are changed
//!    while the program runs.
//! 3. [`event::Event`]: every event, with an example of its handler.
//! 4. [`builder`]: a whole course builder.
//! 5. [`registration`]: what the game is told of the handlers, and what it refuses in it.
//! 6. [`guest`]: what a handler may ask of the game while it runs (queries, the mod's store,
//!    files, the log).
//!
//! # The modules
//!
//! | Module | Holds |
//! | --- | --- |
//! | [`event`], [`handlers`], [`registration`] | the events, the functions a program gives for them, and what the game is told of them |
//! | [`guest`] | the game's functions and the macros that make a program |
//! | [`menu`] | menu entries and picks |
//! | [`page`] | pages and their widgets |
//! | [`action`] | the verbs: what a program asks the game to do, a race's description |
//! | [`picker`] | the car choice screen |
//! | [`hud`], [`draw`] | a HUD frame's input and the drawing commands |
//! | [`results`], [`service`] | how a race ended, and the service between a rally's stages |
//! | [`query`] | the topics a program may ask the game about, and their records |
//! | [`debug`] | a mod's section of the debug window |
//! | [`editor`] | modes of the stage editor |
//! | [`builder`], [`built`], [`course`], [`pairing`] | what a course builder is given and makes |
//! | [`limits`] | every limit, as a constant |
//! | [`error`] | why a call to the game failed |
//! | [`kind`], [`api`], [`block`], [`tags`] | the kinds of program and the format of what passes between a program and the game |
//!
//! # What may change
//!
//! The lists and records of this crate grow with the game: a later version adds events, verbs,
//! widgets, and fields to records. So that a program keeps building:
//!
//! - a `match` over one of this crate's enums needs a `_ =>` arm;
//! - a record is made with its constructor (`Entry::new(..)`) and its fields are then set one
//!   by one (`entry.order = ..`), not written as a whole (`Entry { .. }`).
//!
//! What the documentation does not show is not part of the API.

#![cfg_attr(not(feature = "guest"), no_std)]
#![cfg_attr(not(feature = "guest"), forbid(unsafe_code))]
#![cfg_attr(feature = "guest", deny(unsafe_code))]
#![warn(missing_docs)]

extern crate alloc;

#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod action;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod api;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod block;
pub mod builder;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod built;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod course;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod debug;
pub mod docs;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod draw;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod editor;
pub mod error;
pub mod event;
#[cfg(feature = "guest")]
pub mod guest;
#[cfg(feature = "guest")]
pub mod handlers;
#[doc(hidden)]
pub mod hex;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod hud;
pub mod kind;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod limits;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod menu;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod page;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod pairing;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod picker;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod query;
pub mod registration;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod results;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod service;
#[allow(missing_docs, reason = "its items are not documented one by one yet")]
pub mod tags;
#[doc(hidden)]
pub mod wire;

/// This crate's version (`0.1.0`), as its `Cargo.toml` has it: what the game writes into the
/// `Cargo.toml` of a mod project it makes.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
