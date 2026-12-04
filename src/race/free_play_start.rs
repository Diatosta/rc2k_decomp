//! Whether a free play race starts its car at the start line. A race begun from a front end that
//! has run a race before leaves the car where it was; the developer tools ask for the start line
//! when the car's place would not make sense (another course, or no race yet).

use crate::race::owner_shared::RaceShared;
use std::sync::atomic::Ordering::Relaxed;

/// Says whether free play starts at the start line.
#[cfg(debug_ui)]
pub fn set(shared: &RaceShared, on: bool) {
    shared.free_play_at_start.store(on, Relaxed);
}

/// Whether free play starts at the start line.
pub fn is_on(shared: &RaceShared) -> bool {
    shared.free_play_at_start.load(Relaxed)
}
