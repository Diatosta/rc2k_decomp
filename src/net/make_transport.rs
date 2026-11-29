//! Makes the transport ("NET: Create dplay"). Returns true when made.

use crate::net::link::Link;
use crate::net::lobby::log_bytes;
use crate::net::transport::Transport;
use crate::race::viewer_screen_store::{NetTexts, texts};
use std::sync::Arc;
pub(super) fn make_transport(link: &Link, lines: &NetTexts) -> bool {
    log_bytes(&lines.text(texts::NET_CREATE_DPLAY), true, 2);
    link.set_transport(Arc::new(Transport::new()));
    true
}
