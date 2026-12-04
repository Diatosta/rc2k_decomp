//! The clock as the effects' time shares read it. The shares only feed the debug window's
//! effects page, so no clock is read while that window is closed.

/// The clock's low 32 bits, or `None` while the debug window is closed.
#[inline]
pub fn start() -> Option<u32> {
    crate::debug::timing::clock_low()
}

/// The time since `begun` (`start`'s), or `None` when it read nothing.
#[inline]
pub fn since(begun: Option<u32>) -> Option<i32> {
    let begun = begun?;
    Some(crate::debug::timing::clock_low()?.wrapping_sub(begun) as i32)
}
