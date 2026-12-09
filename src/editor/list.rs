//! The editor's stage list: every stage the editor opens, shown at once on the replay slots'
//! screen (the screen, its pages, keys, pad and mouse are the replays' own), one name to a slot.
//! While the list is up the screen's name table and title hold the stages, put back after.

use crate::errors::{BadInput, Refused};
use crate::menu::name_lists::NAME_LEN;
use crate::owners::Owners;
use crate::race::replay::{LISTED, SLOT_NONE, SLOTS};
use crate::strings::append_string_by_id::{own_text, push_string};
use rc2k_core::mods::rally::COURSES;
use rc2k_core::stage_edit::list::{game_label, mod_label};
use rc2k_core::strings::own::id;

/// The names a slot's page shows (twenty to a page).
const PER_PAGE: usize = 20;

/// A stage of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// One of the game's stages, by course number.
    Game(u32),
    /// The place of a stage among the mods' (`mods::stages`).
    Mod(usize),
    /// A new stage of a mod.
    New,
    /// A target of a mod's editor mode (`mode_targets`), by its place in that list.
    Mode(usize),
}

/// A target a mod's editor mode can be opened on: a document the mod keeps for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeTarget {
    pub mod_id: String,
    pub mode: String,
    pub target: String,
    /// What the list shows.
    pub label: String,
}

/// The targets of the mods' modes that build a course of their own, found as the files of their
/// documents in the mods that are folders (a mod in an archive has its targets in its own menus).
pub fn mode_targets(o: Owners<'static>) -> Vec<ModeTarget> {
    let Ok(root) = super::save::mods_root() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (mod_id, spec) in crate::programs::session::editor_modes(o) {
        let Some(template) = spec.documents.first().map(|d| d.template.as_str()) else {
            continue;
        };
        if spec.course_handler == 0 {
            continue;
        }
        let mut path = root.join(&mod_id);
        let Some((folder, file)) = template.rsplit_once('/') else {
            continue;
        };
        path.extend(folder.split('/'));
        for target in targets_in(&path, file) {
            // A name the document path takes for a target.
            if rc2k_core::programs::editor::registration::document_path(template, &target).is_ok() {
                found.push(ModeTarget {
                    label: format!("{target} - {}", spec.label),
                    mod_id: mod_id.clone(),
                    mode: spec.id.clone(),
                    target,
                });
            }
        }
    }
    found
}

/// The targets named by the files of `folder` that fit `file`, a file name with `{target}` in it.
fn targets_in(folder: &std::path::Path, file: &str) -> Vec<String> {
    let Some((before, after)) = file.split_once("{target}") else {
        return Vec::new();
    };
    let Ok(read) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = read
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|name| {
            name.strip_prefix(before)?
                .strip_suffix(after)
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
        })
        .collect();
    names.sort();
    names
}

/// What the list shows for the stage the player took last: its page.
fn page_of(all: &[Choice], last: Choice) -> u32 {
    all.iter()
        .position(|&c| c == last)
        .map_or(0, |at| (at / PER_PAGE) as u32)
}

/// The text of string `string`.
fn game_text(o: Owners<'static>, string: u32) -> Result<Vec<u8>, BadInput> {
    let mut text = Vec::new();
    push_string(o.string_owners(), &mut text, string)?;
    Ok(text)
}

/// The game's stage `course`: its number and name.
pub(super) fn game_name(o: Owners<'static>, course: u32) -> Result<Vec<u8>, BadInput> {
    use crate::records::stages_store::TrackField;
    let not_found =
        BadInput("a course of the editor's list that is in no track of the stage tables");
    let track = rc2k_core::mods::rally::track_of_course(course).ok_or(not_found)?;
    let stages = o.system.records().stage_tables();
    let entry = stages
        .trak_pak
        .tracks
        .get(track as usize)
        .ok_or(not_found)?;
    let name = game_text(o, entry.get(TrackField::Name))?;
    Ok(game_label(course, &name))
}

/// The list, in order: the game's stages the program found, the mods' stages, a new one.
fn choices(present: impl Fn(u32) -> bool, targets: usize) -> Vec<Choice> {
    COURSES
        .iter()
        .copied()
        .filter(|&course| present(course))
        .map(Choice::Game)
        .chain((0..crate::mods::stages().len()).map(Choice::Mod))
        .chain((0..targets).map(Choice::Mode))
        .chain(std::iter::once(Choice::New))
        .collect()
}

/// The slot names of `all`.
fn names(
    o: Owners<'static>,
    all: &[Choice],
    targets: &[ModeTarget],
) -> Result<Vec<Vec<u8>>, BadInput> {
    let mods = crate::mods::stages();
    all.iter()
        .map(|&choice| {
            Ok(match choice {
                Choice::Game(course) => game_name(o, course)?,
                Choice::Mod(k) => {
                    let stage = mods
                        .get(k)
                        .ok_or(BadInput("a mod's stage that has gone from the list"))?;
                    mod_label(
                        &crate::files::ansi_bytes(&stage.def.name),
                        &crate::files::ansi_bytes(&stage.content_id.mod_id.to_string()),
                    )
                }
                Choice::Mode(k) => {
                    let target = targets
                        .get(k)
                        .ok_or(BadInput("a mode's target that has gone from the list"))?;
                    crate::files::ansi_bytes(&target.label)
                }
                Choice::New => own_text(o.strings, id::STAGE_LIST_NEW),
            })
        })
        .collect()
}

/// The stage chosen from the list (`present` says which of the game's courses the program has), or
/// `None` when the player left it; the list opens on the page of `last`.
pub fn pick(
    o: Owners<'static>,
    present: impl Fn(u32) -> bool,
    last: Choice,
) -> Result<Option<Choice>, Refused> {
    let targets = mode_targets(o);
    let all = choices(present, targets.len());
    if all.len() > SLOTS {
        return Err(BadInput("more stages than the list has slots").into());
    }
    let shown = names(o, &all, &targets)?;
    let replays = o.race.shared.replays();
    let labels = &o.menus.tables.menus.labels.load_replay_labels;
    let pages = &o.menus.tables.pages;
    // What the replays' screen holds, put back whatever the list ends in.
    let held = (
        replays.names.read(),
        replays.kinds.read(),
        labels.get(),
        pages.read().replay_page,
    );
    let mut table = [0u8; LISTED * NAME_LEN];
    for (slot, name) in shown.iter().enumerate() {
        // A slot holds a name and its closing zero.
        let len = name.len().min(NAME_LEN - 1);
        table[slot * NAME_LEN..][..len].copy_from_slice(&name[..len]);
    }
    replays.names.write(&table);
    replays.kinds.write(&[SLOT_NONE; LISTED]);
    labels.set(crate::menu::menus_store::LabelData {
        string: id::STAGE_LIST_TITLE,
        ..held.2
    });
    pages.write().replay_page = page_of(&all, last);
    crate::screens::best_scores::set_list_pages(Some(all.len().div_ceil(PER_PAGE) as u32));
    let slot = crate::menu::replay_slot_loop::replay_slot_loop(o, false);
    crate::screens::best_scores::set_list_pages(None);
    replays.names.write(&held.0);
    replays.kinds.write(&held.1);
    labels.set(held.2);
    pages.write().replay_page = held.3;
    Ok(slot?.and_then(|slot| all.get(slot as usize).copied()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_opens_on_the_page_of_the_last_stage() {
        let all: Vec<Choice> = (0..45).map(Choice::Mod).collect();
        assert_eq!(page_of(&all, Choice::Mod(0)), 0);
        assert_eq!(page_of(&all, Choice::Mod(19)), 0);
        assert_eq!(page_of(&all, Choice::Mod(20)), 1);
        assert_eq!(page_of(&all, Choice::Mod(44)), 2);
        assert_eq!(page_of(&all, Choice::New), 0);
    }
}
