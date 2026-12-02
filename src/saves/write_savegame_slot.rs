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
use crate::files::write_file::write_file_from;
use crate::memory::plain_buffer::PlainBuffer;
use crate::memory::session::PlainDword;
use crate::menu::name_lists::NAME_LEN;
use crate::menu::owner::Menus;
use crate::saves::gather_savegame::gather_savegame;
use crate::saves::owner::Saves;
use rc2k_core::saves::own_savegame::OwnSave;

pub const FILE_LEN: usize = 0x8000;
pub const SLOTS: u32 = 100;

/// A saved game's name: 0x20 bytes.
pub const NAME_BYTES: usize = 0x20;

/// The saved games' buffers.
pub struct SaveGames {
    /// A value the options file (`var\ral.dat`) keeps; nothing else reads it.
    pub kept_a: PlainDword,
    /// The saved game as it is read or written (`FILE_LEN` bytes).
    pub file: PlainBuffer<FILE_LEN>,
    /// The saved games' names, 100 of 0x20 bytes (ten to a page).
    pub names: PlainBuffer<{ SLOTS as usize * NAME_BYTES }>,
    /// A value the options file keeps; nothing else reads it.
    pub kept_b: PlainDword,
}

/// The saved games' buffers, all zero at first.
impl SaveGames {
    pub const fn new() -> Self {
        SaveGames {
            kept_a: PlainDword::new(0),
            file: PlainBuffer::new([0; FILE_LEN]),
            names: PlainBuffer::new([0; SLOTS as usize * NAME_BYTES]),
            kept_b: PlainDword::new(0),
        }
    }
}

pub fn slot_name(saves: &'static Saves, slot: u32) -> crate::memory::place::BytePlace {
    crate::memory::place::BytePlace::In(&saves.save_games.names, slot as usize * NAME_LEN)
}

/// True if the file was written.
pub fn write_savegame_slot(
    menus: &Menus,
    saves: &'static Saves,
    slot: u32,
) -> Result<bool, Refused> {
    if slot >= SLOTS {
        return Err(BadInput("slot past the name list").into());
    }
    {
        let file = &saves.save_games.file;
        // First, because it is what can be refused: nothing else is written before it.
        gather_savegame(menus, file, 0x30)?;
        use rc2k_core::saves::kept;
        let head = kept::slot_head(
            kept::SAVEGAME,
            kept::SAVEGAME_VERSION,
            packed_local_time(),
            &slot_name(saves, slot).read_array::<NAME_LEN>("a savegame's name")?,
        );
        file.write_at(0, &head, "the savegame's file")?;
        let template = saves.files.savegame_template.read();
        let path = numbered_path_bytes(&template[..template.len() - 1], slot)?;
        let bytes = file.read();
        let mut own = OwnSave::from_original(&bytes[..FILE_LEN])
            .ok_or(BadInput("a saved game without its head"))?;
        own.mods = crate::mods::records();
        let own_path = crate::saves::read_savegame_slot::own_path(&path);
        if !write_file_from(&own_path[..], &own.to_bytes())?.ok {
            return Ok(false);
        }
        if own.fits_original() {
            Ok(write_file_from(&path[..], &bytes[..FILE_LEN])?.ok)
        } else {
            crate::files::directories::delete_file(&path);
            Ok(true)
        }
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
        let (menus, saves) = (
            crate::test_support::own::menus(),
            crate::test_support::own::saves(),
        );
        saves
            .save_games
            .names
            .write_at(3 * NAME_BYTES, &[b'n'; NAME_BYTES], "name")
            .unwrap();
        assert!(write_savegame_slot(menus, saves, 3).unwrap());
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
            assert!(crate::saves::read_savegame_slot::read_savegame_slot_in(saves, 3).unwrap());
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
            assert!(write_savegame_slot(menus, saves, 3).unwrap());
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
