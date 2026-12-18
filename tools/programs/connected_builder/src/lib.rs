//! The course builder of the mod `connected`: the game gives it the stages of a rally, it reads
//! their files through the game, joins them into one course and answers with it.
//!
//! All of the work is the crate `rc2k_joined` (`rc2k_joined::program::run`), which also runs
//! outside the game, in its own tests.
//!
//! The mod's files the builder works with, in mods/connected/: the rally `rallies/connected.toml`
//! names it (`program = "connected:course_builder"`) for each drive, with the drive's stages and
//! its document's name, which the game gives the builder; the builder reads the hand fixes of
//! the joins, `programs/joins.toml`, and a drive's join editor document,
//! `programs/joins/<target>.toml` (`wales_fwd.toml`, ...). The stages' own files are the game's. This crate gives it the game's files and loading bar
//! ([`Game`]) and makes the program of it.
//!
//! The program is in the raw form, `program!`: `call` is given the game's input block as bytes
//! and answers the output block as bytes. A builder written from scratch uses
//! `rc2k_program::course_builder!`, whose function is given a `BuildIn` and returns a `Course`.
//! This one cannot: `rc2k_joined` reads the input block and writes the output block itself, so
//! that the same bytes come out in the game and in its tests, and before a race it answers the
//! game's question "which document will you read" with a plan, which is not a `Course`.
#![deny(unsafe_code)]

use rc2k_joined::program::{self, ReadError, Source};
use rc2k_program::error::Error;
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::kind::Kind;

/// The files and the loading bar of the game, as `rc2k_joined` asks for them.
struct Game;

impl Source for Game {
    /// A file of the game or of a mod, whole: `guest::read_file` asks the game for it. A key such
    /// as `programs/joins.toml` is a file of the mod's folder, mods/connected/.
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        guest::read_file(key).map_err(|e| match e {
            Error::NotFound => ReadError::NotFound,
            other => ReadError::Failed(other.to_string()),
        })
    }

    /// Moves the loading bar: `guest::progress` answers an error when the player cancelled.
    fn progress(&mut self, done: u32, total: u32) -> Result<(), String> {
        guest::progress(done, total).map_err(|e| e.to_string())
    }
}

/// Called once, when the game starts the program: the one job the program does.
fn init() -> Result<Vec<Kind>, Failure> {
    Ok(vec![Kind::CourseBuilder])
}

/// Called by the game for a course: the input block in, the output block out.
fn call(_handler: Kind, input: &[u8]) -> Result<Vec<u8>, Failure> {
    guest::log(Level::Info, "building the connected rally");
    program::run(&mut Game, input).map_err(Failure)
}

// Connects `init` and `call` to the game.
rc2k_program::program!(init, call);
