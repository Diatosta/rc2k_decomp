//! The mods of a network game: the host tells the set it plays with, a machine that joins takes
//! that set for the session (its own mods that change play are set aside), asking the host to
//! send what it lacks when the player agrees (`menu::net_screens::mods_join`), and gives its own
//! back when the session ends.
//! The rules and the limits are `rc2k_core::net::mod_sync`; what is put in force, and the
//! folder what is received is kept in, are `mods::online`; the bytes go in the session's own
//! frames (`net::dp_session`).

use crate::errors::Refused;
use crate::net::dp_session::{ModsHost, Session};
use crate::owners::Owners;
use rc2k_core::net::mod_sync::Offer;
use rc2k_core::strings::own::id;
use std::sync::{Arc, Mutex};

/// The ids of the session's mods, as the lobby shows them: none outside a session.
static SESSION_MODS: Mutex<Option<Vec<String>>> = Mutex::new(None);

pub(crate) fn note_session_mods(offer: &Offer) {
    *SESSION_MODS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some(offer.mods.iter().map(|m| m.record.id.to_string()).collect());
}

/// The session's mods are no more.
pub fn forget_session_mods() {
    *SESSION_MODS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// The stage of a mod the host's menus have in force, as the session tells it (empty: one of the
/// game's).
pub fn chosen_stage_text() -> String {
    crate::mods::stage_redirect::current()
        .map(|s| s.content_id.to_string())
        .unwrap_or_default()
}

/// The host tells its session the stage of a mod its menus have in force now (called where the
/// session is made and where the lobby's stage choice is left).
pub fn tell_stage(session: &Session) {
    let text = chosen_stage_text();
    if !text.is_empty() && !session_mods().is_empty() {
        let mod_id = text.split(':').next().unwrap_or("");
        if !session_mods().iter().any(|m| m == mod_id) {
            crate::program_log::log(&format!(
                "net: the stage {text} is of a mod that is not in the session's set"
            ));
        }
    }
    crate::program_log::log(&format!("net: the session's stage is `{text}`"));
    session.set_stage(&text, &crate::net::course::chosen_order());
}

/// Puts the session's course in force for the race about to load, on every machine alike: the
/// stage of a mod the host told, or none (the game's own stage, by its number in the host's
/// record). Refused, naming it, when this machine's mods in force do not hold the stage (the
/// host's mods were put in force at the join, so only a mod that went away since can cause it).
pub fn select_session_stage(o: Owners<'static>) -> Result<(), Refused> {
    let Some(session) = o.net.link.transport().and_then(|t| t.open_session()) else {
        return Ok(());
    };
    let text = session.stage();
    if text.is_empty() {
        crate::mods::stage_redirect::clear();
        return Ok(());
    }
    let missing = crate::errors::BadInput("the session's stage is not among the mods in force");
    let named: rc2k_core::mods::id::ContentId = text.parse().map_err(|_| missing)?;
    let stage = crate::mods::stage(&named).ok_or_else(|| {
        crate::program_log::log(&format!(
            "net: the session's stage {named} is not in this machine's mods"
        ));
        missing
    })?;
    crate::mods::stage_redirect::select(Some(&stage));
    crate::program_log::log(&format!("net: the race is on the stage {named}"));
    Ok(())
}

/// The ids of the mods the session is played with: none for no session, or one with no mods.
pub fn session_mods() -> Vec<String> {
    SESSION_MODS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .unwrap_or_default()
}

/// What this machine tells and sends of its mods when it hosts.
struct HostMods {
    offer: Offer,
    told: Vec<u8>,
}

impl ModsHost for HostMods {
    fn offer(&self) -> Vec<u8> {
        self.told.clone()
    }

    fn bundle(&self, id: &str) -> Option<Vec<u8>> {
        crate::mods::online::bundle(&self.offer, id)
    }
}

/// The host's mods: the play set in force in the menus now, which is the session's.
pub fn host() -> Arc<dyn ModsHost> {
    let offer = crate::mods::online::offer();
    note_session_mods(&offer);
    for m in &offer.mods {
        crate::program_log::log(&format!(
            "net: the session's mods: {} {} ({} bytes)",
            m.record.id, m.record.version, m.bytes
        ));
    }
    let told = offer.encode();
    Arc::new(HostMods { offer, told })
}

/// The session's mods in force on this machine; they are taken away, and the player's own put
/// back, when this is dropped.
pub struct InForce {
    pub(crate) o: Owners<'static>,
    /// Whether the host's mods were put in force (and so are to be ended).
    pub(crate) begun: bool,
}

impl Drop for InForce {
    fn drop(&mut self) {
        forget_session_mods();
        if self.begun
            && let Err(e) = crate::mods::online::end(self.o)
        {
            crate::program_log::log(&format!(
                "net: the player's own mods could not be put back: {e:?}"
            ));
        }
    }
}

/// The lobby's line about the session's mods.
pub fn lobby_text() -> String {
    let mods = session_mods();
    if mods.is_empty() {
        return crate::notices::text_with(id::NET_MODS_NONE, "");
    }
    crate::notices::text_with(id::NET_MODS_LOBBY, &mods.join(", "))
}
