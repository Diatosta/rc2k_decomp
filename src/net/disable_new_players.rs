//! On the host, with a transport, sets the session description to refuse new players
//! and joins ("NET: Disable new players").

use crate::net::lobby::{log_bytes, log_hex};
use crate::net::owner::Net;
use crate::race::viewer_screen_store::{NetTexts, texts};
use rc2k_core::net::error::result_code;

const CLOSED: u32 = 0x21; // DPSESSION_NEWPLAYERSDISABLED | DPSESSION_JOINDISABLED
pub(super) fn disable_new_players(net: &Net, lines: &NetTexts) {
    if !net.vars.own.state().is_host() {
        return;
    }
    log_bytes(&lines.text(texts::NET_DISABLE_NEW_PLAYERS), false, 2);
    let Some(transport) = net.link.transport() else {
        return;
    };
    net.link.update_session_desc(|desc| desc.flags |= CLOSED);
    let desc = net
        .link
        .session_desc_named(&net.setup().machine_name.read());
    log_hex(result_code(&transport.set_session_desc(&desc)), true);
}

/// On the host, with the session closed by `disable_new_players`, the session is opened to
/// new players again (0x21 cleared), so a player who left can join again between races.
/// Caller: `menu::net_screens::lobby_loop`, each frame no player is still racing (only then: a player let
/// in while others raced would be sent their race's messages).
pub(crate) fn enable_new_players(net: &Net) {
    let flags = net.link.session_desc().flags;
    if !net.vars.own.state().is_host() || flags & CLOSED == 0 {
        return;
    }
    let Some(transport) = net.link.transport() else {
        return;
    };
    net.link.update_session_desc(|desc| desc.flags &= !CLOSED);
    let desc = net
        .link
        .session_desc_named(&net.setup().machine_name.read());
    let result = result_code(&transport.set_session_desc(&desc));
    crate::program_log::log(&format!("net: new players let in again ({result:#x})"));
}
