//! Lists the sessions afresh ("NET: Find sessions"): the transport's sessions for the game's GUID
//! are walked, called directly or, with `posting` set, on the receiving thread (`net::post_call`);
//! then the window is restored. Returns true when done; false for no transport, a user cancel or a
//! failure.

use crate::errors::Refused;
use crate::net::link::Link;
use crate::net::lobby::log_bytes;
use crate::net::owner::Net;
use crate::net::session_found::Sighting;
use crate::race::viewer_screen_store::{NetTexts, texts};
use rc2k_core::net::error::NetError;
use rc2k_core::net::lists::Flow;

/// The session description made ready: emptied.
pub(super) fn zeroed_description(link: &Link) {
    link.clear_session_desc();
}

/// The sessions heard walked as the receiving thread calls it when it is posted: a session
/// that is full or closed is left out, and the walk ends with the time-out.
pub(super) fn enum_sessions(net: &Net, lines: &NetTexts) -> Result<(), NetError> {
    let link = &net.link;
    let application = link.session_desc().application;
    let transport = link.transport().ok_or(NetError::Uninitialized)?;
    for desc in transport.sessions(&application, true)? {
        if crate::net::session_found::callback(link, lines, Sighting::Session(&desc)) == Flow::Stop
        {
            return Ok(());
        }
    }
    crate::net::session_found::callback(link, lines, Sighting::TimedOut);
    Ok(())
}

/// The piece `code` made: posted to the receiving thread (`net::post_call`) while `posting`
/// is set, else called here.
pub(super) fn posted_or_called(
    o: crate::owners::Owners<'static>,
    lines: &NetTexts,
    code: crate::net::post_call::PostedCall,
) -> Result<(), NetError> {
    if o.net.vars.receiver.posting.is_set() {
        crate::net::post_call::post_call(o, code)
    } else {
        code(o.net, lines)
    }
}
pub fn find_sessions(o: crate::owners::Owners<'static>, lines: &NetTexts) -> Result<bool, Refused> {
    let net = o.net;
    let link = &net.link;
    log_bytes(&lines.text(texts::NET_FIND_SESSIONS), true, 2);
    if !link.has_transport() {
        return Ok(false);
    }
    link.sessions().set(0);
    zeroed_description(link);
    link.update_session_desc(|desc| desc.application = crate::net::store::APP_GUID);
    let result = posted_or_called(o, lines, enum_sessions);
    crate::system::restore_window::restore_window();
    Ok(result.is_ok())
}
