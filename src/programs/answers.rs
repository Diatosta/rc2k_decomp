//! The answers to a program's `query` calls: what the game has now (the registry), the mod's own
//! settings and the progress the game keeps, behind the topic table of
//! `rc2k_core::programs::answers`.
//!
//! The sources are taken once, when a program's instance is made (and again when the mods change:
//! the instance is made again then), so every query of a call is answered from the same snapshot.

use crate::owners::Owners;
use rc2k_core::programs::answers::{Progress, Sources};
use std::sync::Arc;

/// The sources for the program of the mod `mod_id`. The menus' place is set by whoever calls the
/// program. The game keeps no progress a program may read yet: those topics are refused
/// (`AnswerError::NotKept`) until it does.
pub(crate) fn take(o: Owners<'static>, mod_id: &str) -> Result<Arc<Sources>, String> {
    Ok(Arc::new(Sources::new(
        crate::programs::content::registry(o)?,
        crate::mods::setting_records(mod_id)?,
        Progress::default(),
    )))
}
