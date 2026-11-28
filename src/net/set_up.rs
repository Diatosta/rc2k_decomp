//! What the network game needs before anything else: the receiving thread's event (auto-reset,
//! not set). In the limited edition, `most_players` is held to 4 at most.

use crate::net::owner::Net;
use crate::strings::locale::notice_kind;

/// The game's edition limits network play (`rc2k_core::net::lists::LIMITED_EDITION`).
pub(crate) fn limited_edition(strings: &crate::strings::owner::Strings) -> bool {
    notice_kind(strings) == rc2k_core::net::lists::LIMITED_EDITION
}

pub fn set_up(net: &Net, strings: &crate::strings::owner::Strings) {
    let vars = &net.vars;
    if limited_edition(strings) && net.setup().vals().most_players as i32 > 4 {
        net.setup().vals_mut().most_players = 4;
    }
    vars.event.set(crate::platform::sync::create_event(
        crate::platform::sync::EventReset::Auto,
        crate::platform::sync::EventStart::Clear,
    ));
}
