//! When a mod program's store is written to its file: at most once in `SAVE_EVERY`, so a handler
//! that writes every frame does not cost a write to the disk every frame; and after a failed
//! write, later and later (up to `MOST_BACK_OFF`), told to the player once for the whole run of
//! failures, not once for each try.

use std::time::Duration;

/// The shortest time between two writes of one store.
pub const SAVE_EVERY: Duration = Duration::from_secs(5);
/// The longest wait after failed writes.
pub const MOST_BACK_OFF: Duration = Duration::from_secs(300);

/// The pace of one store's saves. Times are given as the time since any fixed start the caller
/// keeps (the core reads no clock), the same start every time.
#[derive(Clone, Debug, Default)]
pub struct SavePace {
    /// No write is due before this (none: the first write is not held back).
    not_before: Option<Duration>,
    /// How many writes in a row failed.
    failures: u32,
}

impl SavePace {
    /// A pace whose first write is due at once.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a write may be made at `now`.
    pub fn due(&self, now: Duration) -> bool {
        self.not_before.is_none_or(|at| now >= at)
    }

    /// A write was made at `now`: the next one waits `SAVE_EVERY`.
    pub fn saved(&mut self, now: Duration) {
        self.not_before = Some(now + SAVE_EVERY);
        self.failures = 0;
    }

    /// A write failed at `now`: the next one waits twice as long as after the one before (from
    /// `SAVE_EVERY` up to `MOST_BACK_OFF`). True for the first failure of a run, the only one to
    /// be told.
    pub fn failed(&mut self, now: Duration) -> bool {
        let first = self.failures == 0;
        let shifts = self.failures.min(16);
        let wait = SAVE_EVERY.saturating_mul(1 << shifts).min(MOST_BACK_OFF);
        self.not_before = Some(now + wait);
        self.failures = self.failures.saturating_add(1);
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_write_is_at_once_and_the_next_waits() {
        let now = Duration::ZERO;
        let mut pace = SavePace::new();
        assert!(pace.due(now));
        pace.saved(now);
        assert!(!pace.due(now + SAVE_EVERY - Duration::from_millis(1)));
        assert!(pace.due(now + SAVE_EVERY));
    }

    #[test]
    fn failures_back_off_to_a_limit_and_are_told_once() {
        let now = Duration::ZERO;
        let mut pace = SavePace::new();
        assert!(pace.failed(now));
        assert!(!pace.due(now + SAVE_EVERY - Duration::from_millis(1)));
        assert!(pace.due(now + SAVE_EVERY));
        assert!(!pace.failed(now));
        assert!(!pace.due(now + SAVE_EVERY * 2 - Duration::from_millis(1)));
        assert!(pace.due(now + SAVE_EVERY * 2));
        for _ in 0..40 {
            assert!(!pace.failed(now));
        }
        assert!(!pace.due(now + MOST_BACK_OFF - Duration::from_millis(1)));
        assert!(pace.due(now + MOST_BACK_OFF));
        // A write that works ends the run: the next failure is told again.
        pace.saved(now);
        assert!(pace.failed(now));
    }
}
