//! The screenshot switch.

use std::cell::Cell;

pub struct Shots {
    /// 1 = screenshots on (the `screensnapshot` setting in `var\ral.cfg`).
    pub on: Cell<u32>,
}

impl Shots {
    pub const fn new() -> Self {
        Shots { on: Cell::new(0) }
    }
}
