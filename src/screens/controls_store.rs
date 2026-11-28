//! The controller screen's variables: the binding being learnt and the names the bindings are
//! drawn with. A struct of plain cells,
//! one static.

use rc2k_core::input::devices::Learning;
use std::cell::Cell;

/// The controller screen's variables.
pub struct ControlsScreen {
    /// The control learning and when it began, while one learns (the keys are not looked at).
    pub learning: Cell<Option<Learning>>,
    /// The axis (0 ..= 5) the axes list opened the axis page for.
    pub axis: Cell<u8>,
    /// The page of controls the buttons page shows (0 or 1).
    pub page: Cell<usize>,
    /// The string ids of the directions of a pad (a device kind below 2).
    pub pad_names: [u16; 9],
    /// The string ids of the directions of a stick.
    pub stick_names: [u16; 9],
}

impl ControlsScreen {
    /// The pad's direction names.
    pub fn pad(&self) -> [u16; 9] {
        self.pad_names
    }

    /// The stick's direction names.
    pub fn stick(&self) -> [u16; 9] {
        self.stick_names
    }
}

impl ControlsScreen {
    pub const fn new() -> Self {
        ControlsScreen {
            learning: Cell::new(None),
            axis: Cell::new(0),
            page: Cell::new(0),
            pad_names: [0, 0x3C4, 0x3C3, 0, 0x3C1, 0, 0, 0, 0x3C2],
            stick_names: [0, 0x3B2, 0x3B1, 0, 0x3C1, 0, 0, 0, 0x3C2],
        }
    }
}
