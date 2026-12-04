//! Hosts a session ("NET: Host"): keeps its description (name, most players, the game's mark), opens
//! it as the host (directly or, with `posting` set, on the receiving thread), logs the result and
//! restores the window; then the own player and the group are made. The name goes to the
//! transport as text. Returns true when hosted.

use crate::errors::Refused;
use crate::net::find_sessions::{posted_or_called, zeroed_description};
use crate::net::link::Link;
use crate::net::lobby::{log_bytes, log_hex};
use crate::net::owner::Net;
use crate::net::transport::Open;
use crate::race::viewer_screen_store::{NetTexts, texts};
use rc2k_core::net::error::{NetError, result_code};

/// The session opened as `how`, with the description named `name`, and the password of the way:
/// the host's own locks the session, the joiner's answers the host's challenge.
pub fn open(link: &Link, how: Open, name: &[u8]) -> Result<(), NetError> {
    let desc = link.session_desc_named(name);
    let password = match how {
        Open::Host => crate::net::password::get(),
        Open::Join => crate::net::password::joining(),
    };
    link.transport()
        .ok_or(NetError::Uninitialized)?
        .open(how, &desc, &password)
}

/// The `Open` as the receiving thread calls it when it is posted.
pub(super) fn posted_open_host(net: &Net, _lines: &NetTexts) -> Result<(), NetError> {
    open(&net.link, Open::Host, &net.link.host_name().read())
}
pub(crate) fn host_session(
    o: crate::owners::Owners<'static>,
    lines: &NetTexts,
) -> Result<bool, Refused> {
    let net = o.net;
    log_bytes(&lines.text(texts::NET_HOST), false, 2);
    log_bytes(&net.setup().machine_name.read(), true, 2);
    if !net.link.has_transport() {
        crate::program_log::log("net: no connection object to host with");
        return Ok(false);
    }
    net.joined().joined.write(&[0; 16]);
    // For `posted_open_host`, which may run on the receiving thread.
    net.link.host_name().write(&net.setup().machine_name.read());
    zeroed_description(&net.link);
    let most_players = net.setup().vals().most_players;
    // The name goes to `open` as text.
    net.link.update_session_desc(|desc| {
        desc.flags = 0x44;
        desc.application = crate::net::store::APP_GUID;
        desc.max_players = most_players;
        desc.user = crate::net::store::SESSION_MARK;
    });
    finish(
        o,
        lines,
        posted_open_host,
        crate::net::create_group::create_group,
        texts::NET_HOST_COMPLETE,
    )
}

/// The session opened (posted or called: `posted`), "NET: Open" and its result logged, the window
/// restored; the session marked made, the player made, then `then` (the group made or joined) and
/// the text numbered `done` logged. Shared with `net::join_session`. Whether all of it worked.
pub fn finish(
    o: crate::owners::Owners<'static>,
    lines: &NetTexts,
    posted: crate::net::post_call::PostedCall,
    then: fn(&Link) -> Result<bool, Refused>,
    done: usize,
) -> Result<bool, Refused> {
    let net = o.net;
    let result = posted_or_called(o, lines, posted);
    crate::net::password::note_refused(result == Err(NetError::InvalidPassword));
    log_bytes(&lines.text(texts::NET_OPEN), false, 2);
    log_hex(result_code(&result), true);
    crate::system::restore_window::restore_window();
    if let Err(e) = result {
        crate::program_log::log(&format!(
            "net: the session could not be opened (error {:#x}: {e})",
            e.code()
        ));
        return Ok(false);
    }
    net.link.mark_session_open();
    if !crate::net::create_player::create_player(net, lines)? {
        crate::program_log::log("net: the own player could not be made in the session");
        return Ok(false);
    }
    if !then(&net.link)? {
        crate::program_log::log("net: the group could not be made or joined");
        return Ok(false);
    }
    log_bytes(&lines.text(done), true, 2);
    Ok(true)
}
