//! The shutdown thread's routine, started by `threading::request_quit`: "SHUTDOWN:START"
//! logged, the input, audio and network receive threads waited for (all of them, three seconds
//! at most) and their handles let go, "SHUTDOWN:workers " and how the wait ended logged, then
//! "SHUTDOWN:DONE". A fatal error on this thread enters it again. The quit switch
//! ends the game's own loop; nothing is sent to the window.

use crate::logfile::write_line::log_text;
use crate::platform::sync::{ThreadHandle, Wait, wait_all};
use crate::threading::thread_slot::SlotThread;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Ends the thread.
pub(super) fn shutdown_thread() -> Result<(), crate::errors::Refused> {
    log_text(b"SHUTDOWN:START", true, 2);
    let running = &SlotThread::Shutdown.slot().running;
    running.store(true, Ordering::SeqCst);
    let ended = wait_for_threads();
    log_text(b"SHUTDOWN:workers ", false, 2);
    log_text(
        match ended {
            Wait::Signalled => b"ended",
            Wait::TimedOut => b"timed out",
        },
        true,
        2,
    );
    running.store(false, Ordering::SeqCst);
    log_text(b"SHUTDOWN:DONE", true, 2);
    // The routine's end ends its thread.
    Ok(())
}

/// The worker threads that were started waited for, three seconds at most, and their handles
/// let go; how the wait ended.
fn wait_for_threads() -> Wait {
    use rc2k_core::threading::{WAIT_MS, wait_order};
    let handles = wait_order(SlotThread::WORKERS.map(|thread| thread.slot().take_handle()));
    let started: Vec<ThreadHandle> = handles.into_iter().flatten().collect();
    wait_all(&started, Duration::from_millis(WAIT_MS))
}
