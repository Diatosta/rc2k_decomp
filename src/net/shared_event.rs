//! The receiving thread's event, which both the game's thread and the receiving thread may
//! reach: made at the network's set-up, let go at its shut-down.

use crate::platform::sync::Event;
use std::sync::Mutex;

/// An event that may be missing, shared between threads.
pub struct SharedEvent(Mutex<Option<Event>>);

impl SharedEvent {
    /// No event.
    pub const fn none() -> Self {
        Self(Mutex::new(None))
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Option<Event>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The event (the same one the other holders have), none before the set-up.
    pub fn get(&self) -> Option<Event> {
        self.slot().clone()
    }

    /// The event set to `event`.
    pub fn put(&self, event: Event) {
        *self.slot() = Some(event);
    }

    /// The event taken, leaving none.
    pub fn take(&self) -> Option<Event> {
        self.slot().take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sync::{EventReset, EventStart, Wait};
    use std::time::Duration;

    /// An event reads back as the same one, and taking it leaves none.
    #[test]
    fn an_event_is_taken_once() {
        let shared = SharedEvent::none();
        assert!(shared.get().is_none() && shared.take().is_none());
        shared.put(Event::new(EventReset::Auto, EventStart::Clear));
        shared.get().unwrap().set();
        let taken = shared.take().unwrap();
        assert_eq!(taken.wait(Duration::ZERO), Wait::Signalled);
        assert!(shared.get().is_none() && shared.take().is_none());
    }
}
