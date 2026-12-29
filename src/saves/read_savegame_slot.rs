//! Reads a saved game, `savedata\savegame\svgameNN`, into the saved games' buffer and copies its
//! name into the saved game list.
//!
//! `slot` is 0 .. 99, or 100 .. 109 for a row of the Auto page (the file that row shows). It reads
//! up to 0x8000 bytes. The file is accepted if the read did not fail, it has all 0x8000 bytes, the
//! first dword is "R5SG" and the dword at +8 is 0x51122; the 0x20 bytes at +0x10 then go to the
//! saved games' names (`names[slot * 0x20]`). A file that is there and fails any of these is
//! damaged: the player is told (`saves::damaged_file`) and the slot stays empty. A slot with no
//! file is empty without a word. It only fills the buffer: putting the state back into the game is
//! done by its callers `screens::draw_savegame_preview` and `menu::load_savegame`. Called for all
//! 100 slots at start-up (`system::load_game_data`). Refuses a slot past the list.
//!
//! The own format's file beside it (`svgameNN.rc2s`, `rc2k_core::saves::own_savegame`) is the one
//! read when there is one, unless the original's file is from a later minute (a program that does
//! not know the own format saved over it): its game is put in the buffer as the original's file
//! would hold it, so everything that reads the buffer is the same for both. The mods the game was
//! played with are kept for `last_read_mods`.

use crate::errors::{BadInput, Refused};
use crate::files::numbered_path::numbered_path_bytes;
use crate::files::read_file::{ReadResult, read_file_into};
use crate::saves::damaged_file;
use crate::saves::owner::Saves;
use crate::saves::owner::{SAVEGAME_TEMPLATE, SLOT_NAME_LEN};
use crate::saves::write_savegame_slot::{FILE_LEN, LISTED};
use rc2k_core::saves::auto_slots;
use rc2k_core::saves::kept::{self, KeptRead};
use rc2k_core::strings::own::id::DAMAGED_SAVEGAME;

/// The own format's file of a slot whose original file is at `path`.
pub fn own_path(path: &[u8]) -> Vec<u8> {
    let mut own = path.to_vec();
    own.extend_from_slice(rc2k_core::saves::own_savegame::SUFFIX.as_bytes());
    own
}

/// The mods the game read last was played with.
static LAST_READ_MODS: std::sync::Mutex<Vec<rc2k_core::mods::record::ModRecord>> =
    std::sync::Mutex::new(Vec::new());

/// The mods the saved game that `read_savegame_slot_in` accepted last was played with.
pub fn last_read_mods() -> Vec<rc2k_core::mods::record::ModRecord> {
    LAST_READ_MODS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn set_last_read_mods(mods: Vec<rc2k_core::mods::record::ModRecord>) {
    *LAST_READ_MODS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = mods;
}

/// The slot's own-format file.
enum Own {
    /// No file, or an empty one.
    Absent,
    Game(Box<rc2k_core::saves::own_savegame::OwnSave>),
    /// A file that is not a saved game this program reads.
    Damaged,
}

/// The slot's own-format game, as its file has it.
fn read_own(path: &[u8]) -> Result<Own, BadInput> {
    // The file is the state and a little: a bigger one is not this program's.
    let mut bytes = vec![0u8; 2 * FILE_LEN];
    let len = crate::files::read_whole_file::read_whole_file_len(&own_path(path), &mut bytes)?;
    Ok(own_of(&bytes[..len]))
}

/// The name of the game in the own-format file of the slot whose original file is at `path`,
/// when it holds one.
pub fn own_name(path: &[u8]) -> Result<Option<Vec<u8>>, BadInput> {
    Ok(own_head(path)?.map(|(_, name)| name.to_vec()))
}

/// The time and the name of the game in the own-format file of the slot whose original file is
/// at `path`, when it holds one.
pub fn own_head(path: &[u8]) -> Result<Option<(u32, [u8; SLOT_NAME_LEN])>, BadInput> {
    Ok(match read_own(path)? {
        Own::Game(game) => {
            let mut name = [0; SLOT_NAME_LEN];
            name.copy_from_slice(&game.name[..SLOT_NAME_LEN]);
            Some((game.time, name))
        }
        Own::Absent | Own::Damaged => None,
    })
}

/// What an own-format file's bytes are.
fn own_of(bytes: &[u8]) -> Own {
    match rc2k_core::saves::own_savegame::OwnSave::parse(bytes) {
        Some(game) => Own::Game(Box::new(game)),
        None if bytes.is_empty() => Own::Absent,
        None => Own::Damaged,
    }
}

/// What the slot's file came to: its name is in the list when it was taken.
pub fn read_savegame_slot_in(saves: &Saves, slot: u32) -> Result<KeptRead, Refused> {
    let path = path_of(saves, slot)?;
    let mut bytes = saves.save_games.file.read();
    let read = read_file_into(&path[..], &mut bytes[..FILE_LEN], 0)?;
    saves.save_games.file.write(&bytes);
    let head = saves
        .save_games
        .file
        .read_at(0, 0x30, "the savegame's head")?;
    let original = kept::slot_name(&head, kept::SAVEGAME, kept::SAVEGAME_VERSION)
        .filter(|_| read.ok && read.bytes_read.is_some_and(|n| n as usize >= FILE_LEN));
    let own = read_own(&path)?;
    // A game saved with mods has only its own-format file: one that does not read is told, as
    // a damaged file of the other format is, and is not taken for an empty slot.
    if matches!(own, Own::Damaged) && original.is_none() {
        set_last_read_mods(Vec::new());
        damaged_file::tell(
            DAMAGED_SAVEGAME,
            &auto_slots::label(auto_slots::Kind::Savegame, slot),
            "its own-format file is not a saved game this program reads",
        );
        return Ok(KeptRead::Damaged);
    }
    if let Own::Game(own) = own
        && original.is_none_or(|_| {
            let time = u32::from_le_bytes(bytes[0xC..0x10].try_into().expect("4 bytes"));
            !rc2k_core::saves::own_savegame::newer_is_original(own.time, time)
        })
    {
        let file: [u8; FILE_LEN] = own
            .to_original()
            .try_into()
            .map_err(|_| BadInput("an own-format game of another length"))?;
        saves.save_games.file.write(&file);
        saves.save_games.names.write_at(
            slot as usize * SLOT_NAME_LEN,
            &own.name[..SLOT_NAME_LEN],
            "a savegame slot's name",
        )?;
        set_last_read_mods(own.mods);
        return Ok(KeptRead::Taken);
    }
    set_last_read_mods(Vec::new());
    take_slot(saves, slot, read)
}

/// The path of the file a listed slot stands for: the slot's own, or the one the Auto page's row
/// shows.
pub fn path_of(saves: &Saves, slot: u32) -> Result<Vec<u8>, Refused> {
    if slot >= LISTED {
        return Err(BadInput("slot past the name list").into());
    }
    if let Some(row) = auto_slots::Kind::Savegame.row_of(slot) {
        let file = saves
            .save_games
            .auto_rows
            .get()
            .file(row)
            .ok_or(BadInput("a row past the auto files"))?;
        return Ok(auto_slots::Kind::Savegame.path(file));
    }
    numbered_path_bytes(SAVEGAME_TEMPLATE, slot)
}

/// The buffer's file, just read (`read` says how), judged: its name goes to the list when it is
/// a whole saved game.
fn take_slot(saves: &Saves, slot: u32, read: ReadResult) -> Result<KeptRead, Refused> {
    let bytes = saves
        .save_games
        .file
        .read_at(0, 0x30, "the savegame's head")?;
    let name = kept::slot_name(&bytes, kept::SAVEGAME, kept::SAVEGAME_VERSION);
    match kept::judge_slot(read.bytes_read, read.ok, FILE_LEN, name) {
        kept::SlotFile::Named(name) => {
            saves.save_games.names.write_at(
                slot as usize * SLOT_NAME_LEN,
                &name[..SLOT_NAME_LEN],
                "a savegame slot's name",
            )?;
            Ok(KeptRead::Taken)
        }
        kept::SlotFile::Absent => Ok(KeptRead::Absent),
        kept::SlotFile::Damaged(why) => {
            damaged_file::tell(
                DAMAGED_SAVEGAME,
                &auto_slots::label(auto_slots::Kind::Savegame, slot),
                why,
            );
            Ok(KeptRead::Damaged)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_own_format_file_that_does_not_read_is_damaged_not_absent() {
        assert!(matches!(own_of(&[]), Own::Absent));
        assert!(matches!(own_of(b"not a saved game"), Own::Damaged));
        assert!(matches!(own_of(&[0; 2 * FILE_LEN]), Own::Damaged));
    }

    /// A saved game's head with the name `n` repeated.
    fn head(n: u8) -> [u8; 0x30] {
        kept::slot_head(
            kept::SAVEGAME,
            kept::SAVEGAME_VERSION,
            0,
            &[n; SLOT_NAME_LEN],
        )
    }

    fn read(bytes_read: Option<u32>, ok: bool) -> ReadResult {
        ReadResult { ok, bytes_read }
    }

    fn name_of(saves: &Saves, slot: usize) -> Vec<u8> {
        saves
            .save_games
            .names
            .read_at(slot * SLOT_NAME_LEN, SLOT_NAME_LEN, "a name")
            .unwrap()
    }

    /// Only a whole file with the right head is taken; a short one (with the head of the file
    /// read before it left in the buffer), a failed read and garbage are not, and none of them
    /// touches the list; no file at all is an empty slot.
    #[test]
    fn a_short_or_garbled_file_is_not_a_saved_game() {
        let saves = Saves::new();
        saves
            .save_games
            .file
            .write_at(0, &head(b'A'), "head")
            .unwrap();
        let whole = FILE_LEN as u32;
        assert_eq!(
            take_slot(&saves, 3, read(Some(whole), true)).unwrap(),
            KeptRead::Taken
        );
        assert_eq!(name_of(&saves, 3), vec![b'A'; SLOT_NAME_LEN]);
        for (slot, result, expected) in [
            (4, read(Some(0x30), true), KeptRead::Damaged),
            (5, read(Some(whole - 1), true), KeptRead::Damaged),
            (6, read(Some(0), true), KeptRead::Damaged),
            (7, read(Some(whole), false), KeptRead::Damaged),
            (8, read(None, false), KeptRead::Absent),
        ] {
            assert_eq!(
                take_slot(&saves, slot, result).unwrap(),
                expected,
                "{result:?}"
            );
            assert_eq!(name_of(&saves, slot as usize), vec![0; SLOT_NAME_LEN]);
        }
        // Garbage of the right length.
        saves
            .save_games
            .file
            .write_at(0, &[0xEE; 0x30], "garbage")
            .unwrap();
        assert_eq!(
            take_slot(&saves, 9, read(Some(whole), true)).unwrap(),
            KeptRead::Damaged
        );
        assert_eq!(name_of(&saves, 9), vec![0; SLOT_NAME_LEN]);
        // The head of another kind of file.
        let replay = kept::slot_head(kept::REPLAY, 0x5_0400, 0, &[b'R'; SLOT_NAME_LEN]);
        saves.save_games.file.write_at(0, &replay, "head").unwrap();
        assert_eq!(
            take_slot(&saves, 10, read(Some(whole), true)).unwrap(),
            KeptRead::Damaged
        );
    }
}
