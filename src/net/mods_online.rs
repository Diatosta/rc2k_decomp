//! The mods of a network game: the host tells the set it plays with, a machine that joins takes
//! that set for the session (its own mods that change play are set aside), asking the host to
//! send what it lacks when the player agrees, and gives its own back when the session ends.
//! The rules and the limits are `rc2k_core::net::mod_sync`; what is put in force, and the
//! folder what is received is kept in, are `mods::online`; the bytes go in the session's own
//! frames (`net::dp_session`).

use crate::errors::Refused;
use crate::net::dp_session::{ModArrival, ModsHost, Session};
use crate::owners::Owners;
use rc2k_core::net::mod_sync::{self, Offer, Offered};
use rc2k_core::strings::own::id;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a machine that has joined waits for the host's word on its mods.
const OFFER_WAIT: Duration = Duration::from_secs(10);
/// How long the mods asked for may take in all (a transfer on a slow link of a mod of the most
/// bytes a mod holds).
const TRANSFER_WAIT: Duration = Duration::from_secs(20 * 60);

/// The ids of the session's mods, as the lobby shows them: none outside a session.
static SESSION_MODS: Mutex<Option<Vec<String>>> = Mutex::new(None);

fn note_session_mods(offer: &Offer) {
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
    session.set_stage(&text);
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
    o: Owners<'static>,
    begun: bool,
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

/// How a wait ended.
enum Waited {
    Done,
    TimedOut,
    Cancelled,
}

/// Frames with `text` shown until `done` says so, `limit` is spent, a key is Escape or the game is
/// quitting.
fn wait(
    o: Owners<'static>,
    limit: Duration,
    text: impl Fn() -> String,
    mut done: impl FnMut() -> bool,
) -> Result<Waited, Refused> {
    let until = Instant::now() + limit;
    crate::input::take_key::take_key(o.input);
    loop {
        if done() {
            return Ok(Waited::Done);
        }
        if o.system.session.flags.quitting.is_set() {
            return Ok(Waited::Cancelled);
        }
        if Instant::now() >= until {
            return Ok(Waited::TimedOut);
        }
        let shown = rc2k_core::files::ansi::ansi_bytes(&text());
        crate::net::lobby::run_frame(o, || {
            crate::menu::net_screens::message_frame::text_frame(o, &shown)
        })?;
        if crate::input::take_key::take_key(o.input) == rc2k_core::input::scan_codes::ESCAPE {
            return Ok(Waited::Cancelled);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `text` as a notice, in the form of "not joined".
fn not_joined(why: &str) {
    crate::error_dialog::notice(&crate::error_dialog::text_with(
        id::NET_MODS_NOT_JOINED,
        why,
    ));
}

/// The machine has joined the session: the host's mods are put in force for it, the ones it
/// lacks taken from the host first if the player agrees. `None` when the game is not to go on
/// (the player has been told why; nothing of the player's mods has changed).
pub fn joined(o: Owners<'static>) -> Result<Option<InForce>, Refused> {
    let Some(session) = o.net.link.transport().and_then(|t| t.open_session()) else {
        return Ok(Some(InForce { o, begun: false }));
    };
    let key = session.host_key();
    let mut guard = InForce { o, begun: false };
    // The host's word on its mods follows its welcome.
    let waiting = || "...".to_owned();
    let arrived = wait(o, OFFER_WAIT, waiting, || session.host_offer().is_some())?;
    let offer = match (arrived, session.host_offer()) {
        (Waited::Done, Some(bytes)) => match Offer::decode(&bytes) {
            Ok(offer) => offer,
            Err(why) => {
                not_joined(&why);
                return Ok(None);
            }
        },
        (Waited::Cancelled, _) => return Ok(None),
        _ => {
            not_joined("the host did not tell its mods");
            return Ok(None);
        }
    };
    note_session_mods(&offer);
    if offer.mods.is_empty() && crate::mods::records().iter().all(|r| !r.changes_play()) {
        // Nothing of the player's changes play, and the host's play has no mod: as it always was.
        return Ok(Some(guard));
    }
    let candidates = crate::mods::online::candidates(&key, &offer);
    let plan = mod_sync::plan(&offer, &candidates);
    if !plan.send.is_empty() {
        if let Some(why) = mod_sync::too_much(&plan.send) {
            not_joined(&why);
            return Ok(None);
        }
        let text = crate::error_dialog::text_with(
            id::NET_MODS_ASK,
            &mod_sync::consent_lines(&plan.send).join("\n"),
        );
        if !crate::error_dialog::ask_yes_text(rc2k_core::strings::own::id::DIALOG_NOTICE, &text, 0)
        {
            let names: Vec<String> = plan.send.iter().map(|m| m.record.id.to_string()).collect();
            not_joined(&format!(
                "the mods the host plays with were not accepted ({})",
                names.join(", ")
            ));
            return Ok(None);
        }
        if let Err(why) = take(o, &session, &key, &plan.send)? {
            not_joined(&why);
            return Ok(None);
        }
    }
    if let Err(why) = crate::mods::online::begin(o, &key, &offer) {
        not_joined(&why);
        return Ok(None);
    }
    guard.begun = true;
    Ok(Some(guard))
}

/// The mods `send` asked of the host and stored as they come; why not when it cannot be done
/// (`Err` inside), `Err` outside for the game's own refusals.
fn take(
    o: Owners<'static>,
    session: &Arc<Session>,
    key: &str,
    send: &[Offered],
) -> Result<Result<(), String>, Refused> {
    let ids: Vec<String> = send.iter().map(|m| m.record.id.to_string()).collect();
    session.want_mods(&ids);
    let mut pending: Vec<&Offered> = send.iter().collect();
    let mut failure: Option<String> = None;
    let progress = || {
        let (taken, announced) = session.mods_progress();
        let of = if announced == 0 {
            String::new()
        } else {
            format!(
                "{} / {}",
                mod_sync::size_text(taken.min(u64::from(u32::MAX)) as u32),
                mod_sync::size_text(announced.min(u64::from(u32::MAX)) as u32)
            )
        };
        crate::error_dialog::text_with(id::NET_MODS_TAKING, &of)
    };
    let waited = wait(o, TRANSFER_WAIT, progress, || {
        // Each mod that has come is stored; the wait is over when none is left or one failed.
        pending.retain(
            |offered| match session.mod_arrival(offered.record.id.as_str()) {
                ModArrival::Waiting => true,
                ModArrival::Unavailable => {
                    failure.get_or_insert_with(|| {
                        format!("the host does not send the mod {}", offered.record.id)
                    });
                    false
                }
                ModArrival::Arrived(bundle) => {
                    if let Err(why) = crate::mods::online::store(key, offered, &bundle) {
                        failure.get_or_insert(why);
                    }
                    false
                }
            },
        );
        if failure.is_none() {
            failure = session.mods_failure();
        }
        pending.is_empty() || failure.is_some() || session.is_lost()
    })?;
    if let Some(why) = failure {
        return Ok(Err(why));
    }
    Ok(match waited {
        Waited::Done if pending.is_empty() => Ok(()),
        Waited::Done => Err("the connection to the host was lost".to_owned()),
        Waited::TimedOut => Err("the host's mods did not come in time".to_owned()),
        Waited::Cancelled => Err("the mods were not taken".to_owned()),
    })
}

/// The lobby's line about the session's mods.
pub fn lobby_text() -> String {
    let mods = session_mods();
    if mods.is_empty() {
        return crate::error_dialog::text_with(id::NET_MODS_NONE, "");
    }
    crate::error_dialog::text_with(id::NET_MODS_LOBBY, &mods.join(", "))
}
