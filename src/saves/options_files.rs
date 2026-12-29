//! The game's options in `var/rc2k.toml` and in the old `var\ral.dat`: which is read at start and
//! which is written (the rule is `rc2k_core::options`). The new file wins when it exists; the old
//! one is read only when the new one is not there yet (its values are brought over and the new
//! file written at once), with `--load-old-options`, or by `load_old`. The options are saved to
//! the new file; to the old one only with `--save-old-options` or by `save_old`.

use crate::errors::{BadInput, FatalError, Refused};
use crate::owners::Owners;
use crate::saves::damaged_file;
use crate::saves::load_options::load_game_options;
use crate::saves::options_state::{self, capture};
use crate::saves::owner::OPTIONS_PATH;
use crate::saves::rebuild_car_lists::rebuild_car_lists;
use rc2k_core::options::files::{self, Asked, Paths, Store};
use rc2k_core::options::{Options, OptionsError};
use rc2k_core::saves::kept::KeptRead;
use rc2k_core::strings::own::id::DAMAGED_FILE;
use std::path::Path;

/// Puts the options into the game's stores, as reading the old file does.
fn apply(o: Owners<'static>, options: &Options) -> Result<(), Refused> {
    options_state::apply(o, options)?;
    rebuild_car_lists(&o.data.cars)?;
    o.menus.screens.loop_flags.write().options_loaded = true;
    Ok(())
}

/// Puts imported options into the game and saves them as a change on the options pages is
/// (the save code's import).
pub fn apply_and_save(o: Owners<'static>, options: &Options) -> Result<(), Refused> {
    apply(o, options)?;
    save(o)?;
    Ok(())
}

/// The options files on the disk.
struct Disk;

impl Store for Disk {
    fn read(&self, path: &Path) -> std::io::Result<Option<Vec<u8>>> {
        match crate::files::capped_read::read_capped(
            path,
            crate::files::capped_read::MOST_SETTINGS_BYTES,
        ) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Written to a name beside the file, then put in place.
    fn write_whole(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        crate::files::write_file::write_whole_atomic(path, bytes)
    }
}

fn paths() -> Paths {
    Paths {
        new: crate::files::host_path(b"var\\rc2k.toml"),
        old: crate::files::host_path(OPTIONS_PATH),
    }
}

/// The name a damaged options file is copied to before the next save writes the file anew.
fn damaged_copy(path: &Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".damaged");
    name.into()
}

/// A damaged options file copied aside: it holds the records' holders, the rally times and the
/// players, which one wrong letter of a hand edit would otherwise lose at the next save. The log
/// says where it went, or why it could not be kept.
fn keep_damaged(path: &Path) {
    let copy = damaged_copy(path);
    match std::fs::copy(path, &copy) {
        Ok(_) => crate::program_log::log(&format!(
            "options: the damaged file is kept as {}",
            copy.display()
        )),
        Err(e) => crate::program_log::log(&format!(
            "options: the damaged file could not be kept as {}: {e}",
            copy.display()
        )),
    }
}

/// What the command line asked for.
fn asked() -> Asked {
    Asked::from_args(crate::platform::os::program_args())
}

/// A file's trouble as the program ends with it; the detail goes to the log and to standard error.
fn refusal(e: &OptionsError) -> Refused {
    crate::program_log::log(&format!("options: {e}"));
    eprintln!("options: {e}");
    match e {
        OptionsError::OutOfDate => FatalError {
            code: 0x80AC_FF01,
            message: "ral.dat out of date",
        }
        .into(),
        OptionsError::Text(_) => BadInput("var/rc2k.toml is not a valid options file").into(),
        OptionsError::TooNew(_) => BadInput("var/rc2k.toml is newer than this program").into(),
        OptionsError::Io(_) => BadInput("an options file could not be read or written").into(),
    }
}

/// Reads the old file into the stores (what a settings button will call, with
/// `--load-old-options` on the command line doing it at start): what the file came to.
pub fn load_old(o: Owners<'static>) -> Result<KeptRead, Refused> {
    load_game_options(o)
}

/// Writes the old file from the stores.
pub fn save_old(o: Owners<'static>) -> Result<(), Refused> {
    crate::saves::save_options::save_options(o, OPTIONS_PATH)
}

/// The start-up load: the options into the stores. Which file they came from, if any was read
/// (a new file that is damaged is told to the player and gives none).
pub fn load(o: Owners<'static>) -> Result<Option<files::Source>, Refused> {
    let paths = paths();
    let base = capture(o)?;
    // The old file's own way is the game's reader; its trouble is kept to be raised as it is.
    let mut trouble = None;
    let mut read_old = || match load_old(o) {
        Ok(KeptRead::Taken) => capture(o).map(Some).map_err(|e| {
            trouble = Some(e);
            OptionsError::Io("the old options".into())
        }),
        Ok(KeptRead::Absent | KeptRead::Damaged) => Ok(None),
        Err(e) => {
            trouble = Some(e);
            Err(OptionsError::Io("the old options".into()))
        }
    };
    let got = files::load(&Disk, &paths, asked(), &base, &mut read_old);
    if let Some(e) = trouble {
        return Err(e);
    }
    // A new file that is not valid TOML is damaged: the game goes on with its defaults and the
    // next save writes the file again.
    let got = match got {
        Err(OptionsError::Text(why)) => {
            damaged_file::tell(DAMAGED_FILE, "rc2k.toml", &why);
            keep_damaged(&paths.new);
            return Ok(None);
        }
        other => other.map_err(|e| refusal(&e))?,
    };
    // Values of the new file that were not valid are at their defaults: the player is told
    // (once the window is there).
    if let Some(loaded) = &got
        && !loaded.skipped.is_empty()
    {
        crate::notices::notice_with(
            rc2k_core::strings::own::id::SETTINGS_RESET,
            &loaded.skipped.join(", "),
        );
    }
    let Some(loaded) = got else {
        return Ok(None);
    };
    // The old file's values are in the stores already.
    if loaded.source == files::Source::New {
        apply(o, &loaded.options)?;
    }
    Ok(Some(loaded.source))
}

/// The options as the file keeps them: with the game's own records, not those of mods that change
/// play (which the stores hold while such mods are in force).
fn game_options(o: Owners<'static>) -> Result<Options, Refused> {
    crate::saves::game_records::as_the_game(o, || capture(o))
}

/// The save: the new file always, the old one too when asked for. A file that cannot be
/// written is told to the player (`saves::not_saved`) and is no refusal.
pub fn save(o: Owners<'static>) -> Result<(), Refused> {
    let paths = paths();
    let options = game_options(o)?;
    let mut trouble = None;
    let mut write_old = |_: &Options| {
        save_old(o).map_err(|e| {
            trouble = Some(e);
            OptionsError::Io("the old options".into())
        })
    };
    let done = files::save(&Disk, &paths, asked(), &options, &mut write_old);
    if let Some(e) = trouble {
        return Err(e);
    }
    match done {
        // A file that cannot be read or written is told, and the game goes on: what else is
        // kept is still saved, and the next save tries this one again.
        Err(OptionsError::Io(why)) => {
            crate::saves::not_saved::tell("rc2k.toml", &why);
            Ok(())
        }
        other => other.map_err(|e| refusal(&e)),
    }
}

#[cfg(test)]
mod tests {
    /// A damaged options file is copied aside under its own name, in its own folder.
    #[test]
    fn a_damaged_options_file_is_kept_beside_it() {
        let dir = std::env::temp_dir().join(format!("rc2k_damaged_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("rc2k.toml");
        std::fs::write(&file, b"[records\nholder = 1").unwrap();
        assert_eq!(damaged_copy(&file), dir.join("rc2k.toml.damaged"));
        keep_damaged(&file);
        assert_eq!(
            std::fs::read(dir.join("rc2k.toml.damaged")).unwrap(),
            b"[records\nholder = 1"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    use super::*;

    /// The options file is written whole through a name beside it, which does not stay, and is
    /// read back; a missing file is nothing.
    #[test]
    fn the_disk_store_writes_whole_and_reads_back() {
        let dir = std::env::temp_dir().join(format!("rc2k_options_disk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("rc2k.toml");
        assert_eq!(Disk.read(&file).unwrap(), None);
        Disk.write_whole(&file, b"one").unwrap();
        Disk.write_whole(&file, b"two").unwrap();
        assert_eq!(Disk.read(&file).unwrap().as_deref(), Some(&b"two"[..]));
        assert!(!dir.join("rc2k.toml.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The stores' options taken and put back are the same options.
    #[test]
    fn capture_and_apply_round_trip() {
        let _lock = crate::test_support::test_lock();
        let o = crate::test_support::own::owners();
        let loaded = o.menus.screens.loop_flags.read().options_loaded;
        let before = capture(o).unwrap();
        let saved: Vec<Vec<u8>> = options_state::pieces()
            .iter()
            .map(|p| p.read().unwrap())
            .collect();
        assert_eq!(before.to_pieces(), saved);
        apply(o, &before).unwrap();
        let after = capture(o).unwrap();
        // `apply` marks the options loaded, as the game's loader does: put the flag back.
        o.menus.screens.loop_flags.write().options_loaded = loaded;
        assert_eq!(after, before);
    }

    /// With mods that change play in force the stores hold that set's records; the options file
    /// is still given the game's own, and the set's stay in the stores.
    #[test]
    fn the_file_keeps_the_games_records_while_a_play_set_is_in_force() {
        use rc2k_core::mods::play_set::PlaySet;
        let _lock = crate::test_support::test_lock();
        let o = crate::test_support::own::owners();
        // The best times' tables are there, as they are once the menus are set up.
        crate::saves::allocate_best_times::allocate_best_times(
            &o.saves.best_times,
            &o.saves.best_tables,
            &o.system.records().stage_tables(),
            o.system.records().stage_tables().championship(),
        )
        .unwrap();
        let game = capture(o).unwrap();
        let set = PlaySet::from_names(&["faster:0123456789abcdef".to_owned()]);
        let set = set.unwrap_or_else(|e| panic!("{e}"));
        crate::saves::game_records::enter(o, &set).unwrap();
        // A time set with the mods on.
        let mut time = o.saves.rally_times.table_bytes(0);
        time[0] ^= 0x5A;
        o.saves.rally_times.set_table_bytes(0, &time);
        let kept = game_options(o);
        let in_stores = o.saves.rally_times.table_bytes(0);
        crate::saves::game_records::enter(o, &PlaySet::default()).unwrap();
        assert_eq!(kept.unwrap(), game);
        assert_eq!(in_stores, time);
        assert_eq!(capture(o).unwrap(), game);
    }

    /// A file whose bytes differ by position, with the head and the end mark of a real one.
    fn varied_old_file() -> Vec<u8> {
        use rc2k_core::saves::kept;
        let mut file = kept::head(kept::OPTIONS, 0x0BAD_CAFE).to_vec();
        file.extend(
            (0..rc2k_core::options::old_file::FILE_LEN - kept::HEAD_LEN - 4)
                .map(|n| (n.wrapping_mul(2_654_435_761) >> 13) as u8),
        );
        file.extend_from_slice(&kept::END_MARK);
        // The two lists of car numbers (pieces 44 and 45) must end in -1 for the stores' car
        // lists to be rebuilt from them: both are empty lists here.
        let lengths = Options::piece_lengths();
        let start = kept::HEAD_LEN + lengths[..44].iter().sum::<usize>();
        let both = lengths[44] + lengths[45];
        file[start..start + both].fill(0xFF);
        // The audio page's retired switches are off in what the stores hold and write.
        let mut options = rc2k_core::options::old_file::read(&file).unwrap().unwrap();
        options.pages.audio.0[1..4].fill(0);
        rc2k_core::options::old_file::write(&options, 0x0BAD_CAFE)
    }

    /// Runs `body` with the stores holding `options`, then puts the stores' options back.
    fn with_options_in_stores<T>(options: &Options, body: impl FnOnce(Owners<'static>) -> T) -> T {
        let _lock = crate::test_support::test_lock();
        let o = crate::test_support::own::owners();
        let loaded = o.menus.screens.loop_flags.read().options_loaded;
        let before = capture(o).unwrap();
        apply(o, options).unwrap();
        let result = body(o);
        apply(o, &before).unwrap();
        o.menus.screens.loop_flags.write().options_loaded = loaded;
        result
    }

    /// A new options file that cannot be written (a folder has its name) is told to the player
    /// and is no refusal: the save goes on to what else is kept.
    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_written_is_told_and_the_save_goes_on() {
        use rc2k_core::options::old_file;
        let options = old_file::read(&varied_old_file()).unwrap().unwrap();
        let dir = std::env::temp_dir().join(format!("rc2k_options_told_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("rc2k.toml")).unwrap();
        let saved = with_options_in_stores(&options, |o| {
            crate::files::redirect::add("var", &dir.to_string_lossy());
            let saved = save(o);
            crate::files::redirect::clear();
            saved
        });
        assert!(saved.is_ok());
        assert!(!crate::notices::raised_with("rc2k.toml").is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Options read from an old file of varied bytes, put into the game's stores and taken out
    /// again, are written to the old file's very bytes: no store changes, drops or reorders a
    /// piece (the stores are the game's truth between load and save).
    #[test]
    fn old_file_through_the_stores_is_the_same_bytes() {
        use rc2k_core::options::old_file;
        let file = varied_old_file();
        let options = old_file::read(&file).unwrap().unwrap();
        let (again, pieces) = with_options_in_stores(&options, |o| {
            let pieces: Vec<Vec<u8>> = options_state::pieces()
                .iter()
                .map(|p| p.read().unwrap())
                .collect();
            (capture(o).unwrap(), pieces)
        });
        assert_eq!(again.to_pieces(), pieces);
        assert_eq!(old_file::write(&again, 0x0BAD_CAFE), file);
    }

    /// The options of a real-looking old file, written to `rc2k.toml`'s text and read back,
    /// are the same options; the text's checksum is frozen (a key renamed or a field moved
    /// shows here, and makes players' files unreadable).
    #[test]
    fn toml_through_the_stores_is_the_same_options_and_text() {
        use rc2k_core::options::{old_file, toml_file};
        let options = old_file::read(&varied_old_file()).unwrap().unwrap();
        let text = with_options_in_stores(&options, |o| {
            toml_file::write(&capture(o).unwrap(), None).unwrap()
        });
        // The file holds the texts up to their NULs: what a buffer keeps after its NUL is not
        // in the options read back.
        let held = rc2k_core::options::document::Document::from(&options)
            .into_options()
            .unwrap();
        assert_eq!(
            toml_file::read(&text, &Options::default())
                .unwrap()
                .map(|read| read.options),
            Some(held)
        );
        let sum = crate::test_support::hash(text.as_bytes());
        assert_eq!((text.len(), sum), (200_320, 14_046_070_650_433_321_252));
    }

    /// Loading the new file through the stores leaves the stores holding what it said, with
    /// keys it lacks kept as they were: a file of one section changes only that section.
    #[test]
    fn a_partial_toml_changes_only_what_it_names() {
        use rc2k_core::options::toml_file;
        let _lock = crate::test_support::test_lock();
        let o = crate::test_support::own::owners();
        let loaded = o.menus.screens.loop_flags.read().options_loaded;
        let before = capture(o).unwrap();
        let wanted = toml_file::read("[display]\nmenu_mode = 5\n", &before)
            .unwrap()
            .unwrap()
            .options;
        apply(o, &wanted).unwrap();
        let after = capture(o).unwrap();
        apply(o, &before).unwrap();
        o.menus.screens.loop_flags.write().options_loaded = loaded;
        let mut expected = before;
        expected.display.menu_mode = 5;
        assert_eq!(after, expected);
    }
}
