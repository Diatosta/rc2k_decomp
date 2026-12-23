//! The editor's stage list: every stage the editor opens, shown at once on the replay slots'
//! screen (the screen, its pages, keys, pad and mouse are the replays' own), one name to a slot.
//! While the list is up the screen's name table and title hold the stages, put back after.

use crate::errors::{BadInput, Refused};
use crate::menu::name_lists::NAME_LEN;
use crate::owners::Owners;
use crate::race::replay::{LISTED, SLOT_NONE, SLOTS};
use crate::strings::append_string_by_id::{own_text, push_string};
use rc2k_core::mods::rally::COURSES;
use rc2k_core::stage_edit::list::{game_label, mod_label, opening_place, repair_label};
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
    /// The place of a stage among those of refused mods that can be put right
    /// (`mods::repair::all_offered`).
    Repair(usize),
    /// A new stage of a mod.
    New,
    /// A target of a mod's editor mode (`mode_targets`), by its place in that list.
    Mode(usize),
}

/// A target a mod's editor mode can be opened on: the document of a drive of a rally in force.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeTarget {
    pub mod_id: String,
    pub mode: String,
    pub target: String,
    /// What the list shows.
    pub label: String,
}

/// The targets of the mods' modes that build a course of their own: the documents of the drives
/// of the rallies in force whose course the mode's mod builds (`mods::drive_documents`), whether
/// the player has saved anything in them yet or not.
pub fn mode_targets(o: Owners<'static>) -> Vec<ModeTarget> {
    let mut found = Vec::new();
    for (mod_id, spec) in crate::programs::session::editor_modes(o) {
        if !spec.course.is_built() {
            continue;
        }
        for drive in crate::mods::drive_documents(&mod_id) {
            let target = drive.document.target;
            // A name the document path takes for a target.
            let fits = spec.documents.first().is_none_or(|d| {
                rc2k_core::programs::editor::registration::document_path(&d.template, &target)
                    .is_ok()
            });
            if fits {
                found.push(ModeTarget {
                    label: rc2k_core::stage_edit::list::target_label(
                        &drive.document.title,
                        &spec.label,
                    ),
                    mod_id: mod_id.clone(),
                    mode: spec.id.clone(),
                    target,
                });
            }
        }
    }
    found
}

/// Where the list opens for the stage the player took last: its page and highlighted item.
fn place_of(all: &[Choice], last: Choice) -> (u32, u32) {
    opening_place(all.iter().position(|&c| c == last), PER_PAGE)
}

/// The text of string `string`.
fn game_text(o: Owners<'static>, string: u32) -> Result<Vec<u8>, BadInput> {
    let mut text = Vec::new();
    push_string(o.string_owners(), &mut text, string)?;
    Ok(text)
}

/// The game's stage `course`: its number and name.
pub(super) fn game_name(o: Owners<'static>, course: u32) -> Result<Vec<u8>, BadInput> {
    Ok(game_label(course, &stage_name(o, course)?))
}

/// The name of the game's stage `course` as the game's text has it.
pub(super) fn stage_name(o: Owners<'static>, course: u32) -> Result<Vec<u8>, BadInput> {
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
    game_text(o, entry.get(TrackField::Name))
}

/// The list, in order: a new stage (the first row, one key press from the list's start), the
/// game's stages the program found, the mods' stages, the refused mods' stages that can be put
/// right, the modes' targets.
fn choices(
    present: impl Fn(u32) -> bool,
    mods: usize,
    repairs: usize,
    targets: usize,
) -> Vec<Choice> {
    std::iter::once(Choice::New)
        .chain(
            COURSES
                .iter()
                .copied()
                .filter(|&course| present(course))
                .map(Choice::Game),
        )
        .chain((0..mods).map(Choice::Mod))
        .chain((0..repairs).map(Choice::Repair))
        .chain((0..targets).map(Choice::Mode))
        .collect()
}

/// The slot names of `all`.
fn names(
    o: Owners<'static>,
    all: &[Choice],
    repairs: &[crate::mods::repair::ToRepair],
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
                Choice::Repair(k) => {
                    let stage = repairs.get(k).ok_or(BadInput(
                        "a refused mod's stage that has gone from the list",
                    ))?;
                    repair_label(
                        &own_text(o.strings, id::STAGE_LIST_REPAIR),
                        &crate::files::ansi_bytes(&stage.shown),
                    )
                }
                Choice::Mode(k) => {
                    let target = targets
                        .get(k)
                        .ok_or(BadInput("a mode's target that has gone from the list"))?;
                    // A slot holds NAME_LEN - 1 bytes: a longer label is cut between words.
                    crate::files::ansi_bytes(&rc2k_core::options::advanced::shorten_words_to_width(
                        &target.label,
                        NAME_LEN as i32 - 1,
                        |text| crate::files::ansi_bytes(text).len() as i32,
                    ))
                }
                Choice::New => own_text(o.strings, id::STAGE_LIST_NEW),
            })
        })
        .collect()
}

/// The stage chosen from the list (`present` says which of the game's courses the program has), or
/// `None` when the player left it; the list opens on the page of `last`, with it highlighted.
pub fn pick(
    o: Owners<'static>,
    present: impl Fn(u32) -> bool,
    last: Choice,
) -> Result<Option<Choice>, Refused> {
    let targets = mode_targets(o);
    let mut repairs = crate::mods::repair::all_offered();
    let mods = crate::mods::stages().len();
    // The refused mods take only the slots the rest leaves: they do not close the list to the
    // stages that are in order. Those left out are said in the log.
    let others = choices(&present, mods, 0, targets.len()).len();
    let room = SLOTS.saturating_sub(others);
    if repairs.len() > room {
        crate::program_log::log(&format!(
            "stage editor: the list has room for {room} of the {} stages to repair",
            repairs.len()
        ));
        repairs.truncate(room);
    }
    let all = choices(&present, mods, repairs.len(), targets.len());
    if all.len() > SLOTS {
        return Err(BadInput("more stages than the list has slots").into());
    }
    let shown = names(o, &all, &repairs, &targets)?;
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
    let (page, item) = place_of(&all, last);
    pages.write().replay_page = page;
    crate::screens::best_scores::set_list_pages(Some(all.len().div_ceil(PER_PAGE) as u32));
    let slot = crate::menu::replay_slot_loop::replay_slot_loop_on(o, item);
    crate::screens::best_scores::set_list_pages(None);
    // The slots the list had greyed are the replays' again.
    for item in 1..=PER_PAGE as u32 {
        crate::menu::disable_item::set_item(o.menus, item, true)?;
    }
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
    fn the_list_opens_on_the_place_of_the_last_stage() {
        let all: Vec<Choice> = (0..45).map(Choice::Mod).collect();
        assert_eq!(place_of(&all, Choice::Mod(0)), (0, 1));
        assert_eq!(place_of(&all, Choice::Mod(19)), (0, 20));
        assert_eq!(place_of(&all, Choice::Mod(20)), (1, 1));
        assert_eq!(place_of(&all, Choice::Mod(44)), (2, 5));
        assert_eq!(place_of(&all, Choice::New), (0, 1));
        assert_eq!(place_of(&all, Choice::Game(0x15)), (0, 1));
    }

    #[test]
    fn a_new_stage_is_the_first_row() {
        let all = choices(|course| course == 0x15 || course == 0x16, 2, 1, 1);
        assert_eq!(
            all,
            [
                Choice::New,
                Choice::Game(0x15),
                Choice::Game(0x16),
                Choice::Mod(0),
                Choice::Mod(1),
                Choice::Repair(0),
                Choice::Mode(0)
            ]
        );
    }
}
