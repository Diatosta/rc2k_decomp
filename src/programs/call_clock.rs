//! A program call's time: the processor time of the thread that runs it (the game's thread for the
//! interface's calls, the program's own for a build), not the clock. A machine busy with other
//! work makes a call take longer by the clock while the call runs no more of its own: only what
//! the call ran is held against its limit. Where the system gives no thread's processor time (the
//! browser) the clock is the measure, and the program log says so once.

use crate::platform::thread_clock::{CpuStamp, Measure, measure};
use std::sync::Once;
use std::time::Duration;

/// A call's clock: the time it has run since it began, and its limit.
#[derive(Clone, Copy, Debug)]
pub(super) struct CallClock {
    started: CpuStamp,
    limit: Duration,
}

impl CallClock {
    /// A call that begins now on the calling thread, held to `limit` of its processor time.
    pub(super) fn start(limit: Duration) -> Self {
        say_measure();
        Self {
            started: CpuStamp::now(),
            limit,
        }
    }

    /// The processor time the call has run (read on the thread that runs it).
    pub(super) fn used(&self) -> Duration {
        self.started.elapsed()
    }

    /// Whether the call has run its limit.
    pub(super) fn is_over(&self) -> bool {
        self.used() >= self.limit
    }

    /// The clock's time since the call began (what the player waited).
    pub(super) fn wall(&self) -> Duration {
        self.started.wall_elapsed()
    }
}

/// The processor time a piece of work on the calling thread takes from here: what the mods' HUD
/// costs a frame is measured with it.
pub(super) fn work_started() -> CpuStamp {
    say_measure();
    CpuStamp::now()
}

/// The log is told once when calls are measured by the clock.
fn say_measure() {
    static SAID: Once = Once::new();
    if let Measure::Clock(why) = measure() {
        SAID.call_once(|| {
            crate::program_log::log(&format!(
                "programs: the time limits of a call are measured by the clock, not by its processor time: {why}"
            ));
        });
    }
}
