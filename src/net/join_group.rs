//! Lists the session's groups to find the host's, and adds this machine's player to it.
//! Returns true when joined.

use crate::net::create_group::join;
use crate::net::link::Link;
use rc2k_core::net::lists::Flow;
pub(super) fn join_group(link: &Link) -> bool {
    let Some(Ok(groups)) = link.transport().map(|transport| transport.groups()) else {
        return false;
    };
    for group in &groups {
        if crate::net::group_found::callback(link, group) == Flow::Stop {
            break;
        }
    }
    join(link)
}
