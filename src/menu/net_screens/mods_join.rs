//! A machine that joins a network game takes the host's mods for the session: it waits for the
//! host's word on them, asks the player before taking the ones it lacks, takes them from the host
//! over the session's frames, and puts them in force (`net::mods_online` keeps the session's set
//! and gives the player's own back at the end; the rules are `rc2k_core::net::mod_sync`).

use crate::errors::Refused;
use crate::net::dp_session::{ModArrival, Session};
use crate::net::mods_online::{InForce, note_session_mods};
use crate::notices::text_with;
use crate::owners::Owners;
use rc2k_core::net::mod_sync::{self, Offer, Offered};
use rc2k_core::strings::own::id;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a machine that has joined waits for the host's word on its mods.
const OFFER_WAIT: Duration = Duration::from_secs(10);
/// How long the mods asked for may take in all (a transfer on a slow link of a mod of the most
/// bytes a mod holds).
const TRANSFER_WAIT: Duration = Duration::from_secs(20 * 60);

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
        let shown = rc2k_core::strings::letters::bytes_of(&text());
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
    crate::notices::notice_with(id::NET_MODS_NOT_JOINED, why);
}

/// Why the host's mods cannot be taken, in the language in use.
fn too_much_text(why: &mod_sync::TooMuch) -> String {
    match why {
        mod_sync::TooMuch::Mod(mod_id) => text_with(id::NET_MODS_TOO_BIG, mod_id.as_str()),
        mod_sync::TooMuch::Total(size) => text_with(id::NET_MODS_TOO_MANY, size),
    }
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
            not_joined(&text_with(id::NET_MODS_NOT_TOLD, ""));
            return Ok(None);
        }
    };
    note_session_mods(&offer);
    if crate::mods::safe_mode() && !offer.mods.is_empty() {
        let ids: Vec<String> = offer.mods.iter().map(|m| m.record.id.to_string()).collect();
        not_joined(&text_with(id::NET_MODS_SAFE_MODE, &ids.join(", ")));
        return Ok(None);
    }
    if offer.mods.is_empty() && crate::mods::records().iter().all(|r| !r.changes_play()) {
        // Nothing of the player's changes play, and the host's play has no mod: as it always was.
        return Ok(Some(guard));
    }
    let candidates = crate::mods::online::candidates(&key, &offer);
    let plan = mod_sync::plan(&offer, &candidates);
    if !plan.send.is_empty() {
        for m in &plan.send {
            let here = candidates.iter().find(|r| r.id == m.record.id);
            crate::program_log::log(&format!(
                "net: the host's mod {} {} is to be taken: {}",
                m.record.id,
                m.record.version,
                here.map_or_else(
                    || "it is not here".to_owned(),
                    |r| format!("the one here ({}) has other files", r.version)
                )
            ));
        }
        if let Some(why) = mod_sync::too_much(&plan.send) {
            crate::program_log::log(&format!("net: the host's mods are not taken: {why}"));
            not_joined(&too_much_text(&why));
            return Ok(None);
        }
        let mut lines = mod_sync::consent_lines(&plan.send);
        lines.push(text_with(
            id::NET_MODS_TOTAL,
            &mod_sync::total_size_text(&plan.send),
        ));
        let text = text_with(id::NET_MODS_ASK, &lines.join("\n"));
        if !crate::error_dialog::ask_yes_text(id::DIALOG_NOTICE, &text, 0) {
            let names: Vec<String> = plan.send.iter().map(|m| m.record.id.to_string()).collect();
            not_joined(&text_with(id::NET_MODS_DECLINED, &names.join(", ")));
            return Ok(None);
        }
        if let Err(why) = take(o, &session, &key, &plan.send)? {
            not_joined(&why);
            return Ok(None);
        }
    }
    if let Err(why) = crate::mods::online::begin(o, &key, &offer) {
        not_joined(&text_with(id::NET_MODS_UNUSABLE, &why));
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
        text_with(id::NET_MODS_TAKING, &of)
    };
    let waited = wait(o, TRANSFER_WAIT, progress, || {
        // Each mod that has come is stored; the wait is over when none is left or one failed.
        pending.retain(
            |offered| match session.mod_arrival(offered.record.id.as_str()) {
                ModArrival::Waiting => true,
                ModArrival::Unavailable => {
                    failure.get_or_insert_with(|| {
                        text_with(id::NET_MODS_NOT_SENT, offered.record.id.as_str())
                    });
                    false
                }
                ModArrival::Arrived(bundle) => {
                    if let Err(why) = crate::mods::online::store(key, offered, &bundle) {
                        failure.get_or_insert_with(|| text_with(id::NET_MODS_UNUSABLE, &why));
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
        Waited::Done => Err(text_with(
            id::NET_MODS_LOST,
            &session
                .lost_why()
                .map_or_else(String::new, |why| format!(" ({why})")),
        )),
        Waited::TimedOut => Err(text_with(id::NET_MODS_LATE, "")),
        Waited::Cancelled => Err(text_with(id::NET_MODS_NOT_TAKEN, "")),
    })
}
