//! A replay of more than two cars is heard with every recorded car (each has a sound object of
//! its own). Watched in one view, the sounds are placed from the followed car, so the cars far
//! from it are quiet; in a split screen each car keeps its own place, as in the race.

use crate::race::owner::Race;
use crate::race::owner_shared::RaceShared;
use std::sync::atomic::Ordering::Relaxed;

/// Whether the cars of the replay now viewed are all heard (set with the sound objects).
pub fn set(shared: &RaceShared, on: bool) {
    shared.every_car_heard.store(on, Relaxed);
}

/// Whether every car of a viewed replay is heard.
pub fn is_on(shared: &RaceShared) -> bool {
    shared.every_car_heard.load(Relaxed)
}

/// The camera place `car`'s sounds are placed against when it is not the car's own: the
/// followed car's (the first view's) while every car is heard in one view, else none.
pub fn listener_place(shared: &RaceShared) -> Option<[f32; 3]> {
    if is_on(shared) && shared.view().views == 1 {
        shared
            .car_blocks()
            .of(shared.view().view_blocks[0])
            .map(|listener| listener.camera_position)
    } else {
        None
    }
}

/// The car models of the viewed replay when it has more than two cars (and so every car is
/// heard), as `rc2k_core::race::replay_v2::Extension::heard_cars` says.
pub fn every_car_kinds(race: &Race) -> Option<Vec<u32>> {
    race.replay
        .v2()
        .lock()
        .ext
        .as_ref()
        .and_then(rc2k_core::race::replay_v2::Extension::heard_kinds)
}
