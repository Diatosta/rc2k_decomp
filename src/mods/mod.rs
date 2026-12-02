//! Mods: folders and `.zip` archives in `mods\` that put their own files in the place of the game's (the overlay,
//! `files::mod_overlay`). At start the player's list (`var\rc2k.toml`, `[[mods.list]]`) and the
//! folders found are put together: each mod switched on that passes its checks has its files
//! looked in before the game's, in the list's order; a mod that does not pass is switched off
//! with its reason, whole. The mods of a run are fixed at its start: the mods page changes the
//! list, which counts from the next start.
//!
//! The rules are `rc2k_core::mods`; this reads the folders and keeps the result.

mod scan;
pub mod stage_redirect;

use rc2k_core::mods::assess::{Accepted, holds_text};
use rc2k_core::mods::fingerprint::Fingerprint;
use rc2k_core::mods::id::ContentId;
use rc2k_core::mods::manifest::Version;
use rc2k_core::mods::overlay::{FOLDER, Overlay};
use rc2k_core::mods::rally::{Direction, Place, STAGES};
use rc2k_core::mods::settings::ModList;
use rc2k_core::mods::stage::StageDef;
use rc2k_core::stage_edit::edits::EditList;
use rc2k_core::stage_edit::merge::{ModLists, merge};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// What became of a mod of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Switched on and passed its checks.
    On,
    /// Switched off.
    Off,
    /// Failed its checks (the reason): looked in by nothing, whatever the list says.
    Refused(String),
    /// On the list, but its folder is not there.
    Missing,
}

/// One line of the mods page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The folder's name, the mod's id.
    pub id: String,
    /// The manifest's name (the id for a mod whose manifest was refused).
    pub name: String,
    pub version: Option<Version>,
    pub author: String,
    pub description: String,
    /// What the mod holds, in words (`3 pictures, 1 sounds`).
    pub holds: String,
    pub fingerprint: Option<Fingerprint>,
    /// The list's switch.
    pub enabled: bool,
    pub status: Status,
    /// Whether the mod's files are looked in during this run.
    pub in_force: bool,
}

/// A folder or an archive of `mods` assessed.
struct Folder {
    id: String,
    result: Result<Accepted, String>,
    /// The directory of an accepted archive.
    archive: Option<scan::Archive>,
    /// The stage edit lists the mod holds: each file's key and text.
    edit_lists: Vec<(String, Result<String, String>)>,
}

struct State {
    folders: Vec<Folder>,
    /// The list as the page has it now; saved with the options.
    list: ModList,
    /// The ids in force this run, in order.
    in_force: Vec<String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The list in `var\rc2k.toml`: empty when there is no file. A file that cannot be read as
/// options is refused later by the options' own load, with its own message.
fn saved_list() -> ModList {
    let path = crate::files::host_path(b"var\\rc2k.toml");
    let Ok(text) = std::fs::read_to_string(path) else {
        return ModList::default();
    };
    match rc2k_core::options::toml_file::read(&text, &rc2k_core::options::Options::default()) {
        Ok(Some(read)) => read.options.mods,
        _ => ModList::default(),
    }
}

/// The overlay of the accepted mods that `list` switches on, with their ids in order.
fn in_force(folders: &[Folder], list: &ModList) -> (Overlay, Vec<String>) {
    let mut held = Vec::new();
    for id in list.enabled() {
        if let Some(Folder {
            result: Ok(mod_), ..
        }) = folders.iter().find(|f| f.id == id)
        {
            held.push((&mod_.manifest.id, mod_.archive, mod_.keys.as_slice()));
        }
    }
    let ids = held.iter().map(|(id, _, _)| id.to_string()).collect();
    (Overlay::new(held), ids)
}

fn log(text: &str) {
    crate::program_log::log(&format!("mods: {text}"));
}

/// Finds the mods, puts those switched on in force and says so in the log. Once, at start,
/// before any file of the game is read.
pub fn start() {
    let found = scan_folders().unwrap_or_else(|why| {
        log(&format!("no mods: {why}"));
        Vec::new()
    });
    let mut folders: Vec<Folder> = found
        .into_iter()
        .map(|f| Folder {
            id: f.name,
            result: f.result,
            archive: f.archive,
            edit_lists: f.edit_lists,
        })
        .collect();
    let names: Vec<String> = folders.iter().map(|f| f.id.clone()).collect();
    // The list is kept whole even when nothing could be read, so saving the options never
    // drops the player's list.
    let list = saved_list().arranged(&names);
    let edits = put_edit_lists_together(&mut folders, &list);
    refuse_rallies_without_their_stages(&mut folders, &list);
    let (overlay, ids) = in_force(&folders, &list);
    for row in rows_of(&folders, &list, &ids) {
        log(&describe(&row));
    }
    if !overlay.is_empty() {
        log(&format!(
            "{} mod(s) in force: {}",
            ids.len(),
            ids.join(", ")
        ));
    }
    crate::files::mod_overlay::set(overlay);
    set_archives(&folders, &ids);
    let _ = EDIT_LISTS.set(edits);
    *state() = Some(State {
        folders,
        list,
        in_force: ids,
    });
}

/// The stages' edit lists of the mods in force, put together (`edit_list`).
static EDIT_LISTS: std::sync::OnceLock<BTreeMap<u32, EditList>> = std::sync::OnceLock::new();

/// The edit list that stands for `stage`: the lists of the mods in force put together, in the
/// mods' order. `None` where no mod has one.
pub fn edit_list(stage: u32) -> Option<&'static EditList> {
    EDIT_LISTS.get()?.get(&stage)
}

/// The stage edit lists of the mods switched on, put together in the list's order
/// (`rc2k_core::stage_edit::merge`). A mod whose lists cannot be read or overlap an earlier mod's
/// is refused whole, with the reason, like a mod that fails its other checks.
fn put_edit_lists_together(folders: &mut [Folder], list: &ModList) -> BTreeMap<u32, EditList> {
    let order: Vec<usize> = list
        .enabled()
        .filter_map(|id| {
            folders
                .iter()
                .position(|f| f.id == id && f.result.is_ok() && !f.edit_lists.is_empty())
        })
        .collect();
    let lists: Vec<ModLists<'_>> = order
        .iter()
        .map(|&n| ModLists {
            id: &folders[n].id,
            files: folders[n].edit_lists.clone(),
        })
        .collect();
    let merged = merge(&lists);
    let refused: Vec<(usize, String)> = merged
        .refused
        .iter()
        .map(|(place, why)| (order[*place], why.clone()))
        .collect();
    for (n, why) in refused {
        folders[n].result = Err(why);
    }
    merged.stages
}

/// Refuses, whole and with the reason, each mod in force that has a rally naming a stage of a
/// mod that is not in force (not installed, switched off or refused itself). A refusal takes the
/// refused mod's own stages away from the rallies of others, so it goes on until nothing changes.
fn refuse_rallies_without_their_stages(folders: &mut [Folder], list: &ModList) {
    loop {
        let held: Vec<ContentId> = list
            .enabled()
            .filter_map(|id| folders.iter().find(|f| f.id == id)?.result.as_ref().ok())
            .flat_map(|m| m.stages.iter().map(|s| s.content_id(&m.manifest.id)))
            .collect();
        let missing = list.enabled().find_map(|id| {
            let folder = folders.iter().find(|f| f.id == id)?;
            let accepted = folder.result.as_ref().ok()?;
            accepted.rallies.iter().find_map(|rally| {
                rally.first_missing_stage(&held).map(|(place, named)| {
                    (
                        folder.id.clone(),
                        format!(
                            "rallies/{}.toml: stage {place}: the stage {named} is not in a mod in force",
                            rally.id
                        ),
                    )
                })
            })
        });
        let Some((id, why)) = missing else {
            return;
        };
        if let Some(folder) = folders.iter_mut().find(|f| f.id == id) {
            folder.result = Err(why);
        }
    }
}

/// The archives in force, to read files out of (`read_archived`).
struct Archives {
    /// The text the game's paths begin with.
    base: Vec<u8>,
    by_id: std::collections::HashMap<String, scan::Archive>,
}

static ARCHIVES: std::sync::OnceLock<Archives> = std::sync::OnceLock::new();

fn set_archives(folders: &[Folder], in_force: &[String]) {
    let by_id = folders
        .iter()
        .filter(|f| in_force.contains(&f.id))
        .filter_map(|f| Some((f.id.clone(), f.archive.clone()?)))
        .collect();
    let base = crate::files::resolve_path::resolve_unmodded(b"").unwrap_or_default();
    let _ = ARCHIVES.set(Archives { base, by_id });
}

/// The bytes of a file in an archive in force, when `resolved` (the path the game opens, `base`
/// first) names one (`mods\<id>.zip\<path>`): `None` for any other path.
pub fn read_archived(resolved: &[u8]) -> Option<Result<Vec<u8>, String>> {
    let archives = ARCHIVES.get()?;
    let moved = resolved.strip_prefix(archives.base.as_slice())?;
    let (id, path) = rc2k_core::mods::overlay::archive_entry(moved)?;
    let archive = archives.by_id.get(id)?;
    Some(archive.read(path))
}

/// Whether `resolved` names a file inside an archive in force.
pub fn read_archived_is(resolved: &[u8]) -> bool {
    ARCHIVES.get().is_some_and(|archives| {
        resolved
            .strip_prefix(archives.base.as_slice())
            .and_then(rc2k_core::mods::overlay::archive_entry)
            .is_some_and(|(id, _)| archives.by_id.contains_key(id))
    })
}

/// The folders of `mods`, each assessed.
fn scan_folders() -> Result<Vec<scan::Folder>, String> {
    let known =
        |what: &str, e: crate::errors::BadInput| format!("the {what} is not known: {}", e.0);
    let base =
        crate::files::resolve_path::resolve_unmodded(b"").map_err(|e| known("game's folder", e))?;
    let root = crate::files::resolve_path::resolve_unmodded(FOLDER.as_bytes())
        .map_err(|e| known("mods folder", e))?;
    scan::scan(&crate::files::host_path(&root), base.len())
}

/// The log line of a mod's result.
fn describe(row: &Row) -> String {
    let version = row.version.map_or(String::new(), |v| format!(" {v}"));
    match &row.status {
        Status::On => format!(
            "{}{version} on: {}; fingerprint {}",
            row.id,
            row.holds,
            row.fingerprint.map_or_else(String::new, |f| f.to_string())
        ),
        Status::Off => format!("{}{version} off", row.id),
        Status::Refused(why) => format!("{} refused: {why}", row.id),
        Status::Missing => format!("{} is on the list but its folder is not there", row.id),
    }
}

fn rows_of(folders: &[Folder], list: &ModList, in_force: &[String]) -> Vec<Row> {
    list.list
        .iter()
        .map(|entry| {
            let folder = folders.iter().find(|f| f.id == entry.id);
            let (name, version, author, description, holds, fingerprint, status) = match folder {
                None => (
                    entry.id.clone(),
                    None,
                    String::new(),
                    String::new(),
                    String::new(),
                    None,
                    Status::Missing,
                ),
                Some(Folder {
                    result: Err(why), ..
                }) => (
                    entry.id.clone(),
                    None,
                    String::new(),
                    String::new(),
                    String::new(),
                    None,
                    Status::Refused(why.clone()),
                ),
                Some(Folder { result: Ok(m), .. }) => (
                    m.manifest.name.clone(),
                    Some(m.manifest.version),
                    m.manifest.author.clone(),
                    m.manifest.description.clone(),
                    holds_text(&m.holds),
                    Some(m.fingerprint),
                    if entry.enabled {
                        Status::On
                    } else {
                        Status::Off
                    },
                ),
            };
            Row {
                id: entry.id.clone(),
                name,
                version,
                author,
                description,
                holds,
                fingerprint,
                enabled: entry.enabled,
                in_force: in_force.contains(&entry.id),
                status,
            }
        })
        .collect()
}

/// The mods of the list in order, as the page shows them.
pub fn rows() -> Vec<Row> {
    state()
        .as_ref()
        .map_or_else(Vec::new, |s| rows_of(&s.folders, &s.list, &s.in_force))
}

/// The mods in force this run, in their order, as a replay or a saved game keeps them.
pub fn records() -> Vec<rc2k_core::mods::record::ModRecord> {
    use rc2k_core::mods::record::ModRecord;
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    s.in_force
        .iter()
        .filter_map(|id| {
            let Some(Folder {
                result: Ok(accepted),
                ..
            }) = s.folders.iter().find(|f| &f.id == id)
            else {
                return None;
            };
            Some(ModRecord {
                id: accepted.manifest.id.clone(),
                version: accepted.manifest.version,
                fingerprint: accepted.fingerprint,
                areas: ModRecord::area_bits(accepted.holds.iter().map(|&(area, _)| area)),
            })
        })
        .collect()
}

/// A stage a mod in force adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModStage {
    /// `mod:stage`.
    pub content_id: ContentId,
    pub def: StageDef,
    /// The behaviour fingerprint of the mod it comes from.
    pub fingerprint: Fingerprint,
    /// Whether the mod is an archive (its files are inside the `.zip`).
    pub archive: bool,
    /// Whether the stage has settings of its own (`localdat`) to lay over its base stage's.
    pub has_prefs: bool,
}

/// The stages of the mods in force, in the mods' order and each mod's by name.
pub fn stages() -> Vec<ModStage> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    stages_in(&s.folders, &s.in_force)
}

fn stages_in(folders: &[Folder], in_force: &[String]) -> Vec<ModStage> {
    in_force
        .iter()
        .filter_map(|id| folders.iter().find(|f| &f.id == id)?.result.as_ref().ok())
        .flat_map(|accepted| {
            accepted.stages.iter().map(|def| ModStage {
                content_id: def.content_id(&accepted.manifest.id),
                def: def.clone(),
                fingerprint: accepted.fingerprint,
                archive: accepted.archive,
                has_prefs: accepted.keys.contains(&rc2k_core::mods::stage::key(
                    &def.id,
                    rc2k_core::mods::stage::PREFS,
                )),
            })
        })
        .collect()
}

/// The stage of a mod in force that `id` names.
pub fn stage(id: &ContentId) -> Option<ModStage> {
    stages().into_iter().find(|s| s.content_id == *id)
}

/// How a stage of a rally is driven: the game's stage it is (a stage of a mod: its base), which
/// way, and the stage of a mod it stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RallyStage {
    /// The place in the game's stage table.
    pub track: u32,
    pub direction: Direction,
    pub mod_stage: Option<ModStage>,
}

/// A rally a mod in force adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModRally {
    /// `mod:rally`.
    pub id: rc2k_core::mods::id::ContentId,
    /// The behaviour fingerprint of the mod it comes from.
    pub fingerprint: Fingerprint,
    pub rally: rc2k_core::mods::rally::Rally,
    /// Each stage as it is driven.
    pub stages: [RallyStage; STAGES],
}

/// The rallies of the mods in force, in the mods' order and each mod's rallies by name: the
/// order the stage choice lists them in after the game's six.
pub fn rallies() -> Vec<ModRally> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    let stages = stages_in(&s.folders, &s.in_force);
    s.in_force
        .iter()
        .filter_map(|id| s.folders.iter().find(|f| &f.id == id)?.result.as_ref().ok())
        .flat_map(|accepted| {
            let stages = &stages;
            accepted.rallies.iter().map(move |rally| ModRally {
                id: rally.content_id(&accepted.manifest.id),
                fingerprint: accepted.fingerprint,
                rally: rally.clone(),
                stages: std::array::from_fn(|n| {
                    let stage = &rally.stages[n];
                    let (track, mod_stage) = match &stage.place {
                        Place::Game { track, .. } => (*track, None),
                        Place::Mod(named) => {
                            let found = stages
                                .iter()
                                .find(|m| m.content_id == *named)
                                .expect("checked when the mods were put together");
                            (found.def.base_track, Some(found.clone()))
                        }
                    };
                    RallyStage {
                        track,
                        direction: stage.direction,
                        mod_stage,
                    }
                }),
            })
        })
        .collect()
}

/// The first text id of a rally's name: the rally's place in `rallies()` after it.
pub fn rally_name_id(place: usize) -> u32 {
    rc2k_core::strings::own::MOD_FIRST + place as u32
}

/// The text of a mod's text id (a rally's name, as the game's text is: Windows-1252, ASCII
/// here as `Rally::parse` demands); nothing for an id no mod gives.
pub fn text(id: u32) -> Vec<u8> {
    let place = (id - rc2k_core::strings::own::MOD_FIRST) as usize;
    rallies()
        .get(place)
        .map_or_else(Vec::new, |r| r.rally.name.clone().into_bytes())
}

/// The list as it is now, for the options file.
pub fn list() -> ModList {
    state()
        .as_ref()
        .map_or_else(ModList::default, |s| s.list.clone())
}

/// Switches the mod at `place` of the list on or off, from the next start.
pub fn toggle(place: usize) {
    if let Some(s) = state().as_mut() {
        s.list = s.list.toggled(place);
    }
}

/// Moves the mod at `place` one place earlier (`later`: later) in the list, from the next
/// start; the place it is at after (the same when it cannot move).
pub fn move_one(place: usize, later: bool) -> usize {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return place;
    };
    let moved = if later {
        s.list.moved_later(place)
    } else {
        s.list.moved_earlier(place)
    };
    let new = match (later, moved == s.list) {
        (_, true) => place,
        (true, false) => place + 1,
        (false, false) => place - 1,
    };
    s.list = moved;
    new
}

/// Puts the registry back to nothing when a test that made one ends (the options tests read it).
#[cfg(test)]
pub(crate) struct ResetOnDrop;

#[cfg(test)]
impl Drop for ResetOnDrop {
    fn drop(&mut self) {
        *state() = None;
    }
}

/// A registry of `folders` and `list` for a test, with the guard that clears it again.
#[cfg(test)]
pub(crate) fn set_state_for_test(
    folders: Vec<(String, Result<Accepted, String>)>,
    list: ModList,
) -> ResetOnDrop {
    let folders: Vec<Folder> = folders
        .into_iter()
        .map(|(id, result)| Folder {
            id,
            result,
            archive: None,
            edit_lists: Vec::new(),
        })
        .collect();
    let (_, ids) = in_force(&folders, &list);
    *state() = Some(State {
        folders,
        list,
        in_force: ids,
    });
    ResetOnDrop
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rc2k_core::mods::assess::{Found, assess};

    /// A mod of the folder `id` holding `files` (keys), accepted.
    pub(crate) fn accepted(id: &str, files: &[&str]) -> Result<Accepted, String> {
        let manifest =
            format!("id = \"{id}\"\nname = \"Name {id}\"\nversion = \"1.0.0\"\nauthor = \"A\"\n");
        let files: Vec<String> = files.iter().map(|f| (*f).to_owned()).collect();
        assess(
            &Found {
                folder: id,
                archive: false,
                manifest: Ok(&manifest),
                files: &files,
            },
            0,
            &mut |path, _| {
                // A picture's head the game can take.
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

    fn folders() -> Vec<Folder> {
        vec![
            Folder {
                id: "a".into(),
                result: accepted("a", &["files/x.pcx", "files/y.pcx"]),
                archive: None,
                edit_lists: Vec::new(),
            },
            Folder {
                id: "b".into(),
                result: accepted("b", &["files/x.pcx"]),
                archive: None,
                edit_lists: Vec::new(),
            },
            Folder {
                id: "bad".into(),
                result: Err("no manifest".into()),
                archive: None,
                edit_lists: Vec::new(),
            },
        ]
    }

    #[test]
    fn rows_say_on_off_refused_and_missing() {
        let names: Vec<String> = folders().iter().map(|f| f.id.clone()).collect();
        let saved = ModList {
            list: vec![
                rc2k_core::mods::settings::Entry {
                    id: "gone".into(),
                    enabled: true,
                },
                rc2k_core::mods::settings::Entry {
                    id: "b".into(),
                    enabled: true,
                },
                rc2k_core::mods::settings::Entry {
                    id: "bad".into(),
                    enabled: true,
                },
            ],
        };
        let list = saved.arranged(&names);
        let (_, ids) = in_force(&folders(), &list);
        assert_eq!(ids, ["b"]);
        let rows = rows_of(&folders(), &list, &ids);
        let status: Vec<_> = rows
            .iter()
            .map(|r| (r.id.as_str(), r.status.clone(), r.in_force))
            .collect();
        assert_eq!(
            status,
            [
                ("gone", Status::Missing, false),
                ("b", Status::On, true),
                ("bad", Status::Refused("no manifest".into()), false),
                ("a", Status::Off, false),
            ]
        );
        assert_eq!(rows[1].name, "Name b");
        assert_eq!(rows[1].holds, "1 pictures");
    }

    fn list_text(stage: u32, faces: &[u32]) -> (String, Result<String, String>) {
        let mut list = EditList::new(stage);
        for &f in faces {
            list.removed.insert(f, 0);
        }
        (
            format!("srclvls/level{stage:02}/cdat00c.edit.toml"),
            Ok(list.to_text()),
        )
    }

    #[test]
    fn a_later_mod_that_changes_what_an_earlier_one_does_is_refused_in_the_page() {
        let mut found = folders();
        let key = "srclvls/level41/cdat00c.edit.toml";
        found[0].result = accepted("a", &[key]);
        found[0].edit_lists = vec![list_text(41, &[1, 2])];
        found[1].result = accepted("b", &[key]);
        found[1].edit_lists = vec![list_text(41, &[2, 3])];
        let on = |id: &str| rc2k_core::mods::settings::Entry {
            id: id.into(),
            enabled: true,
        };
        // Both switched on, `a` first.
        let list = ModList {
            list: vec![on("a"), on("b")],
        };
        let enabled: Vec<&str> = list.enabled().collect();
        assert_eq!(enabled, ["a", "b"]);
        let merged = put_edit_lists_together(&mut found, &list);
        let why = found[1].result.as_ref().unwrap_err();
        assert!(why.contains("face 2") && why.contains("mod a"), "{why}");
        assert!(found[0].result.is_ok());
        assert_eq!(
            merged[&41].removed.keys().copied().collect::<Vec<_>>(),
            [1, 2]
        );
        // The page shows it, and the overlay leaves the mod out.
        let (_, ids) = in_force(&found, &list);
        assert_eq!(ids, ["a"]);
        let rows = rows_of(&found, &list, &ids);
        assert!(matches!(&rows[1].status, Status::Refused(w) if w.contains("face 2")));
    }

    #[test]
    fn the_first_mod_of_the_list_holds_a_shared_file() {
        let list = ModList::default()
            .arranged(&["a".to_owned(), "b".to_owned()])
            .toggled(0)
            .toggled(1)
            .moved_earlier(1);
        let (overlay, ids) = in_force(&folders(), &list);
        assert_eq!(ids, ["b", "a"]);
        assert_eq!(overlay.holder(b"files\\x.pcx").unwrap().as_str(), "b");
        assert_eq!(overlay.holder(b"files\\y.pcx").unwrap().as_str(), "a");
    }

    #[test]
    fn a_change_of_the_list_counts_from_the_next_start() {
        let _lock = crate::test_support::test_lock();
        let _reset = set_state_for_test(
            vec![("a".into(), accepted("a", &["files/x.pcx"]))],
            ModList::default().arranged(&["a".to_owned()]),
        );
        assert!(!rows()[0].enabled && !rows()[0].in_force);
        toggle(0);
        assert!(rows()[0].enabled && !rows()[0].in_force);
        toggle(0);
        assert!(!rows()[0].enabled && !rows()[0].in_force);
        assert_eq!(list().list.len(), 1);
        // At the ends a mod stays.
        assert_eq!(move_one(0, false), 0);
        assert_eq!(move_one(0, true), 0);
    }

    #[test]
    fn a_move_reports_where_the_mod_went() {
        let _lock = crate::test_support::test_lock();
        let ids: Vec<String> = ["a", "b", "c"].iter().map(|s| (*s).to_owned()).collect();
        let folders = ids
            .iter()
            .map(|id| (id.clone(), accepted(id, &["files/x.pcx"])))
            .collect();
        let _reset = set_state_for_test(folders, ModList::default().arranged(&ids));
        assert_eq!(move_one(1, false), 0);
        assert_eq!(move_one(1, true), 2);
        let order: Vec<_> = rows().into_iter().map(|r| r.id).collect();
        assert_eq!(order, ["b", "c", "a"]);
    }

    #[test]
    fn the_records_are_the_mods_in_force_in_order_with_their_areas() {
        use rc2k_core::mods::fingerprint::Area;
        let _lock = crate::test_support::test_lock();
        let ids: Vec<String> = ["a", "b", "c"].iter().map(|s| (*s).to_owned()).collect();
        let folders = vec![
            ("a".to_owned(), accepted("a", &["files/x.pcx"])),
            ("b".to_owned(), accepted("b", &["srclvls/level05/cdat00c"])),
            ("c".to_owned(), accepted("c", &["files/z.pcx"])),
        ];
        // `b` first, `c` left off.
        let list = ModList::default()
            .arranged(&ids)
            .toggled(0)
            .toggled(1)
            .moved_earlier(1);
        let _reset = set_state_for_test(folders, list);
        let records = records();
        let seen: Vec<_> = records
            .iter()
            .map(|r| (r.id.as_str(), r.areas(), r.changes_play()))
            .collect();
        assert_eq!(
            seen,
            [
                ("b", vec![Area::Courses], true),
                ("a", vec![Area::Pictures], false)
            ]
        );
    }
}
