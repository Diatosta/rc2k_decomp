//! Joins a session ("NET: Join session"): keeps its record, opens it as a joiner
//! (directly or, with `posting` set, on the receiving thread), logs the result and restores the
//! window; then the own player is made and the group joined. Returns true when joined.

use crate::errors::Refused;
use crate::net::host_session::{finish, open};
use crate::net::lobby::{log_bytes, log_int_nl};
use crate::net::owner::Net;
use crate::net::transport::Open;
use crate::race::viewer_screen_store::{NetTexts, texts};
use rc2k_core::net::error::NetError;

/// The `Open` as the receiving thread calls it when it is posted.
fn posted_open_join(net: &Net, _lines: &NetTexts) -> Result<(), NetError> {
    open(&net.link, Open::Join, b"")
}

fn join_group(link: &crate::net::link::Link) -> Result<bool, Refused> {
    Ok(crate::net::join_group::join_group(link))
}
pub(crate) fn join_session(
    o: crate::owners::Owners<'static>,
    lines: &NetTexts,
    number: u32,
) -> Result<bool, Refused> {
    let net = o.net;
    log_bytes(&lines.text(texts::NET_JOIN_SESSION), false, 2);
    log_int_nl(number, 1);
    if !net.link.has_transport() {
        return Ok(false);
    }
    let s = crate::net::tables::with_session(&net.link, number, |s| *s)?;
    net.joined()
        .joined
        .write_at(0, &s.instance, "the joined session")?;
    net.link.clear_session_desc();
    let instance = net.joined().joined.read();
    net.link
        .update_session_desc(|desc| desc.instance = instance);
    crate::net::password::note_cancelled(false);
    crate::net::password::set_joining(b"");
    let mut wrong = false;
    loop {
        // A locked session asks for its password first; a session without one joins at once.
        if s.locked {
            let Some(answer) = crate::menu::net_screens::password_prompt::ask(o, wrong)? else {
                crate::net::password::note_cancelled(true);
                return Ok(false);
            };
            crate::net::password::set_joining(&answer);
        }
        let joined = finish(
            o,
            lines,
            posted_open_join,
            join_group,
            texts::NET_JOIN_COMPLETE,
        )?;
        if joined || !s.locked || !crate::net::password::refused() {
            crate::net::password::set_joining(b"");
            return Ok(joined);
        }
        wrong = true;
    }
}
