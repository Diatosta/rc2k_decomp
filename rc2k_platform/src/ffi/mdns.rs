//! Multicast DNS (Bonjour) over the `mdns-sd` crate: services announced on the local network and
//! the ones other machines announce. The crate runs its own thread; this is the one place that
//! names it. (iOS uses the system's own, `dns_sd`.)

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::net::SocketAddr;

/// The mDNS daemon, with the thread it runs on.
pub struct Daemon(ServiceDaemon);

/// What a search heard.
pub enum Sighting {
    /// A service found, with where it can be reached.
    Resolved {
        full_name: String,
        addresses: Vec<SocketAddr>,
    },
    /// A service that went away.
    Removed { full_name: String },
    /// Anything else the daemon reports.
    Other,
}

/// A running search for one kind of service.
pub struct Search(mdns_sd::Receiver<ServiceEvent>);

impl Daemon {
    /// Starts the daemon; the error text when it cannot (no network interface).
    pub fn start() -> Result<Daemon, String> {
        ServiceDaemon::new().map(Daemon).map_err(|e| e.to_string())
    }

    /// Announces a service of `kind` (such as `_name._udp.local.`) called `name` on `host`, on
    /// `port`, at the machine's own addresses. Its full name, for `unannounce`.
    pub fn announce(
        &self,
        kind: &str,
        name: &str,
        host: &str,
        port: u16,
    ) -> Result<String, String> {
        let info = ServiceInfo::new(kind, name, host, "", port, None::<HashMap<String, String>>)
            .map_err(|e| e.to_string())?
            .enable_addr_auto();
        let full_name = info.get_fullname().to_owned();
        self.0.register(info).map_err(|e| e.to_string())?;
        Ok(full_name)
    }

    /// Withdraws a service announced under `full_name`.
    pub fn unannounce(&self, full_name: &str) {
        let _ = self.0.unregister(full_name);
    }

    /// Begins a search for services of `kind`; none when the daemon refuses.
    pub fn search(&self, kind: &str) -> Option<Search> {
        self.0.browse(kind).ok().map(Search)
    }
}

impl Search {
    /// The next thing heard, waited for; none when the search has ended.
    pub fn hear(&self) -> Option<Sighting> {
        Some(match self.0.recv().ok()? {
            ServiceEvent::ServiceResolved(service) => Sighting::Resolved {
                full_name: service.get_fullname().to_owned(),
                addresses: service
                    .get_addresses_v4()
                    .into_iter()
                    .map(|ip| SocketAddr::from((ip, service.get_port())))
                    .collect(),
            },
            ServiceEvent::ServiceRemoved(_, full_name) => Sighting::Removed { full_name },
            _ => Sighting::Other,
        })
    }
}
