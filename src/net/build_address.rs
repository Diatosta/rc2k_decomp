//! Builds the connection's compound address ("NET: DPCA"). TCP/IP gets the provider, the host's
//! address and the port if set; any other provider the record's service provider and `posting`
//! set (its calls then run on the receiving thread, for modem and serial dialogs).

use crate::errors::{BadInput, Refused};
use crate::net::add_address_element::{self as elements, add_address_element};
use crate::net::lobby::log_bytes;
use crate::net::owner::Net;
use crate::race::viewer_screen_store::{NetTexts, texts};
use rc2k_core::net::address::{
    self, AID_INET, AID_INET_PORT, AID_SERVICE_PROVIDER, Provider, SP_TCPIP,
};
pub(super) fn build_address(
    net: &Net,
    lines: &NetTexts,
    connection_number: u32,
) -> Result<(), Refused> {
    let (vars, link) = (&net.vars, &net.link);
    log_bytes(&lines.text(texts::NET_DPCA), true, 2);
    let guid = crate::net::tables::with_connection(link, connection_number, |c| c.provider)?;
    elements::clear(net);
    vars.receiver.posting.set(false);
    let provider = address::provider(|_| -> Result<bool, Refused> { Ok(SP_TCPIP == guid) })?;
    match provider {
        Provider::TcpIp => {
            add_address_element(net, &AID_SERVICE_PROVIDER, &SP_TCPIP);
            let host = net.setup().host_address.read();
            let length = host
                .iter()
                .position(|&c| c == 0)
                .ok_or(BadInput("a host address without its end"))? as u32;
            let size = address::host_address_size(length) as usize;
            add_address_element(net, &AID_INET, &host[..size]);
            if address::has_port(net.setup().vals().port) {
                let port = net.setup().vals().port.to_le_bytes();
                add_address_element(net, &AID_INET_PORT, &port[..address::PORT_SIZE as usize]);
            }
        }
        Provider::Other => {
            let data = &guid[..address::PROVIDER_SIZE as usize];
            add_address_element(net, &AID_SERVICE_PROVIDER, data);
        }
    }
    if address::posts(provider) {
        vars.receiver.posting.set(true);
    }
    let made = address::compound(&elements::elements(net));
    crate::net::tables::count(link, made.len() as u32)?;
    link.tables().with(|t| t.address = made)?;
    Ok(())
}
