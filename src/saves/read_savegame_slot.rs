//! Reads a saved game, `savedata\savegame\svgameNN`, into the saved games' buffer and copies
//! its name into the saved game list.
//!
//! `slot` is 0 .. 99. It reads up to 0x8000 bytes. The file is accepted if the read did not
//! fail, it has all 0x8000 bytes, the first dword is "R5SG" and the dword at +8 is 0x51122; the
//! 0x20 bytes at +0x10 then go to the saved games' names (`names[slot * 0x20]`). A file that is
//! there and fails any of these is damaged: the player is told (`saves::damaged_file`) and the
//! slot stays empty. A slot with no file is empty without a word. It only fills the buffer: putting the
//! state back into the game is done by its callers `screens::draw_savegame_preview` and
//! `menu::load_savegame`. Called for all 100 slots at start-up (`system::load_game_data`).
//! Refuses a slot past 99.

use crate::errors::{BadInput, Refused};
use crate::files::numbered_path::numbered_path_bytes;
use crate::files::read_file::{ReadResult, read_file_into};
use crate::saves::damaged_file;
use crate::saves::owner::SLOT_NAME_LEN;
use crate::saves::owner::Saves;
use crate::saves::write_savegame_slot::{FILE_LEN, SLOTS};
use rc2k_core::strings::own::id::DAMAGED_SAVEGAME;

/// True if the slot's file was read and accepted.
pub fn read_savegame_slot_in(saves: &Saves, slot: u32) -> Result<bool, Refused> {
    if slot >= SLOTS {
        return Err(BadInput("slot past the name list").into());
    }
    let template = saves.files.savegame_template.read();
    let path = numbered_path_bytes(&template[..template.len() - 1], slot)?;
    let mut bytes = saves.save_games.file.read();
    let read = read_file_into(&path[..], &mut bytes[..FILE_LEN], 0)?;
    saves.save_games.file.write(&bytes);
    take_slot(saves, slot, read)
}

/// The buffer's file, just read (`read` says how), judged: its name goes to the list when it is
/// a whole saved game.
fn take_slot(saves: &Saves, slot: u32, read: ReadResult) -> Result<bool, Refused> {
    use rc2k_core::saves::kept;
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
            Ok(true)
        }
        kept::SlotFile::Absent => Ok(false),
        kept::SlotFile::Damaged(why) => {
            damaged_file::tell(DAMAGED_SAVEGAME, &(slot + 1).to_string(), why);
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::saves::kept;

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
        assert!(take_slot(&saves, 3, read(Some(whole), true)).unwrap());
        assert_eq!(name_of(&saves, 3), vec![b'A'; SLOT_NAME_LEN]);
        for (slot, result) in [
            (4, read(Some(0x30), true)),
            (5, read(Some(whole - 1), true)),
            (6, read(Some(0), true)),
            (7, read(Some(whole), false)),
            (8, read(None, false)),
        ] {
            assert!(!take_slot(&saves, slot, result).unwrap(), "{result:?}");
            assert_eq!(name_of(&saves, slot as usize), vec![0; SLOT_NAME_LEN]);
        }
        // Garbage of the right length.
        saves
            .save_games
            .file
            .write_at(0, &[0xEE; 0x30], "garbage")
            .unwrap();
        assert!(!take_slot(&saves, 9, read(Some(whole), true)).unwrap());
        assert_eq!(name_of(&saves, 9), vec![0; SLOT_NAME_LEN]);
        // The head of another kind of file.
        let replay = kept::slot_head(kept::REPLAY, 0x5_0400, 0, &[b'R'; SLOT_NAME_LEN]);
        saves.save_games.file.write_at(0, &replay, "head").unwrap();
        assert!(!take_slot(&saves, 10, read(Some(whole), true)).unwrap());
    }
}
