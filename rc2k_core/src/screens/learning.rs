//! Learning a control on the controller page.
//!
//! A control is learnt for up to 5 s; the first thing that moves from where the controller
//! rested (`rc2k_core::input::profile::detect`) is the answer. When the time runs out or
//! space cancels, the control stays as it was; delete or backspace (a pad's Back held) takes its
//! binding away.

use crate::input::scan_codes;

/// The time a control is learnt for, in ms.
pub(crate) const LEARNING_MS: u32 = 5000;
/// Whether the learning's time is up: `since` (the clock less its start) at least 5 s.
pub fn timed_out(since: u32) -> bool {
    since.wrapping_sub(LEARNING_MS) as i32 >= 0
}

/// How a key ends a learning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The control stays as it was.
    Stop,
    /// The control's binding is taken away.
    Clear,
}

/// What the pending key `scan_code` does to a learning (none: nothing).
pub fn key_ending(scan_code: u8) -> Option<Ending> {
    match scan_code {
        scan_codes::SPACE => Some(Ending::Stop),
        scan_codes::DELETE | scan_codes::BACKSPACE => Some(Ending::Clear),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules() {
        assert!(!timed_out(4999) && timed_out(5000) && !timed_out(0xFFFF_FFFF));
    }

    #[test]
    fn space_stops_and_delete_or_backspace_clear() {
        assert_eq!(key_ending(scan_codes::SPACE), Some(Ending::Stop));
        assert_eq!(key_ending(scan_codes::DELETE), Some(Ending::Clear));
        assert_eq!(key_ending(scan_codes::BACKSPACE), Some(Ending::Clear));
        assert_eq!(key_ending(0), None);
        assert_eq!(key_ending(scan_codes::LEFT), None);
    }
}
