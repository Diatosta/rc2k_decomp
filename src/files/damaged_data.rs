//! A data file of the game (a stage's, an object's, a packed one) that does not hold what it
//! should: logged with the reason, then given back as a trouble the game goes back from.

use crate::errors::{Recover, Refused};

/// `what` (the file, for the log) is damaged for `why`; `message` is what the player is told.
pub fn damaged_data(message: &'static str, what: &str, why: &str) -> Refused {
    crate::program_log::log(&format!("files: {what} is damaged: {why}"));
    Recover(message).into()
}
