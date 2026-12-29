//! Applying a program's ops to the document: every op is checked again as it is applied, against
//! the document and the course as they are then, and a call's ops are all applied or none are.

use super::history::Touched;
use rc2k_program::editor::ops::Op;

/// What a call's ops did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    /// The ids of the entries the call added, in order.
    pub added: Vec<u32>,
    /// The steps of undo it made.
    pub steps: usize,
    /// The ops that do not change the document (a selection, a status line, a popup, faces to
    /// hide), checked, in order: the editor carries them out.
    pub effects: Vec<Op>,
    /// The phases of the entries it changed.
    pub touched: Touched,
}
