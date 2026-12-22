//! The lobby's stage item (the host's): runs the stage screen; unless left with Escape, the
//! chosen stage and its direction go into the player's record. The background is drawn again.

use crate::errors::Refused;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_screen};
use crate::net::store::NetShared;
use crate::owners::Owners;
use rc2k_core::net::record;

/// The stage screen; the lobby loop's leftovers it carries (see `menu::net_screens::choose_car`) are all 0
/// here.
pub fn choose_stage(o: Owners<'static>, vars: &NetShared) -> Result<(), Refused> {
    let race = o.race;
    let draw_work = &o.menus.screens.draw_work;
    draw_work.write().escape_pressed = false;
    { run_screen(ScreenId::SelectStage, &Entry::new(o)) }?;
    // A stage chosen whose course a mod's program builds is ordered for the session (told with the
    // stage); one that cannot be is refused with the reason, and the choice is left as with
    // Escape (the session keeps its stage).
    let refused = if draw_work.read().escape_pressed {
        false
    } else if let Err(why) = crate::net::course::choose_in_lobby(o)? {
        crate::menu::net_screens::show_message::show_text(
            o,
            &crate::notices::text_with(rc2k_core::strings::own::id::NET_PROGRAM_COURSE, &why),
        )?;
        true
    } else {
        false
    };
    let escaped = draw_work.read().escape_pressed || refused;
    // The stage panel selects the stage it shows; leaving with Escape keeps the one the session
    // had, and a stage chosen is told to the session.
    let session = o.net.link.transport().and_then(|t| t.open_session());
    if let Some(session) = &session {
        if escaped {
            crate::net::mods_online::select_session_stage(o)?;
        } else {
            crate::net::mods_online::tell_stage(session);
        }
    }
    if !escaped {
        let stage = race.shared.state.data().settings.stage as u8;
        vars.own.update(|r| r.set_byte(record::STAGE, stage));
        // The direction is bit 0 of the byte; the bots' setting in the others stays.
        let direction = rc2k_core::net::bots::with_direction(
            vars.own.get().byte(record::DIRECTION),
            race.shared.state.data().settings.direction as u8 & 1 != 0,
        );
        vars.own
            .update(|r| r.set_byte(record::DIRECTION, direction));
    }
    crate::menu::net_screens::show_background::show_background(o)?;
    Ok(())
}
