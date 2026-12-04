//! Handles a session's system message by its first dword: a player or group made, the sync
//! table is to be cleared again; destroyed, the same and the player is removed from the group;
//! session lost, `net::destroy_connection`; host, this machine becomes the host and the stage item
//! opens. Others do nothing.

use crate::errors::Refused;
use crate::net::destroy_connection::destroy_connection;
use crate::net::owner::Net;
use crate::net::receive_message::ROOM;
use rc2k_core::net::ids::PlayerId;
use rc2k_core::net::message::SystemMessage;
use rc2k_core::net::players::{Subject, System};

/// `data` is the message's bytes (the room's rest 0).
pub(super) fn system_message(
    net: &Net,
    data: &[u8; ROOM as usize],
    lines: &crate::race::viewer_screen_store::NetTexts,
) -> Result<(), Refused> {
    let (vars, link) = (&net.vars, &net.link);
    let message = SystemMessage::parse(&data[..12]);
    match message.kind {
        System::Created => vars.sync_first.set(true),
        System::Destroyed => {
            vars.sync_first.set(true);
            if message.subject == Subject::Player
                && let Some(player) = PlayerId::new(message.id)
            {
                // The player leaves the group with the session; a group or transport gone
                // already has nothing to take it from.
                if let (Some(transport), Some(group)) = (link.transport(), link.send_group()) {
                    let _ = transport.remove_from_group(group, player);
                }
                crate::net::left::player_destroyed(net, player);
            }
        }
        System::SessionLost => {
            crate::net::left::session_lost(net);
            destroy_connection(net, lines)?;
        }
        System::Host => {
            vars.own.set_state(vars.own.state().made_host());
            vars.sync_first.set(true);
            vars.stage_item.set(true);
        }
        System::Other => {}
    }
    Ok(())
}
