//! A course builder that builds nothing: it reads one of the stage's files, tells the loading bar,
//! writes to the log and answers with a report of what it read, and nothing else.
//!
//! This is the raw form: a block in, a block out; real builders use `course_builder!`. It is raw
//! because a course builder answers a whole course (course file, banks, sections, timed lines) and
//! this program answers only a report, which the game's tests check byte for byte. `init` says
//! which job the program does, `call` does it, and `program!` exports what the game calls. The
//! instance lives for the session, so a static keeps what the program wants to remember between
//! calls.
#![deny(unsafe_code)]

use rc2k_program::block::BlockWriter;
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::kind::Kind;
use rc2k_program::tags::course_builder::OUT_REPORT;
use std::sync::atomic::{AtomicU32, Ordering};

/// The file the program reads: a game path, as the game names its files.
const SETTINGS: &str = "files/levels/level41/localdat";

/// How many times a handler has been called in this session.
static CALLS: AtomicU32 = AtomicU32::new(0);

fn init() -> Result<Vec<Kind>, Failure> {
    Ok(vec![Kind::CourseBuilder])
}

fn call(_handler: Kind, _input: &[u8]) -> Result<Vec<u8>, Failure> {
    let call = CALLS.fetch_add(1, Ordering::Relaxed) + 1;
    guest::log(Level::Info, "reading the stage's settings");
    guest::progress(0, 2)?;
    let settings = guest::read_file(SETTINGS)?;
    guest::progress(1, 2)?;
    let report = format!("{SETTINGS}: {} bytes\ncall {call}\n", settings.len());
    let mut block = BlockWriter::new();
    block.record(OUT_REPORT, report.as_bytes())?;
    Ok(block.finish())
}

rc2k_program::program!(init, call);
