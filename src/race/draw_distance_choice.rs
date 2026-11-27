//! How far the world is drawn (`rc2k_core::race::draw_distance::DrawDistance`), chosen in the
//! options and kept in `rc2k.toml` (`draw_distance`). Only the drawing reads it.

use rc2k_core::race::draw_distance::DrawDistance;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

static CHOICE: AtomicU8 = AtomicU8::new(0);

pub fn get() -> DrawDistance {
    DrawDistance::ALL[usize::from(CHOICE.load(Relaxed)).min(DrawDistance::ALL.len() - 1)]
}

pub fn set(choice: DrawDistance) {
    let at = DrawDistance::ALL
        .iter()
        .position(|&d| d == choice)
        .unwrap_or(0);
    CHOICE.store(at as u8, Relaxed);
}

/// One choice on (`up`) or back.
pub fn step(up: bool) {
    set(get().step(up));
}
