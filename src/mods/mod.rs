//! Mods: folders and `.zip` archives in `mods\` that put their own files in the place of the game's (the overlay,
//! `files::mod_overlay`). At start the player's list (`var\rc2k.toml`, `[[mods.list]]`) and the
//! folders found are put together: each mod switched on that passes its checks has its files
//! looked in before the game's, in the list's order; a mod that does not pass is switched off
//! with its reason, whole.
//!
//! The mods in force change while the menus are up, never during a race: the mods page's
//! changes take effect at once (`apply`), and a replay or a saved game is played with exactly its
//! own mods, switched in for it and out again after (`enter`, `leave`). A change swaps the
//! overlay and reads again what the changed mods' files can have been read for (`reload`).
//!
//! The rules are `rc2k_core::mods`; this reads the folders and keeps the result.

pub mod check;
pub mod describe_look;
pub mod install;
pub mod new_mod;
pub mod online;
pub mod own_list;
pub mod pick;
mod reload;
pub mod road_surfaces;
pub(crate) mod scan;
pub mod stage_redirect;
pub mod var_files;

use crate::errors::Refused;
use crate::owners::Owners;
use rc2k_core::menu::car_lists::CarList;
use rc2k_core::mods::added::Assets;
use rc2k_core::mods::assess::{Accepted, holds_text};
use rc2k_core::mods::depends::{self, Info};
use rc2k_core::mods::fingerprint::Fingerprint;
use rc2k_core::mods::id::{ContentId, ModId};
use rc2k_core::mods::manifest::Version;
use rc2k_core::mods::overlay::{FOLDER, Held, Overlay};
use rc2k_core::mods::play_set::PlaySet;
use rc2k_core::mods::rally::{Direction, Place, STAGES};
use rc2k_core::mods::record::ModRecord;
use rc2k_core::mods::record_keys::{ModParts, keys_of};
use rc2k_core::mods::setting_def::{Kind as SettingKind, Value};
use rc2k_core::mods::setting_values::{self, ModValues, Resolved, Saved};
use rc2k_core::mods::settings::ModList;
use rc2k_core::mods::stage::StageDef;
use rc2k_core::mods::switch::{Reloads, changed_areas, room_for_cars, room_for_rallies};
use rc2k_core::mods::var_files::ModFile;
use rc2k_core::programs::edits::StageEdits;
use rc2k_core::programs::key::Digest;
use rc2k_core::stage_edit::edits::EditList;
use rc2k_core::stage_edit::merge::{ModLists, merge_with};
use rc2k_core::strings::letters;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, RwLock};

/// What became of a mod of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Switched on and passed its checks.
    On,
    /// Switched off.
    Off,
    /// Failed its checks (the reason): looked in by nothing, whatever the list says.
    Refused(String),
    /// On the list, but this run is in safe mode (`--no-mods`): no mod is read, so none is judged.
    SafeMode,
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
    /// Whether the mod's files are looked in now.
    pub in_force: bool,
    /// How many settings the mod offers.
    pub settings: usize,
    /// How many HUD pieces the mod's interface program draws.
    pub hud_pieces: usize,
    /// The mod's programs, in words ("interface", "course builder"); an interface program that
    /// was stopped says so and why (`programs::session`).
    pub programs: Vec<String>,
    /// The language code the mod's texts are shown in when the game's language is not among the
    /// mod's (`rc2k_core::mods::texts`); none when they are the player's or the mod has none.
    pub texts_in: Option<String>,
    /// What of the mod's files was left out, each with its file and why (`Accepted::left_out`).
    pub left_out: Vec<String>,
}

/// The values the settings of the accepted mods have, by the mod's id (a mod with no settings
/// has no entry).
type Values = BTreeMap<String, Resolved>;

/// A folder or an archive of `mods` assessed.
#[derive(Clone)]
struct Folder {
    id: String,
    /// The folder of the mods folder it is in, `/` between its parts: none for the player's own
    /// mods, `.received/<host>` for a mod a host sent for a network game (`online`).
    under: String,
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
    /// The values the player chose for the mods' settings; saved in their own file.
    saved: Saved,
    /// The values the settings of the mods in force have now: the player's, or a replay's or
    /// saved game's while that is in force.
    values: Values,
    /// The same for the mods the menus are made for.
    menu_values: Values,
    /// The ids in force now, in order.
    in_force: Vec<String>,
    /// The mods the list switches on that are left out, with why: the mods before them already
    /// add the most rallies the game has room for.
    left_out: Vec<(String, String)>,
    /// Which set is in force instead of the list's (a replay's, a saved game's); none while the
    /// list's is.
    aside: Option<Aside>,
    /// An event (a rally, a time trial, an arcade game, a championship) is being played: its
    /// rally and tables are in use, so the list's changes wait for its end (`around_event`).
    playing: bool,
    /// The mods the menus (the stage choice's rallies, the records) are made for: the list's
    /// mods in force, whatever a replay of the race level has in force.
    menus: Vec<String>,
    /// The stages' edit lists of the mods in force, put together.
    edits: BTreeMap<u32, EditList>,
    /// The ids of the mods whose lists make each stage's edit list, in the mods' order.
    edit_sources: BTreeMap<u32, Vec<String>>,
    /// The models and pictures the mods in force add, with the numbers the game gives them now.
    assets: Arc<Assets>,
    /// What a network game's set of mods set aside, while one is in force (`online`).
    session: Option<online::Aside>,
    /// The cars the mods of the menus add, kept from one question to the next.
    menu_cars: Option<MenuCars>,
}

/// The cars the mods of the menus add, as they were made for one set of mods and the numbers its
/// models and pictures had: the menus ask for them many times a frame.
struct MenuCars {
    ids: Vec<String>,
    assets: Arc<Assets>,
    cars: Arc<[rc2k_core::race::car_def::ModCar]>,
}

impl State {
    /// The cars the mods of the menus add, in the mods' order; made again when the mods of the menus,
    /// their files or the numbers of their models and pictures are others.
    fn menu_cars(&mut self) -> Arc<[rc2k_core::race::car_def::ModCar]> {
        let kept = self
            .menu_cars
            .as_ref()
            .filter(|kept| kept.ids == self.menus && Arc::ptr_eq(&kept.assets, &self.assets));
        if let Some(kept) = kept {
            return kept.cars.clone();
        }
        let cars: Arc<[_]> = new_cars_iter(&self.folders, &self.menus, &self.assets).collect();
        self.menu_cars = Some(MenuCars {
            ids: self.menus.clone(),
            assets: self.assets.clone(),
            cars: cars.clone(),
        });
        cars
    }
}

/// A set of mods in force in the place of the list's, and what comes back when it is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Aside {
    /// A saved game's (or a network game's) set, the menus included: leaving puts the list's back.
    Menus,
    /// A replay's set, for its race only. `in_menus`: it was entered while a set of `Menus` was in
    /// force (a replay watched in a loaded championship), which is what leaving it puts back.
    Race { in_menus: bool },
}

/// How far a change of the mods in force reaches.
#[derive(Clone, Copy)]
enum Reach {
    /// The files a race reads: the overlay only (a replay is watched from the menus as they are).
    Race,
    /// The menus too: what they read at the front end's start is read again (`reload`).
    Menus(Owners<'static>),
}

/// The mods chosen to be in force: their overlay, ids in order, those left out with why and the
/// stages' edit lists they hold together.
struct Chosen {
    overlay: Overlay,
    /// The values the settings have in it.
    values: Values,
    ids: Vec<String>,
    left_out: Vec<(String, String)>,
    edits: BTreeMap<u32, EditList>,
    edit_sources: BTreeMap<u32, Vec<String>>,
    assets: Arc<Assets>,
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
    let text = match crate::files::capped_read::read_text_capped(
        &path,
        crate::files::capped_read::MOST_SETTINGS_BYTES,
    ) {
        Ok(text) => text,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                log(&format!(
                    "var/rc2k.toml is not read for the mod list ({e}); no mods are listed from it"
                ));
            }
            return ModList::default();
        }
    };
    match rc2k_core::options::toml_file::read(&text, &rc2k_core::options::Options::default()) {
        Ok(Some(read)) => read.options.mods,
        _ => ModList::default(),
    }
}

/// The player's values of the mods' settings, from each mod's own file: none for a mod that has
/// no file. A file that is not values is put aside as `.bad` (the next change writes a new one) and
/// said in the log; that mod's settings have their defaults.
fn read_saved() -> Saved {
    let mut saved = Saved::default();
    for (id, values) in var_files::read_all(ModFile::Settings, ModValues::parse) {
        saved.put(&id, values);
    }
    saved
}

/// Writes the player's values of the settings of the mod `id`: its file whole, or no file when
/// every setting has its default.
fn write_saved(saved: &Saved, id: &str) {
    let text = saved.of(id).map(ModValues::to_text);
    var_files::keep(id, ModFile::Settings, text.as_deref());
}

/// What the game keeps for the mod `id` taken away, when the mod is removed: the folder with its
/// settings' values, its HUD choices, what its program kept and the documents the editor saved
/// for it, and the values and choices this run holds. The records of its rallies and stages are
/// not in the folder and stay. The reason when the folder could not be taken away (what this run
/// holds is dropped all the same).
pub fn clear_kept(id: &str) -> Result<(), String> {
    if let Some(s) = state().as_mut() {
        s.saved.clear_mod(id);
    }
    crate::programs::hud::forget_choices(id);
    var_files::clear(id)
}

/// The accepted mod of a folder `choose` kept.
fn accepted(folder: &Folder) -> &Accepted {
    folder.result.as_ref().expect("only accepted mods are kept")
}

/// The mods of `wanted` (ids, in order) that can be in force together, as an overlay. A mod is
/// left out, whole and with the reason, when it passed its checks but: its rallies do not fit in
/// the room the game has for them after the mods before it, its stage edit lists overlap those of
/// an earlier mod (or its sections of a stage of the game those of an earlier mod), a rally of it names a stage of a mod that is not in force, or a mod it needs
/// (`depends`) is not in force or is too old; the mods are loaded each after the mods it needs. A
/// mod left out takes its own stages and lists away from the others, so the checks go on, one mod out at a
/// time, until nothing changes.
fn choose<'a>(
    folders: &[Folder],
    wanted: impl IntoIterator<Item = &'a str>,
    values: &Values,
) -> Chosen {
    let mut left_out: Vec<(String, String)> = Vec::new();
    let wanted: Vec<&str> = wanted.into_iter().collect();
    let candidates: Vec<&Folder> = wanted
        .iter()
        .filter_map(|id| folders.iter().find(|f| f.id == *id && f.result.is_ok()))
        .collect();
    loop {
        let mut kept: Vec<&Folder> = candidates
            .iter()
            .copied()
            .filter(|f| !left_out.iter().any(|(id, _)| *id == f.id))
            .collect();
        // The mods a mod needs: one that cannot have them is left out, then the others are put
        // in an order that has each after what it needs.
        let absent = |id: &ModId| -> String {
            match folders.iter().find(|f| f.id == id.as_str()) {
                None => "is not installed".to_owned(),
                Some(Folder {
                    result: Err(why), ..
                }) => format!("is refused ({why})"),
                Some(f) => match left_out.iter().find(|(out, _)| *out == f.id) {
                    Some((_, why)) => format!("is left out ({why})"),
                    None if wanted.contains(&f.id.as_str()) => "is left out".to_owned(),
                    None => "is off".to_owned(),
                },
            }
        };
        if let Some((place, why)) = depends::problem(&infos_of(&kept), &absent) {
            left_out.push((kept[place].id.clone(), why));
            continue;
        }
        let order = depends::order(&infos_of(&kept));
        kept = order.into_iter().map(|n| kept[n]).collect();
        // The models and pictures the mods add, numbered by their ids.
        let added: Vec<(&ModId, &rc2k_core::mods::added::Added)> = kept
            .iter()
            .map(|f| {
                let m = accepted(f);
                (&m.manifest.id, &m.added)
            })
            .collect();
        // What the cars name as their bodies and pictures is numbered apart, with no cap a stage's
        // assets would feel.
        let parts: BTreeSet<String> = kept
            .iter()
            .flat_map(|f| car_part_ids(accepted(f)))
            .collect();
        let assets = match Assets::build_with_parts(&added, &parts) {
            Ok(assets) => assets,
            Err((id, why)) => {
                left_out.push((id.to_string(), why));
                continue;
            }
        };
        // The first mod whose rallies or cars do not fit (cars: only what their texts have ids for).
        let (mut rallies, mut cars) = (0, 0);
        let no_room = kept.iter().find_map(|f| {
            let m = accepted(f);
            match room_for_rallies(rallies, m.rallies.len())
                .and_then(|()| room_for_cars(cars, m.new_cars.len()))
            {
                Ok(()) => {
                    rallies += m.rallies.len();
                    cars += m.new_cars.len();
                    None
                }
                Err(why) => Some((f.id.clone(), why)),
            }
        });
        // The first mod with a car whose model names an asset no mod in force has.
        let no_model = kept.iter().find_map(|f| {
            let m = accepted(f);
            let patches = m
                .cars
                .iter()
                .map(|p| (p.key(), p.icon.as_ref(), p.own.as_ref()));
            let added = m
                .new_cars
                .iter()
                .map(|c| (c.key(), c.icon.as_ref(), c.own.as_ref()));
            patches.chain(added).find_map(|(key, icon, own)| {
                let id = &m.manifest.id;
                let icon = icon.and_then(|spec| resolve_icon(spec, id, &assets).err());
                let why = icon.or_else(|| resolve_own(own?, id, &assets).err())?;
                Some((f.id.clone(), format!("{key}: {why}")))
            })
        });
        // The mods whose edit lists clash with an earlier mod's.
        let lists: Vec<(usize, ModLists<'_>)> = kept
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.edit_lists.is_empty())
            .map(|(n, f)| {
                (
                    n,
                    ModLists {
                        id: &f.id,
                        files: f.edit_lists.clone(),
                    },
                )
            })
            .collect();
        let (places, lists): (Vec<usize>, Vec<ModLists<'_>>) = lists.into_iter().unzip();
        let merged = merge_with(&lists, &assets);
        let clash = merged
            .refused
            .first()
            .map(|(place, why)| (kept[places[*place]].id.clone(), why.clone()));
        // The first mod with a rally that names a stage no mod in force has.
        let held: Vec<ContentId> = kept
            .iter()
            .flat_map(|f| {
                let m = accepted(f);
                m.stages.iter().map(|s| s.content_id(&m.manifest.id))
            })
            .collect();
        let missing = kept.iter().find_map(|f| {
            accepted(f).rallies.iter().find_map(|rally| {
                rally.first_missing_stage(&held).map(|(place, named)| {
                    (
                        f.id.clone(),
                        format!(
                            "rallies/{}.toml: {place}: the stage {named} is not in a mod in force",
                            rally.id
                        ),
                    )
                })
            })
        });
        // The first mod that gives a stage of the game sections an earlier mod gave already.
        let sections_clash = kept.iter().enumerate().find_map(|(n, f)| {
            let stages = edit_sections_stages(accepted(f));
            let (stage, earlier) = stages.iter().find_map(|stage| {
                kept[..n]
                    .iter()
                    .find(|e| edit_sections_stages(accepted(e)).contains(stage))
                    .map(|e| (*stage, e))
            })?;
            Some((
                f.id.clone(),
                format!(
                    "its sections of stage {stage} and the mod {}'s: a stage has one set of \
                     sections, so the later mod is refused",
                    earlier.id
                ),
            ))
        });
        // The first mod whose HUD piece replaces a piece of the game's an earlier mod replaces.
        let hud_pieces: Vec<(&str, &[rc2k_core::mods::manifest::HudPieceDef])> = kept
            .iter()
            .map(|f| (f.id.as_str(), accepted(f).manifest.hud_pieces.as_slice()))
            .collect();
        let hud_clash = rc2k_core::mods::manifest::hud_clash(&hud_pieces)
            .map(|(place, why)| (kept[place].id.clone(), why));
        if let Some(out) = no_room
            .or(no_model)
            .or(clash)
            .or(sections_clash)
            .or(missing)
            .or(hud_clash)
        {
            left_out.push(out);
            continue;
        }
        let held: Vec<_> = kept
            .iter()
            .map(|f| {
                let m = accepted(f);
                Held {
                    id: &m.manifest.id,
                    archive: m.archive,
                    keys: m.keys.as_slice(),
                    variants: variant_files_in(m, values),
                    aliases: assets
                        .aliases_of(&m.manifest.id)
                        .into_iter()
                        .chain(
                            m.new_cars
                                .iter()
                                .flat_map(|car| car.aliases(&m.manifest.id)),
                        )
                        .chain(m.cars.iter().flat_map(|p| p.aliases(&m.manifest.id)))
                        .collect(),
                    under: &f.under,
                }
            })
            .collect();
        let ids = held.iter().map(|h| h.id.to_string()).collect();
        return Chosen {
            overlay: Overlay::with_variants(held),
            values: values.clone(),
            ids,
            left_out,
            edits: merged.stages,
            edit_sources: merged
                .sources
                .iter()
                .map(|(stage, at)| {
                    let ids = at.iter().map(|p| kept[places[*p]].id.clone()).collect();
                    (*stage, ids)
                })
                .collect(),
            assets: Arc::new(assets),
        };
    }
}

/// The stages of the game the mod gives sections (`srclvls/level<NN>/sections.toml`).
fn edit_sections_stages(accepted: &Accepted) -> Vec<u32> {
    accepted
        .keys
        .iter()
        .filter_map(|key| rc2k_core::mods::sections::edit_stage_of_key(key))
        .collect()
}

/// The mod in force that gives the game's stage `stage` sections: its id (the mods in force have
/// at most one, `choose` leaves a second out).
pub fn edit_sections_holder(stage: u32) -> Option<String> {
    let guard = state();
    let s = guard.as_ref()?;
    s.in_force.iter().find_map(|id| {
        edit_sections_stages(accepted_of(&s.folders, id)?)
            .contains(&stage)
            .then(|| id.clone())
    })
}

/// The folder of the mod `id` as a path from the game's folder (`mods\<id>\`, or its archive's).
pub fn home_of(id: &str) -> Option<String> {
    let guard = state();
    let folder = guard.as_ref()?.folders.iter().find(|f| f.id == id)?;
    Some(rc2k_core::mods::overlay::mod_path(
        &folder.under,
        &folder.id,
        folder.archive.is_some(),
    ))
}

/// The files of the mod's variants that its settings' values switch in: the key each stands for
/// and the folder it is in.
fn variant_files_in<'a>(accepted: &'a Accepted, values: &Values) -> Vec<(String, &'a str)> {
    let Some(resolved) = values.get(accepted.manifest.id.as_str()) else {
        return Vec::new();
    };
    let variants = &accepted.manifest.variants;
    let in_force = setting_values::active(variants, resolved);
    accepted
        .variant_files
        .iter()
        .filter(|f| in_force.contains(&&variants[f.variant]))
        .map(|f| (f.key.clone(), variants[f.variant].folder.as_str()))
        .collect()
}

/// The values the settings of the accepted mods of `folders` have in `saved`; the notes tell
/// the saved values that were not used.
fn resolved_values(folders: &[Folder], saved: &Saved) -> (Values, Vec<String>) {
    let mut values = Values::new();
    let mut notes = Vec::new();
    for folder in folders {
        let Ok(m) = &folder.result else { continue };
        if m.manifest.settings.is_empty() {
            continue;
        }
        let (resolved, why) = saved.resolve(&folder.id, &m.manifest.settings);
        notes.extend(why.into_iter().map(|w| format!("{}: {w}", folder.id)));
        values.insert(folder.id.clone(), resolved);
    }
    (values, notes)
}

/// `values` with the values a replay or a saved game kept (`made_with`) for the settings that change
/// play; the reason when one cannot be used.
fn values_for(
    folders: &[Folder],
    values: &Values,
    made_with: &[ModRecord],
) -> Result<Values, String> {
    let mut out = values.clone();
    for record in made_with.iter().filter(|r| !r.settings.is_empty()) {
        let m = accepted_of(folders, record.id.as_str())
            .ok_or_else(|| format!("the mod `{}` is not installed", record.id))?;
        let here = values.get(record.id.as_str()).cloned().unwrap_or_default();
        let used = setting_values::with_recorded(&m.manifest.settings, &here, &record.settings)
            .map_err(|why| format!("the mod `{}`: {why}", record.id))?;
        out.insert(record.id.to_string(), used);
    }
    Ok(out)
}

/// What the dependencies of the mods `kept` are decided by.
fn infos_of<'a>(kept: &[&'a Folder]) -> Vec<Info<'a>> {
    kept.iter()
        .map(|f| {
            let m = accepted(f);
            Info {
                id: &m.manifest.id,
                version: m.manifest.version,
                depends: &m.manifest.depends,
            }
        })
        .collect()
}

/// What `list` switches on, chosen.
fn chosen_by(folders: &[Folder], list: &ModList, values: &Values) -> Chosen {
    choose(folders, list.enabled(), values)
}

fn log(text: &str) {
    crate::program_log::log(&format!("mods: {text}"));
}

/// The values of the settings of the mods `ids` in force, in the log.
fn log_settings(ids: &[String], values: &Values) {
    let set: Vec<String> = ids
        .iter()
        .filter_map(|id| Some((id, values.get(id)?)))
        .flat_map(|(id, values)| values.iter().map(move |(k, v)| format!("{id}.{k}={v}")))
        .collect();
    if !set.is_empty() {
        log(&format!("settings in force: {}", set.join(", ")));
    }
}

/// Says in the log which stages of the mods `ids` in force no rally of theirs names: the stage
/// choice does not offer them, which their maker would not see from the game.
fn log_stages_in_no_rally(folders: &[Folder], ids: &[String]) {
    let mods = || ids.iter().filter_map(|id| accepted_of(folders, id));
    let stages = mods().flat_map(|m| m.stages.iter().map(|s| s.content_id(&m.manifest.id)));
    let rallies = mods().flat_map(|m| &m.rallies);
    for stage in rc2k_core::mods::rally::stages_in_no_rally(stages, rallies) {
        log(&format!(
            "{}: the stage {} is in no rally, so the stage choice does not offer it: name it in a \
             file of rallies/",
            stage.mod_id,
            stage.name()
        ));
    }
}

/// Whether this run was started with no mods (`--no-mods`): nothing of the mods' folder is read, the
/// list the player saved is kept as it is and changed by nothing.
pub fn safe_mode() -> bool {
    crate::platform::os::program_switches().no_mods
}

/// Tells the player, in a notice, that `what` is not done in safe mode (the switch is named).
pub fn refuse_in_safe_mode() {
    crate::notices::notice_with(rc2k_core::strings::own::id::SAFE_MODE_REFUSED, "");
}

/// Finds the mods, puts those switched on in force and says so in the log. Once, at start,
/// before any file of the game is read. In safe mode nothing is read: the list is kept for the
/// next start, and no mod is in force.
pub fn start() {
    crate::strings::append_string_by_id::set_mod_text(text);
    let safe = safe_mode();
    let found = if safe {
        log("safe mode (--no-mods): no mod is read or put in force; the saved list is kept");
        crate::notices::notice_own_later(
            "safe_mode",
            rc2k_core::strings::own::id::SAFE_MODE_NOTICE,
            "",
        );
        Vec::new()
    } else {
        scan_folders().unwrap_or_else(|why| {
            log(&format!("no mods: {why}"));
            Vec::new()
        })
    };
    let mut folders: Vec<Folder> = found
        .into_iter()
        .map(|f| Folder {
            id: f.name,
            under: String::new(),
            result: f.result,
            archive: f.archive,
            edit_lists: f.edit_lists,
        })
        .collect();
    let names: Vec<String> = folders.iter().map(|f| f.id.clone()).collect();
    put_measure_rally(&mut folders);
    // The list is kept whole even when nothing could be read, so saving the options never
    // drops the player's list.
    let list = if safe {
        saved_list()
    } else {
        saved_list().arranged(&names)
    };
    let saved = read_saved();
    let (values, notes) = resolved_values(&folders, &saved);
    for note in notes {
        log(&note);
    }
    // A run made for one mod (`--only-mod`), that checks one (`--check-mod`) or that draws a car of
    // one (`--service-picture`, `--car-icons`) has it in force with the mods it needs (alone, a mod
    // with `depends` would be left out); the saved list stays as it was.
    let switches = crate::platform::os::program_switches();
    let one = match switches.only_mod.as_deref() {
        Some(id) => Some(id),
        None => check::active().or(crate::race::car_picture::mod_of_the_car()),
    };
    let in_play = match one {
        _ if safe => ModList::default(),
        Some(id) => list.with_only(&needed_with(&folders, id)),
        None => list.clone(),
    };
    let chosen = chosen_by(&folders, &in_play, &values);
    for row in rows_of(&folders, &in_play, &chosen.ids, &chosen.left_out) {
        log(&describe(&row));
        tell_left_out(&row);
    }
    if !chosen.overlay.is_empty() {
        log(&format!(
            "{} mod(s) in force: {}",
            chosen.ids.len(),
            chosen.ids.join(", ")
        ));
    }
    log_settings(&chosen.ids, &chosen.values);
    log_stages_in_no_rally(&folders, &chosen.ids);
    log_programs(&folders);
    crate::files::mod_overlay::set(chosen.overlay);
    set_archives(&folders, &chosen.ids);
    put_cars_in_force(&folders, &chosen.ids, &chosen.assets);
    let specs = interface_specs(&folders, &chosen.ids, &chosen.values);
    *state() = Some(State {
        folders,
        list,
        saved,
        menu_values: chosen.values.clone(),
        values: chosen.values,
        menus: chosen.ids.clone(),
        in_force: chosen.ids,
        left_out: chosen.left_out,
        aside: None,
        playing: false,
        edits: chosen.edits,
        edit_sources: chosen.edit_sources,
        assets: chosen.assets,
        session: None,
        menu_cars: None,
    });
    crate::programs::session::reload(specs);
}

/// The mod `id` and every mod it needs, and those they need: what a check of `id` puts in force.
fn needed_with(folders: &[Folder], id: &str) -> Vec<String> {
    let mut ids = vec![id.to_owned()];
    let mut next = 0;
    while let Some(at) = ids.get(next).cloned() {
        next += 1;
        if let Some(accepted) = accepted_of(folders, &at) {
            for (needed, _) in &accepted.manifest.depends {
                if !ids.iter().any(|have| have == needed.as_str()) {
                    ids.push(needed.to_string());
                }
            }
        }
    }
    ids
}

/// A run that measures a stage (`--measure-stage`, `--only-mod <mod> --stage-id <stage>`): the
/// stage is put first in a rally of its own, the mod's first (the stage choice lists it as 7-1),
/// since a stage of a mod is raced as a stage of a rally. The mod's folder is not changed.
fn put_measure_rally(folders: &mut [Folder]) {
    let switches = crate::platform::os::program_switches();
    let (Some(mod_id), Some(stage)) = (switches.only_mod.as_deref(), switches.stage_id.as_deref())
    else {
        return;
    };
    let Some(Ok(accepted)) = folders
        .iter_mut()
        .find(|f| f.id == mod_id)
        .map(|f| &mut f.result)
    else {
        return;
    };
    let text = format!("name = \"Measure\"\n[[stage]]\nstage = \"{stage}\"\n");
    match rc2k_core::mods::rally::Rally::parse(&accepted.manifest.id, MEASURE_RALLY, &text) {
        Ok(rally) => accepted.rallies.insert(0, rally),
        Err(why) => log(&format!("the rally of the stage to measure: {why}")),
    }
}

/// The name of the rally a measure run puts its stage in.
const MEASURE_RALLY: &str = "measure-run";

/// The archives in force, to read files out of (`read_archived`).
struct Archives {
    /// The text the game's paths begin with.
    base: Vec<u8>,
    by_id: std::collections::HashMap<String, scan::Archive>,
}

static ARCHIVES: RwLock<Option<Arc<Archives>>> = RwLock::new(None);

fn archives() -> Option<Arc<Archives>> {
    ARCHIVES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn set_archives(folders: &[Folder], in_force: &[String]) {
    let by_id = folders
        .iter()
        .filter(|f| in_force.contains(&f.id))
        .filter_map(|f| Some((f.id.clone(), f.archive.clone()?)))
        .collect();
    let base = crate::files::resolve_path::resolve_unmodded(b"").unwrap_or_default();
    *ARCHIVES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some(Arc::new(Archives { base, by_id }));
}

/// The bytes of a file in an archive in force, when `resolved` (the path the game opens, `base`
/// first) names one (`mods\<id>.zip\<path>`): `None` for any other path.
pub fn read_archived(resolved: &[u8]) -> Option<Result<Vec<u8>, String>> {
    let archives = archives()?;
    let moved = resolved.strip_prefix(archives.base.as_slice())?;
    let (id, path) = rc2k_core::mods::overlay::archive_entry(moved)?;
    let archive = archives.by_id.get(id)?;
    Some(archive.read(path))
}

/// Whether `resolved` names a file inside an archive in force.
pub fn read_archived_is(resolved: &[u8]) -> bool {
    archives().is_some_and(|archives| {
        resolved
            .strip_prefix(archives.base.as_slice())
            .and_then(rc2k_core::mods::overlay::archive_entry)
            .is_some_and(|(id, _)| archives.by_id.contains_key(id))
    })
}

/// The folders of `mods`, each assessed.
fn scan_folders() -> Result<Vec<scan::Folder>, String> {
    let (root, base_len) = mods_root()?;
    let mut folders = scan::scan(&root, base_len)?;
    tell_build_steps(&mut folders, &own_list::current());
    Ok(folders)
}

/// The `mods` folder on this machine, and the length of the text the game's paths begin with.
fn mods_root() -> Result<(std::path::PathBuf, usize), String> {
    let known =
        |what: &str, e: crate::errors::BadInput| format!("the {what} is not known: {}", e.0);
    let base =
        crate::files::resolve_path::resolve_unmodded(b"").map_err(|e| known("game's folder", e))?;
    let root = crate::files::resolve_path::resolve_unmodded(FOLDER.as_bytes())
        .map_err(|e| known("mods folder", e))?;
    Ok((crate::files::host_path(&root), base.len()))
}

/// The refusal of each mod of `folders` that `own` lists as made on this machine with a
/// program's project says what makes the program, when the program is what is missing.
fn tell_build_steps(folders: &mut [scan::Folder], own: &rc2k_core::mods::own_list::OwnMods) {
    for folder in folders {
        if own.has_project(&folder.name)
            && let Err(why) = &mut folder.result
        {
            *why = rc2k_core::mods::assess::with_build_step(std::mem::take(why));
        }
    }
}

/// A line in the log for each program an accepted mod holds: its file, the start of its hash, its
/// size and the API it was built for. Nothing runs a program yet.
fn log_programs(folders: &[Folder]) {
    for folder in folders {
        if let Ok(accepted) = &folder.result {
            for program in &accepted.programs {
                log(&format!("{} program {}", folder.id, program.describe()));
            }
        }
    }
}

/// The parts of the mod of `row` that were left out, each in the log, and the player told once
/// for the run (for what is left out) when the mod is on.
fn tell_left_out(row: &Row) {
    for why in &row.left_out {
        log(&format!("{} left out: {why}", row.id));
    }
    if !row.left_out.is_empty() && row.status == Status::On {
        crate::notices::notice_with_once(
            // Told again when what is left out changes (an edit of the mod since).
            &format!("mod parts left out {} {}", row.id, row.left_out.join("\n")),
            rc2k_core::strings::own::id::MOD_PARTS_LEFT_OUT,
            &row.id,
        );
    }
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
        Status::SafeMode => format!("{} is on the list, off for this run (safe mode)", row.id),
    }
}

fn rows_of(
    folders: &[Folder],
    list: &ModList,
    in_force: &[String],
    left_out: &[(String, String)],
) -> Vec<Row> {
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
                    match left_out.iter().find(|(id, _)| *id == entry.id) {
                        Some((_, why)) if entry.enabled => Status::Refused(why.clone()),
                        _ if entry.enabled => Status::On,
                        _ => Status::Off,
                    },
                ),
            };
            let settings = match folder {
                Some(Folder { result: Ok(m), .. }) => m.manifest.settings.len(),
                _ => 0,
            };
            let hud_pieces = match folder {
                Some(Folder { result: Ok(m), .. }) => m.manifest.hud_pieces.len(),
                _ => 0,
            };
            let programs = match folder {
                Some(Folder { result: Ok(m), .. }) => m
                    .programs
                    .iter()
                    .map(|p| p.kind.name().replace('_', " "))
                    .collect(),
                _ => Vec::new(),
            };
            let texts_in = match folder {
                Some(Folder { result: Ok(m), .. }) => m
                    .shown_language
                    .as_ref()
                    .filter(|shown| shown.is_default)
                    .map(|shown| shown.code.clone()),
                _ => None,
            };
            let left_out = match folder {
                Some(Folder { result: Ok(m), .. }) => m.left_out.clone(),
                _ => Vec::new(),
            };
            Row {
                settings,
                hud_pieces,
                programs,
                texts_in,
                left_out,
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
    let mut rows = state().as_ref().map_or_else(Vec::new, |s| {
        rows_of(&s.folders, &s.list, &s.in_force, &s.left_out)
    });
    if safe_mode() {
        for row in &mut rows {
            row.status = Status::SafeMode;
        }
    }
    // Where an interface program stands is the host's to say (the state's lock is not held now).
    for row in &mut rows {
        if let Some(text) = crate::programs::session::status_text(&row.id)
            && let Some(slot) = row.programs.iter_mut().find(|p| *p == "interface")
        {
            *slot = text;
        }
    }
    rows
}

/// How the mod `id` stands in this run, whatever the player's list says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// No folder and no archive of that name was found.
    Missing,
    /// Found and refused (the log has the reason).
    Refused,
    /// Accepted, but not among the mods in force.
    NotInForce,
    InForce,
}

/// How the mod `id` stands in this run: a run that checks a mod asks this, as the rows of the
/// mods page speak of the player's list and not of the mods the run put in force.
pub fn standing(id: &str) -> Standing {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Standing::Missing;
    };
    match s.folders.iter().find(|f| f.id == id) {
        None => Standing::Missing,
        Some(Folder { result: Err(_), .. }) => Standing::Refused,
        Some(_) if s.left_out.iter().any(|(left, _)| left == id) => Standing::Refused,
        Some(_) if s.in_force.iter().any(|on| on == id) => Standing::InForce,
        Some(_) => Standing::NotInForce,
    }
}

/// Why the mod `id` was refused, when it was.
pub fn why_refused(id: &str) -> Option<String> {
    let guard = state();
    let s = guard.as_ref()?;
    match &s.folders.iter().find(|f| f.id == id)?.result {
        Err(why) => Some(why.clone()),
        Ok(_) => s
            .left_out
            .iter()
            .find(|(left, _)| left == id)
            .map(|(_, why)| why.clone()),
    }
}

/// Whether the course of mod `builder` is one the mod `owner` has a say on: its own, or that of a
/// mod that needs it (`depends`, however far). Only mods in force count.
pub fn course_of_mod_or_dependant(builder: &str, owner: &str) -> bool {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return false;
    };
    let needs = |id: &str| -> Vec<String> {
        accepted_of(&s.folders, id).map_or_else(Vec::new, |m| {
            m.manifest
                .depends
                .iter()
                .map(|(d, _)| d.to_string())
                .collect()
        })
    };
    depends::is_or_needs(&needs, builder, owner)
}

/// A piece of HUD a mod's interface program draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudPiece {
    pub mod_id: String,
    pub mod_name: String,
    pub def: rc2k_core::mods::manifest::HudPieceDef,
}

fn hud_pieces_of(accepted: &Accepted) -> Vec<HudPiece> {
    accepted
        .manifest
        .hud_pieces
        .iter()
        .map(|def| HudPiece {
            mod_id: accepted.manifest.id.as_str().to_owned(),
            mod_name: accepted.manifest.name.clone(),
            def: def.clone(),
        })
        .collect()
}

/// The HUD pieces of the mods the list has in force, in the mods' order (not a replay's set: a
/// replay is watched with the HUD the player has on).
pub fn hud_pieces() -> Vec<HudPiece> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    s.menus
        .iter()
        .filter_map(|id| accepted_of(&s.folders, id))
        .flat_map(hud_pieces_of)
        .collect()
}

/// The HUD pieces of the mod at `place` of the list, whether it is switched on or not (the page
/// shows what the player can choose).
pub fn hud_pieces_at(place: usize) -> Vec<HudPiece> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    s.list
        .list
        .get(place)
        .and_then(|entry| accepted_of(&s.folders, &entry.id))
        .map_or_else(Vec::new, hud_pieces_of)
}

/// The module `file` of the folder `folder`, read: out of its archive, or from its folder.
fn module_loader(
    folder: &Folder,
    file: &str,
) -> (
    crate::programs::interface::Loader,
    Option<std::path::PathBuf>,
) {
    if let Some(archive) = folder.archive.clone() {
        let file = file.to_owned();
        return (Box::new(move || archive.read(file.as_bytes())), None);
    }
    let path = crate::files::resolve_path::resolve_unmodded(FOLDER.as_bytes())
        .map(|root| {
            let mut path = crate::files::host_path(&root);
            if !folder.under.is_empty() {
                path.push(&folder.under);
            }
            path.push(&folder.id);
            path.join(file)
        })
        .ok();
    let read_from = path.clone();
    (
        Box::new(move || {
            let path = read_from.as_ref().ok_or("the mods folder is not known")?;
            std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
        }),
        path,
    )
}

/// Why a mod's own file is not given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnError {
    /// The mod has no such file.
    NotThere,
    /// The file is there and is not read (the reason): a link, too large, a failed read. Never to
    /// be taken for a file that is not there.
    Failed(String),
}

impl std::fmt::Display for OwnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotThere => f.write_str("the mod has no such file"),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

/// Reads files of a mod's own folder (or archive): what a course builder's `programs/` keys are.
pub type OwnReader = Box<dyn Fn(&str) -> Result<Vec<u8>, OwnError> + Send>;

/// Where the mod's own files are read from, so as to make a reader of them for each program run.
#[derive(Clone)]
struct OwnPlace {
    archive: Option<scan::Archive>,
    /// The mod's folder, when it is not an archive and the mods folder is known.
    root: Option<std::path::PathBuf>,
}

impl OwnPlace {
    /// The mod's own file `key`. A folder's file is measured, and refused when it is a link or too
    /// large, before it is read. Only a file the mod does not have is "not there".
    fn read(&self, key: &str) -> Result<Vec<u8>, OwnError> {
        if let Some(archive) = &self.archive {
            return if archive.holds(key.as_bytes()) {
                archive.read(key.as_bytes()).map_err(OwnError::Failed)
            } else {
                Err(OwnError::NotThere)
            };
        }
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| OwnError::Failed("the mods folder is not known".to_owned()))?;
        let path = root.join(key);
        let fail = |e: std::io::Error| OwnError::Failed(format!("{}: {e}", path.display()));
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if crate::files::is_no_such_file(&e) => return Err(OwnError::NotThere),
            Err(e) => return Err(fail(e)),
        };
        if !meta.is_file() {
            return Err(OwnError::Failed(format!(
                "{} is not a plain file",
                path.display()
            )));
        }
        if meta.len() > rc2k_core::programs::limits::MAX_FILE_BYTES {
            return Err(OwnError::Failed(format!(
                "{} is larger than a program may read",
                path.display()
            )));
        }
        std::fs::read(&path).map_err(fail)
    }

    fn reader(&self) -> OwnReader {
        let place = self.clone();
        Box::new(move |key| place.read(key))
    }
}

/// The place of `folder`'s own files. When the mods folder is not known a folder mod's place has
/// no root, and each read of it fails with that reason.
fn own_place(folder: &Folder) -> OwnPlace {
    let root = if folder.archive.is_some() {
        None
    } else {
        crate::files::resolve_path::resolve_unmodded(FOLDER.as_bytes())
            .ok()
            .map(|root| {
                let mut path = crate::files::host_path(&root);
                if !folder.under.is_empty() {
                    path.push(&folder.under);
                }
                path.push(&folder.id);
                path
            })
    };
    OwnPlace {
        archive: folder.archive.clone(),
        root,
    }
}

/// A mod's course builder, ready to run: its module, the API it was built for and the reader of
/// the mod's own files.
pub struct BuilderProgram {
    pub module: Vec<u8>,
    pub api: u32,
    pub own: OwnReader,
}

/// The file `key` of mod `mod_id` (in force), within `most` bytes: `Ok(None)` when the mod has no
/// such file. The editor reads what a mod ships for it this way (its presets), and a program's
/// page its pictures.
pub fn own_file(mod_id: &str, key: &str, most: u64) -> Result<Option<Vec<u8>>, String> {
    let place = {
        let guard = state();
        let s = guard.as_ref().ok_or("the mods are not read yet")?;
        if !s.in_force.iter().any(|id| id == mod_id) {
            return Err(format!("the mod {mod_id} is not switched on"));
        }
        own_place(
            s.folders
                .iter()
                .find(|f| f.id == mod_id)
                .ok_or_else(|| format!("no mod {mod_id}"))?,
        )
    };
    match place.read(key) {
        Ok(bytes) if bytes.len() as u64 > most => Err(format!(
            "{key} of the mod {mod_id} is larger than {most} bytes"
        )),
        Ok(bytes) => Ok(Some(bytes)),
        Err(OwnError::NotThere) => Ok(None),
        Err(OwnError::Failed(why)) => Err(why),
    }
}

/// The file of mod `mod_id` (in force) that stands for its file `key` in the player's language:
/// its version in a language (`lang/<code>/<key>`) or the file itself, as
/// `rc2k_core::mods::texts::Texts::version_of` orders them. `Ok(None)`: the mod has it in no form.
pub fn own_version(mod_id: &str, key: &str) -> Result<Option<String>, String> {
    let guard = state();
    let s = guard.as_ref().ok_or("the mods are not read yet")?;
    if !s.in_force.iter().any(|id| id == mod_id) {
        return Err(format!("the mod {mod_id} is not switched on"));
    }
    let accepted = accepted_of(&s.folders, mod_id).ok_or_else(|| format!("no mod {mod_id}"))?;
    let language = crate::language::own_texts::game_language_name();
    Ok(accepted.texts.version_of(&language, key, |version| {
        accepted.keys.iter().any(|k| k == version)
    }))
}

/// The game's path of the file `key` of mod `mod_id` (in force), as the game's own file reads
/// open it (`mods\<id>\programs\speech.wav`, or inside its archive), for a stream to play.
pub fn own_game_path(mod_id: &str, key: &str) -> Result<Vec<u8>, String> {
    let guard = state();
    let s = guard.as_ref().ok_or("the mods are not read yet")?;
    if !s.in_force.iter().any(|id| id == mod_id) {
        return Err(format!("the mod {mod_id} is not switched on"));
    }
    let folder = s
        .folders
        .iter()
        .find(|f| f.id == mod_id)
        .ok_or_else(|| format!("no mod {mod_id}"))?;
    let home =
        rc2k_core::mods::overlay::mod_path(&folder.under, &folder.id, folder.archive.is_some());
    Ok(format!("{home}{}", key.replace('/', "\\")).into_bytes())
}

/// The course builder of mod `mod_id`, which must be in force. Refused, in words: the mod is not in
/// force, has no course builder, or its module is not the file that was accepted.
pub fn course_builder(mod_id: &str) -> Result<BuilderProgram, String> {
    course_builders(mod_id)?
        .into_iter()
        .next()
        .map(|(_, program)| program)
        .ok_or_else(|| format!("the mod {mod_id} has no course builder"))
}

/// Every course builder of mod `mod_id`, which must be in force, each with its file in the mod, in
/// the manifest's order. Refused, in words: the mod is not in force, or a module is not the file
/// that was accepted.
pub fn course_builders(mod_id: &str) -> Result<Vec<(String, BuilderProgram)>, String> {
    let guard = state();
    let s = guard.as_ref().ok_or("the mods are not read yet")?;
    if !s.in_force.iter().any(|id| id == mod_id) {
        return Err(format!("the mod {mod_id} is not switched on"));
    }
    let folder = s
        .folders
        .iter()
        .find(|f| f.id == mod_id)
        .ok_or_else(|| format!("no mod {mod_id}"))?;
    let accepted = folder.result.as_ref().map_err(Clone::clone)?;
    accepted
        .programs
        .iter()
        .filter(|p| p.kind == rc2k_program::kind::Kind::CourseBuilder)
        .map(|program| {
            let (load, _) = module_loader(folder, &program.file);
            let module = load()?;
            if rc2k_core::programs::key::Digest::of(&module) != program.hash {
                return Err(format!(
                    "the file {} of the mod {mod_id} changed since the mod was accepted",
                    program.file
                ));
            }
            Ok((
                program.file.clone(),
                BuilderProgram {
                    module,
                    api: program.api,
                    own: own_place(folder).reader(),
                },
            ))
        })
        .collect()
}

/// Where the store of the programs of the mod in `folder` is kept: the player's file of the mod's
/// id, or, for a mod a network game's host sent (it stands in the place of the player's mod of
/// that id for the session), a store apart, so the host's program neither reads nor changes what
/// the player's own mod saved.
fn program_store(folder: &Folder) -> Result<crate::programs::store_file::StoreFile, String> {
    use crate::programs::store_file::StoreFile;
    if folder.under.is_empty() {
        StoreFile::of(&folder.id)
    } else {
        Ok(StoreFile::apart())
    }
}

/// The interface programs of the mods `in_force`, as the host takes them. `world` tells the host
/// whether an instance made before was answered from the same game (the mods and values in force).
fn interface_specs(
    folders: &[Folder],
    in_force: &[String],
    values: &Values,
) -> Vec<crate::programs::interface::Spec> {
    use std::hash::{Hash, Hasher};
    let mut world = std::collections::hash_map::DefaultHasher::new();
    for id in in_force {
        id.hash(&mut world);
        if let Some(m) = accepted_of(folders, id) {
            m.fingerprint.to_string().hash(&mut world);
        }
        format!("{:?}", values.get(id)).hash(&mut world);
    }
    let world = world.finish();
    let mut specs = Vec::new();
    for id in in_force {
        let Some(folder) = folders.iter().find(|f| f.id == *id) else {
            continue;
        };
        let Ok(accepted) = &folder.result else {
            continue;
        };
        // A mod's program reads its own `programs/` files from its own mod, not from whichever mod
        // in force holds that name first.
        let place = own_place(folder);
        for program in accepted
            .programs
            .iter()
            .filter(|p| p.kind == rc2k_program::kind::Kind::Interface)
        {
            let (load, watch) = module_loader(folder, &program.file);
            let place = place.clone();
            let store = match program_store(folder) {
                // A run that checks a mod leaves the mod's saved data as it is.
                Ok(store) if check::active().is_some() => store.never_written(),
                Ok(store) => store,
                Err(why) => {
                    // The id passed the manifest's check, so this does not happen; a program with
                    // no store would run where it expects one, so it is not made.
                    crate::programs::session::notice(&format!(
                        "The mod {id}'s program is not started: no place for its data ({why})."
                    ));
                    continue;
                }
            };
            specs.push(crate::programs::interface::Spec {
                mod_id: id.clone(),
                mod_name: accepted.manifest.name.clone(),
                file: program.file.clone(),
                api: program.api,
                hash: program.hash,
                load,
                world,
                files: Box::new(move || {
                    Box::new(crate::programs::game_files::ModFiles::new(place.reader()))
                }),
                watch,
                pieces: accepted
                    .manifest
                    .hud_pieces
                    .iter()
                    .map(|p| p.id.clone())
                    .collect(),
                store: Some(store),
                texts: std::sync::Arc::new(accepted.texts.clone()),
                language: crate::language::own_texts::game_language_name(),
            });
        }
    }
    specs
}

/// The bits of the areas the files of `accepted` are in.
fn area_bits_of(accepted: &Accepted) -> u32 {
    ModRecord::area_bits(accepted.holds.iter().map(|&(area, _)| area))
}

/// The mod `accepted` as a replay or a saved game keeps it, with the values its settings have in
/// `values`.
fn record_of(accepted: &Accepted, values: &Values) -> ModRecord {
    let settings = values
        .get(accepted.manifest.id.as_str())
        .map_or_else(Vec::new, |resolved| {
            setting_values::play_values(&accepted.manifest.settings, resolved)
        });
    ModRecord {
        id: accepted.manifest.id.clone(),
        version: accepted.manifest.version,
        fingerprint: accepted.fingerprint,
        areas: area_bits_of(accepted),
        settings,
    }
}

/// The fingerprint the records of what `accepted` adds are kept under: its own, with the values
/// of its settings that change play.
fn fingerprint_in(accepted: &Accepted, values: &Values) -> Fingerprint {
    values
        .get(accepted.manifest.id.as_str())
        .map_or(accepted.fingerprint, |resolved| {
            setting_values::fingerprint_with(
                accepted.fingerprint,
                &accepted.manifest.settings,
                resolved,
            )
        })
}

/// The fingerprint the records of the rallies `accepted` adds are kept under: the same as
/// `fingerprint_in`, from the files that decide the times only.
fn race_fingerprint_in(accepted: &Accepted, values: &Values) -> Fingerprint {
    values
        .get(accepted.manifest.id.as_str())
        .map_or(accepted.race_fingerprint, |resolved| {
            setting_values::fingerprint_with(
                accepted.race_fingerprint,
                &accepted.manifest.settings,
                resolved,
            )
        })
}

/// The accepted mod of the folder `id`.
fn accepted_of<'a>(folders: &'a [Folder], id: &str) -> Option<&'a Accepted> {
    folders.iter().find(|f| f.id == id)?.result.as_ref().ok()
}

/// The mods in force now, in their order, as a replay or a saved game keeps them.
pub fn records() -> Vec<ModRecord> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    s.in_force
        .iter()
        .filter_map(|id| accepted_of(&s.folders, id))
        .map(|m| record_of(m, &s.values))
        .collect()
}

/// The fingerprint of the mod `id` as it is in force now: its files that change play and the
/// values of its settings that do (what a network game's course order names); none when the mod is
/// not in force.
pub fn play_fingerprint(id: &str) -> Option<rc2k_core::mods::fingerprint::Fingerprint> {
    let guard = state();
    let s = guard.as_ref()?;
    if !s.in_force.iter().any(|m| m == id) {
        return None;
    }
    accepted_of(&s.folders, id).map(|m| fingerprint_in(m, &s.values))
}

/// The ids of the mods installed, switched on or not, checked or refused, with the ones hosts
/// sent that are still kept: what a thing kept for a mod (a program's builds) is kept by. None
/// when that is not known: in safe mode, where no mod is read, or when a mods folder cannot be
/// listed now (the reason is logged), so that nothing is let go for a folder unreadable for once.
pub fn installed_ids() -> Option<Vec<String>> {
    if safe_mode() {
        return None;
    }
    online::mods_root()
        .and_then(|root| online::installed_ids_at(&root))
        .map_err(|why| log(&format!("the mods installed are not known: {why}")))
        .ok()
}

/// Every mod that passed its checks, switched on or off, as a replay or a saved game keeps a mod:
/// what a replay's mods are looked for among.
pub fn installed() -> Vec<ModRecord> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    s.folders
        .iter()
        .filter_map(|f| f.result.as_ref().ok())
        .map(|m| record_of(m, &s.values))
        .collect()
}

/// Every mod that passed its checks, switched on or off, as a replay's mods are weighed against
/// it: its record, the pieces of its files and the mods it needs.
fn installed_weighed() -> Vec<rc2k_core::mods::record::Installed> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    s.folders
        .iter()
        .filter_map(|f| f.result.as_ref().ok())
        .map(|m| rc2k_core::mods::record::Installed {
            record: record_of(m, &s.values),
            pieces: m.pieces(),
            depends: m
                .manifest
                .depends
                .iter()
                .map(|(id, _)| id.clone())
                .collect(),
        })
        .collect()
}

/// The mods in force that the race of `uses` needed (`race_uses::needed`), in their order, as a
/// replay keeps them.
pub fn needed_records(uses: &rc2k_core::mods::race_uses::Uses) -> Vec<ModRecord> {
    let (needed, left) = needed_split(Accepted::pieces, uses);
    if !left.is_empty() {
        let left: Vec<&str> = left.iter().map(|r| r.id.as_str()).collect();
        log(&format!(
            "the replay keeps the mods the race needed; not these, which decide nothing it used: {}",
            left.join(", ")
        ));
    }
    needed
}

/// The mods in force that would have decided how a race of `uses` made without them went
/// (`Accepted::deciding_pieces`), in their order.
pub fn reaching_records(uses: &rc2k_core::mods::race_uses::Uses) -> Vec<ModRecord> {
    needed_split(Accepted::deciding_pieces, uses).0
}

/// The mods in force that the race of `uses` needed, each weighed by its `pieces`, and the others,
/// each in their order.
fn needed_split(
    pieces: fn(&Accepted) -> Vec<rc2k_core::mods::race_uses::Piece>,
    uses: &rc2k_core::mods::race_uses::Uses,
) -> (Vec<ModRecord>, Vec<ModRecord>) {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return (Vec::new(), Vec::new());
    };
    let in_force: Vec<&Accepted> = s
        .in_force
        .iter()
        .filter_map(|id| accepted_of(&s.folders, id))
        .collect();
    let pieces: Vec<Vec<rc2k_core::mods::race_uses::Piece>> =
        in_force.iter().map(|m| pieces(m)).collect();
    let depends: Vec<Vec<ModId>> = in_force
        .iter()
        .map(|m| {
            m.manifest
                .depends
                .iter()
                .map(|(id, _)| id.clone())
                .collect()
        })
        .collect();
    let records: Vec<ModRecord> = in_force.iter().map(|m| record_of(m, &s.values)).collect();
    let weighed: Vec<rc2k_core::mods::race_uses::Weighed<'_>> = records
        .iter()
        .zip(pieces.iter().zip(&depends))
        .map(
            |(record, (pieces, depends))| rc2k_core::mods::race_uses::Weighed {
                id: &record.id,
                pieces,
                depends,
            },
        )
        .collect();
    let needed = rc2k_core::mods::race_uses::needed(&weighed, uses);
    records
        .iter()
        .cloned()
        .partition(|r| needed.contains(&&r.id))
}

/// `made_with`'s mods against those installed, weighed as `weigh` says.
pub fn report(
    made_with: &[ModRecord],
    weigh: rc2k_core::mods::record::Weigh<'_>,
) -> rc2k_core::mods::record::Report {
    rc2k_core::mods::record::check_with(made_with, &installed_weighed(), weigh)
}

/// The mods of a replay `made_with` that cannot be checked here (`Report::unchecked`), each
/// with what is not known of it (`Report::questions`): the player is asked before it is watched.
pub fn unchecked(
    made_with: &[ModRecord],
    weigh: rc2k_core::mods::record::Weigh<'_>,
) -> Vec<rc2k_core::mods::record::Question> {
    report(made_with, weigh).questions()
}

/// The name the mods page shows for the mod `id`; its id when it is not installed.
pub fn shown_name(id: &str) -> String {
    rows()
        .into_iter()
        .find(|row| row.id == id)
        .map_or_else(|| id.to_owned(), |row| row.name)
}

/// What the question before a replay is watched says of the mod `question` names, in the
/// player's language.
pub fn question_text(question: &rc2k_core::mods::record::Question) -> String {
    use rc2k_core::strings::own::id;
    let name = shown_name(question.id.as_str());
    match &question.here {
        Some(here) => crate::notices::text_with(id::REPLAY_MOD_CHANGED, "{}")
            .replacen("{}", &name, 1)
            .replacen("{}", &question.version, 1)
            .replacen("{}", here, 1),
        None => crate::notices::text_with(id::REPLAY_MOD_NOT_HERE, "{}")
            .replacen("{}", &name, 1)
            .replacen("{}", &question.version, 1),
    }
}

/// What the mods installed say about a replay or a saved game made with `made_with`, weighed as
/// `weigh` says: why it cannot be played here, or nothing when it can (it is played with the mods
/// it needs, `enter`). `what` is what the words call the file (`record::REPLAY`, `SAVED_GAME`).
pub fn refusal(
    made_with: &[ModRecord],
    weigh: rc2k_core::mods::record::Weigh<'_>,
    what: &str,
) -> Option<String> {
    let report = report(made_with, weigh);
    if let Some(why) = report.refusal_of(what) {
        return Some(if safe_mode() {
            rc2k_core::mods::switch::in_safe_mode(&why)
        } else {
            why
        });
    }
    // The values it was made with must be values the mods installed allow, for the mods it is
    // played with.
    let played = played_with(made_with, &report);
    let guard = state();
    let s = guard.as_ref()?;
    values_for(&s.folders, &s.values, &played)
        .err()
        .map(|why| format!("the {what}'s settings of the mods cannot be used: {why}"))
}

/// Whether the rally `id` is among the rallies of the mods installed.
pub fn rally_installed(id: &rc2k_core::mods::id::ContentId) -> bool {
    let guard = state();
    guard.as_ref().is_some_and(|s| {
        accepted_of(&s.folders, id.mod_id.as_str()).is_some_and(|m| {
            m.rallies
                .iter()
                .any(|r| r.content_id(&m.manifest.id) == *id)
        })
    })
}

/// Whether the stage `id` is among the stages of the mods installed.
pub fn stage_installed(id: &ContentId) -> bool {
    let guard = state();
    guard.as_ref().is_some_and(|s| {
        accepted_of(&s.folders, id.mod_id.as_str())
            .is_some_and(|m| m.stages.iter().any(|d| d.content_id(&m.manifest.id) == *id))
    })
}

/// A stage a mod in force adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModStage {
    /// `mod:stage`.
    pub content_id: ContentId,
    pub def: StageDef,
    /// Whether `def`'s length is the stage's route's (its manifest sets none).
    pub length_from_route: bool,
    /// How much slower a metre of the stage's route is than a metre of its base's, in
    /// ten-thousandths (`stage_pace::against_base`): what its class times follow when it sets
    /// none. None: no route in a file, or a base with no pace.
    pub route_pace: Option<u32>,
    /// The behaviour fingerprint of the mod it comes from.
    pub fingerprint: Fingerprint,
    /// Whether the mod is an archive (its files are inside the `.zip`).
    pub archive: bool,
    /// The folder of the mods folder the mod is in (`Folder::under`).
    pub under: String,
    /// Whether the stage has settings of its own (`localdat`) to lay over its base stage's.
    pub has_prefs: bool,
    /// Whether the stage has a route map of its own (`map.sq`).
    pub has_map: bool,
    /// Whether the stage has a menu picture of its own (`menu.png`) for the stage page.
    pub has_menu_picture: bool,
    /// Whether the stage is cut into sections (`sections.toml`).
    pub has_sections: bool,
    /// Whether the stage has pace notes of its own (`pacenotes.toml`).
    pub has_pace_notes: bool,
    /// The pictures of the stage that a variant in force stands in for: the picture's file name
    /// and the folder it is in instead of the stage's own, as a path from the mod's folder
    /// (`variants/night/stages/flat/`).
    pub pictures: Vec<(String, String)>,
}

/// The pictures of the stage `def` that the variants in force of `accepted` replace.
fn stage_pictures(accepted: &Accepted, def: &StageDef, values: &Values) -> Vec<(String, String)> {
    variant_files_in(accepted, values)
        .into_iter()
        .filter_map(|(key, folder)| {
            let (id, file) = rc2k_core::mods::stage::split_key(&key)?;
            (id == def.id).then(|| {
                (
                    file.to_owned(),
                    format!("{folder}/{}{id}", rc2k_core::mods::stage::FOLDER),
                )
            })
        })
        .collect()
}

/// The stages of the mods in force, in the mods' order and each mod's by name.
pub fn stages() -> Vec<ModStage> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    stages_in(&s.folders, &s.in_force, &s.values)
}

fn stages_in(folders: &[Folder], in_force: &[String], values: &Values) -> Vec<ModStage> {
    in_force
        .iter()
        .filter_map(|id| folders.iter().find(|f| f.id == *id))
        .filter_map(|folder| Some((folder.result.as_ref().ok()?, folder.under.as_str())))
        .flat_map(|(accepted, under)| {
            accepted.stages.iter().map(move |def| ModStage {
                content_id: def.content_id(&accepted.manifest.id),
                def: def.clone(),
                length_from_route: false,
                route_pace: None,
                fingerprint: fingerprint_in(accepted, values),
                archive: accepted.archive,
                under: under.to_owned(),
                has_prefs: accepted.keys.contains(&rc2k_core::mods::stage::key(
                    &def.id,
                    rc2k_core::mods::stage::PREFS,
                )),
                has_map: accepted.keys.contains(&rc2k_core::mods::stage::key(
                    &def.id,
                    rc2k_core::mods::stage::MAP,
                )),
                has_menu_picture: accepted.keys.contains(&rc2k_core::mods::stage::key(
                    &def.id,
                    rc2k_core::mods::stage::MENU_PICTURE,
                )),
                has_sections: accepted.keys.contains(&rc2k_core::mods::stage::key(
                    &def.id,
                    rc2k_core::mods::sections::FILE,
                )),
                has_pace_notes: accepted.keys.contains(&rc2k_core::mods::stage::key(
                    &def.id,
                    rc2k_core::race::pace_file::FILE,
                )),
                pictures: stage_pictures(accepted, def, values),
            })
        })
        .map(with_route_length)
        .collect()
}

/// `stage` with the length of its route as its length when its manifest sets none (the page's
/// extension, the fitted class times, the total and the rivals' times follow from it), and with its
/// route's pace against its base's (the fitted class times follow it).
fn with_route_length(mut stage: ModStage) -> ModStage {
    let Some(facts) = road_surfaces::route_of(&stage) else {
        return stage;
    };
    if stage.def.details.length_m.is_none() {
        stage.def.details.length_m = Some(facts.length_m);
        stage.length_from_route = true;
    }
    stage.route_pace = facts.pace;
    stage
}

/// The stages of the mods in force in the menus, in the mods' order and each mod's by name.
pub fn menu_stages() -> Vec<ModStage> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    stages_in(&s.folders, &s.menus, &s.menu_values)
}

/// The stage of a mod in force that `id` names.
pub fn stage(id: &ContentId) -> Option<ModStage> {
    stages().into_iter().find(|s| s.content_id == *id)
}

/// The edit list that stands for `stage`: the lists of the mods in force put together, in the
/// mods' order. `None` where no mod has one.
/// The models and pictures the mods in force add, with the numbers the game gives them while these
/// mods are in force (none while the registry is not set up).
pub fn assets() -> Arc<Assets> {
    state()
        .as_ref()
        .map(|s| s.assets.clone())
        .unwrap_or_default()
}

pub fn edit_list(stage: u32) -> Option<EditList> {
    state().as_ref()?.edits.get(&stage).cloned()
}

/// What the mods in force change in each game stage (ascending): the mods that make its edit list,
/// by name, and a hash of the list put together. What a course builder's reads of the stages
/// include (`rc2k_core::programs::edits`).
pub fn stage_edits() -> Vec<StageEdits> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    s.edits
        .iter()
        .filter_map(|(stage, list)| {
            let ids = s.edit_sources.get(stage)?;
            let text = list.to_text_with(&s.assets).ok()?;
            let mods = ids
                .iter()
                .filter_map(|id| {
                    let place = s.in_force.iter().position(|held| held == id)?;
                    let accepted = accepted_of(&s.folders, id)?;
                    Some((place, accepted.manifest.name.clone()))
                })
                .collect();
            Some(StageEdits {
                stage: *stage,
                mods,
                digest: Digest::of(text.as_bytes()).prefix(16),
            })
        })
        .collect()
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
    /// What its records are kept under.
    pub keys: rc2k_core::mods::record_keys::RecordKeys,
    pub rally: rc2k_core::mods::rally::Rally,
    /// Each stage as it is driven (the six the menus list).
    pub stages: [RallyStage; STAGES],
    /// For a rally whose courses a program builds: each course's stages as they are driven, a
    /// rally of drives' drives in order, a rally with a course program's one course. Empty for any
    /// other rally.
    pub course_stages: Vec<Vec<RallyStage>>,
}

impl ModRally {
    /// The stages the program that builds the rally's course `drive` is given: each stage of the
    /// course with its way (`backwards_all`: the stage set turns every stage from the way the rally
    /// lists it, as the game's second set and the arcade drive its stages).
    pub fn stage_inputs(
        &self,
        drive: usize,
        backwards_all: bool,
    ) -> Vec<rc2k_core::programs::output::StageInput> {
        self.course_stages
            .get(drive)
            .into_iter()
            .flatten()
            .map(|stage| rc2k_core::programs::output::StageInput {
                place: rc2k_core::mods::rally::COURSES[stage.track as usize],
                backwards: backwards_all != (stage.direction == Direction::Reverse),
                mod_stage: stage.mod_stage.as_ref().map(|found| found.def.id.clone()),
            })
            .collect()
    }
}

/// The rallies of the mods in force in the menus, in the mods' order and each mod's rallies by name: the
/// order the stage choice lists them in after the game's six.
pub fn rallies() -> Vec<ModRally> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    rallies_of(&s.folders, &s.menus, &s.menu_values)
}

/// A document of a drive of a rally in force.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveDocumentOf {
    /// The rally the drive is of.
    pub rally: ModRally,
    pub document: rc2k_core::mods::drive_documents::DriveDocument,
}

/// The documents of the drives of the rallies in force in the menus whose course the course
/// builder of mod `program_mod` builds, in the rallies' order. The one source of what a mode of the
/// mod can be opened on.
pub fn drive_documents(program_mod: &str) -> Vec<DriveDocumentOf> {
    let Ok(program_mod) = rc2k_core::mods::id::ModId::new(program_mod) else {
        return Vec::new();
    };
    let mut found: Vec<DriveDocumentOf> = rallies()
        .into_iter()
        .flat_map(|rally| {
            rally
                .rally
                .drive_documents(&rally.id.mod_id, &program_mod)
                .into_iter()
                .map(|document| DriveDocumentOf {
                    rally: rally.clone(),
                    document,
                })
                .collect::<Vec<_>>()
        })
        .collect();
    // Two drives of one document would save over each other's joins: the later is left out, and the
    // player told (once) which two they are.
    let repeats = rc2k_core::mods::drive_documents::repeated(
        found.iter().map(|d| d.document.target.as_str()),
    );
    for &(first, later) in repeats.iter().rev() {
        tell_repeated_document(&found[first], &found[later]);
        found.remove(later);
    }
    found
}

/// Tells (once for the pair, and in the log) that the drive `later` has the document of `first`.
fn tell_repeated_document(first: &DriveDocumentOf, later: &DriveDocumentOf) {
    static TOLD: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    let (a, b) = (first.rally.id.to_string(), later.rally.id.to_string());
    let mut told = TOLD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if told.iter().any(|(x, y)| *x == a && *y == b) {
        return;
    }
    told.push((a.clone(), b.clone()));
    crate::programs::session::notice(&format!(
        "The rallies {a} and {b} have one joins document, {}: the second is left out of the editor. Name one of them apart with `document` in its file.",
        later.document.target
    ));
}

/// Whether the mod changes how the game's own stages and cars play (`play_set`).
fn alters_game(accepted: &Accepted) -> bool {
    rc2k_core::mods::play_set::alters_game_play(accepted.keys.iter().map(String::as_str))
}

/// The mods of `ids` that change the game's own play, with their fingerprints.
fn play_set_of(folders: &[Folder], ids: &[String], values: &Values) -> PlaySet {
    PlaySet::new(
        ids.iter()
            .filter_map(|id| accepted_of(folders, id))
            .filter(|m| alters_game(m))
            .map(|m| (m.manifest.id.clone(), fingerprint_in(m, values)))
            .collect(),
    )
}

/// The mods of `ids` that change the game's own play, each with its race fingerprint: what the
/// records of a rally are mixed with while they are in force.
fn race_set_of(folders: &[Folder], ids: &[String], values: &Values) -> PlaySet {
    PlaySet::new(
        ids.iter()
            .filter_map(|id| accepted_of(folders, id))
            .filter(|m| alters_game(m))
            .map(|m| (m.manifest.id.clone(), race_fingerprint_in(m, values)))
            .collect(),
    )
}

/// The mods in force in the menus that change the game's own play: while there are any, the
/// game's own records are left alone (`saves::game_records`).
pub fn play_set() -> PlaySet {
    let guard = state();
    guard.as_ref().map_or_else(PlaySet::default, |s| {
        play_set_of(&s.folders, &s.menus, &s.menu_values)
    })
}

/// The rallies of the mods `ids`, in order, each with the keys its records are kept under
/// (`rc2k_core::mods::record_keys`). A rally one of whose
/// stages is a stage of a mod that `ids` do not hold in `folders` is no rally here: the mods in
/// force never have one (`choose` leaves such a mod out), but the folders are read again before
/// the mods in force are chosen from them, and what is asked in between is these.
fn rallies_of(folders: &[Folder], ids: &[String], values: &Values) -> Vec<ModRally> {
    let stages = stages_in(folders, ids, values);
    let set = race_set_of(folders, ids, values);
    let parts: Vec<ModParts<'_>> = ids
        .iter()
        .filter_map(|id| accepted_of(folders, id))
        .map(|m| ModParts {
            id: &m.manifest.id,
            pieces: &m.race_pieces,
            settings: values
                .get(m.manifest.id.as_str())
                .map_or(Fingerprint(0), |resolved| {
                    setting_values::fingerprint_with(Fingerprint(0), &m.manifest.settings, resolved)
                }),
            alters_game: alters_game(m),
        })
        .collect();
    let base_of = |id: &ContentId| {
        let made = stages.iter().find(|m| m.content_id == *id)?;
        Some(made.def.base_course)
    };
    ids.iter()
        .filter_map(|id| accepted_of(folders, id))
        .flat_map(|accepted| {
            let (stages, set, parts, base_of) = (&stages, &set, &parts, &base_of);
            accepted.rallies.iter().filter_map(move |rally| {
                let resolve = |stage: &rc2k_core::mods::rally::Stage| {
                    let (track, mod_stage) = match &stage.place {
                        Place::Game { track, .. } => (*track, None),
                        Place::Mod(named) => {
                            let found = stages.iter().find(|m| m.content_id == *named)?;
                            (found.def.base_track, Some(found.clone()))
                        }
                    };
                    Some(RallyStage {
                        track,
                        direction: stage.direction,
                        mod_stage,
                    })
                };
                // The menus' six stages: a rally with a course program of fewer stages repeats
                // its last (only its first is shown).
                let last = rally.stages.len() - 1;
                let own: Vec<RallyStage> =
                    rally.stages.iter().map(&resolve).collect::<Option<_>>()?;
                let course_stages = if rally.drives.is_empty() && rally.course.is_none() {
                    Vec::new()
                } else {
                    rally
                        .stage_lists()
                        .into_iter()
                        .map(|(_, list)| list.iter().map(&resolve).collect::<Option<Vec<_>>>())
                        .collect::<Option<_>>()?
                };
                let whole = set.rally_fingerprint(
                    &accepted.manifest.id,
                    race_fingerprint_in(accepted, values),
                );
                Some(ModRally {
                    id: rally.content_id(&accepted.manifest.id),
                    keys: keys_of(rally, &accepted.manifest.id, whole, parts, base_of),
                    rally: rally.clone(),
                    stages: std::array::from_fn(|n| own[n.min(last)].clone()),
                    course_stages,
                })
            })
        })
        .collect()
}

/// The ids of the assets the cars of the mod `m` (its own, and those it changes) name as their parts:
/// the body, its dented twin and the hull, the pictures, the icon and its mask.
fn car_part_ids(m: &Accepted) -> Vec<String> {
    let mod_id = &m.manifest.id;
    let models = m.cars.iter().map(|p| p.own.as_ref());
    let models = models.chain(m.new_cars.iter().map(|c| c.own.as_ref()));
    let icons = m.cars.iter().map(|p| p.icon.as_ref());
    let icons = icons.chain(m.new_cars.iter().map(|c| c.icon.as_ref()));
    let mut ids: Vec<String> = models
        .flatten()
        .flat_map(|spec| spec.asset_ids(mod_id))
        .collect();
    ids.extend(icons.flatten().flat_map(|spec| spec.asset_ids(mod_id)));
    ids
}

/// Puts the cars of the mods `ids` in force. A change to a car of a mod that is not in force does
/// nothing: the log says so.
fn put_cars_in_force(folders: &[Folder], ids: &[String], assets: &Assets) {
    use rc2k_core::race::car_def::Patched;
    let patches = car_patches_of(folders, ids, assets);
    let added = new_cars_of(folders, ids, assets);
    for p in &patches {
        if let Patched::Added(car) = &p.patch.car
            && !added.iter().any(|a| a.id == *car)
        {
            log(&format!(
                "{}: {} changes the car {car}, which no mod in force adds: it does nothing",
                p.mod_id,
                p.patch.key()
            ));
        }
    }
    crate::race::active_cars::put_in_force(&patches, &added);
}

/// The changes to cars the mods `ids` bring, in the mods' order. A model or an icon that cannot be
/// resolved was refused when the mods were chosen.
fn car_patches_of(
    folders: &[Folder],
    ids: &[String],
    assets: &Assets,
) -> Vec<rc2k_core::race::car_def::ModPatch> {
    ids.iter()
        .filter_map(|id| accepted_of(folders, id))
        .flat_map(|accepted| accepted.cars.iter().map(move |patch| (accepted, patch)))
        .map(|(accepted, patch)| {
            let mod_id = &accepted.manifest.id;
            let own = patch.own.as_ref();
            let icon = patch.icon.as_ref();
            rc2k_core::race::car_def::ModPatch {
                mod_id: mod_id.clone(),
                patch: patch.clone(),
                own: own.and_then(|spec| resolve_own(spec, mod_id, assets).ok()),
                icon: icon.and_then(|spec| resolve_icon(spec, mod_id, assets).ok()),
            }
        })
        .collect()
}

/// The cars the mods `ids` add, in the mods' order: the car numbered `34 + k` is the `k`th.
fn new_cars_iter<'a>(
    folders: &'a [Folder],
    ids: &'a [String],
    assets: &'a Assets,
) -> impl Iterator<Item = rc2k_core::race::car_def::ModCar> + 'a {
    ids.iter()
        .filter_map(|id| accepted_of(folders, id))
        .flat_map(|accepted| accepted.new_cars.iter().map(move |car| (accepted, car)))
        .map(move |(accepted, car)| {
            // A model that cannot be resolved was refused when the mods were chosen.
            let own = car
                .own
                .as_ref()
                .and_then(|spec| resolve_own(spec, &accepted.manifest.id, assets).ok());
            // An icon that cannot be resolved was refused when the mods were chosen.
            let icon = car
                .icon
                .as_ref()
                .and_then(|spec| resolve_icon(spec, &accepted.manifest.id, assets).ok());
            rc2k_core::race::car_def::ModCar {
                id: car.content_id(&accepted.manifest.id),
                car: car.clone(),
                own,
                icon,
            }
        })
}

/// A car's icon pictures with the numbers the mods in force gave them; or the first name no mod in force
/// holds (an icon's pictures are the mod's own).
fn resolve_icon(
    spec: &rc2k_core::race::car_def::IconSpec,
    mod_id: &ModId,
    assets: &Assets,
) -> Result<rc2k_core::race::car_def::IconPictures, String> {
    let number = |key: &str, name: &str| {
        assets
            .picture_number(&format!("{mod_id}/{name}"))
            .ok_or_else(|| {
                format!("{key}: the picture `{name}` is not in a mod in force (assets.toml)")
            })
    };
    Ok(rc2k_core::race::car_def::IconPictures {
        picture: number("icon", &spec.picture)?,
        mask: number("icon_mask", &spec.mask)?,
    })
}

/// A car's `[model]` with the numbers the mods in force gave the assets it names (its body, dented twin
/// and hull from the mod's own models, its pictures from the mod's own or a pack's); or the first name
/// no mod in force holds.
fn resolve_own(
    spec: &rc2k_core::race::car_model::ModelSpec,
    mod_id: &ModId,
    assets: &Assets,
) -> Result<rc2k_core::race::car_model::OwnModel, String> {
    let id = |name: &str| rc2k_core::race::car_model::asset_id(mod_id, name);
    let model = |name: &str| {
        assets.model_kind(&id(name)).ok_or_else(|| {
            format!("model: the model `{name}` is not in a mod in force (assets.toml)")
        })
    };
    let body = model(&spec.body)?;
    let dented = spec.dented.as_deref().map_or(Ok(body), model)?;
    let hull = model(&spec.hull)?;
    let mut pictures = [0u32; rc2k_core::race::car_model::PICTURES];
    for (to, name) in pictures.iter_mut().zip(&spec.pictures) {
        *to = assets.picture_number(&id(name)).ok_or_else(|| {
            format!("model: the picture `{name}` is not in a mod in force (assets.toml)")
        })?;
    }
    Ok(rc2k_core::race::car_model::OwnModel::new(
        spec,
        [body, dented, hull],
        pictures,
    ))
}

fn new_cars_of(
    folders: &[Folder],
    ids: &[String],
    assets: &Assets,
) -> Vec<rc2k_core::race::car_def::ModCar> {
    new_cars_iter(folders, ids, assets).collect()
}

/// How many cars the mods in force in the menus add.
pub fn menu_new_car_count() -> usize {
    let guard = state();
    guard.as_ref().map_or(0, |s| {
        s.menus
            .iter()
            .filter_map(|id| accepted_of(&s.folders, id))
            .map(|m| m.new_cars.len())
            .sum()
    })
}

/// The cars the mods in force in the menus add that `list` takes (`CarList::takes`), as their places
/// among all those (`menu_new_car`).
pub fn menu_new_cars_for(list: CarList) -> Vec<usize> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    s.menus
        .iter()
        .filter_map(|id| accepted_of(&s.folders, id))
        .flat_map(|m| &m.new_cars)
        .enumerate()
        .filter(|(_, car)| {
            crate::game_data::cars_store::class_of(car.model)
                .is_some_and(|class| list.takes(&car.group(class)))
        })
        .map(|(place, _)| place)
        .collect()
}

/// The `place`th car the mods in force in the menus add, in the mods' order: the car numbered
/// `34 + place` (the same as the cars in force when nothing aside is played).
pub fn menu_new_car(place: usize) -> Option<rc2k_core::race::car_def::ModCar> {
    let cars = state().as_mut()?.menu_cars();
    cars.get(place).cloned()
}

/// The car of each player as a switch of the mods keeps it: the id of one a mod adds (its number is
/// another's when the mods before it are others), none for a car of the game.
pub struct PlayerCars(Vec<Option<ContentId>>);

/// The players' cars among those in force now.
pub fn player_cars(o: Owners<'static>) -> PlayerCars {
    let active = crate::race::active_cars::active();
    let id_of = |number: u32| {
        let place = (number as usize).checked_sub(rc2k_core::race::car_def::CARS)?;
        Some(active.added.get(place)?.id.clone())
    };
    PlayerCars(
        o.data
            .slots
            .records
            .iter()
            .map(|record| id_of(record.get().car_number))
            .collect(),
    )
}

/// The players' cars, `kept` before the mods in force were switched, by the numbers they have now;
/// a car that is gone is the game's first, with its class.
pub fn give_cars_back(o: Owners<'static>, kept: &PlayerCars) -> Result<(), Refused> {
    for (record, id) in o.data.slots.records.iter().zip(&kept.0) {
        let Some(id) = id else { continue };
        let number = crate::race::active_cars::active()
            .number_of(id)
            .unwrap_or_default();
        let entry = crate::game_data::cars_store::car_entry(&o.data.cars.table, number)?;
        let car = crate::game_data::cars_store::description(&o.data.cars.table, entry)?;
        record.update(|p| p.take_car(car.car, car.class));
    }
    reset_stale_cars(o)
}

/// A player whose car is one a mod added that is not in force (the mod is switched off or gone,
/// or the options were saved with it) has the game's first car again, with its class.
pub fn reset_stale_cars(o: Owners<'static>) -> Result<(), Refused> {
    reset_cars_past(o, crate::race::active_cars::count() as u32)
}

/// A player whose car is numbered `limit` or more has the game's first car, with its class.
pub fn reset_cars_past(o: Owners<'static>, limit: u32) -> Result<(), Refused> {
    for record in &o.data.slots.records {
        if record.get().car_number < limit {
            continue;
        }
        let first = crate::game_data::cars_store::car_entry(&o.data.cars.table, 0)?;
        let car = crate::game_data::cars_store::description(&o.data.cars.table, first)?;
        record.update(|p| p.take_car(car.car, car.class));
    }
    Ok(())
}

/// How many arcade levels the mods in force in the menus make (`rc2k_core::menu::arcade::mod_levels`):
/// a level for a rally, or for each drive of a rally of drives.
pub fn arcade_level_count() -> usize {
    rc2k_core::menu::arcade::mod_levels(rallies().iter().map(|r| r.rally.drives.len())).len()
}

/// The names of the arcade levels the mods in force make, in the level choice's order: the rally's,
/// and for each drive of a rally of drives the rally's name and the drive's number ("Rally 1").
pub fn arcade_level_names() -> Vec<String> {
    use rc2k_core::menu::arcade::ModLevel;
    let rallies = rallies();
    rc2k_core::menu::arcade::mod_levels(rallies.iter().map(|r| r.rally.drives.len()))
        .into_iter()
        .map(|level| match level {
            ModLevel::Rally(k) => rallies[k].rally.name.clone(),
            ModLevel::Drive { rally, number, .. } => {
                format!("{} {number}", rallies[rally].rally.name)
            }
        })
        .collect()
}

/// The mods' level (from 0) the arcade level choice's mods' item stands for: the one in front on
/// its carousel while the item is highlighted. Kept from one opening of the level choice to the
/// next, as the highlighted item is; the level choice checks it against the levels there are.
static ARCADE_FRONT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The mods' level the level choice's mods' item stands for.
pub fn arcade_front() -> usize {
    ARCADE_FRONT.load(std::sync::atomic::Ordering::Relaxed)
}

/// The level choice's mods' item stands for the mods' level `level`.
pub fn set_arcade_front(level: usize) {
    ARCADE_FRONT.store(level, std::sync::atomic::Ordering::Relaxed);
}

/// The first text id of a rally's name: the rally's place in `rallies()` after it.
pub fn rally_name_id(place: usize) -> u32 {
    rc2k_core::strings::own::MOD_FIRST + place as u32
}

/// Where the names of the arcade's levels are among the mods' texts (`own::MOD_LEVEL_NAME`).
const FIRST_LEVEL_NAME: usize =
    (rc2k_core::strings::own::MOD_LEVEL_NAME - rc2k_core::strings::own::MOD_FIRST) as usize;

/// The text id of the name of stage `n` of the rally at `place` in `rallies()`, a rally of drives.
pub fn drive_name_id(place: usize, n: usize) -> Option<u32> {
    rc2k_core::strings::own::mod_drive_name_id(place, n)
}

/// The name of the mods' level the arcade level choice's mods' item stands for: its rally's, and
/// for a drive of a rally of drives the rally's name and the drive's number in the arcade's order
/// ("Rally 1"). Nothing when the mods make no such level.
fn level_name() -> Vec<u8> {
    use rc2k_core::menu::arcade::ModLevel;
    let rallies = rallies();
    let levels = rc2k_core::menu::arcade::mod_levels(rallies.iter().map(|r| r.rally.drives.len()));
    let name = |k: usize| rallies[k].rally.name.clone();
    let Some(&level) = levels.get(arcade_front()) else {
        return Vec::new();
    };
    let text = match level {
        ModLevel::Rally(k) => name(k),
        ModLevel::Drive { rally, number, .. } => format!("{} {number}", name(rally)),
    };
    text.into_bytes()
}

/// The text of a mod's text id (a rally's, a stage's or a new car's name, or a word of a game
/// screen a program shows, as the game's text is:
/// Windows-1252; a name is ASCII, as `Rally::parse` and `NewCar::parse` demand); nothing for an id
/// no mod gives.
pub fn text(id: u32) -> Vec<u8> {
    use rc2k_core::strings::own::{
        MOD_FIRST, ModCarText, PROGRAM_SCREEN_FIRST, PROGRAM_SCREEN_LAST, mod_car_text_of,
    };
    // The words of the game screen a mod's program shows (its review's items).
    if (PROGRAM_SCREEN_FIRST..=PROGRAM_SCREEN_LAST).contains(&id) {
        return crate::menu::program_screen::item_text(id);
    }
    if let Some((place, text)) = mod_car_text_of(id) {
        let car = menu_new_car(place);
        let ansi = |text: Option<String>| text.map_or_else(Vec::new, |t| letters::bytes_of(&t));
        return match text {
            // The class or the category after the name, as the game's cars have it in theirs.
            ModCarText::Name => car.map_or_else(Vec::new, |c| {
                crate::game_data::cars_store::class_of(c.car.model)
                    .map_or(c.car.name.clone(), |class| {
                        c.car.group(class).mark(&c.car.name)
                    })
                    .into_bytes()
            }),
            // Each line ends its row, as the text of the game's lines do when they are put together.
            ModCarText::DescriptionLine(line) => {
                let mut text = ansi(car.and_then(|c| c.car.description.get(line).cloned()));
                text.push(b'\n');
                text
            }
            ModCarText::SheetWord(word) => {
                ansi(car.and_then(|c| c.car.sheet.text(word).map(str::to_owned)))
            }
        };
    }
    if id == rc2k_core::strings::own::MOD_MADE_RALLY_NAME {
        return crate::programs::made_rally::name_text();
    }
    if let Some((k, n)) = rc2k_core::strings::own::mod_stage_name_place(id) {
        let listed = rallies();
        // The place after the listed rallies is the rally made for a program's race.
        let name = match listed.get(k) {
            Some(r) => r
                .stages
                .get(n)
                .and_then(|s| Some(s.mod_stage.as_ref()?.def.name.clone())),
            None if k == listed.len() => crate::programs::made_rally::stage_name(n),
            None => None,
        };
        return name.map_or_else(Vec::new, |name| letters::bytes_of(&name));
    }
    if let Some((k, n)) = rc2k_core::strings::own::mod_drive_name_place(id) {
        return rallies()
            .get(k)
            .and_then(|r| r.rally.drives.get(n)?.name.clone())
            .map_or_else(Vec::new, String::into_bytes);
    }
    let place = (id - MOD_FIRST) as usize;
    if place == FIRST_LEVEL_NAME {
        return level_name();
    }
    if place > FIRST_LEVEL_NAME {
        return Vec::new();
    }
    rallies()
        .get(place)
        .map_or_else(Vec::new, |r| r.rally.name.clone().into_bytes())
}

/// The text id of `text` of the new car numbered `number` (34 or more): the blank text's for a car
/// past the ids there are (`MOST_MOD_CARS`; the mods' choice lets no such car in).
pub fn car_text_id(number: u32, text: rc2k_core::strings::own::ModCarText) -> u32 {
    (number as usize)
        .checked_sub(rc2k_core::race::car_def::CARS)
        .and_then(|place| rc2k_core::strings::own::mod_car_text_id(place, text))
        .unwrap_or(rc2k_core::strings::own::id::BLANK)
}

/// The list as it is now, for the options file.
pub fn list() -> ModList {
    state()
        .as_ref()
        .map_or_else(ModList::default, |s| s.list.clone())
}

/// Switches the mod at `place` of the list on or off; `apply` makes it so.
pub fn toggle(place: usize) {
    if safe_mode() {
        return;
    }
    if let Some(s) = state().as_mut() {
        s.list = s.list.toggled(place);
    }
}

/// Moves the mod at `place` one place earlier (`later`: later) in the list; `apply` makes it so.
/// The place it is at after (the same when it cannot move).
pub fn move_one(place: usize, later: bool) -> usize {
    if safe_mode() {
        return place;
    }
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

/// Whether the list cannot change now: a replay's or a saved game's mods are in force, or an
/// event is being played (`apply` waits for the end of both).
pub fn changes_wait() -> bool {
    state()
        .as_ref()
        .is_some_and(|s| s.aside.is_some() || s.playing)
}

/// Each mod of the list that passes its checks with the ids of the mods it needs, for the mods
/// page to say which mods a removal switches off.
pub fn needs() -> Vec<(String, Vec<String>)> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    s.list
        .list
        .iter()
        .filter_map(|e| {
            let m = accepted_of(&s.folders, &e.id)?;
            Some((
                e.id.clone(),
                m.manifest
                    .depends
                    .iter()
                    .map(|(id, _)| id.to_string())
                    .collect(),
            ))
        })
        .collect()
}

/// The mods of `ids` switched off in the list and put in force so (a removal's first step).
pub fn switch_off(o: Owners<'static>, ids: &[String]) -> Result<(), Refused> {
    if safe_mode() {
        return Ok(());
    }
    if let Some(s) = state().as_mut() {
        s.list = s.list.switched_off(ids);
    }
    apply(o)
}

/// The mod `id` gone from the list (its files were removed): the folders are read again.
pub fn forget(o: Owners<'static>, id: &str) -> Result<(), Refused> {
    if safe_mode() {
        return Ok(());
    }
    if let Some(s) = state().as_mut() {
        s.list = s.list.without(id);
    }
    rescan(o)
}

/// The mods the list switches on put in force, in the menus: the overlay is swapped and what the
/// changed mods' files were read for is read again (`reload`). Called after the mods page changed
/// the list. Nothing while a replay's or a saved game's mods are in force (the list counts again
/// when they are left, `leave_menus`) or an event is played (`around_event`).
pub fn apply(o: Owners<'static>) -> Result<(), Refused> {
    let chosen = {
        let guard = state();
        let Some(s) = guard.as_ref() else {
            return Ok(());
        };
        if s.aside.is_some() || s.playing {
            return Ok(());
        }
        chosen_by(
            &s.folders,
            &s.list,
            &resolved_values(&s.folders, &s.saved).0,
        )
    };
    put_in_force(Reach::Menus(o), chosen, Changed::default())
}

/// What the page shows of a setting's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// A switch: on or off (the program's words).
    Switch(bool),
    /// A slider's number or a choice's label.
    Text(String),
}

/// A line of a mod's settings page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingRow {
    pub label: String,
    pub shown: Shown,
}

/// The settings of the mod at `place` of the list with the values the player chose, in the order
/// the mod declares them; none for a mod that has none (or is refused or missing).
pub fn settings_of(place: usize) -> Vec<SettingRow> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Vec::new();
    };
    let Some(entry) = s.list.list.get(place) else {
        return Vec::new();
    };
    let Some(m) = accepted_of(&s.folders, &entry.id) else {
        return Vec::new();
    };
    let (resolved, _) = s.saved.resolve(&entry.id, &m.manifest.settings);
    m.manifest
        .settings
        .iter()
        .zip(&resolved)
        .map(|(def, (_, value))| SettingRow {
            label: def.label.clone(),
            shown: match (&def.kind, value) {
                (SettingKind::Switch, Value::Switch(on)) => Shown::Switch(*on),
                _ => Shown::Text(def.shown(value).unwrap_or_default()),
            },
        })
        .collect()
}

/// The values the player chose for the settings of the mod `id`, the defaults for those not
/// chosen; none for a mod that is not read.
pub fn resolved_settings(id: &str) -> Option<Resolved> {
    let guard = state();
    let s = guard.as_ref()?;
    let m = accepted_of(&s.folders, id)?;
    Some(s.saved.resolve(id, &m.manifest.settings).0)
}

/// The settings of the mod `id` as a program's `settings` query tells them: each with the value
/// the player chose. Refused, in words, when the mod's settings are not ones a program is told of.
pub fn setting_records(id: &str) -> Result<Vec<rc2k_program::query::SettingRecord>, String> {
    let guard = state();
    let Some(s) = guard.as_ref() else {
        return Ok(Vec::new());
    };
    let Some(m) = accepted_of(&s.folders, id) else {
        return Ok(Vec::new());
    };
    let (resolved, _) = s.saved.resolve(id, &m.manifest.settings);
    rc2k_core::programs::answers::own_setting_records(&m.manifest.settings, &resolved)
}

/// The setting `index` of the mod at `place` of the list one step up (`up`) or down, kept at
/// once in the player's values; `apply_values` puts it in force. Nothing when the value cannot
/// go further.
pub fn step_setting(place: usize, index: usize, up: bool) {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return;
    };
    let Some(entry) = s.list.list.get(place) else {
        return;
    };
    let Some(m) = accepted_of(&s.folders, &entry.id) else {
        return;
    };
    let Some(def) = m.manifest.settings.get(index) else {
        return;
    };
    let (resolved, _) = s.saved.resolve(&entry.id, &m.manifest.settings);
    let new = def.stepped(&resolved[index].1, up);
    if new == resolved[index].1 {
        return;
    }
    log(&format!("{}: setting {} is {new}", entry.id, def.id));
    let (id, setting) = (entry.id.clone(), def.id.clone());
    s.saved.set(&id, &setting, &new);
    write_saved(&s.saved, &id);
}

/// Every setting of the mod at `place` back to its default, kept at once in the player's values;
/// `apply_values` puts it in force.
pub fn reset_settings(place: usize) {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return;
    };
    let Some(entry) = s.list.list.get(place) else {
        return;
    };
    log(&format!(
        "{}: its settings are back to the defaults",
        entry.id
    ));
    let id = entry.id.clone();
    s.saved.clear_mod(&id);
    write_saved(&s.saved, &id);
}

/// A program's request to give the mod `mod_id`'s own setting `name` the value its number names (a
/// switch's 0 or 1, a slider's number, a choice's place in its list): kept in the player's values
/// like a step on the settings page. Refused, in words: no such mod or setting, a number that is
/// none of the setting's values. `apply_values` puts it in force.
pub fn set_own_setting(mod_id: &str, name: &str, number: i64) -> Result<(), String> {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return Err("no mods are read".to_owned());
    };
    let Some(m) = accepted_of(&s.folders, mod_id) else {
        return Err(format!("the mod {mod_id} is not one that is read"));
    };
    let Some(def) = m.manifest.settings.iter().find(|d| d.id == name) else {
        return Err(format!("the mod {mod_id} has no setting `{name}`"));
    };
    let value = def.value_from_number(number)?;
    let (resolved, _) = s.saved.resolve(mod_id, &m.manifest.settings);
    if resolved.iter().any(|(id, v)| id == name && *v == value) {
        return Ok(());
    }
    log(&format!("{mod_id}: its program sets {name} to {value}"));
    s.saved.set(mod_id, name, &value);
    write_saved(&s.saved, mod_id);
    Ok(())
}

/// How many settings the mod `mod_id` offers (0 for a mod that is not read).
pub fn setting_count(mod_id: &str) -> usize {
    let guard = state();
    guard
        .as_ref()
        .and_then(|s| accepted_of(&s.folders, mod_id))
        .map_or(0, |m| m.manifest.settings.len())
}

/// The values the player chose put in force, in the menus: what the mods whose values changed
/// have files for is read again. Called after the settings page changed a value. Nothing while a
/// replay's or a saved game's mods are in force or an event is played (the values count again
/// when those end).
pub fn apply_values(o: Owners<'static>) -> Result<(), Refused> {
    let (chosen, content, records) = {
        let guard = state();
        let Some(s) = guard.as_ref() else {
            return Ok(());
        };
        if s.aside.is_some() || s.playing {
            return Ok(());
        }
        let values = resolved_values(&s.folders, &s.saved).0;
        let mut content = Changed::default();
        let mut play = false;
        for id in s
            .in_force
            .iter()
            .filter(|id| values.get(*id) != s.values.get(*id))
        {
            if let Some(m) = accepted_of(&s.folders, id) {
                // Only a setting whose values pick files (a variant's folder) changes what the mod
                // has files for; the others are values the rules and programs read when used.
                let (now, before) = (values.get(id), s.values.get(id));
                let picks_files = m.manifest.settings.iter().any(|d| {
                    let of = |v: Option<&Resolved>| {
                        v.and_then(|r| r.iter().find(|(name, _)| *name == d.id))
                            .map(|(_, value)| value.clone())
                    };
                    of(now) != of(before) && m.manifest.variants.iter().any(|v| v.setting == d.id)
                });
                if picks_files {
                    content.areas |= area_bits_of(m);
                }
                play |= m.manifest.settings.iter().any(|d| d.changes_play);
            }
        }
        (chosen_by(&s.folders, &s.list, &values), content, play)
    };
    // The records of the rallies are written while the values are as they were.
    if records && content != Changed::default() {
        crate::saves::mod_records::save(o)?;
    }
    put_in_force(Reach::Menus(o), chosen, content)
}

/// The `mods` folder read again and what the list switches on put in force: for files a mod
/// gained while the program ran (a mod added, or its files changed on disk). Whatever the mods'
/// files were read for is read again, those of a mod whose files are not what they were included.
/// Nothing while a replay's or a saved game's mods are in force or an event is played.
pub fn rescan(o: Owners<'static>) -> Result<(), Refused> {
    // In safe mode the folders are not read, whatever was added to them.
    if safe_mode() {
        return Ok(());
    }
    {
        let guard = state();
        let Some(s) = guard.as_ref() else {
            return Ok(());
        };
        if s.aside.is_some() || s.playing {
            return Ok(());
        }
    }
    let found = scan_folders().unwrap_or_else(|why| {
        log(&format!("no mods: {why}"));
        Vec::new()
    });
    let folders: Vec<Folder> = found
        .into_iter()
        .map(|f| Folder {
            id: f.name,
            under: String::new(),
            result: f.result,
            archive: f.archive,
            edit_lists: f.edit_lists,
        })
        .collect();
    // The records of the rallies are written while their mods are as they were.
    crate::saves::mod_records::save(o)?;
    let (chosen, content) = {
        let mut guard = state();
        let Some(s) = guard.as_mut() else {
            return Ok(());
        };
        let names: Vec<String> = folders.iter().map(|f| f.id.clone()).collect();
        let content = changed_content(&s.folders, &folders);
        s.list = s.list.arranged(&names);
        s.folders = folders;
        s.menu_cars = None;
        let values = resolved_values(&s.folders, &s.saved).0;
        (chosen_by(&s.folders, &s.list, &values), content)
    };
    let put = put_in_force(Reach::Menus(o), chosen, content);
    // A mod whose files changed may have parts left out now (its stage's splits changed).
    for row in rows() {
        tell_left_out(&row);
    }
    // Reading the mods again is the player's way to try a stopped program once more.
    crate::programs::session::retry_stopped();
    put
}

/// What differs between the mods `before` and `after` that are both there (a mod that is only in
/// one is `changed_areas`'): the areas of those whose files are not the same.
fn changed_content(before: &[Folder], after: &[Folder]) -> Changed {
    let mut changed = Changed::default();
    for new in after {
        let (Some(old), Ok(new_mod)) = (accepted_of(before, &new.id), &new.result) else {
            continue;
        };
        let same = old.fingerprint == new_mod.fingerprint
            && old.keys == new_mod.keys
            && old.manifest.version == new_mod.manifest.version;
        if !same {
            changed.areas |= area_bits_of(old) | area_bits_of(new_mod);
            changed.rallies |= !old.rallies.is_empty() || !new_mod.rallies.is_empty();
        }
    }
    changed
}

/// `event` run with the mods in force kept as they are, even if the player changes the list in
/// the options between its races; the list's changes are made when it ends, whether it ends, is
/// left or refuses.
pub fn around_event(
    o: Owners<'static>,
    event: impl FnOnce() -> Result<(), Refused>,
) -> Result<(), Refused> {
    if let Some(s) = state().as_mut() {
        s.playing = true;
    }
    let result = event();
    if let Some(s) = state().as_mut() {
        s.playing = false;
    }
    result.and(apply(o))
}

/// Exactly the mods a replay was `made_with` put in force for its race, whatever the list
/// switches on: the overlay only, as the menus stay as they are; `leave_race` puts the list's
/// back. The caller has seen that `refusal` has nothing to say.
pub fn enter_race(
    made_with: &[ModRecord],
    weigh: rc2k_core::mods::record::Weigh<'_>,
) -> Result<(), Refused> {
    enter(Reach::Race, made_with, weigh, Changed::default())
}

/// The records of `made_with` that `report` switches in.
fn played_with(
    made_with: &[ModRecord],
    report: &rc2k_core::mods::record::Report,
) -> Vec<ModRecord> {
    let ids = report.switch_in();
    made_with
        .iter()
        .filter(|r| ids.contains(&r.id))
        .cloned()
        .collect()
}

/// The mods of a replay `made_with` that are in force while it is played (`enter_race`).
pub fn in_force_for(
    made_with: &[ModRecord],
    weigh: rc2k_core::mods::record::Weigh<'_>,
) -> Vec<ModRecord> {
    played_with(made_with, &report(made_with, weigh))
}

/// Exactly the mods a saved game was `made_with` put in force, the menus included; `leave_menus`
/// puts the list's back. The caller has seen that `refusal` has nothing to say.
pub fn enter_menus(o: Owners<'static>, made_with: &[ModRecord]) -> Result<(), Refused> {
    let every = rc2k_core::mods::record::Weigh::Every;
    enter(Reach::Menus(o), made_with, every, Changed::default())
}

fn enter(
    reach: Reach,
    made_with: &[ModRecord],
    weigh: rc2k_core::mods::record::Weigh<'_>,
    changed: Changed,
) -> Result<(), Refused> {
    let report = report(made_with, weigh);
    if let Some(why) = report.refusal() {
        log(&format!("a set that cannot be put in force: {why}"));
        return Err(crate::errors::BadInput("a set of mods that is not installed").into());
    }
    let ids: Vec<String> = report.switch_in().iter().map(ToString::to_string).collect();
    let chosen = {
        let guard = state();
        let Some(s) = guard.as_ref() else {
            return Ok(());
        };
        // The values it kept are set for it, the player's others stay.
        let own = resolved_values(&s.folders, &s.saved).0;
        let values =
            values_for(&s.folders, &own, &played_with(made_with, &report)).map_err(|why| {
                log(&format!("a set that cannot be put in force: {why}"));
                crate::errors::BadInput("a set of mods whose settings cannot be used")
            })?;
        choose(&s.folders, ids.iter().map(String::as_str), &values)
    };
    put_in_force(reach, chosen, changed)?;
    if let Some(s) = state().as_mut() {
        s.aside = Some(match reach {
            Reach::Menus(_) => Aside::Menus,
            Reach::Race => Aside::Race {
                in_menus: matches!(s.aside, Some(Aside::Menus | Aside::Race { in_menus: true })),
            },
        });
    }
    Ok(())
}

/// The list's mods back in force after `enter_race`; nothing when none was entered.
pub fn leave_race() -> Result<(), Refused> {
    leave(None, Changed::default())
}

/// The list's mods back in force after `enter_menus`; nothing when none was entered.
pub fn leave_menus(o: Owners<'static>) -> Result<(), Refused> {
    leave(Some(o), Changed::default())
}

fn leave(o: Option<Owners<'static>>, changed: Changed) -> Result<(), Refused> {
    let (chosen, reach) = {
        let mut guard = state();
        let Some(s) = guard.as_mut() else {
            return Ok(());
        };
        let reach = match (s.aside, o) {
            (Some(Aside::Menus), Some(o)) => Reach::Menus(o),
            (Some(Aside::Race { .. }), _) => Reach::Race,
            // Entered for the menus and left with no owners, or not entered: nothing to leave.
            _ => return Ok(()),
        };
        // A replay's set entered over a saved game's (or a network game's) gives that set back:
        // the menus were made for it and still are; the list's comes back when it is left too.
        // While a network game's set is in force it is what comes back (the mods the menus are
        // made for); the player's own list comes back when the game ends (`online::end`).
        // During an event the event's set comes back, whatever the list says by now: its changes
        // wait for the event's end (`around_event`).
        let over_menus = s.session.is_some() || s.aside == Some(Aside::Race { in_menus: true });
        if over_menus || (s.playing && matches!(reach, Reach::Race)) {
            s.aside = over_menus.then_some(Aside::Menus);
            let ids = s.menus.iter().map(String::as_str);
            (choose(&s.folders, ids, &s.menu_values), reach)
        } else {
            s.aside = None;
            let values = resolved_values(&s.folders, &s.saved).0;
            (chosen_by(&s.folders, &s.list, &values), reach)
        }
    };
    put_in_force(reach, chosen, changed)
}

/// The mods of `ids` with their areas, for what changed between two sets.
fn with_areas(folders: &[Folder], ids: &[String]) -> Vec<(rc2k_core::mods::id::ModId, u32)> {
    ids.iter()
        .filter_map(|id| accepted_of(folders, id))
        .map(|m| (m.manifest.id.clone(), area_bits_of(m)))
        .collect()
}

/// What a rescan found changed in the mods' files themselves: the areas of the mods whose files
/// are not the same as before, and whether rallies are among them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Changed {
    areas: u32,
    rallies: bool,
}

/// `chosen` in force in the place of the mods in force now: the overlay and the archives swapped,
/// and for `Reach::Menus` the rallies' records kept and made again, and what the changed mods'
/// files were read for read again.
fn put_in_force(reach: Reach, chosen: Chosen, content: Changed) -> Result<(), Refused> {
    let (reloads, records_differ) = {
        let guard = state();
        let Some(s) = guard.as_ref() else {
            return Ok(());
        };
        if chosen.ids == s.in_force
            && chosen.left_out == s.left_out
            && chosen.values == s.values
            && content == Changed::default()
        {
            return Ok(());
        }
        let areas = content.areas
            | changed_areas(
                &with_areas(&s.folders, &s.in_force),
                &with_areas(&s.folders, &chosen.ids),
            );
        let key = |r: &ModRally| (r.id.clone(), r.keys.clone());
        let before: Vec<_> = rallies_of(&s.folders, &s.menus, &s.menu_values)
            .iter()
            .map(key)
            .collect();
        let after: Vec<_> = rallies_of(&s.folders, &chosen.ids, &chosen.values)
            .iter()
            .map(key)
            .collect();
        // The game's own records change hands with the mods that change its play.
        let sets_differ = play_set_of(&s.folders, &s.menus, &s.menu_values)
            != play_set_of(&s.folders, &chosen.ids, &chosen.values);
        (
            Reloads::for_areas(areas),
            content.rallies || before != after || sets_differ,
        )
    };
    let menus = match reach {
        Reach::Menus(o) => Some(o),
        Reach::Race => None,
    };
    // The records of the rallies in force now are written before they are not (a rescan wrote
    // them already, while the folders were as they had been).
    if let Some(o) = menus
        && records_differ
        && content == Changed::default()
    {
        crate::saves::mod_records::save(o)?;
    }
    let cars = menus.map(|o| (o, player_cars(o)));
    let specs = {
        let mut guard = state();
        let Some(s) = guard.as_mut() else {
            return Ok(());
        };
        crate::files::mod_overlay::set(chosen.overlay);
        set_archives(&s.folders, &chosen.ids);
        put_cars_in_force(&s.folders, &chosen.ids, &chosen.assets);
        log(&format!(
            "{} mod(s) in force: {}",
            chosen.ids.len(),
            chosen.ids.join(", ")
        ));
        log_settings(&chosen.ids, &chosen.values);
        log_stages_in_no_rally(&s.folders, &chosen.ids);
        if menus.is_some() {
            s.menus.clone_from(&chosen.ids);
            s.menu_values.clone_from(&chosen.values);
        }
        s.values = chosen.values;
        s.in_force = chosen.ids;
        s.left_out = chosen.left_out;
        s.edits = chosen.edits;
        s.edit_sources = chosen.edit_sources;
        s.assets = chosen.assets;
        // A stage of a mod that is not in force any more cannot be the one selected; one that is
        // is selected again, with the pictures its mod's settings give it now.
        if let Some(selected) = stage_redirect::current() {
            let now = stages_in(&s.folders, &s.in_force, &s.values)
                .into_iter()
                .find(|m| m.content_id == selected.content_id);
            stage_redirect::select(now.as_ref());
        }
        // The list's mods, not a replay's: an interface program is presentation, so a replay is
        // watched with the HUD of the mods the player has on.
        interface_specs(&s.folders, &s.menus, &s.menu_values)
    };
    // The programs of the mods now in force: those of a mod that is gone are dropped with it.
    crate::programs::session::reload(specs);
    if let Some((o, cars)) = cars {
        give_cars_back(o, &cars)?;
        reload::run(o, reloads, records_differ)?;
    }
    Ok(())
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
            under: String::new(),
            id,
            result,
            archive: None,
            edit_lists: Vec::new(),
        })
        .collect();
    let saved = Saved::default();
    let (values, _) = resolved_values(&folders, &saved);
    let chosen = chosen_by(&folders, &list, &values);
    *state() = Some(State {
        folders,
        list,
        saved,
        menu_values: chosen.values.clone(),
        values: chosen.values,
        menus: chosen.ids.clone(),
        in_force: chosen.ids,
        left_out: chosen.left_out,
        aside: None,
        playing: false,
        edits: chosen.edits,
        edit_sources: chosen.edit_sources,
        assets: chosen.assets,
        session: None,
        menu_cars: None,
    });
    ResetOnDrop
}

#[cfg(test)]
pub(crate) mod tests {
    /// Every mod a file keeps weighed, as a saved game's are.
    const EVERY: rc2k_core::mods::record::Weigh<'static> = rc2k_core::mods::record::Weigh::Every;

    use super::*;

    /// The program of a mod a host sent never gets the file of the player's own mod of that id.
    #[test]
    fn a_received_mods_program_has_a_store_apart_from_the_players() {
        let folder = |under: &str| Folder {
            id: "career".to_owned(),
            under: under.to_owned(),
            result: Err("not looked at".to_owned()),
            archive: None,
            edit_lists: Vec::new(),
        };
        let _lock = crate::test_support::test_lock();
        assert!(!program_store(&folder("")).unwrap().is_apart());
        let received = rc2k_core::net::mod_sync::received_folder("192.168.1.2:47624");
        assert!(program_store(&folder(&received)).unwrap().is_apart());
    }

    /// A folder mod's own files are plain files within the size a program may read: a link (made
    /// after the scan) or a file too large is refused before a byte is read.
    #[test]
    fn a_folder_mods_own_file_is_measured_and_a_link_refused() {
        let dir = crate::test_support::scratch_dir("rc2k_own", "place");
        std::fs::create_dir_all(dir.join("programs")).unwrap();
        std::fs::write(dir.join("programs/data"), b"abc").unwrap();
        std::fs::File::create(dir.join("programs/big"))
            .unwrap()
            .set_len(rc2k_core::programs::limits::MAX_FILE_BYTES + 1)
            .unwrap();
        let place = OwnPlace {
            archive: None,
            root: Some(dir.clone()),
        };
        let failed = |key: &str| match place.read(key) {
            Err(OwnError::Failed(why)) => why,
            other => panic!("{key}: {other:?}"),
        };
        assert_eq!(place.read("programs/data"), Ok(b"abc".to_vec()));
        assert!(failed("programs/big").contains("larger"));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.join("programs/data"), dir.join("programs/link"))
                .unwrap();
            assert!(failed("programs/link").contains("plain"));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Only a file the mod does not have is "not there": one that is there and cannot be read
    /// (here: a folder where the file should be, a file under a file, a mods folder that is not
    /// known) fails with its reason, so that no program takes it for an absent file.
    #[test]
    fn an_own_file_that_cannot_be_read_is_not_a_missing_one() {
        let dir = crate::test_support::scratch_dir("rc2k_own", "failed");
        std::fs::create_dir_all(dir.join("programs/joins.toml")).unwrap();
        std::fs::write(dir.join("programs/data"), b"abc").unwrap();
        let place = OwnPlace {
            archive: None,
            root: Some(dir.clone()),
        };
        assert_eq!(place.read("programs/missing"), Err(OwnError::NotThere));
        assert_eq!(place.read("programs/data/under"), Err(OwnError::NotThere));
        assert!(matches!(
            place.read("programs/joins.toml"),
            Err(OwnError::Failed(why)) if why.contains("plain")
        ));
        let unknown = OwnPlace {
            archive: None,
            root: None,
        };
        assert!(matches!(
            unknown.read("programs/data"),
            Err(OwnError::Failed(why)) if why.contains("not known")
        ));
        std::fs::remove_dir_all(dir).unwrap();
    }
    use rc2k_core::mods::assess::{Found, assess};
    use rc2k_core::mods::fingerprint::Fingerprint;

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

    /// The sample mod folder (`RC2K_CONNECTED_SAMPLE`: a course builder program and
    /// its joins file) is a mod the checker takes.
    #[test]
    #[ignore = "needs the sample mod folder (RC2K_CONNECTED_SAMPLE)"]
    fn the_connected_sample_is_accepted_by_the_mod_checker() {
        let folder = std::env::var("RC2K_CONNECTED_SAMPLE").expect("RC2K_CONNECTED_SAMPLE");
        let accepted = scan::assess_picked(std::path::Path::new(&folder), true, 0).unwrap();
        println!("{accepted:?}");
    }

    fn folders() -> Vec<Folder> {
        vec![
            Folder {
                under: String::new(),
                id: "a".into(),
                result: accepted("a", &["files/x.pcx", "files/y.pcx"]),
                archive: None,
                edit_lists: Vec::new(),
            },
            Folder {
                under: String::new(),
                id: "b".into(),
                result: accepted("b", &["files/x.pcx"]),
                archive: None,
                edit_lists: Vec::new(),
            },
            Folder {
                under: String::new(),
                id: "bad".into(),
                result: Err("no manifest".into()),
                archive: None,
                edit_lists: Vec::new(),
            },
        ]
    }

    /// A mod of the folder `id` with the car patch `cars/<stem>.toml` of `text`.
    fn with_car_patch(id: &str, stem: &str, text: &str) -> Folder {
        let manifest =
            format!("id = \"{id}\"\nname = \"Name {id}\"\nversion = \"1.0.0\"\nauthor = \"A\"\n");
        let files = vec![format!("cars/{stem}.toml")];
        let result = assess(
            &Found {
                folder: id,
                archive: false,
                manifest: Ok(&manifest),
                files: &files,
            },
            0,
            &mut |_, _| Ok(text.as_bytes().to_vec()),
        );
        Folder {
            under: String::new(),
            id: id.into(),
            result,
            archive: None,
            edit_lists: Vec::new(),
        }
    }

    const NEW_CAR: &str = "[car]\nname = \"Fast Clone\"\nmodel = 3\n[spec]\nengine_top = 9000\n";

    #[test]
    fn the_new_cars_of_the_mods_in_force_are_numbered_in_the_mods_order() {
        let folders = vec![
            with_car_patch("a", "one", NEW_CAR),
            with_car_patch("b", "two", &NEW_CAR.replace("Fast Clone", "Slow Clone")),
        ];
        let ids = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let cars = new_cars_of(&folders, &ids(&["b", "a"]), &Assets::build(&[]).unwrap());
        let names: Vec<_> = cars.iter().map(|c| c.id.to_string()).collect();
        assert_eq!(names, ["b:two", "a:one"]);
        assert!(new_cars_of(&folders, &[], &Assets::build(&[]).unwrap()).is_empty());
    }

    #[test]
    fn the_car_patches_of_the_mods_in_force_come_in_the_mods_order() {
        let folders = vec![
            with_car_patch("a", "03", "[spec]\nengine_top = 9000\n"),
            with_car_patch("b", "03", "[spec]\nengine_top = 8000\n"),
        ];
        let ids = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let assets = Assets::build(&[]).unwrap();
        let patches = car_patches_of(&folders, &ids(&["b", "a"]), &assets);
        let cars = rc2k_core::race::car_def::cars_with(&patches);
        assert_eq!(patches.len(), 2);
        assert_eq!(cars[3].spec[23], 9000);
        assert!(car_patches_of(&folders, &[], &assets).is_empty());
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
        let chosen = chosen_by(&folders(), &list, &Values::new());
        assert_eq!(chosen.ids, ["b"]);
        let rows = rows_of(&folders(), &list, &chosen.ids, &chosen.left_out);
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
    fn a_later_mod_that_changes_what_an_earlier_one_does_is_left_out_and_comes_back_with_the_earlier_one_off()
     {
        let mut found = folders();
        let key = "srclvls/level41/cdat00c.edit.toml";
        found[0].result = accepted("a", &[key]);
        found[0].edit_lists = vec![list_text(41, &[1, 2])];
        found[1].result = accepted("b", &[key]);
        found[1].edit_lists = vec![list_text(41, &[2, 3])];
        // Both switched on, `a` first.
        let both = ["a", "b"];
        let chosen = choose(&found, both, &Values::new());
        assert_eq!(chosen.ids, ["a"]);
        let (id, why) = &chosen.left_out[0];
        assert_eq!(id, "b");
        assert!(why.contains("face 2") && why.contains("mod a"), "{why}");
        assert_eq!(
            chosen.edits[&41]
                .removed
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            [1, 2]
        );
        // The page shows it.
        let list = ModList {
            list: both
                .iter()
                .map(|id| rc2k_core::mods::settings::Entry {
                    id: (*id).into(),
                    enabled: true,
                })
                .collect(),
        };
        let rows = rows_of(&found, &list, &chosen.ids, &chosen.left_out);
        assert!(matches!(&rows[1].status, Status::Refused(w) if w.contains("face 2")));
        // With `a` off, `b` is in force with its own list: nothing was refused for good.
        let alone = choose(&found, ["b"], &Values::new());
        assert_eq!(alone.ids, ["b"]);
        assert!(alone.left_out.is_empty());
        assert_eq!(
            alone.edits[&41].removed.keys().copied().collect::<Vec<_>>(),
            [2, 3]
        );
        // The mods whose lists make a stage's are known, for the line that names them.
        assert_eq!(chosen.edit_sources[&41], ["a"]);
        assert_eq!(alone.edit_sources[&41], ["b"]);
    }

    #[test]
    fn a_later_mod_that_gives_a_stage_sections_an_earlier_one_gave_is_left_out() {
        // The sections' files are checked as files when a mod is read; here only their keys matter.
        let giving = |id: &str, stage: u32| {
            let mut m = accepted(id, &["files/a/tx0001.pcx"]).unwrap();
            m.keys = vec![rc2k_core::mods::sections::edit_key(stage, "sections.toml")];
            Ok(m)
        };
        let mut found = folders();
        found[0].result = giving("a", 41);
        found[1].result = giving("b", 41);
        let chosen = choose(&found, ["a", "b"], &Values::new());
        assert_eq!(chosen.ids, ["a"]);
        let (id, why) = &chosen.left_out[0];
        assert_eq!(id, "b");
        assert!(why.contains("stage 41") && why.contains("mod a"), "{why}");
        // Sections of different stages go together.
        found[1].result = giving("b", 42);
        let chosen = choose(&found, ["a", "b"], &Values::new());
        assert_eq!(chosen.ids, ["a", "b"]);
        assert_eq!(
            edit_sections_stages(found[1].result.as_ref().unwrap()),
            [42]
        );
    }

    #[test]
    fn a_mod_whose_files_changed_is_found_changed_by_a_rescan() {
        let make = |files: &[&str], fingerprint: u64| {
            let mut m = accepted("a", files).unwrap();
            m.fingerprint = Fingerprint(fingerprint);
            m.holds = vec![(rc2k_core::mods::fingerprint::Area::Courses, 1)];
            vec![Folder {
                under: String::new(),
                id: "a".into(),
                result: Ok(m),
                archive: None,
                edit_lists: Vec::new(),
            }]
        };
        let before = make(&["srclvls/level05/cdat00c"], 1);
        assert_eq!(
            changed_content(&before, &make(&["srclvls/level05/cdat00c"], 1)),
            Changed::default()
        );
        // A saved stage changes the fingerprint (and the files); the areas of the mod are read again.
        let after = make(&["srclvls/level05/cdat00c", "srclvls/level06/cdat00c"], 2);
        let changed = changed_content(&before, &after);
        assert_eq!(
            changed.areas,
            rc2k_core::mods::fingerprint::Area::Courses.bit()
        );
        assert!(!changed.rallies);
        // A mod that was not there is for `changed_areas`, not this.
        assert_eq!(changed_content(&[], &after), Changed::default());
    }

    #[test]
    fn the_first_mod_of_the_list_holds_a_shared_file() {
        let list = ModList::default()
            .arranged(&["a".to_owned(), "b".to_owned()])
            .toggled(0)
            .toggled(1)
            .moved_earlier(1);
        let Chosen { overlay, ids, .. } = chosen_by(&folders(), &list, &Values::new());
        assert_eq!(ids, ["b", "a"]);
        assert_eq!(overlay.holder(b"files\\x.pcx").unwrap().as_str(), "b");
        assert_eq!(overlay.holder(b"files\\y.pcx").unwrap().as_str(), "a");
    }

    #[test]
    fn a_change_of_the_list_waits_for_apply() {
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

    #[test]
    fn a_replay_is_played_with_exactly_its_own_mods_and_the_list_comes_back() {
        let _lock = crate::test_support::test_lock();
        let ids: Vec<String> = ["a", "b"].iter().map(|s| (*s).to_owned()).collect();
        let folders = vec![
            ("a".to_owned(), accepted("a", &["srclvls/level05/cdat00c"])),
            ("b".to_owned(), accepted("b", &["files/y.pcx"])),
        ];
        // `a` is on, `b` off.
        let list = ModList::default().arranged(&ids).toggled(0);
        let _reset = set_state_for_test(folders, list);
        let in_force = || -> Vec<String> { records().iter().map(|r| r.id.to_string()).collect() };
        assert_eq!(in_force(), ["a"]);
        // A replay made with no mod: none of the list's mods are in force for it.
        enter_race(&[], EVERY).unwrap();
        assert!(in_force().is_empty());
        leave_race().unwrap();
        assert_eq!(in_force(), ["a"]);
        // A replay made with `b` (looks only): `b` is switched in though it is off, `a` is out.
        let b = installed()
            .into_iter()
            .find(|r| r.id.as_str() == "b")
            .unwrap();
        assert_eq!(
            refusal(
                std::slice::from_ref(&b),
                EVERY,
                rc2k_core::mods::record::REPLAY
            ),
            None
        );
        enter_race(std::slice::from_ref(&b), EVERY).unwrap();
        assert_eq!(in_force(), ["b"]);
        leave_race().unwrap();
        assert_eq!(in_force(), ["a"]);
        // Leaving with nothing entered changes nothing.
        leave_race().unwrap();
        assert_eq!(in_force(), ["a"]);
    }

    /// A replay watched in a loaded championship (the saved game's set in force for the menus)
    /// gives that set back when it is left, and leaves the menus' leaving to the load screen: the
    /// list's mods, their menus and interface programs, come back with it.
    #[test]
    fn a_replay_watched_over_a_saved_games_set_gives_that_set_back() {
        let _lock = crate::test_support::test_lock();
        let ids: Vec<String> = ["a", "b"].iter().map(|s| (*s).to_owned()).collect();
        let folders = vec![
            ("a".to_owned(), accepted("a", &["srclvls/level05/cdat00c"])),
            ("b".to_owned(), accepted("b", &["files/y.pcx"])),
        ];
        // `a` is on, `b` off.
        let list = ModList::default().arranged(&ids).toggled(0);
        let _reset = set_state_for_test(folders, list);
        let in_force = || -> Vec<String> { records().iter().map(|r| r.id.to_string()).collect() };
        let aside = || state().as_ref().unwrap().aside;
        let menus = || state().as_ref().unwrap().menus.clone();
        // A saved game made with `b` in force, the menus included, as `enter_menus` leaves it (its
        // reading again needs the game's files, which a test has not).
        {
            let mut guard = state();
            let s = guard.as_mut().unwrap();
            let chosen = choose(&s.folders, ["b"], &s.values);
            s.in_force.clone_from(&chosen.ids);
            s.menus = chosen.ids;
            s.aside = Some(Aside::Menus);
        }
        assert_eq!(in_force(), ["b"]);
        // The race's replay, made with no mod, and the viewer left.
        enter_race(&[], EVERY).unwrap();
        assert!(in_force().is_empty());
        assert_eq!(aside(), Some(Aside::Race { in_menus: true }));
        leave_race().unwrap();
        assert_eq!(in_force(), ["b"]);
        assert_eq!(menus(), ["b"]);
        // Leaving the load screen still has the saved game's set to take away.
        assert_eq!(aside(), Some(Aside::Menus));
        // A replay watched from the list's set alone gives the list back, nothing left aside.
        {
            let mut guard = state();
            let s = guard.as_mut().unwrap();
            s.aside = None;
        }
        enter_race(&[], EVERY).unwrap();
        assert_eq!(aside(), Some(Aside::Race { in_menus: false }));
        leave_race().unwrap();
        assert_eq!(in_force(), ["a"]);
        assert_eq!(aside(), None);
    }

    /// The replay of a race saved between the races of an event: the event goes on with the mods it
    /// began with, also when the player changed the list meanwhile (`around_event` makes that change
    /// at its end).
    #[test]
    fn a_replay_opened_during_an_event_gives_the_events_set_back() {
        let _lock = crate::test_support::test_lock();
        let ids: Vec<String> = ["a", "b"].iter().map(|s| (*s).to_owned()).collect();
        let folders = vec![
            ("a".to_owned(), accepted("a", &["srclvls/level05/cdat00c"])),
            ("b".to_owned(), accepted("b", &["files/y.pcx"])),
        ];
        // Both are on.
        let list = ModList::default().arranged(&ids).toggled(0).toggled(1);
        let _reset = set_state_for_test(folders, list);
        let in_force = || -> Vec<String> { records().iter().map(|r| r.id.to_string()).collect() };
        {
            let mut guard = state();
            let s = guard.as_mut().unwrap();
            s.menus.clone_from(&s.in_force);
            s.menu_values.clone_from(&s.values);
            s.playing = true;
        }
        let events = in_force();
        assert_eq!(events.len(), 2);
        let a = installed()
            .into_iter()
            .find(|r| r.id.as_str() == "a")
            .unwrap();
        for list_changes in [false, true] {
            if list_changes {
                let mut guard = state();
                let s = guard.as_mut().unwrap();
                s.list = s.list.toggled(1);
            }
            enter_race(std::slice::from_ref(&a), EVERY).unwrap();
            assert_eq!(in_force(), ["a"]);
            leave_race().unwrap();
            assert_eq!(in_force(), events, "the list changed: {list_changes}");
            assert_eq!(state().as_ref().unwrap().aside, None);
        }
    }

    #[test]
    fn a_replay_that_needs_a_mod_not_installed_or_changed_is_refused_by_name() {
        let _lock = crate::test_support::test_lock();
        let _reset = set_state_for_test(
            vec![("a".to_owned(), accepted("a", &["srclvls/level05/cdat00c"]))],
            ModList::default().arranged(&["a".to_owned()]),
        );
        let mut gone = installed().remove(0);
        gone.id = rc2k_core::mods::id::ModId::new("gone").unwrap();
        gone.areas = ModRecord::area_bits([rc2k_core::mods::fingerprint::Area::Courses]);
        assert!(
            refusal(&[gone.clone()], EVERY, rc2k_core::mods::record::REPLAY)
                .unwrap()
                .contains("`gone`")
        );
        assert!(enter_race(&[gone], EVERY).is_err());
        let mut changed = installed().remove(0);
        changed.fingerprint = Fingerprint(changed.fingerprint.0 ^ 1);
        assert!(
            refusal(&[changed], EVERY, rc2k_core::mods::record::REPLAY)
                .unwrap()
                .contains("`a`")
        );
    }

    #[test]
    fn mods_past_the_rallies_the_game_has_room_for_are_left_out_with_the_reason() {
        use rc2k_core::mods::rally::Rally;
        let id = rc2k_core::mods::id::ModId::new("big").unwrap();
        let text = format!("name = \"R\"\n{}", "[[stage]]\ncourse = 75\n".repeat(6));
        let one = Rally::parse(&id, "r", &text).unwrap();
        let mut big = accepted("big", &["files/x.pcx"]).unwrap();
        big.rallies = vec![one; rc2k_core::mods::switch::MOST_RALLIES];
        let small = {
            let mut m = accepted("small", &["files/y.pcx"]).unwrap();
            m.rallies = big.rallies[..1].to_vec();
            m
        };
        let folders = vec![
            Folder {
                under: String::new(),
                id: "big".into(),
                result: Ok(big),
                archive: None,
                edit_lists: Vec::new(),
            },
            Folder {
                under: String::new(),
                id: "small".into(),
                result: Ok(small),
                archive: None,
                edit_lists: Vec::new(),
            },
        ];
        let chosen = choose(&folders, ["big", "small"], &Values::new());
        assert_eq!(chosen.ids, ["big"]);
        assert_eq!(chosen.left_out.len(), 1);
        assert_eq!(chosen.left_out[0].0, "small");
        let room = rc2k_core::mods::switch::MOST_RALLIES.to_string();
        assert!(chosen.left_out[0].1.contains(&room));
    }

    /// A rally that names a stage of a mod the given mods do not hold is left out, not a panic:
    /// the folders are read again before the mods in force are chosen from them.
    #[test]
    fn a_rally_whose_stage_is_not_among_the_mods_is_no_rally() {
        use rc2k_core::mods::id::{ContentId, ModId};
        use rc2k_core::mods::rally::Rally;
        let id = ModId::new("a").unwrap();
        let text = format!("name = \"R\"\n{}", "[[stage]]\ncourse = 75\n".repeat(6));
        let whole = Rally::parse(&id, "whole", &text).unwrap();
        let mut lacking = Rally::parse(&id, "lacking", &text).unwrap();
        lacking.stages[2].place =
            Place::Mod(ContentId::new(ModId::new("b").unwrap(), "gone").unwrap());
        let mut a = accepted("a", &["files/x.pcx"]).unwrap();
        a.rallies = vec![lacking, whole];
        let folders = vec![Folder {
            under: String::new(),
            id: "a".into(),
            result: Ok(a),
            archive: None,
            edit_lists: Vec::new(),
        }];
        let rallies = rallies_of(&folders, &["a".to_owned()], &Values::new());
        let ids: Vec<String> = rallies.iter().map(|r| r.id.to_string()).collect();
        assert_eq!(ids, ["a:whole"]);
    }

    /// A mod `id` with a switch `night` (and, with `play`, a slider `grip` that changes play: a
    /// rally of the mod reads it), whose pictures `files/x.pcx` has a variant in `v/night/`.
    fn with_settings(id: &str, play: bool) -> Folder {
        let play_setting = if play {
            "[[settings]]\nid = \"grip\"\nlabel = \"Grip\"\nkind = \"slider\"\nmin = 0\nmax = 10\ndefault = 5\n"
        } else {
            ""
        };
        let manifest = format!(
            "id = \"{id}\"\nname = \"Name {id}\"\nversion = \"1.0.0\"\nauthor = \"A\"\n\
             [[settings]]\nid = \"night\"\nlabel = \"Night\"\nkind = \"switch\"\ndefault = false\n{play_setting}\
             [[files_if]]\nsetting = \"night\"\nvalue = true\nfolder = \"v/night\"\n"
        );
        let mut files = vec!["files/x.pcx".to_owned(), "v/night/files/x.pcx".to_owned()];
        let rally = "name = \"R\"\n[course]\nprogram = \"other:course_builder\"\n\
                     [course.args]\ngrip = \"@grip\"\n[[stage]]\ncourse = 41\n[[stage]]\ncourse = 42\n";
        if play {
            files.push("rallies/r.toml".to_owned());
        }
        let result = assess(
            &Found {
                folder: id,
                archive: false,
                manifest: Ok(&manifest),
                files: &files,
            },
            0,
            &mut |path, _| {
                if path == "rallies/r.toml" {
                    return Ok(rally.as_bytes().to_vec());
                }
                let mut head = vec![0u8; 0x80];
                (head[0], head[3], head[0x41]) = (0x0A, 8, 1);
                Ok(head)
            },
        );
        Folder {
            under: String::new(),
            id: id.into(),
            result,
            archive: None,
            edit_lists: Vec::new(),
        }
    }

    #[test]
    fn the_files_of_a_variant_are_looked_at_while_its_setting_has_the_value() {
        let found = vec![with_settings("m", false)];
        let mut saved = Saved::default();
        let moved = |saved: &Saved| {
            let (values, notes) = resolved_values(&found, saved);
            assert!(notes.is_empty(), "{notes:?}");
            choose(&found, ["m"], &values)
                .overlay
                .moved(b"files\\x.pcx")
                .unwrap()
        };
        assert_eq!(moved(&saved), b"mods\\m\\files\\x.pcx");
        saved.set("m", "night", &Value::Switch(true));
        assert_eq!(moved(&saved), b"mods\\m\\v\\night\\files\\x.pcx");
    }

    #[test]
    fn the_records_keep_the_values_that_change_play_and_the_fingerprint_the_files() {
        let found = vec![with_settings("m", true)];
        let m = accepted_of(&found, "m").unwrap();
        let (values, _) = resolved_values(&found, &Saved::default());
        let record = record_of(m, &values);
        assert_eq!(record.settings, [("grip".to_owned(), "5".to_owned())]);
        assert_eq!(record.fingerprint, m.fingerprint);
        assert!(record.changes_play());
        // Other values keep their records apart.
        let mut saved = Saved::default();
        saved.set("m", "grip", &Value::Number(7));
        let (other, _) = resolved_values(&found, &saved);
        assert_ne!(fingerprint_in(m, &values), fingerprint_in(m, &other));
        assert_eq!(record_of(m, &other).fingerprint, record.fingerprint);
        // A mod without settings that change play is as it was.
        let plain = vec![with_settings("p", false)];
        let (pv, _) = resolved_values(&plain, &Saved::default());
        let p = accepted_of(&plain, "p").unwrap();
        assert_eq!(fingerprint_in(p, &pv), p.fingerprint);
        assert!(record_of(p, &pv).settings.is_empty());
    }

    #[test]
    fn a_replays_values_are_set_for_it_and_one_that_cannot_be_used_is_said() {
        let found = vec![with_settings("m", true)];
        let (here, _) = resolved_values(&found, &Saved::default());
        let mut record = record_of(accepted_of(&found, "m").unwrap(), &here);
        record.settings = vec![("grip".into(), "9".into())];
        let used = values_for(&found, &here, std::slice::from_ref(&record)).unwrap();
        assert_eq!(used["m"][1].1, Value::Number(9));
        assert_eq!(here["m"][1].1, Value::Number(5));
        record.settings = vec![("grip".into(), "11".into())];
        let why = values_for(&found, &here, std::slice::from_ref(&record)).unwrap_err();
        assert!(why.contains("`m`") && why.contains("grip"), "{why}");
        // A record that kept none (a mod made before it had settings) leaves the values as they are:
        // its fingerprint, which holds the declarations, tells the two apart.
        record.settings = Vec::new();
        assert_eq!(values_for(&found, &here, &[record]).unwrap(), here);
    }

    #[test]
    fn the_rows_say_how_many_settings_a_mod_offers() {
        let found = vec![
            with_settings("m", true),
            Folder {
                under: String::new(),
                id: "p".into(),
                result: accepted("p", &["files/x.pcx"]),
                archive: None,
                edit_lists: Vec::new(),
            },
        ];
        let list = ModList::default().arranged(&["m".to_owned(), "p".to_owned()]);
        let rows = rows_of(&found, &list, &[], &[]);
        assert_eq!((rows[0].settings, rows[1].settings), (2, 0));
    }

    #[test]
    fn a_stages_pictures_come_from_the_variant_in_force() {
        let mut m = with_settings("m", false).result.unwrap();
        m.stages = vec![
            rc2k_core::mods::stage::StageDef::parse(
                &"m".parse().unwrap(),
                "flat",
                "name = \"Flat\"\nbase = 41\n",
            )
            .unwrap(),
        ];
        m.variant_files = vec![rc2k_core::mods::assess::VariantFile {
            variant: 0,
            key: "stages/flat/tx0902.pcx".into(),
        }];
        let def = m.stages[0].clone();
        let off = Values::from([(
            "m".to_owned(),
            vec![("night".to_owned(), Value::Switch(false))],
        )]);
        let on = Values::from([(
            "m".to_owned(),
            vec![("night".to_owned(), Value::Switch(true))],
        )]);
        assert!(stage_pictures(&m, &def, &off).is_empty());
        assert_eq!(
            stage_pictures(&m, &def, &on),
            [("tx0902.pcx".to_owned(), "v/night/stages/flat".to_owned())]
        );
    }
}
