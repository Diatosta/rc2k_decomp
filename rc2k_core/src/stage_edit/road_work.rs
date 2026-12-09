//! The state of a road build that another thread can watch and cancel: how far it has come and
//! whether the player asked it to stop. The build looks at it between roads, between pairs of
//! roads and every few hundred cuts, so a very long road never holds the editor.

use super::EditError;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// What a cancelled build says as its refusal.
pub const CANCELLED: &str = "the road build was cancelled";

/// Progress is kept in this many parts.
const PARTS: u32 = 10_000;

/// A road build in progress: shared between the thread that builds and the one that watches.
#[derive(Debug, Default)]
pub struct RoadWork {
    cancelled: AtomicBool,
    done: AtomicU32,
}

impl RoadWork {
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the build to stop at its next look.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// How much of the build is done, from 0 to 1.
    pub fn progress(&self) -> f32 {
        self.done.load(Ordering::Relaxed) as f32 / PARTS as f32
    }

    /// Says how much is done (`share`, 0 to 1; never taken back) and stops the build if it was
    /// cancelled.
    pub(super) fn reached(&self, share: f64) -> Result<(), EditError> {
        let parts = (share.clamp(0.0, 1.0) * f64::from(PARTS)) as u32;
        self.done.fetch_max(parts, Ordering::Relaxed);
        self.look()
    }

    /// Stops the build if it was cancelled.
    pub(super) fn look(&self) -> Result<(), EditError> {
        if self.is_cancelled() {
            Err(EditError::new(CANCELLED))
        } else {
            Ok(())
        }
    }
}

/// Whether a refusal is the cancelled build's own.
pub fn was_cancelled(why: &EditError) -> bool {
    why.0 == CANCELLED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_only_goes_forward_and_a_cancel_stops_the_next_look() {
        let work = RoadWork::new();
        assert!(work.reached(0.5).is_ok());
        assert!(work.reached(0.25).is_ok());
        assert!((work.progress() - 0.5).abs() < 1e-3);
        work.cancel();
        let why = work.reached(0.6).unwrap_err();
        assert!(was_cancelled(&why));
        assert!(work.look().is_err());
    }
}
