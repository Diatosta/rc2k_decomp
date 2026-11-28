//! The callback for each player the transport lists: while fewer than eight players are listed,
//! the player's id and printable short name are noted in a list made aside; `publish` then puts
//! the whole list into the players' blocks at once (`net::list_players`), so that no message is
//! met with a list half made. Stops the walk when eight are listed.

use crate::errors::Refused;
use crate::net::owner::Net;
use crate::net::transport::Listed;
use rc2k_core::net::ids::PlayerId;
use rc2k_core::net::lists::Flow;
use std::cell::RefCell;

/// The players listed so far: each one's id and printable short name.
pub type Found = Vec<Listed<PlayerId>>;

/// The player's id and short name noted.
pub fn player_found(found: &RefCell<Found>, player: &Listed<PlayerId>) -> Result<Flow, Refused> {
    let listed = found.borrow().len() as u32;
    if rc2k_core::net::lists::player_found(listed).is_none() {
        return Ok(Flow::Stop);
    }
    let name = crate::strings::copy_printable::printable_from(&player.name, 0x1F)?;
    found.borrow_mut().push(Listed {
        id: player.id,
        name,
    });
    Ok(Flow::Continue)
}

pub fn callback(found: &RefCell<Found>, player: &Listed<PlayerId>) -> Flow {
    crate::net::lobby::callback_entry("net::player_found", || player_found(found, player))
}

/// The list put into the players' blocks and counted. The roster's lock is held by the caller.
pub fn publish(net: &Net, found: &Found) -> Result<(), Refused> {
    for (n, player) in found.iter().enumerate() {
        let block = net.vars.player_block(n as u32)?;
        block.id.set(player.id);
        block.name.write_at(0, &player.name, "a player's name")?;
    }
    net.race_slot.set_players(found.len() as u32);
    Ok(())
}
