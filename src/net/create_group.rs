//! The host's group, which every player joins and every message goes to, made under the name
//! "susanivanovafanclub" and the own player added to it. Returns true when made and joined.

use crate::errors::Refused;
use crate::net::link::Link;

/// The player put in the group: whether it went.
pub fn join(link: &Link) -> bool {
    let (Some(transport), Some(group), Some(player)) =
        (link.transport(), link.send_group(), link.own_player())
    else {
        return false;
    };
    transport.add_to_group(group, player).is_ok()
}
pub(super) fn create_group(link: &Link) -> Result<bool, Refused> {
    let Some(transport) = link.transport() else {
        return Ok(false);
    };
    let Ok(group) = transport.create_group(&crate::net::store::GROUP_NAME) else {
        return Ok(false);
    };
    link.set_send_group(group);
    Ok(join(link))
}
