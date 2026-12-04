//! The input thread's catch-up after a gap in the tick clock. The thread counts one key tick for
//! every `tick_ms` of the clock gone; a clock that stepped back (the unsigned difference is near
//! 4e9) or a machine that slept would make it count millions of ticks in one go, so a gap past
//! `LONGEST_CATCH_UP_MS` is taken as one tick and the thread goes on from the clock's new time.

/// The longest gap (ms) whose ticks are all counted: well past a wait of a second with the
/// window not the active one, which is a gap the ticks follow.
pub const LONGEST_CATCH_UP_MS: u32 = 5000;

/// The tick time `last` and the time `gone` since it, after a jump of the clock is ruled out:
/// a gap past `LONGEST_CATCH_UP_MS` moves `last` on by all but one tick of it, leaving one tick
/// to count; a shorter one is left as it is.
pub fn without_jump(last: u32, gone: u32, tick_ms: u32) -> (u32, u32) {
    if gone > LONGEST_CATCH_UP_MS {
        (last.wrapping_add(gone - tick_ms), tick_ms)
    } else {
        (last, gone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_gap_is_all_counted() {
        assert_eq!(without_jump(100, 20, 20), (100, 20));
        assert_eq!(without_jump(100, 1000, 20), (100, 1000));
        assert_eq!(without_jump(100, 5000, 20), (100, 5000));
    }

    #[test]
    fn a_long_gap_leaves_one_tick() {
        assert_eq!(without_jump(100, 60000, 20), (60080, 20));
        // A clock stepped back from 1000 to 100: the unsigned difference is huge.
        let (last, gone) = without_jump(1000, 100u32.wrapping_sub(1000), 20);
        assert_eq!(gone, 20);
        // `last` plus the one tick is the clock's reading.
        assert_eq!(last.wrapping_add(20), 100);
    }
}
