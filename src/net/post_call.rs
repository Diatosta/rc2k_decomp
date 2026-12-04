//! With `receiver.posting` set, hands the given Rust function to the receiving thread (its event is
//! signalled, so it takes the call at once rather than at the end of its wait), and waits (pumping
//! the window's messages every few milliseconds) until it has answered or the game is closing;
//! returns its result. Network calls that may show a dialog
//! (modem, serial link) are made on the receiving thread this way. Without posting it just
//! calls `code`.

use crate::net::owner::Net;
use crate::net::store::{NetShared, take_flag};
use crate::race::viewer_screen_store::NetTexts;
use rc2k_core::net::error::NetError;
use std::sync::Mutex;

/// A piece of code posted to the receiving thread: it gets the network's state and the
/// lines's texts.
pub(super) type PostedCall = fn(&Net, &NetTexts) -> Result<(), NetError>;

/// How often the poster looks for the answer, pumping the window's messages in between.
const POLL_MS: u32 = 5;

/// The call posted, while `posted_call` is set.
static POSTED: Mutex<Option<PostedCall>> = Mutex::new(None);
pub(super) fn post_call(
    o: crate::owners::Owners<'static>,
    code: PostedCall,
) -> Result<(), NetError> {
    let net = o.net;
    if net.vars.receiver.posting.is_set() {
        *POSTED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(code);
        net.vars.receiver.posted_call.set(true);
        if let Some(event) = net.vars.event.get() {
            event.set();
        }
        loop {
            if take_flag(&net.vars.receiver.posted_answered) {
                break;
            }
            crate::clock::sleep::sleep(POLL_MS);
            crate::shell::frame::pump_messages_now(o);
            if o.system.session.flags.quitting.is_set() {
                break;
            }
        }
    }
    net.vars.receiver.posted_result()
}

/// The call posted, taken by the receiving thread (none waiting: `None`).
pub(super) fn take_posted(vars: &NetShared) -> Option<PostedCall> {
    if !take_flag(&vars.receiver.posted_call) {
        return None;
    }
    POSTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}
