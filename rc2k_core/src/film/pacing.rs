//! When a film's next picture is shown: at its time on the film's clock (the sound's, where
//! the film has sound), unless that clock has stalled.

use std::time::Duration;

/// How far the film's clock may fall behind the wall clock before a picture is shown without
/// waiting for it (a sound device that stalls would otherwise stop the clock for good).
pub const MOST_CLOCK_LAG: Duration = Duration::from_secs(1);

/// Whether a picture due at `due` on the film's clock is still waited for: the clock has not
/// reached it and has not stalled (`wall`, the time since the film began, is not more than
/// `MOST_CLOCK_LAG` past `due`).
pub fn still_waiting(due: Duration, clock_now: Duration, wall: Duration) -> bool {
    clock_now < due && wall <= due + MOST_CLOCK_LAG
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stalled_clock_is_not_waited_on_for_good() {
        let ms = Duration::from_millis;
        // Due later on a running clock: wait.
        assert!(still_waiting(ms(100), ms(40), ms(40)));
        // Reached: no wait.
        assert!(!still_waiting(ms(100), ms(100), ms(100)));
        // The clock stuck at 40 ms while the wall clock passes the due time and the lag.
        assert!(still_waiting(ms(100), ms(40), ms(1_100)));
        assert!(!still_waiting(ms(100), ms(40), ms(1_101)));
    }
}
