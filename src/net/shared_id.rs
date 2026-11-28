//! A DirectPlay id both the game's thread and the receiving thread may reach: one atomic word,
//! 0 meaning no id (DirectPlay hands out no id 0), read and written as an `Option`.

use std::sync::atomic::{AtomicU32, Ordering};

/// The id DirectPlay's layer reads as "no object / no player".
pub const NO_ID: u32 = 0;

/// An id that may be missing, shared between threads.
pub struct SharedId(AtomicU32);

impl SharedId {
    /// No id.
    pub const fn none() -> Self {
        Self(AtomicU32::new(NO_ID))
    }

    /// The id, if there is one.
    pub fn get(&self) -> Option<u32> {
        Some(self.0.load(Ordering::Relaxed)).filter(|&id| id != NO_ID)
    }

    /// The id as DirectPlay's layer takes it: `NO_ID` when there is none.
    pub fn raw(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }

    /// The id set (`NO_ID` makes it none).
    pub fn set(&self, id: u32) {
        self.0.store(id, Ordering::Relaxed);
    }

    /// No id.
    pub fn clear(&self) {
        self.set(NO_ID);
    }

    /// The id taken, leaving none.
    pub fn take(&self) -> Option<u32> {
        Some(self.0.swap(NO_ID, Ordering::SeqCst)).filter(|&id| id != NO_ID)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An id reads back as set, none as `None`, and taking leaves none.
    #[test]
    fn an_id_is_an_option() {
        let id = SharedId::none();
        assert_eq!(id.get(), None);
        id.set(7);
        assert_eq!((id.get(), id.raw()), (Some(7), 7));
        assert_eq!(id.take(), Some(7));
        assert_eq!((id.get(), id.take(), id.raw()), (None, None, NO_ID));
    }
}
