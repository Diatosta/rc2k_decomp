//! The receiving thread's event handle, which both the game's thread and the receiving thread
//! may reach: one atomic word, 0 meaning no event (the platform hands out no handle 0).

use std::sync::atomic::{AtomicU32, Ordering};

/// The word that stands for no event handle.
const NO_EVENT: u32 = 0;

/// An event handle that may be missing, shared between threads.
pub struct SharedEvent(AtomicU32);

impl SharedEvent {
    /// No event.
    pub const fn none() -> Self {
        Self(AtomicU32::new(NO_EVENT))
    }

    /// The handle as the platform's calls take it (0 when there is none).
    pub fn raw(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }

    /// The handle set.
    pub fn set(&self, handle: u32) {
        self.0.store(handle, Ordering::Relaxed);
    }

    /// The handle taken, leaving none.
    pub fn take(&self) -> Option<u32> {
        Some(self.0.swap(NO_EVENT, Ordering::SeqCst)).filter(|&handle| handle != NO_EVENT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A handle reads back as set, and taking it leaves none.
    #[test]
    fn a_handle_is_taken_once() {
        let event = SharedEvent::none();
        assert_eq!((event.raw(), event.take()), (0, None));
        event.set(7);
        assert_eq!(event.raw(), 7);
        assert_eq!(event.take(), Some(7));
        assert_eq!((event.raw(), event.take()), (0, None));
    }
}
