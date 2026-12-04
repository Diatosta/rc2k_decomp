//! How a handler of an editor mode is held to account: a call that fails (over its allowance, a
//! refused answer, a refused query) is counted, and a handler that fails
//! `EDITOR_FAILURES_TO_STOP` of its last `EDITOR_FAILURE_WINDOW` calls is switched off for the
//! session.

use rc2k_program::limits::{EDITOR_FAILURE_WINDOW, EDITOR_FAILURES_TO_STOP};
use std::collections::VecDeque;

/// The last calls of one handler: whether each failed.
#[derive(Clone, Debug, Default)]
pub struct FailureWindow {
    last: VecDeque<bool>,
}

impl FailureWindow {
    /// Counts a call; true when the handler has now failed too often and is to be switched off.
    pub fn record(&mut self, failed: bool) -> bool {
        if self.last.len() == EDITOR_FAILURE_WINDOW as usize {
            self.last.pop_front();
        }
        self.last.push_back(failed);
        self.last.iter().filter(|&&f| f).count() >= EDITOR_FAILURES_TO_STOP as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_failures_in_twenty_calls_switch_a_handler_off_and_spread_out_ones_do_not() {
        let mut w = FailureWindow::default();
        assert!(!w.record(true));
        assert!(!w.record(true));
        assert!(w.record(true));
        // One failure in every ten calls never adds up to three in a window of twenty.
        let mut w = FailureWindow::default();
        for n in 0..400 {
            assert!(!w.record(n % 10 == 0), "call {n}");
        }
        // Two failures, then good calls until they leave the window, then two more: fine.
        let mut w = FailureWindow::default();
        w.record(true);
        w.record(true);
        for _ in 0..EDITOR_FAILURE_WINDOW {
            assert!(!w.record(false));
        }
        assert!(!w.record(true));
        assert!(!w.record(true));
    }
}
