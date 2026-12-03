//! What the game and a running program share: the player's cancel, and how far the work is.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// One run's cancel flag and progress. The game's thread sets the first and reads the second; the
/// thread the program runs on does the opposite.
#[derive(Debug, Default)]
pub struct Control {
    cancelled: AtomicBool,
    progress: AtomicU64,
}

impl Control {
    pub fn new() -> Self {
        Self::default()
    }

    /// The player cancelled.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// The program says it has done `done` of `total`.
    pub fn set_progress(&self, done: u32, total: u32) {
        self.progress.store(
            (u64::from(done) << 32) | u64::from(total),
            Ordering::Relaxed,
        );
    }

    /// The last `(done, total)` the program said, `(0, 0)` before any.
    pub fn progress(&self) -> (u32, u32) {
        let both = self.progress.load(Ordering::Relaxed);
        ((both >> 32) as u32, both as u32)
    }

    /// How far, from 0 to 1 (0 when no total is known).
    pub fn fraction(&self) -> f32 {
        match self.progress() {
            (_, 0) => 0.0,
            (done, total) => (done.min(total) as f32) / (total as f32),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_and_cancel_are_kept() {
        let c = Control::new();
        assert_eq!(
            (c.progress(), c.is_cancelled(), c.fraction()),
            ((0, 0), false, 0.0)
        );
        c.set_progress(1, 4);
        assert_eq!(c.fraction(), 0.25);
        c.set_progress(9, 4);
        assert_eq!(c.fraction(), 1.0);
        c.cancel();
        assert!(c.is_cancelled());
    }
}
