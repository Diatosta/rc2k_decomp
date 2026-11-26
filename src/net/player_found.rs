//! DirectPlay's `EnumPlayers` callback: while fewer than eight players are listed, the player's
//! id and short name are noted in a list made aside; `publish` then puts the whole list into the
//! players' blocks at once (`net::list_players`), so that no message is met with a list half made.
//! Returns 1 to go on, 0 to stop (eight listed).

use crate::errors::Refused;
use crate::net::owner::Net;
use std::cell::RefCell;

/// The players listed so far: each one's id and printable short name.
pub type Found = Vec<(u32, Vec<u8>)>;

/// The player's id and short name noted.
pub fn player_found(found: &RefCell<Found>, id: u32, short: &[u8]) -> Result<u32, Refused> {
    let listed = found.borrow().len() as u32;
    if rc2k_core::net::lists::player_found(listed).is_none() {
        return Ok(0);
    }
    let name = crate::strings::copy_printable::printable_from(short, 0x1F)?;
    found.borrow_mut().push((id, name));
    Ok(1)
}

pub fn callback(found: &RefCell<Found>, id: u32, short: &[u8]) -> u32 {
    crate::net::lobby::callback_entry("net::player_found", || player_found(found, id, short))
}

/// The list put into the players' blocks and counted. The roster's lock is held by the caller.
pub fn publish(net: &Net, found: &Found) -> Result<(), Refused> {
    for (n, (id, name)) in found.iter().enumerate() {
        let player = net.vars.player_block(n as u32)?;
        player.id.set(*id);
        player.name.write_at(0, name, "a player's name")?;
    }
    net.race_slot.set_players(found.len() as u32);
    Ok(())
}
