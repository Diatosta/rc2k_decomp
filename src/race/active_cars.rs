//! The cars in force: the game's 34 with the patches of the mods in force written in
//! (`rc2k_core::race::car_def`), as the spec records (`CarSpecs`) and the kind tables
//! (`KindTables`) the race reads.
//!
//! The set changes only between races (`mods::put_in_force`). A set is made once per distinct list
//! of patches and kept for the rest of the run, so a race holds plain `&'static` tables; a run
//! makes as many as the lists of patches the player switched through, each some 8 KB.

use crate::race::car_specs_store::CarSpecs;
use crate::race::kind_store::KindTables;
use rc2k_core::race::car_def::{CarPatch, cars_with};
use std::sync::{Mutex, MutexGuard, RwLock};

/// The tables made from one list of patches.
pub struct ActiveCars {
    patches: Vec<CarPatch>,
    pub specs: CarSpecs,
    pub kinds: KindTables,
}

/// Every set made, the game's own (no patches) first.
static MADE: Mutex<Vec<&'static ActiveCars>> = Mutex::new(Vec::new());
/// The set in force; the game's own while nothing was put in force.
static IN_FORCE: RwLock<Option<&'static ActiveCars>> = RwLock::new(None);

fn made() -> MutexGuard<'static, Vec<&'static ActiveCars>> {
    MADE.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The set of `patches`, made when it was not yet.
fn set_of(patches: &[CarPatch]) -> &'static ActiveCars {
    let mut made = made();
    if let Some(found) = made.iter().find(|a| a.patches == patches) {
        return found;
    }
    let cars = cars_with(patches);
    // Leaked on purpose: see the module's text.
    let set: &'static ActiveCars = Box::leak(Box::new(ActiveCars {
        patches: patches.to_vec(),
        specs: CarSpecs::of(&cars),
        kinds: KindTables::of(&cars),
    }));
    made.push(set);
    set
}

/// The cars in force.
pub fn active() -> &'static ActiveCars {
    let held = *IN_FORCE
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    held.unwrap_or_else(|| set_of(&[]))
}

/// The spec records in force.
pub fn specs() -> &'static CarSpecs {
    &active().specs
}

/// The kind tables in force.
pub fn kinds() -> &'static KindTables {
    &active().kinds
}

/// Puts the cars made with `patches` in force.
pub fn put_in_force(patches: &[CarPatch]) {
    let set = set_of(patches);
    *IN_FORCE
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(set);
}
