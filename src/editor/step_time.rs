//! What a step of the editor's work cost, told in the program's log: the processor time of the
//! thread that ran it, and the time by the clock beside it (a busy machine makes the clock's
//! longer, not the processor's).

use crate::platform::thread_clock::CpuStamp;
use std::time::Duration;

/// A frame of the editor that takes longer than this by the clock is told in the log.
pub(super) const SLOW_FRAME: Duration = Duration::from_millis(100);

/// A step being timed, from where it was started on this thread.
#[derive(Clone, Copy)]
pub(super) struct StepTime(CpuStamp);

impl StepTime {
    pub(super) fn start() -> Self {
        Self(CpuStamp::now())
    }

    /// The processor time and the clock's time since the start, in milliseconds.
    pub(super) fn millis(&self) -> (u128, u128) {
        (
            self.0.elapsed().as_millis(),
            self.0.wall_elapsed().as_millis(),
        )
    }

    /// The clock's time since the start.
    pub(super) fn clock(&self) -> Duration {
        self.0.wall_elapsed()
    }

    /// Tells the log what the step `what` took.
    pub(super) fn log(&self, what: &str) {
        crate::program_log::log(&said(what, self.millis()));
    }
}

/// The log's line for a step `what` that took `millis` (processor, clock).
fn said(what: &str, (processor, clock): (u128, u128)) -> String {
    format!("editor: {what}: {processor} ms of processor time ({clock} ms by the clock)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_told_with_both_times() {
        assert_eq!(
            said("the roads laid", (12, 340)),
            "editor: the roads laid: 12 ms of processor time (340 ms by the clock)"
        );
    }
}
