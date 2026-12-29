//! The callback for each session the transport hears and for the time-out that ends the hearing:
//! logs it; a time-out stops the walk, a session whose `dwUser2` bit 0 is clear is passed over,
//! else (up to 0x100) a record is added.

use crate::errors::Refused;
use crate::net::dp_session::Desc;
use crate::net::link::Link;
use crate::net::lobby::{log_bytes, log_hex};
use crate::net::tables::{copy_printable_into, with_session};
use crate::race::viewer_screen_store::{NetTexts, texts};
use rc2k_core::net::lists::{self, Flow, Found};

/// What the enumeration of sessions has to say.
#[derive(Clone, Copy)]
pub enum Sighting<'a> {
    /// A session answered.
    Session(&'a Desc),
    /// No more will.
    TimedOut,
}

/// The flags the log shows for a sighting: 1 for the time-out.
fn logged_flags(sighting: Sighting<'_>) -> u32 {
    match sighting {
        Sighting::Session(_) => 0,
        Sighting::TimedOut => 1,
    }
}

pub fn session_found(
    link: &Link,
    lines: &NetTexts,
    sighting: Sighting<'_>,
) -> Result<Flow, Refused> {
    log_bytes(&lines.text(texts::NET_FOUND), false, 2);
    log_hex(logged_flags(sighting), false);
    if let Sighting::Session(d) = sighting {
        log_bytes(d.name.as_bytes(), false, 2);
    }
    log_bytes(b"", true, 2);
    // The time-out ends the enumeration.
    let Sighting::Session(d) = sighting else {
        return Ok(Flow::Stop);
    };
    let count = match lists::session_found(d.user[1], || link.sessions().get()) {
        Found::Stop => return Ok(Flow::Stop),
        Found::Pass => return Ok(Flow::Continue),
        Found::List(n) => n,
    };
    link.sessions().set(count + 1);
    let mut name = with_session(link, count, |s| s.name)?;
    copy_printable_into(
        &rc2k_core::strings::letters::bytes_of(&d.name),
        &mut name,
        0x40,
    )?;
    let mut user = [0u8; 16];
    for (k, v) in d.user.iter().enumerate() {
        user[4 * k..4 * k + 4].copy_from_slice(&v.to_le_bytes());
    }
    with_session(link, count, |s| {
        s.name = name;
        s.instance = d.instance;
        s.max_players = d.max_players;
        s.players = d.current_players;
        s.user = user;
        s.locked = d.flags & crate::net::dp_session::DPSESSION_PASSWORDREQUIRED != 0;
    })?;
    Ok(Flow::Continue)
}

pub fn callback(link: &Link, lines: &NetTexts, sighting: Sighting<'_>) -> Flow {
    crate::net::lobby::callback_entry("net::session_found", || {
        session_found(link, lines, sighting)
    })
}
