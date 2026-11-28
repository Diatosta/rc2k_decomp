//! Releases the transport, if any ("Destroy dplay" logged).

use crate::net::link::Link;
use crate::race::viewer_screen_store::{NetTexts, texts};
pub(super) fn release_transport(link: &Link, lines: &NetTexts) {
    if link.has_transport() {
        crate::net::lobby::log_bytes(&lines.text(texts::NET_DESTROY_DPLAY), true, 2);
        link.release_transport();
    }
}
