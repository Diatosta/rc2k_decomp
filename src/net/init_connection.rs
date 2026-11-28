//! Builds the connection's address and sets the transport to it ("NET: Init connection").
//! Returns true when made.

use crate::errors::Refused;
use crate::net::build_address::build_address;
use crate::net::lobby::{log_bytes, log_hex, log_int_nl};
use crate::net::owner::Net;
use crate::race::viewer_screen_store::{NetTexts, texts};
use rc2k_core::net::error::result_code;
pub(crate) fn init_connection(
    net: &Net,
    lines: &NetTexts,
    connection: u32,
) -> Result<bool, Refused> {
    let link = &net.link;
    log_bytes(&lines.text(texts::NET_INIT_CONNECTION_INDEX), false, 2);
    log_int_nl(connection, 2);
    let Some(transport) = link.transport() else {
        return Ok(false);
    };
    build_address(net, lines, connection)?;
    let result = {
        let address = link.tables().with(|t| t.address.clone())?;
        transport.initialize(&address)
    };
    log_bytes(&lines.text(texts::NET_INIT), false, 2);
    log_hex(result_code(&result), true);
    Ok(result.is_ok())
}
