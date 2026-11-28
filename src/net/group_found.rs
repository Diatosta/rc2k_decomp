//! The callback for each group the transport lists: the group whose short name is
//! "susanivanovafanclub" is the one to send to, and the walk stops; any other goes on.

use crate::errors::Refused;
use crate::net::link::Link;
use crate::net::transport::Listed;
use rc2k_core::net::ids::GroupId;
use rc2k_core::net::lists::Flow;

pub(super) fn group_found(link: &Link, group: &Listed<GroupId>) -> Result<Flow, Refused> {
    let order =
        crate::strings::same_text::compare_bytes(&group.name, &crate::net::store::GROUP_NAME);
    if order != std::cmp::Ordering::Equal {
        return Ok(Flow::Continue);
    }
    link.set_send_group(group.id);
    Ok(Flow::Stop)
}

pub fn callback(link: &Link, group: &Listed<GroupId>) -> Flow {
    crate::net::lobby::callback_entry("net::group_found", || group_found(link, group))
}
