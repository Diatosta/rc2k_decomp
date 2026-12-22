//! What the player is told of a kept file (the options, the best times, the mods' records) that
//! could not be written: the reason goes to the log, the notice to the screen (once in a run for
//! the same file), and the game goes on, so that one file that cannot be written never keeps
//! the others from being saved.

/// Logs `why` and tells the player that `file` (its name) was not saved.
pub fn tell(file: &str, why: &str) {
    crate::program_log::log(&format!("saves: {file} was not saved: {why}"));
    crate::notices::notice_with_once(
        &format!("not saved {file}"),
        rc2k_core::strings::own::id::NOT_SAVED,
        file,
    );
}
