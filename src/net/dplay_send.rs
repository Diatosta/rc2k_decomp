//! DirectPlay's `Send` of `data` from this machine's player to `to`. Nothing checks for a
//! missing DirectPlay object, and no caller reads the result.

use crate::net::link::Link;

#[cfg(test)]
thread_local! {
    /// What this thread sent, oldest first (for the tests that check the messages' bytes).
    static SENT: std::cell::RefCell<Vec<Vec<u8>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What this thread sent since the last call, oldest first.
#[cfg(test)]
pub(super) fn take_sent() -> Vec<Vec<u8>> {
    SENT.with(|sent| std::mem::take(&mut *sent.borrow_mut()))
}

pub(crate) fn dplay_send(link: &Link, to: u32, data: &[u8]) {
    #[cfg(test)]
    SENT.with(|sent| sent.borrow_mut().push(data.to_vec()));
    crate::net::dp_objects::send(link.dplay(), link.player_id(), to, data);
}
