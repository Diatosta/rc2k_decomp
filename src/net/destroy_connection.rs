//! Ends the network race and, with a transport, closes the session and releases it; the network's
//! memory is given back either way. Refuses what
//! `net::free_messages` refuses.

use crate::errors::Refused;
use crate::net::owner::Net;
use crate::net::{close_session, free_messages, release_transport};
use crate::race::viewer_screen_store::{NetTexts, texts};
pub(super) fn destroy_connection(net: &Net, lines: &NetTexts) -> Result<(), Refused> {
    let link = &net.link;
    if link.has_transport() {
        net.race_slot.end();
        crate::net::lobby::log_bytes(&lines.text(texts::NET_DESTROY_CONNECTION), true, 2);
        close_session::close_session(link);
        release_transport::release_transport(link, lines);
    }
    free_messages::free_messages(net)
}
