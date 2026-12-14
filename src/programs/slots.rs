//! The saved games and replays a program may list and use (`Topic::Slots`, `LoadSlot`, `SaveSlot`,
//! `PlayReplay`): the slots are the game's own lists' (a hundred the player saves into and the Auto
//! page's rows), and what a verb does is what the game's load, save and replay screens do for the
//! slot. A program never sees a file, a path or a file's contents: only a slot's name, date and
//! the words a verb is refused with.

use crate::owners::Owners;
use crate::programs::menus::Unable;
use crate::saves::owner::SLOT_NAME_LEN;
use rc2k_core::files::ansi::ansi_text;
use rc2k_core::saves::auto_slots::{self, FIRST_LISTED};
use rc2k_core::system::time::stamp_text;
use rc2k_program::query::SlotRecord;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::SystemTime;

/// A slot's name from the bytes of the list (up to the first NUL, in the game's letters).
fn name_text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    ansi_text(&bytes[..end])
}

/// Whether the file at `path` is there and, if it is, the stamp of its head (what the game stamps
/// its saves with; 0 for a head that cannot be read), cached while the file is as it was.
fn stamp_of(path: &[u8]) -> Option<u32> {
    static CACHE: Mutex<Option<HashMap<std::path::PathBuf, (SystemTime, u32)>>> = Mutex::new(None);
    let host = crate::files::host_path(path);
    let modified = std::fs::metadata(&host).and_then(|m| m.modified()).ok()?;
    let mut guard = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let cache = guard.get_or_insert_with(HashMap::new);
    if let Some((time, stamp)) = cache.get(&host)
        && *time == modified
    {
        return Some(*stamp);
    }
    let stamp = (|| {
        use std::io::Read;
        let mut head = [0u8; 0x10];
        std::fs::File::open(&host)
            .ok()?
            .read_exact(&mut head)
            .ok()?;
        Some(u32::from_le_bytes(head[0xC..0x10].try_into().ok()?))
    })()
    .unwrap_or(0);
    cache.insert(host, (modified, stamp));
    Some(stamp)
}

/// The own format's file of a saved game, when the game was made with a mod that changes play and
/// has no file of the 1999 format.
fn own_stamp_of(path: &[u8]) -> Option<u32> {
    stamp_of(&crate::saves::read_savegame_slot::own_path(path))
}

/// A slot of a list: its name as the player gave it and its date when a file is there; an empty
/// slot has neither (the game's list shows it under a default name, which is not a name).
fn record(slot: u32, name: &[u8], file: Option<u32>) -> SlotRecord {
    SlotRecord {
        slot,
        name: if file.is_some() {
            name_text(name)
        } else {
            String::new()
        },
        date: file.map(stamp_text).unwrap_or_default(),
        stage: String::new(),
        taken: file.is_some(),
        writable: slot < FIRST_LISTED,
    }
}

/// The saved games' list: the player's hundred slots, and the rows of the Auto page that hold one.
pub(crate) fn savegames(o: Owners<'static>) -> Option<Vec<SlotRecord>> {
    let saves = o.saves;
    let mut rows = Vec::new();
    for slot in 0..crate::saves::write_savegame_slot::LISTED {
        let name = saves
            .save_games
            .names
            .read_at(
                slot as usize * SLOT_NAME_LEN,
                SLOT_NAME_LEN,
                "a saved game's name",
            )
            .ok()?;
        let path = crate::saves::read_savegame_slot::path_of(saves, slot).ok()?;
        let file = stamp_of(&path).or_else(|| own_stamp_of(&path));
        // The Auto page's rows that show no file are not slots.
        if slot >= FIRST_LISTED && file.is_none() {
            continue;
        }
        rows.push(record(slot, &name, file));
    }
    Some(rows)
}

/// The replays' list, as the saved games'.
pub(crate) fn replays(o: Owners<'static>) -> Option<Vec<SlotRecord>> {
    let race = o.race;
    let mut rows = Vec::new();
    for slot in 0..crate::race::replay::LISTED as u32 {
        let name = race
            .shared
            .replays()
            .names
            .read_at(
                slot as usize * SLOT_NAME_LEN,
                SLOT_NAME_LEN,
                "a replay's name",
            )
            .ok()?;
        let path = crate::saves::read_replay_slot::path_of(race, slot).ok()?;
        let own = crate::race::replay_path::own_format(&path);
        let file = stamp_of(&own).or_else(|| stamp_of(&path));
        if slot >= FIRST_LISTED && file.is_none() {
            continue;
        }
        rows.push(record(slot, &name, file));
    }
    Some(rows)
}

/// Plays the replay in listed slot `slot`: the game's viewer opens it as it opens a replay of the
/// load screen. Refused, in words: a slot that holds no replay the viewer can open.
pub(crate) fn play_replay(o: Owners<'static>, slot: u32) -> Result<(), Unable> {
    if !replays(o).is_some_and(|rows| rows.iter().any(|r| r.slot == slot && r.taken)) {
        return Err(Unable::Asked(format!(
            "plays the replay slot {slot}, which holds no replay"
        )));
    }
    let viewer_slot = auto_slots::replay_slot(Some(slot), o.race.shared.replays().auto_rows.get())
        .ok_or_else(|| {
            Unable::Asked(format!(
                "plays the replay slot {slot}, which the game has not"
            ))
        })?;
    crate::menu::launch::play_asked_replay(o, viewer_slot).map_err(Unable::Now)
}

/// Loads the saved game in listed slot `slot` and plays on from where it stands. Refused, in
/// words: a slot that holds no saved game.
pub(crate) fn load_game(o: Owners<'static>, slot: u32) -> Result<(), Unable> {
    if !savegames(o).is_some_and(|rows| rows.iter().any(|r| r.slot == slot && r.taken)) {
        return Err(Unable::Asked(format!(
            "loads the slot {slot}, which holds no saved game"
        )));
    }
    let _handed_over = crate::menu::advanced_items::HandedOver::begin();
    crate::menu::load_savegame::load_slot(o, slot)
        .map_err(|e| Unable::Now(format!("the slot {slot} could not be loaded ({e:?})")))
}

/// Saves the last race's replay into slot `slot` under `name`, as the replay save screen does.
/// Refused, in words: no last race to save, a name the game's letters do not have.
pub(crate) fn save_replay(o: Owners<'static>, slot: u32, name: &str) -> Result<(), Unable> {
    let race = o.race;
    if race.shared.state.data().settings.no_replay_set()
        || race.shared.replay_file().replay_closed != 1
    {
        return Err(Unable::Now("there is no race's replay to save yet".into()));
    }
    let bytes = name
        .chars()
        .map(rc2k_core::files::ansi::typed_byte)
        .collect::<Option<Vec<u8>>>()
        .ok_or_else(|| {
            Unable::Asked(
                "saves a replay under a name with letters the game's fonts have not".into(),
            )
        })?;
    let mut field = [0u8; SLOT_NAME_LEN];
    field[..bytes.len().min(SLOT_NAME_LEN - 1)]
        .copy_from_slice(&bytes[..bytes.len().min(SLOT_NAME_LEN - 1)]);
    race.shared
        .replays()
        .names
        .write_at(slot as usize * SLOT_NAME_LEN, &field, "a replay's name")
        .map_err(|_| {
            Unable::Asked(format!(
                "saves into the replay slot {slot}, which the game has not"
            ))
        })?;
    race.shared.replay_file_mut().viewer_slot = Some(slot);
    let saved = crate::race::save_last_replay::save_last_replay(race, o.system, slot)
        .map_err(|e| Unable::Now(format!("the replay could not be saved ({e:?})")))?;
    if saved {
        Ok(())
    } else {
        Err(Unable::Now(
            "the replay could not be saved (its file could not be written)".into(),
        ))
    }
}

/// Saves a game into slot `slot`. The game keeps one to save only inside a championship's own
/// screens; a program's pages are shown between games, so there is none: refused.
pub(crate) fn save_game(_o: Owners<'static>, slot: u32) -> Result<(), Unable> {
    Err(Unable::Now(format!(
        "no game is in progress to save into the slot {slot}: a game is saved from a championship's own screens"
    )))
}
