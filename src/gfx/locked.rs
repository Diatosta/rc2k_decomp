//! The surface-locked switch.

use std::cell::Cell;

/// The surface-locked switch.
pub struct Locked {
    /// The screen's surface is locked for drawing.
    pub surface: Cell<bool>,
}

impl Locked {
    pub const fn new() -> Self {
        Locked {
            surface: Cell::new(false),
        }
    }
}
