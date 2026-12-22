//! Lists the connections ("NET: Find connections"): unless the receiving thread has ended, makes
//! the transport and the lists' memory, then walks the connections it offers. Returns true when
//! some were listed. Games launched from a lobby are not supported.

use crate::errors::Refused;
use crate::net::lobby::log_bytes;
use crate::net::owner::Net;
use crate::net::transport::Transport;
use crate::net::{allocate_lists, make_transport};
use crate::race::viewer_screen_store::{NetTexts, texts};
use rc2k_core::net::lists::Flow;
pub(crate) fn find_connections(
    net: &Net,
    strings: &crate::strings::owner::Strings,
    lines: &NetTexts,
) -> Result<bool, Refused> {
    let link = &net.link;
    log_bytes(&lines.text(texts::NET_FIND_CONNECTIONS), true, 2);
    if net.vars.receive_done.is_set() || !make_transport::make_transport(link, lines) {
        return Ok(false);
    }
    allocate_lists::allocate_lists(link)?;
    link.connections().set(0);
    // Steam started since the last time is listed from now on.
    crate::net::steam::look();
    for found in Transport::connections() {
        if crate::net::connection_found::callback(link, strings, lines, &found) == Flow::Stop {
            break;
        }
    }
    // False when none was listed.
    Ok(link.connections().get() >= 1)
}
