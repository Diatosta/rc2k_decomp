//! The callback for each connection the transport lists: logs the connection and, unless it is a
//! serial or modem provider (with the notice kind 2), copies its data into the network's memory
//! and adds a record to the list (up to 0x100). Stops the walk when out of memory or the list is
//! full.

use crate::errors::Refused;
use crate::net::link::Link;
use crate::net::lobby::log_bytes;
use crate::net::tables::{copy_printable_into, with_connection};
use crate::net::transport::ConnectionInfo;
use crate::race::viewer_screen_store::{NetTexts, texts};
use crate::strings::owner::Strings;
use rc2k_core::net::address::{SP_MODEM, SP_SERIAL};
use rc2k_core::net::lists::{self, Flow};

pub fn connection_found(
    link: &Link,
    strings: &Strings,
    lines: &NetTexts,
    found: &ConnectionInfo,
) -> Result<Flow, Refused> {
    log_bytes(&lines.text(texts::NET_FOUND), false, 2);
    log_bytes(&found.name, true, 2);
    if crate::net::set_up::limited_edition(strings)
        && [SP_SERIAL, SP_MODEM].contains(&found.provider)
    {
        return Ok(Flow::Continue);
    }
    crate::net::tables::count(link, found.address.len() as u32)?;
    let Some(count) = lists::connection_listed(link.connections().get()) else {
        return Ok(Flow::Stop);
    };
    link.connections().set(count + 1);
    let mut name = with_connection(link, count, |c| c.name)?;
    copy_printable_into(&found.name, &mut name, 0x40)?;
    with_connection(link, count, |c| {
        c.data = found.address.clone();
        c.provider = found.provider;
        c.name = name;
    })?;
    Ok(Flow::Continue)
}

pub fn callback(link: &Link, strings: &Strings, lines: &NetTexts, found: &ConnectionInfo) -> Flow {
    crate::net::lobby::callback_entry("net::connection_found", || {
        connection_found(link, strings, lines, found)
    })
}
