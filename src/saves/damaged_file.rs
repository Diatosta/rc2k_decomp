//! What the player is told of a kept file that is there and cannot be used (a cut or garbled
//! saved game, replay, options file or best times): the reason goes to the log, the notice to
//! the screen, and the game goes on without the file.

/// Logs `why` and tells the player (once in a run for the same file) with the notice `id`,
/// `what` the text's "{}" (a slot's number, a file's name).
pub fn tell(id: u32, what: &str, why: &str) {
    crate::program_log::log(&format!("saves: {what} is damaged: {why}"));
    crate::error_dialog::notice_with_once(&format!("damaged {id} {what}"), id, what);
}
