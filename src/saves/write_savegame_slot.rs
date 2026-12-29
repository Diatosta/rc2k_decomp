//! Builds a saved game in the save-games buffer and writes it to `savedata\savegame\svgameNN`.
//!
//! `slot` is 0 .. 99. The file is always 0x8000 bytes: "R5SG", 0, version 0x51122,
//! `packed_local_time`, the slot's 0x20-byte name from the saved game list (`names`), then what
//! `gather_savegame` collects (0x725C bytes); the rest of the buffer is written as it is. Only
//! caller: `menu::edit_savegame_name`. Refuses a slot past 99 and what `gather_savegame`
//! refuses.
//!
//! The game is also written in the own format beside it (`svgameNN.rc2s`,
//! `rc2k_core::saves::own_savegame`), with the mods in force, and that file is the one read back.
//! The original's file is written only when no mod that changes play was in force (it holds
//! exactly what it always held); with one, the slot's original file is taken away so that no
//! program that does not know mods loads the game with the wrong content.

use crate::clock::packed_local_time::packed_local_time;
use crate::errors::{BadInput, Refused};
use crate::files::numbered_path::numbered_path_bytes;
use crate::files::write_file::{Written, write_file_from};
use crate::memory::plain_buffer::PlainBuffer;
use crate::menu::owner::Menus;
use crate::saves::gather_savegame::gather_savegame;
use crate::saves::owner::Saves;
use crate::saves::owner::{SAVEGAME_TEMPLATE, SLOT_NAME_LEN};
use rc2k_core::saves::own_savegame::OwnSave;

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

/// Whether the file was written.
pub fn write_savegame_slot(
    menus: &Menus,
    saves: &'static Saves,
    slot: u32,
    data: &crate::game_data::owner::GameData,
) -> Result<Written, Refused> {
    if slot >= SLOTS {
        return Err(BadInput("slot past the name list").into());
    }
    let name = slot_name(saves, slot).read_array::<SLOT_NAME_LEN>("a savegame's name")?;
    // The file is made first, because it is what can be refused: nothing is written before it.
    build_file(menus, saves, &name, packed_local_time(), data)?;
    let path = numbered_path_bytes(SAVEGAME_TEMPLATE, slot)?;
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

/// The saved game in the buffer written to `path`, and in the own format beside it with the mods
/// in force; whether it was written (a file that could not be is told to the player). A game made with a mod that changes play has only the own
/// file: the original's is taken away.
pub fn write_built(saves: &Saves, path: &[u8]) -> Result<Written, Refused> {
    let bytes = saves.save_games.file.read();
    let mut own = OwnSave::from_original(&bytes[..FILE_LEN])
        .ok_or(BadInput("a saved game without its head"))?;
    own.mods = crate::mods::records();
    let own_path = crate::saves::read_savegame_slot::own_path(path);
    let not_written = |path: &[u8]| {
        crate::saves::not_saved::tell(
            &crate::files::ansi_text(path),
            "the saved game was not written",
        );
        Written::Failed
    };
    if write_file_from(&own_path[..], &own.to_bytes())? == Written::Failed {
        return Ok(not_written(&own_path));
    }
    if own.fits_original() {
        Ok(match write_file_from(path, &bytes[..FILE_LEN])? {
            Written::Failed => not_written(path),
            written => written,
        })
    } else {
        crate::files::directories::delete_file(&crate::files::host_path(path));
        Ok(Written::Whole)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use rc2k_core::saves::own_savegame::OwnSave;

    /// A game saved with no mod writes the original's file as before and the own format's beside it, the
    /// two holding the same game; either alone is read back; with a mod that changes play only the own
    /// file is written and the original's of the slot taken away.
    #[test]
    fn a_saved_game_is_written_in_both_formats_and_read_back_from_either() {
        let _guard = crate::test_support::test_lock();
        let dir = std::env::temp_dir().join(format!("rc2k_save_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("savegame")).unwrap();
        crate::files::redirect::add("savedata", &dir.to_string_lossy());
        let (menus, saves, data) = (
            crate::test_support::own::menus(),
            crate::test_support::own::saves(),
            &crate::test_support::own::owners().data,
        );
        saves
            .save_games
            .names
            .write_at(3 * NAME_BYTES, &[b'n'; NAME_BYTES], "name")
            .unwrap();
        assert!(write_savegame_slot(menus, saves, 3, data).unwrap() == Written::Whole);
        let original = std::fs::read(dir.join("savegame/svgame03")).unwrap();
        let own_bytes = std::fs::read(dir.join("savegame/svgame03.rc2s")).unwrap();
        // The original's file is the buffer as it always was.
        assert_eq!(original.len(), FILE_LEN);
        assert_eq!(original, saves.save_games.file.read()[..FILE_LEN]);
        let own = OwnSave::parse(&own_bytes).expect("the own file reads");
        assert!(own.mods.is_empty());
        assert_eq!(own.to_original(), original);
        // Read back from the own file alone, then from the original alone.
        let read = |saves: &'static Saves| {
            saves.save_games.file.write(&[0; FILE_LEN]);
            assert!(
                crate::saves::read_savegame_slot::read_savegame_slot_in(saves, 3)
                    .unwrap()
                    .is_taken()
            );
            saves.save_games.file.read()[..FILE_LEN].to_vec()
        };
        std::fs::remove_file(dir.join("savegame/svgame03")).unwrap();
        assert_eq!(read(saves), original);
        std::fs::write(dir.join("savegame/svgame03"), &original).unwrap();
        std::fs::remove_file(dir.join("savegame/svgame03.rc2s")).unwrap();
        assert_eq!(read(saves), original);
        assert!(crate::saves::read_savegame_slot::last_read_mods().is_empty());
        // With a mod that changes play: the own file only, with the mod in it.
        {
            let list = rc2k_core::mods::settings::ModList::default()
                .arranged(&["wales".to_owned()])
                .toggled(0);
            let _mods = crate::mods::set_state_for_test(
                vec![(
                    "wales".to_owned(),
                    crate::mods::tests::accepted("wales", &["srclvls/level05/cdat00c"]),
                )],
                list,
            );
            assert!(write_savegame_slot(menus, saves, 3, data).unwrap() == Written::Whole);
            assert!(!dir.join("savegame/svgame03").exists());
            let own = OwnSave::parse(&std::fs::read(dir.join("savegame/svgame03.rc2s")).unwrap())
                .unwrap();
            assert_eq!(own.mods.len(), 1);
            assert_eq!(own.to_original(), original);
            assert_eq!(read(saves), original);
            assert_eq!(crate::saves::read_savegame_slot::last_read_mods().len(), 1);
        }
        crate::files::redirect::clear();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
