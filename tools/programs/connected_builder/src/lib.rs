//! The connected rally's builder as a program: the game calls `course_builder` with the rally's
//! stages, the program reads their files through the game's `read` (only the files the game lets a
//! course builder read), builds the one course and answers with it. All of the work is
//! `rc2k_joined::program`; this crate gives it the game's file service and the exports.
#![deny(unsafe_code)]
// The program calls the game through the guest imports, which exist only in the WebAssembly
// build; natively the crate is empty, so a plain `cargo test` compiles.
#![cfg(target_arch = "wasm32")]

use rc2k_joined::program::{self, ReadError, Source};
use rc2k_program::error::Error;
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::kind::Kind;

/// The files and the loading bar of the game.
struct Game;

impl Source for Game {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        guest::read_file(key).map_err(|e| match e {
            Error::NotFound => ReadError::NotFound,
            other => ReadError::Failed(other.to_string()),
        })
    }

    fn progress(&mut self, done: u32, total: u32) -> Result<(), String> {
        guest::progress(done, total).map_err(|e| e.to_string())
    }
}

fn init() -> Result<Vec<Kind>, Failure> {
    Ok(vec![Kind::CourseBuilder])
}

fn call(_handler: Kind, input: &[u8]) -> Result<Vec<u8>, Failure> {
    guest::log(Level::Info, "building the connected rally");
    program::run(&mut Game, input).map_err(Failure)
}

rc2k_program::program!(init, call);
