//! The document's undo and redo: steps of entry changes, each reversible exactly.

/// Which phases a set of changes touched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    pub before_build: bool,
    pub after_build: bool,
}
