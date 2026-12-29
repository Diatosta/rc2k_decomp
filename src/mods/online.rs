//! The mods in a network game, on this machine's side: what the host offers of its mods and how
//! it sends them (`offer`, `bundle`), the mods a host sent before and the ones that arrive
//! (`candidates`, `store`), and the session's set put in force and taken away again (`begin`,
//! `end`). The rules are `rc2k_core::net::mod_sync`; the network carries the bytes
//! (`net::mods_online`).
//!
//! The host's play set is the session's. A mod that arrives is written in the folder of the host
//! it came from (`mods/.received/<host>/<id>`), where the player's own scan never looks, and is
//! assessed like any mod. For the session it stands in the place of the player's mod of the same
//! id (the player's own is set aside, untouched) and goes when the session ends.

use super::*;
use rc2k_core::net::mod_sync::{self, Offer, Offered};
use std::path::{Path, PathBuf};

/// The folders of hosts kept under `mods/.received`: the most recently used, and the one in use.
const HOSTS_KEPT: usize = 8;

/// What a network session set aside of the player's mods, and what it added.
pub(super) struct Aside {
    /// The mods folders as they were before the session.
    original: Vec<Folder>,
}

/// The mods folder as a path on disk.
pub(super) fn mods_root() -> Result<PathBuf, String> {
    crate::files::resolve_path::resolve_unmodded(FOLDER.as_bytes())
        .map(|root| crate::files::host_path(&root))
        .map_err(|e| format!("the mods folder is not known: {}", e.0))
}

/// The ids of every mod installed under `root`, the mods folder: the player's own, switched on
/// or not, checked or refused, and the ones hosts sent that are still kept. Why not, when a
/// folder cannot be listed: what is installed is then not known.
pub(super) fn installed_ids_at(root: &Path) -> Result<Vec<String>, String> {
    let mut ids = super::scan::names(root)?;
    let received = root.join(mod_sync::RECEIVED_ROOT);
    match std::fs::read_dir(&received) {
        Ok(hosts) => {
            for host in hosts.flatten().filter(|host| host.path().is_dir()) {
                ids.extend(super::scan::names(&host.path())?);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(format!(
                "the folder {} cannot be listed: {e}",
                received.display()
            ));
        }
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// The folder of the host `key`'s mods on disk.
fn received_root(key: &str) -> Result<PathBuf, String> {
    Ok(mods_root()?.join(mod_sync::received_folder(key)))
}

/// The mods in force in the menus that change play, and those they need, in the mods' order, as
/// the offer tells them: each with how many bytes and files its bundle would hold.
pub fn offer() -> Offer {
    let (records, ids) = {
        let guard = state();
        let Some(s) = guard.as_ref() else {
            return Offer::default();
        };
        let records: Vec<(ModRecord, Vec<ModId>)> = s
            .menus
            .iter()
            .filter_map(|id| accepted_of(&s.folders, id))
            .map(|m| {
                (
                    record_of(m, &s.menu_values),
                    m.manifest
                        .depends
                        .iter()
                        .map(|(id, _)| id.clone())
                        .collect(),
                )
            })
            .collect();
        let ids: Vec<String> = s.menus.clone();
        (records, ids)
    };
    // The mods that change play, and, over and over, the mods those need.
    let mut offered: Vec<bool> = records.iter().map(|(r, _)| r.changes_play()).collect();
    loop {
        let needed: Vec<usize> = records
            .iter()
            .enumerate()
            .filter(|&(n, _)| offered[n])
            .flat_map(|(_, (_, needs))| needs.iter())
            .filter_map(|need| records.iter().position(|(r, _)| r.id == *need))
            .filter(|&n| !offered[n])
            .collect();
        if needed.is_empty() {
            break;
        }
        for n in needed {
            offered[n] = true;
        }
    }
    let root = mods_root().ok();
    let mods = records
        .into_iter()
        .zip(ids)
        .zip(offered)
        .filter(|(_, wanted)| *wanted)
        .map(|(((record, _), id), _)| {
            let (bytes, files) = root
                .as_deref()
                .and_then(|root| scan::measure(root, &id).ok())
                .map_or((mod_sync::TOO_BIG, 0), |(bytes, files)| {
                    (
                        u32::try_from(bytes)
                            .ok()
                            .filter(|&b| b <= mod_sync::BUNDLE_BYTES_MOST)
                            .unwrap_or(mod_sync::TOO_BIG),
                        files as u32,
                    )
                });
            Offered {
                record,
                bytes,
                files,
            }
        })
        .collect();
    Offer { mods }
}

/// The bundle of the mod `id`, as it is sent: only a mod of the offer `offered` is given.
pub fn bundle(offered: &Offer, id: &str) -> Option<Vec<u8>> {
    let wanted = offered.mods.iter().find(|m| m.record.id.as_str() == id)?;
    if wanted.bytes == mod_sync::TOO_BIG {
        return None;
    }
    let root = mods_root().ok()?;
    match scan::read_all(&root, id) {
        Ok(files) => Some(mod_sync::encode_bundle(&files)),
        Err(why) => {
            log(&format!("the mod {id} cannot be sent: {why}"));
            None
        }
    }
}

/// The folders of what the host `key` sent before, assessed.
fn scan_received(key: &str) -> Result<Vec<Folder>, String> {
    let base = crate::files::resolve_path::resolve_unmodded(b"")
        .map_err(|e| format!("the game's folder is not known: {}", e.0))?;
    scan_received_at(
        &received_root(key)?,
        &mod_sync::received_folder(key),
        base.len(),
    )
}

/// The folders of the mods in `root`, the folder of a host's mods (`under` from the mods folder),
/// assessed. `base_len` is the length of the text the game's paths begin with.
fn scan_received_at(root: &Path, under: &str, base_len: usize) -> Result<Vec<Folder>, String> {
    // The folders are further from the game's folder by the host's own: the checks of path
    // lengths count it.
    let found = scan::scan(root, base_len + under.len() + 1)?;
    Ok(found
        .into_iter()
        // Only folders: what the player put there as an archive is not what a host sent.
        .filter(|f| f.archive.is_none() && !matches!(&f.result, Ok(m) if m.archive))
        .map(|f| Folder {
            id: f.name,
            under: under.to_owned(),
            result: f.result,
            archive: None,
            edit_lists: f.edit_lists,
        })
        .collect())
}

/// What the host `key` sent before and what is installed: the records the host's offer is
/// checked against. Of the player's own mods and the ones received, the one with the host's
/// files is the one counted, so a mod received once is not asked for again.
pub fn candidates(key: &str, offer: &Offer) -> Vec<ModRecord> {
    let received = scan_received(key).unwrap_or_else(|why| {
        log(&format!("the mods received from this host: {why}"));
        Vec::new()
    });
    let mut records = installed();
    for folder in &received {
        let Ok(accepted) = &folder.result else {
            continue;
        };
        let record = record_of(accepted, &Values::new());
        let wanted = offer.mods.iter().find(|m| m.record.id == record.id);
        let own_matches = records
            .iter()
            .find(|r| r.id == record.id)
            .zip(wanted)
            .is_some_and(|(own, wanted)| same_files(own, &wanted.record));
        let received_matches = wanted.is_some_and(|w| same_files(&record, &w.record));
        match records.iter().position(|r| r.id == record.id) {
            None => records.push(record),
            Some(at) if !own_matches && received_matches => records[at] = record,
            Some(_) => {}
        }
    }
    records
}

/// Whether `a` plays as `b`: the same behaviour files (the same fingerprint).
fn same_files(a: &ModRecord, b: &ModRecord) -> bool {
    a.fingerprint == b.fingerprint
}

/// Writes the mod `offered` as the host `key` sent it (`bundle`: its files) in the host's folder,
/// beside what the host sent before, and checks it as any mod is checked: it must be accepted and
/// play as the host said (the same fingerprint). Why not, in words, and then nothing is kept.
pub fn store(key: &str, offered: &Offered, bundle: &[u8]) -> Result<(), String> {
    let base = crate::files::resolve_path::resolve_unmodded(b"")
        .map_err(|e| format!("the game's folder is not known: {}", e.0))?;
    store_at(
        &received_root(key)?,
        &mod_sync::received_folder(key),
        base.len(),
        offered,
        bundle,
    )
}

/// `store` in the folder `root` of a host's mods (`under` from the mods folder).
fn store_at(
    root: &Path,
    under: &str,
    base_len: usize,
    offered: &Offered,
    bundle: &[u8],
) -> Result<(), String> {
    let files = mod_sync::decode_bundle(bundle)?;
    let id = offered.record.id.as_str();
    std::fs::create_dir_all(root)
        .map_err(|e| format!("the folder {} cannot be made: {e}", root.display()))?;
    prune_hosts(root);
    // Written under a name the scan skips (a leading dot), then put in its place.
    let temporary = root.join(format!(".{id}.part"));
    let place = root.join(id);
    let _ = std::fs::remove_dir_all(&temporary);
    let write = || -> std::io::Result<()> {
        for (path, bytes) in &files {
            let target = temporary.join(path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(target, bytes)?;
        }
        Ok(())
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_dir_all(&temporary);
        return Err(format!("the mod {id} could not be written: {e}"));
    }
    let _ = std::fs::remove_dir_all(&place);
    std::fs::rename(&temporary, &place)
        .map_err(|e| format!("the mod {id} could not be put in its place: {e}"))?;
    let checked = scan_received_at(root, under, base_len)?
        .into_iter()
        .find(|f| f.id == id)
        .ok_or_else(|| format!("the mod {id} is not among the files written"))
        .and_then(|f| f.result);
    let verdict = checked.and_then(|accepted| {
        let record = record_of(&accepted, &Values::new());
        if record.fingerprint == offered.record.fingerprint {
            Ok(())
        } else {
            Err("it is not the mod the host offered (its files play differently)".to_owned())
        }
    });
    if let Err(why) = verdict {
        let _ = std::fs::remove_dir_all(&place);
        return Err(format!("the mod {id} sent is refused: {why}"));
    }
    mark_used(root);
    Ok(())
}

/// The file in a host's folder whose time says when the host's mods were last used (a name the
/// scan of the folder passes over).
const USED_MARK: &str = ".used";

/// Notes that the mods the host of the folder `host` sent are used now. A folder's own time
/// changes only when a mod is written into it, so a host joined often whose mods never change
/// would count as the oldest. Nothing when the host never sent a mod.
fn mark_used(host: &Path) {
    if host.is_dir()
        && let Err(e) = std::fs::write(host.join(USED_MARK), b"")
    {
        log(&format!(
            "the use of {} could not be noted: {e}",
            host.display()
        ));
    }
}

/// When the mods in the host's folder `host` were last used: the mark's time, or the folder's
/// own for a folder with no mark.
fn last_used(host: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(host.join(USED_MARK))
        .or_else(|_| std::fs::metadata(host))
        .ok()?
        .modified()
        .ok()
}

/// Hosts' folders past the `HOSTS_KEPT` used last are removed (the one at `current` is never).
fn prune_hosts(current: &Path) {
    let Some(parent) = current.parent() else {
        return;
    };
    let Ok(listing) = std::fs::read_dir(parent) else {
        return;
    };
    let mut hosts: Vec<(std::time::SystemTime, PathBuf)> = listing
        .flatten()
        .filter(|e| e.path().is_dir() && e.path() != current)
        .filter_map(|e| Some((last_used(&e.path())?, e.path())))
        .collect();
    remove_oldest(&mut hosts);
}

/// The oldest of `hosts` (by their times) are removed, the others being fewer than `HOSTS_KEPT`
/// so that the one at `current` makes up the most kept.
fn remove_oldest(hosts: &mut Vec<(std::time::SystemTime, PathBuf)>) {
    hosts.sort();
    while hosts.len() >= HOSTS_KEPT {
        let (_, oldest) = hosts.remove(0);
        let _ = std::fs::remove_dir_all(oldest);
    }
}

/// The host `key`'s mods put in force for the session, the player's own set aside: the mods of
/// `offer` (each the player's own with the host's files, or the one the host sent), then the
/// player's own mods of looks only. Why not, in words, when a mod of the offer cannot be in force
/// as the host has it; then nothing has changed.
pub fn begin(o: Owners<'static>, key: &str, offer: &Offer) -> Result<(), String> {
    mark_used(&received_root(key)?);
    let received = scan_received(key)?;
    let (original, own_records) = {
        let guard = state();
        let s = guard
            .as_ref()
            .ok_or_else(|| "the mods are not known".to_owned())?;
        if s.aside.is_some() || s.session.is_some() {
            return Err("other mods are in force for something else".to_owned());
        }
        (s.folders.clone(), records_in_force(s))
    };
    crate::saves::mod_records::save(o).map_err(|e| format!("the records: {e:?}"))?;
    let folders = session_folders(&original, &received, offer)?;
    let areas = {
        let guard = state();
        let s = guard
            .as_ref()
            .ok_or_else(|| "the mods are not known".to_owned())?;
        with_areas(&s.folders, &s.in_force)
            .iter()
            .fold(0, |bits, (_, a)| bits | a)
    };
    {
        let mut guard = state();
        let s = guard
            .as_mut()
            .ok_or_else(|| "the mods are not known".to_owned())?;
        s.folders = folders;
        s.menu_cars = None;
        s.session = Some(Aside {
            original: original.clone(),
        });
    }
    let made_with = mod_sync::session_records(offer, &own_records);
    let changed = Changed {
        areas,
        rallies: true,
    };
    // A session's races are not known when it is joined: every mod of the host's counts.
    let every = rc2k_core::mods::record::Weigh::Every;
    let result = enter(Reach::Menus(o), &made_with, every, changed).map_err(|e| format!("{e:?}"));
    let kept = {
        let guard = state();
        guard
            .as_ref()
            .map(|s| s.in_force.clone())
            .unwrap_or_default()
    };
    // Every mod of the host's must be in force as it has it (one that could not be, for a rally
    // that does not fit or a mod it needs, would play another game).
    let missing = offer
        .mods
        .iter()
        .find(|m| !kept.iter().any(|k| k == m.record.id.as_str()));
    let outcome = result.and_then(|()| match missing {
        None => Ok(()),
        Some(m) => Err(format!(
            "the mod {} cannot be in force here{}",
            m.record.id,
            state()
                .as_ref()
                .and_then(|s| s
                    .left_out
                    .iter()
                    .find(|(id, _)| *id == m.record.id.as_str()))
                .map_or(String::new(), |(_, why)| format!(": {why}"))
        )),
    });
    if outcome.is_err() {
        // Put back as it was.
        let _ = end(o);
    }
    outcome
}

/// The folders the session is played with: `own` (the player's folders) with, for each mod of the
/// offer whose files the player's own mod does not have, the folder the host sent (`received`)
/// in its place, or added when the player has none. Why not when a mod of the offer is neither.
fn session_folders(
    own: &[Folder],
    received: &[Folder],
    offer: &Offer,
) -> Result<Vec<Folder>, String> {
    let mut folders = own.to_vec();
    for offered in &offer.mods {
        let id = offered.record.id.as_str();
        let held = folders.iter().position(|f| f.id == id);
        let matches = |folder: &Folder| {
            folder
                .result
                .as_ref()
                .is_ok_and(|m| same_files(&record_of(m, &Values::new()), &offered.record))
        };
        if held.is_some_and(|at| matches(&folders[at])) {
            continue;
        }
        let sent = received
            .iter()
            .find(|f| f.id == id && matches(f))
            .ok_or_else(|| format!("the mod {id} is neither here nor received"))?;
        match held {
            Some(at) => folders[at] = sent.clone(),
            None => folders.push(sent.clone()),
        }
    }
    Ok(folders)
}

/// The records of the mods in force, in order.
fn records_in_force(s: &State) -> Vec<ModRecord> {
    s.in_force
        .iter()
        .filter_map(|id| accepted_of(&s.folders, id))
        .map(|m| record_of(m, &s.values))
        .collect()
}

/// The session's mods taken away and the player's own in force again. Nothing when no session's
/// set is in force.
pub fn end(o: Owners<'static>) -> Result<(), Refused> {
    let (areas, has) = {
        let guard = state();
        let Some(s) = guard.as_ref() else {
            return Ok(());
        };
        let areas = with_areas(&s.folders, &s.in_force)
            .iter()
            .fold(0, |bits, (_, a)| bits | a);
        (areas, s.session.is_some())
    };
    if !has {
        return Ok(());
    }
    // The records of the session's rallies are written while the session's mods are there.
    crate::saves::mod_records::save(o)?;
    let aside = {
        let mut guard = state();
        let Some(s) = guard.as_mut() else {
            return Ok(());
        };
        s.session.take()
    };
    if let Some(aside) = aside
        && let Some(s) = state().as_mut()
    {
        s.folders = aside.original;
    }
    leave(
        Some(o),
        Changed {
            areas,
            rallies: true,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::mods::fingerprint::Area;

    fn scratch(name: &str) -> PathBuf {
        let dir = crate::test_support::scratch_dir("rc2k_online", name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn manifest(id: &str) -> String {
        format!("id = \"{id}\"\nname = \"N\"\nversion = \"1.0.0\"\nauthor = \"A\"\n")
    }

    /// A mod of `root` that changes play: one course file.
    fn make(root: &Path, id: &str, course: &[u8]) {
        write(&root.join(id).join("mod.toml"), manifest(id).as_bytes());
        write(&root.join(id).join("srclvls/level05/cdat00c"), course);
        write(&root.join(id).join("files/a/readme.txt"), b"text");
    }

    fn offered_of(root: &Path, id: &str) -> (Offered, Vec<u8>) {
        let found = scan::scan(root, 0).unwrap();
        let accepted = found
            .into_iter()
            .find(|f| f.name == id)
            .unwrap()
            .result
            .unwrap();
        let files = scan::read_all(root, id).unwrap();
        let bundle = mod_sync::encode_bundle(&files);
        let (bytes, count) = scan::measure(root, id).unwrap();
        assert_eq!(
            bytes as usize,
            files.iter().map(|(_, b)| b.len()).sum::<usize>()
        );
        assert_eq!(count, files.len());
        let record = record_of(&accepted, &Values::new());
        assert!(record.areas & Area::Courses.bit() != 0);
        (
            Offered {
                record,
                bytes: bytes as u32,
                files: count as u32,
            },
            bundle,
        )
    }

    #[test]
    fn a_mod_sent_is_written_beside_the_hosts_others_and_checked_like_any_mod() {
        let host_mods = scratch("host");
        make(&host_mods, "grip", b"course one");
        let (offered, bundle) = offered_of(&host_mods, "grip");
        let received = scratch("received").join(".received/h0123");
        store_at(&received, ".received/h0123", 40, &offered, &bundle).unwrap();
        // It is there, as a folder of its own, with every file as the host has it.
        assert_eq!(
            std::fs::read(received.join("grip/srclvls/level05/cdat00c")).unwrap(),
            b"course one"
        );
        assert!(received.join("grip/mod.toml").is_file());
        // No half-written folder is left.
        assert!(!received.join(".grip.part").exists());
        let found = scan_received_at(&received, ".received/h0123", 40).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].under, ".received/h0123");
        assert!(found[0].result.is_ok());
        // Sent again, it takes the place of what was there.
        store_at(&received, ".received/h0123", 40, &offered, &bundle).unwrap();
    }

    #[test]
    fn a_mod_that_plays_otherwise_than_offered_is_refused_and_nothing_is_kept() {
        let host_mods = scratch("host2");
        make(&host_mods, "grip", b"course one");
        let (offered, _) = offered_of(&host_mods, "grip");
        // The bundle holds another course than the one the offer's fingerprint is of.
        let mut files = scan::read_all(&host_mods, "grip").unwrap();
        for (path, bytes) in &mut files {
            if path.ends_with("cdat00c") {
                *bytes = b"course two".to_vec();
            }
        }
        let bundle = mod_sync::encode_bundle(&files);
        let received = scratch("received2").join(".received/h1");
        let why = store_at(&received, ".received/h1", 40, &offered, &bundle).unwrap_err();
        assert!(why.contains("play differently"), "{why}");
        assert!(!received.join("grip").exists());
    }

    #[test]
    fn a_bundle_that_is_not_a_mod_is_refused_whole() {
        let host_mods = scratch("host3");
        make(&host_mods, "grip", b"course one");
        let (offered, _) = offered_of(&host_mods, "grip");
        let received = scratch("received3").join(".received/h2");
        let escaping = mod_sync::encode_bundle(&[
            ("mod.toml".to_owned(), manifest("grip").into_bytes()),
            ("../../outside".to_owned(), b"x".to_vec()),
        ]);
        let why = store_at(&received, ".received/h2", 40, &offered, &escaping).unwrap_err();
        assert!(why.contains("not usable"), "{why}");
        assert!(!received.join("grip").exists());
        assert!(!received.parent().unwrap().join("outside").exists());
        // A mod the game would refuse is refused as well (no manifest id match).
        let no_manifest =
            mod_sync::encode_bundle(&[("mod.toml".to_owned(), manifest("another").into_bytes())]);
        assert!(store_at(&received, ".received/h2", 40, &offered, &no_manifest).is_err());
        assert!(!received.join("grip").exists());
    }

    /// Every file and folder under `dir`.
    fn everything_under(dir: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut open = vec![dir.to_path_buf()];
        while let Some(next) = open.pop() {
            for entry in std::fs::read_dir(&next).unwrap().flatten() {
                if entry.file_type().unwrap().is_dir() {
                    open.push(entry.path());
                }
                found.push(entry.path());
            }
        }
        found.sort();
        found
    }

    #[test]
    fn a_hostile_hosts_bundle_writes_nothing_outside_its_place_and_leaves_nothing_behind() {
        let host_mods = scratch("host5");
        make(&host_mods, "grip", b"course one");
        let (offered, _) = offered_of(&host_mods, "grip");
        let top = scratch("received5");
        write(&top.join("outside/kept.txt"), b"kept");
        let received = top.join("mods/.received/h5");
        let deep = format!("{}x.pcx", "a/".repeat(17));
        let long_part = format!("files/{}.pcx", "x".repeat(300));
        let long_path = format!("{}x.pcx", "abcdefgh/".repeat(15).repeat(4));
        let before = everything_under(&top);
        for path in [
            "../../../outside/kept.txt",
            "..",
            "files/../../../../outside/kept.txt",
            "/abs/x.pcx",
            "C:/x.pcx",
            "c:x.pcx",
            "files\\..\\..\\x.pcx",
            "\\\\server\\share\\x",
            "files/x.pcx\0.txt",
            "files/con.pcx",
            "files/NUL",
            "files/nul .txt",
            "files/com1.txt",
            "files/CONOUT$",
            "files/x.pcx:stream",
            "files/x.pcx.",
            "files/x.pcx ",
            "files//x.pcx",
            "files/./x.pcx",
            ".hidden/x.pcx",
            "files/caf\u{e9}.pcx",
            "var/rc2k.toml",
            "savedata/slot1",
            // A file where a folder of the mod is, and under a file of the mod.
            "srclvls",
            "mod.toml/x.pcx",
            deep.as_str(),
            long_part.as_str(),
            long_path.as_str(),
        ] {
            let bundle = mod_sync::encode_bundle(&[
                ("mod.toml".to_owned(), manifest("grip").into_bytes()),
                ("srclvls/level05/cdat00c".to_owned(), b"course one".to_vec()),
                (path.to_owned(), b"hostile".to_vec()),
            ]);
            let refused = store_at(&received, ".received/h5", 40, &offered, &bundle);
            assert!(refused.is_err(), "{path:?} was taken");
            // The host's folder may have been made; nothing is in it, nor anywhere else.
            let after: Vec<PathBuf> = everything_under(&top)
                .into_iter()
                .filter(|p| !received.starts_with(p))
                .collect();
            assert_eq!(after, before, "{path:?}");
        }
        assert_eq!(
            std::fs::read(top.join("outside/kept.txt")).unwrap(),
            b"kept"
        );
        // A bundle that says it holds more than it does, of every length up to a whole one.
        let whole = mod_sync::encode_bundle(&[
            ("mod.toml".to_owned(), manifest("grip").into_bytes()),
            ("srclvls/level05/cdat00c".to_owned(), b"course one".to_vec()),
        ]);
        let mut claims = whole.clone();
        claims[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(store_at(&received, ".received/h5", 40, &offered, &claims).is_err());
        let mut long_file = whole.clone();
        let at = 4 + 4 + "mod.toml".len();
        long_file[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(store_at(&received, ".received/h5", 40, &offered, &long_file).is_err());
        assert!(!received.join("grip").exists());
        std::fs::remove_dir_all(top).unwrap();
        std::fs::remove_dir_all(host_mods).unwrap();
    }

    /// A mod accepted with `extra` lines in its manifest and the files `keys`.
    fn accepted_with(id: &str, extra: &str, keys: &[&str]) -> Result<Accepted, String> {
        use rc2k_core::mods::assess::{Found, assess};
        let manifest =
            format!("id = \"{id}\"\nname = \"N\"\nversion = \"1.0.0\"\nauthor = \"A\"\n{extra}\n");
        let files: Vec<String> = keys.iter().map(|k| (*k).to_owned()).collect();
        assess(
            &Found {
                folder: id,
                archive: false,
                manifest: Ok(&manifest),
                files: &files,
            },
            0,
            &mut |path, _| {
                Ok(if path.ends_with(".pcx") {
                    let mut head = vec![0u8; 0x80];
                    (head[0], head[3], head[0x41]) = (0x0A, 8, 1);
                    head
                } else {
                    b"b".to_vec()
                })
            },
        )
    }

    #[test]
    fn the_offer_is_the_mods_that_change_play_and_the_mods_they_need() {
        let _lock = crate::test_support::test_lock();
        let folders = vec![
            (
                "a".to_owned(),
                accepted_with(
                    "a",
                    "depends = { b = \">= 1.0\" }",
                    &["srclvls/level05/cdat00c"],
                ),
            ),
            (
                "b".to_owned(),
                accepted_with("b", "", &["files/d/gfx/x.pcx"]),
            ),
            (
                "c".to_owned(),
                accepted_with("c", "", &["files/d/gfx/y.pcx"]),
            ),
            (
                "d".to_owned(),
                accepted_with("d", "", &["srclvls/level06/cdat00c"]),
            ),
        ];
        let ids: Vec<String> = folders.iter().map(|(id, _)| id.clone()).collect();
        let list = rc2k_core::mods::settings::ModList::default()
            .arranged(&ids)
            .toggled(0)
            .toggled(1)
            .toggled(2)
            .toggled(3);
        let _reset = crate::mods::set_state_for_test(folders, list);
        let offer = offer();
        let offered: Vec<&str> = offer.mods.iter().map(|m| m.record.id.as_str()).collect();
        // `c` changes looks only and nothing needs it; `b` is needed by `a`, which is loaded after it.
        assert_eq!(offered, ["b", "a", "d"]);
        assert!(offer.mods[1].record.changes_play() && !offer.mods[0].record.changes_play());
        // The offer is what a machine reads.
        assert_eq!(Offer::decode(&offer.encode()), Ok(offer));
    }

    /// The mod `id` of `root` as a folder of the session's or the player's own.
    fn folder_of(root: &Path, id: &str, under: &str) -> Folder {
        let found = scan::scan(root, 0).unwrap();
        let f = found.into_iter().find(|f| f.name == id).unwrap();
        Folder {
            id: f.name,
            under: under.to_owned(),
            result: f.result,
            archive: None,
            edit_lists: f.edit_lists,
        }
    }

    #[test]
    fn the_session_uses_the_players_mod_when_it_has_the_hosts_files_and_the_received_one_when_not()
    {
        let host_mods = scratch("sf_host");
        make(&host_mods, "same", b"one");
        make(&host_mods, "differs", b"two");
        make(&host_mods, "absent", b"three");
        let player_mods = scratch("sf_player");
        make(&player_mods, "same", b"one");
        make(&player_mods, "differs", b"other course");
        make(&player_mods, "mine", b"mine");
        let received_mods = scratch("sf_received");
        make(&received_mods, "differs", b"two");
        make(&received_mods, "absent", b"three");
        let offer = Offer {
            mods: ["same", "differs", "absent"]
                .iter()
                .map(|id| offered_of(&host_mods, id).0)
                .collect(),
        };
        let own: Vec<Folder> = ["differs", "mine", "same"]
            .iter()
            .map(|id| folder_of(&player_mods, id, ""))
            .collect();
        let received: Vec<Folder> = ["absent", "differs"]
            .iter()
            .map(|id| folder_of(&received_mods, id, ".received/h9"))
            .collect();
        let used = session_folders(&own, &received, &offer).unwrap();
        let by = |id: &str| used.iter().find(|f| f.id == id).unwrap();
        assert_eq!(by("same").under, "");
        assert_eq!(by("differs").under, ".received/h9");
        assert_eq!(by("absent").under, ".received/h9");
        assert_eq!(by("mine").under, "");
        assert_eq!(used.len(), 4);
        // The player's own are as they were.
        assert_eq!(own.len(), 3);
        // A mod that is neither here nor received cannot be played.
        let why = session_folders(&own, &received[..1], &offer).err().unwrap();
        assert!(why.contains("differs"), "{why}");
    }

    #[test]
    fn the_hosts_oldest_folders_go_when_there_are_too_many() {
        let all = scratch("hosts");
        // The times are given, not read from the disk: a file system's own clock may be coarse
        // or refuse to be set.
        let mut hosts = Vec::new();
        for n in 0..HOSTS_KEPT + 3 {
            std::fs::create_dir_all(all.join(format!("h{n}"))).unwrap();
            let when = std::time::SystemTime::UNIX_EPOCH
                + std::time::Duration::from_secs(1_000_000 + n as u64);
            hosts.push((when, all.join(format!("h{n}"))));
        }
        // Not in order of age.
        hosts.reverse();
        let current = all.join("current");
        std::fs::create_dir_all(&current).unwrap();
        remove_oldest(&mut hosts);
        let left = std::fs::read_dir(&all).unwrap().count();
        assert_eq!(left, HOSTS_KEPT);
        assert!(current.exists());
        // The newest of the others stays, the oldest is gone.
        assert!(all.join(format!("h{}", HOSTS_KEPT + 2)).exists());
        assert!(!all.join("h0").exists());
    }

    /// A host joined again counts as used then, whenever its mods were written.
    #[test]
    fn the_mods_installed_are_the_players_and_the_ones_hosts_sent() {
        let root = scratch("installed");
        for folder in [
            "own",
            "refused",
            ".received/h1/sent",
            ".received/h2/other",
            ".hidden",
        ] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        std::fs::write(root.join("packed.zip"), b"").unwrap();
        std::fs::write(root.join("notes.txt"), b"").unwrap();
        std::fs::write(root.join(".received/h1/.used"), b"").unwrap();
        assert_eq!(
            installed_ids_at(&root).unwrap(),
            ["other", "own", "packed", "refused", "sent"]
        );
        // No mods folder at all: nothing is installed, and that is known.
        assert!(installed_ids_at(&root.join("none")).unwrap().is_empty());
        // A folder that cannot be listed: not known.
        assert!(installed_ids_at(&root.join("notes.txt")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_hosts_folder_is_as_old_as_its_last_use() {
        let all = scratch("hosts_used");
        let host = all.join("h1");
        // A host that never sent a mod has no folder, and none is made for the mark.
        mark_used(&host);
        assert!(!host.exists());
        std::fs::create_dir_all(&host).unwrap();
        mark_used(&host);
        let mark = host.join(USED_MARK);
        let then = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::File::options()
            .write(true)
            .open(&mark)
            .unwrap()
            .set_modified(then)
            .unwrap();
        assert_eq!(last_used(&host), Some(then));
        mark_used(&host);
        assert!(last_used(&host).unwrap() > then);
        // The mark is not a mod of the host's.
        assert!(scan_received_at(&host, "h1", 0).unwrap().is_empty());
    }

    #[test]
    fn the_hosts_folders_are_pruned_beside_the_current_one() {
        let all = scratch("hosts_disk");
        for n in 0..HOSTS_KEPT + 3 {
            std::fs::create_dir_all(all.join(format!("h{n}"))).unwrap();
        }
        let current = all.join("current");
        std::fs::create_dir_all(&current).unwrap();
        prune_hosts(&current);
        // Whichever went, the current one is kept and the number is the one kept.
        assert!(current.exists());
        assert_eq!(std::fs::read_dir(&all).unwrap().count(), HOSTS_KEPT);
    }
}
