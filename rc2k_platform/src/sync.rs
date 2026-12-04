//! The game's threads and events on std.
//!
//! An `Event` and a `ThreadHandle` are shared handles on a gate: a state under a `Mutex` with a
//! `Condvar` for its waiters. Dropping the last handle on one frees it; a thread runs on without
//! its handle. Thread ids are numbers given by this module, 1 up, one per thread for its life; a
//! slot's thread gets its id before it starts.

#![allow(unsafe_code)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What a wait ended in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// The waiter was let through.
    Signalled,
    /// The time ran out first.
    TimedOut,
}

/// A state that is open or shut and wakes its waiters when it opens.
struct Gate {
    open: Mutex<bool>,
    changed: Condvar,
    /// Whether the waiter let through shuts it again (an auto-reset event).
    shuts_behind: bool,
}

impl Gate {
    fn new(open: bool, shuts_behind: bool) -> Arc<Gate> {
        Arc::new(Gate {
            open: Mutex::new(open),
            changed: Condvar::new(),
            shuts_behind,
        })
    }

    fn lock(&self) -> MutexGuard<'_, bool> {
        self.open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Opened, and its waiters woken.
    fn open(&self) {
        *self.lock() = true;
        self.changed.notify_all();
    }

    /// Waits until the gate lets the thread through (taking its pass if it shuts behind) or
    /// `until` passes (None: never).
    fn wait_until(&self, until: Option<Instant>) -> Wait {
        let mut open = self.lock();
        loop {
            if *open {
                *open = !self.shuts_behind;
                return Wait::Signalled;
            }
            open = match until {
                None => self
                    .changed
                    .wait(open)
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
                Some(until) => {
                    let now = Instant::now();
                    if now >= until {
                        return Wait::TimedOut;
                    }
                    self.changed
                        .wait_timeout(open, until - now)
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .0
                }
            };
        }
    }
}

// ---- thread ids ----

static NEXT_ID: AtomicU32 = AtomicU32::new(1);

thread_local! {
    #[cfg_attr(
        target_os = "android",
        allow(
            clippy::missing_const_for_thread_local,
            reason = "clippy reports an initializer that is already const when building for Android"
        )
    )]
    static ID: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Whether `spawn` made the thread (`exit_thread` unwinds only there).
    #[cfg_attr(
        target_os = "android",
        allow(
            clippy::missing_const_for_thread_local,
            reason = "clippy reports an initializer that is already const when building for Android"
        )
    )]
    static SPAWNED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// An id for a thread `spawn` will start (a slot gets it before its thread runs).
pub fn new_thread_id() -> u32 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// The running thread's id: given at its first asking, or before it
/// started for a thread `spawn` made.
pub fn thread_id() -> u32 {
    ID.with(|id| {
        if id.get() == 0 {
            id.set(NEXT_ID.fetch_add(1, Ordering::Relaxed));
        }
        id.get()
    })
}

// ---- events ----

/// How an event is cleared once a waiter has been let through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventReset {
    /// The first waiter through clears it.
    Auto,
    /// It stays set until cleared by hand.
    Manual,
}

/// Whether a new event starts set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventStart {
    Clear,
    Set,
}

/// An event, set from any thread and waited for on another. Clones are the same event.
#[derive(Clone)]
pub struct Event(Arc<Gate>);

impl Event {
    pub fn new(reset: EventReset, start: EventStart) -> Event {
        Event(Gate::new(
            start == EventStart::Set,
            reset == EventReset::Auto,
        ))
    }

    /// The event set and its waiters woken.
    pub fn set(&self) {
        self.0.open();
    }

    /// Waits for the event to be set, `timeout` at most.
    pub fn wait(&self, timeout: Duration) -> Wait {
        self.0.wait_until(Some(Instant::now() + timeout))
    }
}

// ---- threads ----

/// The marker `exit_thread` unwinds with.
struct ThreadExit;

/// A started thread, as the shutdown waits for it. Dropping it lets the thread run on.
pub struct ThreadHandle(Arc<Gate>);

impl ThreadHandle {
    /// Waits for the thread to end, `timeout` at most.
    pub fn wait(&self, timeout: Duration) -> Wait {
        wait_all(std::slice::from_ref(self), timeout)
    }
}

/// Waits for every thread of `threads` to end, `timeout` at most for all of them.
pub fn wait_all(threads: &[ThreadHandle], timeout: Duration) -> Wait {
    let until = Instant::now() + timeout;
    for thread in threads {
        if thread.0.wait_until(Some(until)) == Wait::TimedOut {
            return Wait::TimedOut;
        }
    }
    Wait::Signalled
}

/// A thread started on `routine` with the id `id` (`new_thread_id`): its handle. A routine that
/// panics ends the program; None if the system starts no thread.
pub fn spawn(name: &str, id: u32, routine: impl FnOnce() + Send + 'static) -> Option<ThreadHandle> {
    let ended = Gate::new(false, false);
    let mine = ended.clone();
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            ID.with(|cell| cell.set(id));
            SPAWNED.with(|cell| cell.set(true));
            let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(routine));
            mine.open();
            if let Err(payload) = ended
                && !payload.is::<ThreadExit>()
            {
                crate::ffi::process::finish(
                    &format!(
                        "sync: the thread {id} ({:?}) panicked",
                        std::thread::current().name()
                    ),
                    1,
                );
            }
        })
        .ok()?;
    Some(ThreadHandle(ended))
}

/// Ends the running thread, from any depth of a thread `spawn` made: it
/// unwinds to the thread's start. On another thread it ends the program.
pub fn exit_thread() -> ! {
    if !SPAWNED.with(std::cell::Cell::get) {
        crate::ffi::process::finish("sync: a thread not started here was to end itself", 1);
    }
    std::panic::resume_unwind(Box::new(ThreadExit))
}

/// The running thread's priority (0 normal, 1 .. 14 above, 15 time-critical, below 0 lower),
/// through SDL.
pub fn set_priority(priority: i32) {
    use sdl3_sys::thread::*;
    let p = match priority {
        15.. => SDL_THREAD_PRIORITY_TIME_CRITICAL,
        1..=14 => SDL_THREAD_PRIORITY_HIGH,
        0 => SDL_THREAD_PRIORITY_NORMAL,
        _ => SDL_THREAD_PRIORITY_LOW,
    };
    // SAFETY: a plain value; it fails harmlessly where the system refuses.
    unsafe { SDL_SetCurrentThreadPriority(p) };
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_millis(10);
    const LONG: Duration = Duration::from_secs(5);

    #[test]
    fn events_wake_and_reset() {
        let auto = Event::new(EventReset::Auto, EventStart::Clear);
        assert_eq!(auto.wait(SHORT), Wait::TimedOut);
        auto.set();
        assert_eq!(auto.wait(Duration::ZERO), Wait::Signalled);
        assert_eq!(
            auto.wait(Duration::ZERO),
            Wait::TimedOut,
            "an auto-reset event clears"
        );
        let manual = Event::new(EventReset::Manual, EventStart::Set);
        assert_eq!(manual.wait(Duration::ZERO), Wait::Signalled);
        assert_eq!(manual.wait(Duration::ZERO), Wait::Signalled);
        let setter = auto.clone();
        let thread = spawn("test", new_thread_id(), move || {
            std::thread::sleep(Duration::from_millis(20));
            setter.set();
        })
        .unwrap();
        assert_eq!(auto.wait(LONG), Wait::Signalled);
        assert_eq!(wait_all(&[thread], LONG), Wait::Signalled);
    }

    #[test]
    fn threads_have_their_ids_and_exit_from_any_depth() {
        let seen = Arc::new(AtomicU32::new(0));
        let s = seen.clone();
        let id = new_thread_id();
        let thread = spawn("test", id, move || {
            s.store(thread_id(), Ordering::SeqCst);
            exit_thread();
        })
        .unwrap();
        assert_eq!(thread.wait(LONG), Wait::Signalled);
        assert_eq!(seen.load(Ordering::SeqCst), id);
        assert_ne!(id, thread_id());
    }

    #[test]
    fn a_thread_still_running_times_the_wait_out() {
        let release = Event::new(EventReset::Manual, EventStart::Clear);
        let held = release.clone();
        let thread = spawn("test", new_thread_id(), move || {
            held.wait(LONG);
        })
        .unwrap();
        assert_eq!(
            wait_all(std::slice::from_ref(&thread), SHORT),
            Wait::TimedOut
        );
        release.set();
        assert_eq!(thread.wait(LONG), Wait::Signalled);
    }
}
