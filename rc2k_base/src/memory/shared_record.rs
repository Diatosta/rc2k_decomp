//! A record two threads share: copied out and in whole, each under a lock for the copy only.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// A record shared by two threads: read as a copy, written whole or changed under the lock. A
/// thread that panicked while holding the lock leaves the record as it was last written.
pub struct SharedRecord<T: Copy>(Mutex<T>);

impl<T: Copy> SharedRecord<T> {
    pub const fn new(record: T) -> Self {
        Self(Mutex::new(record))
    }

    fn locked(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A copy of the record.
    pub fn get(&self) -> T {
        *self.locked()
    }

    pub fn set(&self, record: T) {
        *self.locked() = record;
    }

    /// The record changed by `change`, under the lock.
    pub fn update(&self, change: impl FnOnce(&mut T)) {
        change(&mut self.locked());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_is_read_whole_and_changed_under_the_lock() {
        let record = SharedRecord::new((1u32, true));
        assert_eq!(record.get(), (1, true));
        record.update(|r| r.0 += 1);
        assert_eq!(record.get(), (2, true));
        record.set((7, false));
        assert_eq!(record.get(), (7, false));
    }
}
