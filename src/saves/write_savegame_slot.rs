//! Builds a saved game in the save-games buffer and writes it to `savedata\savegame\svgameNN`.
//!
//! `slot` is 0 .. 99. The file is always 0x8000 bytes: "R5SG", 0, version 0x51122,
//! `packed_local_time`, the slot's 0x20-byte name from the saved game list (`names`), then what
//! `gather_savegame` collects (0x725C bytes); the rest of the buffer is written as it is. Only
//! caller: `menu::edit_savegame_name`. Refuses a slot past 99 and what `gather_savegame`
//! refuses.

use crate::clock::packed_local_time::packed_local_time;
use crate::errors::{BadInput, Refused};
use crate::files::numbered_path::numbered_path_bytes;
use crate::files::write_file::write_file_from;
use crate::memory::plain_buffer::PlainBuffer;
use crate::menu::owner::Menus;
use crate::saves::gather_savegame::gather_savegame;
use crate::saves::owner::SLOT_NAME_LEN;
use crate::saves::owner::Saves;

pub const FILE_LEN: usize = 0x8000;
/// The slots saved into by hand.
pub const SLOTS: u32 = 100;
/// The slots the list names: those, and the Auto page's rows.
pub const LISTED: u32 = rc2k_core::saves::auto_slots::LISTED_SAVEGAMES;

/// A saved game's name: 0x20 bytes.
pub const NAME_BYTES: usize = 0x20;

/// The saved games' buffers.
pub struct SaveGames {
    /// A value the options file (`var\ral.dat`) keeps; nothing else reads it.
    pub kept_a: std::cell::Cell<u32>,
    /// The saved game as it is read or written (`FILE_LEN` bytes).
    pub file: PlainBuffer<FILE_LEN>,
    /// The saved games' names, 100 of 0x20 bytes (ten to a page), then the Auto page's ten.
    pub names: PlainBuffer<{ LISTED as usize * NAME_BYTES }>,
    /// Which auto saved game file each row of the Auto page shows.
    pub auto_rows: std::cell::Cell<rc2k_core::saves::auto_slots::Rows>,
    /// A value the options file keeps; nothing else reads it.
    pub kept_b: std::cell::Cell<u32>,
}

/// The saved games' buffers, all zero at first.
impl SaveGames {
    pub const fn new() -> Self {
        SaveGames {
            kept_a: std::cell::Cell::new(0),
            file: PlainBuffer::new([0; FILE_LEN]),
            names: PlainBuffer::new([0; LISTED as usize * NAME_BYTES]),
            auto_rows: std::cell::Cell::new(rc2k_core::saves::auto_slots::Rows::in_order(
                rc2k_core::saves::auto_slots::Kind::Savegame,
            )),
            kept_b: std::cell::Cell::new(0),
        }
    }
}

pub fn slot_name(saves: &'static Saves, slot: u32) -> crate::memory::place::BytePlace {
    crate::memory::place::BytePlace::In(&saves.save_games.names, slot as usize * SLOT_NAME_LEN)
}

/// True if the file was written.
pub fn write_savegame_slot(
    menus: &Menus,
    saves: &'static Saves,
    slot: u32,
    data: &crate::game_data::owner::GameData,
) -> Result<bool, Refused> {
    if slot >= SLOTS {
        return Err(BadInput("slot past the name list").into());
    }
    let name = slot_name(saves, slot).read_array::<SLOT_NAME_LEN>("a savegame's name")?;
    // The file is made first, because it is what can be refused: nothing is written before it.
    build_file(menus, saves, &name, packed_local_time(), data)?;
    let template = saves.files.savegame_template.read();
    let path = numbered_path_bytes(&template[..template.len() - 1], slot)?;
    write_built(saves, &path)
}

/// The saved game made in the buffer: the head with `name` and the time stamp `stamp`, then what
/// `gather_savegame` collects. Refuses what `gather_savegame` refuses.
pub fn build_file(
    menus: &Menus,
    saves: &Saves,
    name: &[u8; SLOT_NAME_LEN],
    stamp: u32,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let file = &saves.save_games.file;
    gather_savegame(menus, file, 0x30, data)?;
    use rc2k_core::saves::kept;
    let head = kept::slot_head(kept::SAVEGAME, kept::SAVEGAME_VERSION, stamp, name);
    file.write_at(0, &head, "the savegame's file")?;
    Ok(())
}

/// The saved game in the buffer written to `path`; whether it was written.
pub fn write_built(saves: &Saves, path: &[u8]) -> Result<bool, Refused> {
    Ok(write_file_from(path, &saves.save_games.file.read()[..FILE_LEN])?.ok)
}
