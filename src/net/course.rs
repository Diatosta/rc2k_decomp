//! A network race on a course a mod's program builds (the rules are `rc2k_core::net::course`).
//!
//! The host's stage choice in the lobby makes the course's order (`choose_in_lobby`), which the
//! session tells every machine with the stage (`net::mods_online::tell_stage`). At the race's set-up
//! every machine puts the order in force (`put_in_force`) and builds the course where the stage
//! loads, as a single race does (the kept build when it is the same, the loading bar and every
//! player's share meanwhile); then it tells the others the hash of what it built (`tell_built`).
//! The host starts the race only when every player's hash is its own (`host_verdict`); one that
//! differs calls the race off on every machine (`call_off`), which go back to the lobby with the
//! reason. Nothing here knows which mod's program it is.

use crate::errors::Refused;
use crate::net::owner::Net;
use rc2k_core::net::course::{NOT_BUILT, Order, Refusal, Verdict};
use rc2k_core::net::ids::PlayerId;
use rc2k_core::net::message::Message;
use rc2k_core::programs::key::{Digest, HOST_REVISION};
use rc2k_core::programs::record::ProgramRecord;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

#[derive(Default)]
struct State {
    /// The host: the order of the course its lobby's stage choice names (none: the stage's own
    /// files), told with the session's stage.
    chosen: Option<Vec<u8>>,
    /// This race is on a course an order named, on this machine.
    ordered: bool,
    /// The hash of the course this machine built (`NOT_BUILT` when it could not), once built.
    own: Option<Digest>,
    /// The others' hashes, by player.
    heard: HashMap<PlayerId, Digest>,
    /// Why the race was called off, when it was.
    called_off: Option<Refusal>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard: MutexGuard<'_, Option<State>> = STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    f(guard.get_or_insert_with(State::default))
}

/// A session begins or ends: nothing is kept of the last one's course.
pub fn forget() {
    finish();
    with(|s| *s = State::default());
}

/// The order the host's lobby chose, as the session tells it (empty: none).
pub fn chosen_order() -> Vec<u8> {
    with(|s| s.chosen.clone().unwrap_or_default())
}

/// The host left its lobby's stage screen with a stage chosen: the order of the course the
/// stage's rally asks a program for is kept to be told, none for a stage raced from its own files.
/// `Ok(Err(why))`: the course cannot be ordered (its mod or its program cannot be read, or the
/// order would be too long to tell); the session's order is then left as it was.
pub fn choose_in_lobby(o: crate::owners::Owners<'static>) -> Result<Result<(), String>, Refused> {
    let order = match order_of_choice(o)? {
        Ok(order) => order,
        Err(why) => return Ok(Err(why)),
    };
    let bytes = order.as_ref().map(Order::to_bytes);
    if bytes
        .as_ref()
        .is_some_and(|b| b.len() > rc2k_core::net::course::ORDER_MOST)
    {
        return Ok(Err(
            "its order is too long to tell the other machines".to_owned()
        ));
    }
    if let Some(order) = &order {
        crate::program_log::log(&format!(
            "net: the session's course: {} stage {} of {} stages, the program {} of {} (fingerprint {}), {} bytes",
            order.record.rally,
            order.drive + 1,
            order.record.stages.len(),
            order.record.module.prefix(8),
            order.record.mod_id,
            order.fingerprint,
            bytes.as_ref().map_or(0, Vec::len),
        ));
    }
    with(|s| s.chosen = bytes);
    Ok(Ok(()))
}

/// The order of the course the lobby's stage choice asks a program for; none for a stage raced
/// from its own files. `Ok(Err(why))`: its mod's program or fingerprint cannot be read.
fn order_of_choice(
    o: crate::owners::Owners<'static>,
) -> Result<Result<Option<Order>, String>, Refused> {
    let Some(selection) = crate::screens::draw_stage_records::selection_in(o.menus, o.system)?
    else {
        return Ok(Ok(None));
    };
    let chosen = {
        let stages = &*o.system.records().stage_tables();
        stages.mod_course_of(selection.record, selection.group)?
    };
    let Some(chosen) = chosen else {
        return Ok(Ok(None));
    };
    let program = match crate::mods::course_builder(&chosen.mod_id) {
        Ok(program) => program,
        Err(why) => return Ok(Err(why)),
    };
    let Some(fingerprint) = crate::mods::play_fingerprint(&chosen.mod_id) else {
        return Ok(Err(format!("the mod {} is not in force", chosen.mod_id)));
    };
    Ok(Ok(Some(Order {
        drive: chosen.drive as u32,
        fingerprint,
        record: ProgramRecord {
            mod_id: chosen.mod_id,
            rally: chosen.rally,
            module: Digest::of(&program.module),
            api: program.api,
            host_revision: HOST_REVISION,
            args: chosen.args,
            stages: chosen.stages,
            document: chosen.document,
            // Not known before the host builds: the hashes are told after the builds.
            course: NOT_BUILT,
            rules: chosen.rules,
        },
    })))
}

/// Puts the course the host ordered in force for the race about to load, on every machine alike
/// (the host's too): the program course is chosen from the order, and the mods' saved documents
/// are passed over while it is built. A machine that cannot build the host's course (its mod
/// differs, or its program) chooses none and will tell `NOT_BUILT`, so the race is called off
/// with the reason; nothing is done when the session has no order.
pub fn put_in_force(session: &crate::net::dp_session::Session) {
    let bytes = session.course();
    with(|s| {
        s.ordered = !bytes.is_empty();
        s.own = None;
    });
    if bytes.is_empty() {
        return;
    }
    let order = Order::from_bytes(&bytes)
        .ok_or_else(|| "the host's order is not one this game reads".to_owned())
        .and_then(|order| {
            let module = crate::mods::course_builder(&order.record.mod_id)
                .map(|program| Digest::of(&program.module))?;
            order.check(crate::mods::play_fingerprint(&order.record.mod_id), &module)?;
            Ok(order)
        });
    let order = match order {
        Ok(order) => order,
        Err(why) => {
            crate::program_log::log(&format!(
                "net: this machine cannot build the session's course: {why}"
            ));
            with(|s| s.own = Some(NOT_BUILT));
            return;
        }
    };
    crate::program_log::log(&format!(
        "net: the race is on {} stage {}, built by the program of {}",
        order.record.rally,
        order.drive + 1,
        order.record.mod_id
    ));
    crate::mods::stage_redirect::clear();
    let record = order.record;
    crate::race::program_course::choose(Some(crate::race::program_course::Chosen {
        rally: record.rally,
        drive: order.drive as usize,
        mod_id: record.mod_id,
        args: record.args,
        stages: record.stages,
        document: record.document,
        // The host's rules, not this machine's settings: every car wears and changes tyres alike.
        rules: record.rules,
        editor: None,
        // The course is compared by its hash once every machine has built it (`host_verdict`).
        expect: None,
        may_differ: false,
    }));
}

/// After the race's load: this machine tells the others the hash of the course it built (none is
/// told on a stage's own files).
pub fn tell_built(net: &Net) {
    let own = with(|s| {
        if !s.ordered {
            return None;
        }
        let own = s.own.unwrap_or_else(|| {
            crate::race::program_course::record().map_or(NOT_BUILT, |r| r.course)
        });
        s.own = Some(own);
        Some(own)
    });
    let Some(course) = own else {
        return;
    };
    crate::program_log::log(&format!(
        "net: this machine built the course {}",
        course.prefix(8)
    ));
    crate::net::transport_send::transport_send(
        &net.link,
        net.link.send_target(),
        &Message::CourseBuilt { course }.encode(),
    );
}

/// The hash player `id`'s machine built.
pub fn note_built(id: PlayerId, course: Digest) {
    crate::program_log::log(&format!(
        "net: player {id:?} built the course {}",
        course.prefix(8)
    ));
    with(|s| {
        s.heard.insert(id, course);
    });
}

/// The host called the race off, with the reason.
pub fn note_refused(refusal: Refusal) {
    crate::program_log::log(&format!("net: the host called the race off: {refusal}"));
    with(|s| s.called_off = Some(refusal));
}

/// The host's look at the hashes before the race starts: whether every player built its course.
/// A race on a stage's own files goes at once.
pub fn host_verdict(net: &Net) -> Result<Verdict, Refused> {
    let (ordered, own, heard) = with(|s| (s.ordered, s.own, s.heard.clone()));
    if !ordered {
        return Ok(Verdict::Go);
    }
    let me = net.link.own_player();
    let mut players = Vec::new();
    for n in 0..net.race_slot.players() {
        let block = net.vars.player_block(n)?;
        let Some(id) = block.id.get() else { continue };
        // A player who left is not waited for.
        if Some(id) == me
            || block
                .record
                .state()
                .has(rc2k_core::net::players::State::LEFT_OUT)
        {
            continue;
        }
        let name = block.name.text();
        let name = name.split(|&b| b == 0).next().unwrap_or_default();
        players.push((
            rc2k_core::files::ansi::ansi_text(name),
            heard.get(&id).copied(),
        ));
    }
    // Every machine that builds the host's course has the same, so the host's own reach is all's.
    if own.is_some_and(|own| own != NOT_BUILT)
        && let Some(built) = crate::race::program_course::built()
        && let Err(refusal) = rc2k_core::net::course::within_reach(built.result.summary.farthest)
    {
        return Ok(Verdict::Refuse(refusal));
    }
    Ok(rc2k_core::net::course::verdict(own.as_ref(), &players))
}

/// The host calls the race off: every machine is told the reason, and this one leaves too.
pub fn call_off(net: &Net, refusal: Refusal) {
    crate::program_log::log(&format!("net: the race is called off: {refusal}"));
    crate::net::transport_send::transport_send(
        &net.link,
        net.link.send_target(),
        &Message::CourseRefused(refusal.clone()).encode(),
    );
    with(|s| s.called_off = Some(refusal));
}

/// Why the race was called off, when it was.
pub fn called_off() -> Option<Refusal> {
    with(|s| s.called_off.clone())
}

/// The refusal in the language in use, for the player.
pub fn refusal_text(refusal: &Refusal) -> String {
    use rc2k_core::strings::own::id;
    match refusal {
        Refusal::HostNotBuilt => crate::notices::text_with(id::NET_COURSE_HOST_NOT_BUILT, ""),
        Refusal::TooFar => crate::notices::text_with(id::NET_COURSE_TOO_FAR, ""),
        Refusal::NotBuilt { name } => crate::notices::text_with(id::NET_COURSE_NOT_BUILT, name),
        Refusal::Differs { name, .. } => crate::notices::text_with(id::NET_COURSE_DIFFERS, name),
    }
}

/// The race is over (run, left or called off): its course is let go, and the hashes heard with it.
pub fn finish() {
    crate::race::program_course::finish();
    with(|s| {
        s.ordered = false;
        s.own = None;
        s.heard.clear();
        s.called_off = None;
    });
}

/// The text ids of the name the lobby shows for the session's course, when it is one a program
/// builds, as the stage page names it: the rally's name, then its drive's when the drive has one
/// ("Connected" "Wales"). None when the order names a rally the menus do not list (then the lobby
/// shows what the stage's number names).
pub fn lobby_name_ids(
    tables: &crate::records::stages_store::StageTables,
    session: &crate::net::dp_session::Session,
) -> Option<Vec<u32>> {
    let order = Order::from_bytes(&session.course())?;
    let table = tables
        .mod_rallies()
        .iter()
        .find(|t| t.rally.id.to_string() == order.record.rally)?;
    let drive = table
        .drive_name_ids
        .get(order.drive as usize)
        .copied()
        .flatten();
    Some(std::iter::once(table.name_id).chain(drive).collect())
}
