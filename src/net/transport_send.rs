//! A message sent from this machine's player to `to`. Nothing checks for a missing transport,
//! and no caller reads the result.

use crate::net::link::Link;
use rc2k_core::net::ids::Target;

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

pub(crate) fn transport_send(link: &Link, to: Target, data: &[u8]) {
    #[cfg(test)]
    SENT.with(|sent| sent.borrow_mut().push(data.to_vec()));
    // A message that cannot go (no transport or player yet, or the session lost) is lost, as
    // one sent over a connection that has just ended is.
    if let (Some(transport), Some(own)) = (link.transport(), link.own_player()) {
        let _ = transport.send(own, to, data);
    }
}
