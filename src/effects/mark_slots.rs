//! The matrix a mark slot is turned by (the slots themselves: `mark_slots_store`).

use crate::race::owner_frame::Frame;

/// A matrix a mark slot is turned by. The view place matrix is the only one
/// `effects::add_mark_slot` is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotMatrix {
    /// The frame's `view_place` matrix.
    ViewPlace,
}

impl SlotMatrix {
    /// The matrix now.
    pub(super) fn matrix(self, frame: &Frame) -> crate::scene::matrix::Matrix {
        match self {
            SlotMatrix::ViewPlace => frame.view_kept.borrow().view_place,
        }
    }
}
