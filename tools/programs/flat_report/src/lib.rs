//! The game's test program: a course builder that builds nothing. It reads one of a stage's
//! files, moves the loading bar, writes to the log and answers a report of what it read. The
//! game's tests build it and run it (`src/programs/tests.rs`) to check the game's functions a
//! program calls (`guest::read_file`, `guest::progress`, `guest::log`) and that a program's
//! memory stays between calls.
//!
//! It is in the raw form, `program!`: `init` names the job the program does, and `call` is given
//! the game's input block as bytes and answers the output block as bytes. It is raw because its
//! answer is a report and no course, which the typed form (`rc2k_program::course_builder!`,
//! whose function returns a `Course`) cannot answer and a race would refuse. A course builder
//! to learn from is `rebuild_test/builder`, or the example of `rc2k_program::builder`.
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

/// Called once, when the game starts the program: the one job the program does.
fn init() -> Result<Vec<Kind>, Failure> {
    Ok(vec![Kind::CourseBuilder])
}

/// Called by the game for a course: the input block in (not read here), the output block out.
fn call(_handler: Kind, _input: &[u8]) -> Result<Vec<u8>, Failure> {
    // The program stays in memory between calls: the count goes up with each.
    let call = CALLS.fetch_add(1, Ordering::Relaxed) + 1;
    // A line in the game's log.
    guest::log(Level::Info, "reading the stage's settings");
    // The loading bar: none of two steps done. An error here is the player's cancel.
    guest::progress(0, 2)?;
    // The file, whole, as the game holds it.
    let settings = guest::read_file(SETTINGS)?;
    guest::progress(1, 2)?;
    // The output block: one record, the report.
    let report = format!("{SETTINGS}: {} bytes\ncall {call}\n", settings.len());
    let mut block = BlockWriter::new();
    block.record(OUT_REPORT, report.as_bytes())?;
    Ok(block.finish())
}

// Connects `init` and `call` to the game.
rc2k_program::program!(init, call);
