//! Whether the screen has its surfaces yet: the platform layer says so when it makes the screen;
//! the clear functions test it.

use std::cell::Cell;

/// The screen's surfaces.
pub struct Surfaces {
    /// The screen has its surfaces.
    pub present: Cell<bool>,
}

impl Surfaces {
    /// No surfaces yet.
    pub const fn new() -> Self {
        Surfaces {
            present: Cell::new(false),
        }
    }
}
