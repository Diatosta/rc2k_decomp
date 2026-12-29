//! The refused mods as the stage editor reads them, to be put right: what is wrong with each
//! (`rc2k_core::mods::repair`) and the stages it can open. Nothing else in the game asks this: a
//! refused mod's stages are in no list of stages, no race and no records.
//!
//! A refused mod's folder is read again for its faults when they are first asked for (the mods' scan
//! keeps the first alone), and they are kept until the mods are read again.

use rc2k_core::mods::repair::Told;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// What was found of each refused mod asked for, by its id, with the refusal it was found for.
static FOUND: Mutex<BTreeMap<String, (String, Arc<Told>)>> = Mutex::new(BTreeMap::new());

fn found() -> std::sync::MutexGuard<'static, BTreeMap<String, (String, Arc<Told>)>> {
    FOUND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The mods were read again: what was found of them before is of files that may have changed.
pub(super) fn forget() {
    found().clear();
}
