//! Reads a saved game, `savedata\savegame\svgameNN`, into the saved games' buffer and copies
//! its name into the saved game list.
//!
//! `slot` is 0 .. 99. It reads up to 0x8000 bytes. The file is accepted if the read did not
//! fail, the first dword is "R5SG" and the dword at +8 is 0x51122; the 0x20 bytes at +0x10
//! then go to the saved games' names (`names[slot * 0x20]`). A short file is not noticed as
//! such: what the buffer held before decides (kept). It only fills the buffer: putting the
//! state back into the game is done by its callers `screens::draw_savegame_preview` and
//! `saves::load_savegame`. Called for all 100 slots at start-up (`system::load_game_data`).
//! Refuses a slot past 99.
//!
//! The own format's file beside it (`svgameNN.rc2s`, `rc2k_core::saves::own_savegame`) is the one
//! read when there is one, unless the original's file is from a later minute (a program that does
//! not know the own format saved over it): its game is put in the buffer as the original's file
//! would hold it, so everything that reads the buffer is the same for both. The mods the game was
//! played with are kept for `last_read_mods`.

use crate::errors::{BadInput, Refused};
use crate::files::numbered_path::numbered_path_bytes;
use crate::files::read_file::read_file_into;
use crate::menu::name_lists::NAME_LEN;
use crate::saves::owner::Saves;
use crate::saves::write_savegame_slot::{FILE_LEN, SLOTS};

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

/// The slot's own-format game, if its file is there and well made.
fn read_own(path: &[u8]) -> Result<Option<rc2k_core::saves::own_savegame::OwnSave>, BadInput> {
    // The file is the state and a little: a bigger one is not this program's.
    let mut bytes = vec![0u8; 2 * FILE_LEN];
    let len = crate::files::read_whole_file::read_whole_file_len(&own_path(path), &mut bytes)?;
    Ok(rc2k_core::saves::own_savegame::OwnSave::parse(
        &bytes[..len],
    ))
}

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
    use rc2k_core::saves::kept;
    let original =
        kept::slot_name(&bytes[..0x30], kept::SAVEGAME, kept::SAVEGAME_VERSION).filter(|_| read.ok);
    if let Some(own) = read_own(&path)?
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
            slot as usize * NAME_LEN,
            &own.name[..NAME_LEN],
            "a savegame slot's name",
        )?;
        set_last_read_mods(own.mods);
        return Ok(true);
    }
    set_last_read_mods(Vec::new());
    match original {
        Some(name) => {
            saves.save_games.names.write_at(
                slot as usize * NAME_LEN,
                &name[..NAME_LEN],
                "a savegame slot's name",
            )?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

//
// Slots without a file take the failing path. Files with a wrong head are only covered if
// such files happen to exist.
