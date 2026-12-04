//! Sets every entry of the flag table (`Service::repair_flags`) to off: nothing is chosen any
//! more.

use crate::service::owner::Service;

pub fn clear_repair_flags(service: &Service) {
    service.repair_flags.clear();
}
