//! The processor time of the calling thread: what a piece of work cost the thread that ran it,
//! without the time the system gave other threads and programs while it waited. A busy machine
//! (a build, another game) makes work take longer by the clock, not by this.
//!
//! Each system's own source:
//! - Linux, Android, macOS and iOS: `clock_gettime(CLOCK_THREAD_CPUTIME_ID)`, in nanoseconds.
//! - Windows: `QueryThreadCycleTime`, the thread's count of the processor's time-stamp ticks (exact,
//!   where the thread times `GetThreadTimes` gives are charged a whole clock tick, 15.6 ms, at a
//!   time). The ticks are turned into time at the time-stamp rate, which Windows does not tell: it
//!   is measured ([`TickRate`]).
//! - The browser has no thread's processor time: there the clock is measured instead
//!   ([`Measure::Clock`]), and the caller says so.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

/// What a [`CpuStamp`] measures on this system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// The thread's own processor time.
    ThreadCpu,
    /// The clock, from the stamp to the reading: the system gives no thread's processor time (the
    /// reason).
    Clock(&'static str),
}

/// What stamps measure here, found out once (on Windows the time-stamp rate is measured then).
pub fn measure() -> Measure {
    static FOUND: OnceLock<Measure> = OnceLock::new();
    *FOUND.get_or_init(find_measure)
}

#[cfg(web)]
fn find_measure() -> Measure {
    Measure::Clock("the browser gives no thread's processor time")
}

#[cfg(all(unix, not(web)))]
fn find_measure() -> Measure {
    match crate::ffi::unix::thread_cpu_nanos() {
        Some(_) => Measure::ThreadCpu,
        None => Measure::Clock("the system refuses the thread's processor clock"),
    }
}

#[cfg(windows)]
fn find_measure() -> Measure {
    if crate::ffi::win32::thread_cycles().is_none() {
        return Measure::Clock("the system refuses the thread's cycle count");
    }
    match TICK_RATE.calibrate() {
        Ok(()) => Measure::ThreadCpu,
        Err(why) => Measure::Clock(why),
    }
}

/// The thread's raw count now: nanoseconds, or time-stamp ticks on Windows (none: [`Measure::Clock`]).
fn raw_now() -> Option<u64> {
    if measure() != Measure::ThreadCpu {
        return None;
    }
    system_count()
}

#[cfg(windows)]
fn system_count() -> Option<u64> {
    crate::ffi::win32::thread_cycles()
}

#[cfg(all(unix, not(web)))]
fn system_count() -> Option<u64> {
    crate::ffi::unix::thread_cpu_nanos()
}

#[cfg(web)]
fn system_count() -> Option<u64> {
    None
}

/// A moment of the calling thread, to measure the processor time it runs from there.
#[derive(Clone, Copy, Debug)]
pub struct CpuStamp {
    /// The thread's count at the stamp (none where the clock is measured).
    raw: Option<u64>,
    wall: Instant,
    thread: ThreadId,
}

impl CpuStamp {
    /// The calling thread now.
    pub fn now() -> Self {
        // The clock is read before the count here and after it in `elapsed`: the clock's span
        // holds the count's, so a rate measured from the two is never above the true one.
        let wall = Instant::now();
        Self {
            raw: raw_now(),
            wall,
            thread: std::thread::current().id(),
        }
    }

    /// The processor time the thread has run since the stamp (where [`measure`] is
    /// [`Measure::Clock`], the clock's time). Read on the thread that took the stamp: another
    /// thread's count is not this one's.
    pub fn elapsed(&self) -> Duration {
        debug_assert_eq!(
            self.thread,
            std::thread::current().id(),
            "a thread's processor time read on another thread"
        );
        let Some(start) = self.raw else {
            return self.wall.elapsed();
        };
        let Some(end) = raw_now() else {
            return self.wall.elapsed();
        };
        let ran = end.saturating_sub(start);
        #[cfg(windows)]
        {
            TICK_RATE.time_of(ran, self.wall.elapsed())
        }
        #[cfg(not(windows))]
        {
            Duration::from_nanos(ran)
        }
    }

    /// The clock's time since the stamp.
    pub fn wall_elapsed(&self) -> Duration {
        self.wall.elapsed()
    }
}

/// The rate of the processor's time-stamp ticks a thread's cycle count is in (Windows), as
/// measured: the most ticks a second ever seen over a span of the clock. A thread runs at most the
/// whole span, so no measure is above the true rate, and every span the thread ran through
/// without being set aside meets it. Until one has, the rate is low and the time a little long,
/// but never longer than the clock's.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' cycle count only; tested everywhere")
)]
struct TickRate {
    /// Ticks a second (0: not measured).
    per_second: AtomicU64,
}

/// The shortest span of the clock a rate is measured over: the clock's own step (100 ns on
/// Windows) is then a hundredth of a percent of it.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' cycle count only; tested everywhere")
)]
const SHORTEST_RATE_SPAN: Duration = Duration::from_millis(1);
/// The spans the thread runs through when the rate is first measured, and each one's length.
#[cfg(windows)]
const CALIBRATION_SPANS: u32 = 8;
#[cfg(windows)]
const CALIBRATION_SPAN: Duration = Duration::from_millis(1);
/// Below this rate the count does not move as a processor's ticks do (1 MHz).
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' cycle count only; tested everywhere")
)]
const LOWEST_TICK_RATE: u64 = 1_000_000;

#[cfg(windows)]
static TICK_RATE: TickRate = TickRate::new();

#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' cycle count only; tested everywhere")
)]
impl TickRate {
    const fn new() -> Self {
        Self {
            per_second: AtomicU64::new(0),
        }
    }

    /// Takes in a span: `ticks` run in `span` of the clock.
    fn observe(&self, ticks: u64, span: Duration) {
        if span < SHORTEST_RATE_SPAN {
            return;
        }
        let rate = u128::from(ticks) * 1_000_000_000 / span.as_nanos().max(1);
        let rate = u64::try_from(rate).unwrap_or(u64::MAX);
        self.per_second.fetch_max(rate, Ordering::Relaxed);
    }

    /// The time of `ticks` that ran within `span` of the clock (the span measures the rate too).
    fn time_of(&self, ticks: u64, span: Duration) -> Duration {
        self.observe(ticks, span);
        let rate = self
            .per_second
            .load(Ordering::Relaxed)
            .max(LOWEST_TICK_RATE);
        let nanos = u128::from(ticks) * 1_000_000_000 / u128::from(rate);
        // One thread runs no longer than the clock.
        Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX)).min(span)
    }

    /// Measures the rate over a few spans the calling thread runs through (a few milliseconds).
    #[cfg(windows)]
    fn calibrate(&self) -> Result<(), &'static str> {
        for _ in 0..CALIBRATION_SPANS {
            let wall = Instant::now();
            let start = crate::ffi::win32::thread_cycles()
                .ok_or("the system refuses the thread's cycle count")?;
            while wall.elapsed() < CALIBRATION_SPAN {
                std::hint::spin_loop();
            }
            let end = crate::ffi::win32::thread_cycles()
                .ok_or("the system refuses the thread's cycle count")?;
            self.observe(end.saturating_sub(start), wall.elapsed());
        }
        if self.per_second.load(Ordering::Relaxed) < LOWEST_TICK_RATE {
            return Err("the thread's cycle count does not move");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the processor for `time` of the clock.
    fn spin(time: Duration) {
        let begun = Instant::now();
        while begun.elapsed() < time {
            std::hint::spin_loop();
        }
    }

    #[test]
    fn waiting_is_not_counted() {
        if measure() != Measure::ThreadCpu {
            return;
        }
        let stamp = CpuStamp::now();
        std::thread::sleep(Duration::from_millis(200));
        assert!(stamp.wall_elapsed() >= Duration::from_millis(200));
        let ran = stamp.elapsed();
        assert!(
            ran < Duration::from_millis(20),
            "{ran:?} counted while asleep"
        );
    }

    #[test]
    fn running_is_counted() {
        let stamp = CpuStamp::now();
        spin(Duration::from_millis(60));
        let ran = stamp.elapsed();
        // A busy machine may set the thread aside for part of the spin; it ran some of it.
        assert!(ran > Duration::from_millis(5), "{ran:?}");
        assert!(ran <= stamp.wall_elapsed(), "{ran:?}");
    }

    #[test]
    fn the_tick_rate_is_the_highest_seen_and_skips_short_spans() {
        let rate = TickRate::new();
        // Unmeasured, and a span too short to measure it: the clock's span at most.
        assert_eq!(
            rate.time_of(3_000, Duration::from_micros(10)),
            Duration::from_micros(10)
        );
        rate.observe(2_000_000, Duration::from_millis(1));
        rate.observe(1_000_000, Duration::from_millis(1));
        assert_eq!(rate.per_second.load(Ordering::Relaxed), 2_000_000_000);
        // A thread set aside for half a span gives half the rate: not taken.
        assert_eq!(
            rate.time_of(2_000_000, Duration::from_millis(2)),
            Duration::from_millis(1)
        );
        // Never more than the clock's span when the rate was met in it.
        assert_eq!(
            rate.time_of(4_000_000, Duration::from_millis(1)),
            Duration::from_millis(1)
        );
    }
}
