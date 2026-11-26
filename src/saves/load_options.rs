//! Reads the game's kept options, `var\ral.dat`: up to 0x10000 bytes of the file go into the
//! scratch block; it is taken if it is whole (the head and the 69 pieces of 0xB656 bytes in all,
//! then "####"), starts "R5CI" and has 0x50004 at +8. The pieces are the options, applied to the
//! game's state (`saves::options_state`). Then `saves::rebuild_car_lists`, and the loaded flag (0
//! until then) becomes 1. A file that is there and is cut, garbled or out of date is damaged:
//! the player is told (`saves::damaged_file`), nothing of it is applied and the options stay
//! as they were (the game's defaults at start-up). No file is no options, without a word.
//! `saves::save_options` writes the same pieces the other way.

use crate::errors::{BadInput, Refused};
use crate::files::read_file::{ReadResult, read_file_to_buffer};
use crate::memory::plain_buffer::PlainBuffer;
use crate::owners::Owners;
use crate::saves::damaged_file;
use crate::saves::options_state;
use crate::saves::rebuild_car_lists::rebuild_car_lists;
use crate::settings::TEXT_ROOM;
use rc2k_core::options::Options;
use rc2k_core::saves::kept::{self, KeptRead};
use rc2k_core::strings::own::id::DAMAGED_FILE;

/// Where the function works: the game's own places, or a test's.
pub struct Places<'a> {
    /// The buffer the file is read into.
    pub file: &'a crate::memory::plain_buffer::PlainBuffer<65536>,
    /// Sets the loaded flag.
    pub set_loaded: &'a dyn Fn(bool),
    /// Puts the options read into the game's state.
    pub apply: &'a mut dyn FnMut(&Options) -> Result<(), Refused>,
    pub rebuild_car_lists: &'a mut dyn FnMut() -> Result<(), BadInput>,
}

/// The file's name as the notice says it.
const FILE_NAME: &str = "ral.dat";

/// What the options file came to: its options are in the game when it was taken.
pub fn load_options(path: &PlainBuffer<12>, places: &mut Places) -> Result<KeptRead, Refused> {
    (places.set_loaded)(false);
    let file = places.file;
    let read = read_file_to_buffer(
        &crate::files::cstring_in(&path.read())?,
        file,
        TEXT_ROOM + 1,
        0,
    )?;
    let block = file.read_at(0, TEXT_ROOM as usize + 1, "the options file")?;
    take_options(read, &block, places)
}

/// The file just read (`read` says how; `block` is the buffer) judged and, when it is whole,
/// applied.
fn take_options(read: ReadResult, block: &[u8], places: &mut Places) -> Result<KeptRead, Refused> {
    let pieces = match kept::judge_pieces(
        read.bytes_read,
        read.ok,
        block,
        kept::OPTIONS,
        &Options::piece_lengths(),
    ) {
        kept::PiecesFile::Absent => return Ok(KeptRead::Absent),
        kept::PiecesFile::Damaged(why) => {
            damaged_file::tell(DAMAGED_FILE, FILE_NAME, why);
            return Ok(KeptRead::Damaged);
        }
        kept::PiecesFile::Whole(pieces) => pieces,
    };
    let mut options = Options::default();
    if !options.take_pieces(&pieces) {
        return Err(BadInput("the options' pieces do not fit the model").into());
    }
    (places.apply)(&options)?;
    (places.rebuild_car_lists)()?;
    (places.set_loaded)(true);
    Ok(KeptRead::Taken)
}

pub(super) fn load_game_options(o: Owners<'static>) -> Result<KeptRead, Refused> {
    let menus = o.menus;
    load_options(
        &o.saves.files.options_path,
        &mut Places {
            file: &o.system.work().files.buffer,
            set_loaded: &|loaded| menus.screens.loop_flags.write().options_loaded = loaded,
            apply: &mut |options| options_state::apply(o, options),
            rebuild_car_lists: &mut || rebuild_car_lists(&o.data.cars),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// An options file: the head, each piece filled with `fill`, and the end mark.
    fn file(fill: u8) -> Vec<u8> {
        let lengths = Options::piece_lengths();
        let pieces: Vec<Vec<u8>> = lengths.iter().map(|&len| vec![fill; len]).collect();
        let refs: Vec<&[u8]> = pieces.iter().map(Vec::as_slice).collect();
        kept::options_file(0, &refs)
    }

    /// What `take_options` did with a file: the answer, how many times the options were applied
    /// and the loaded flag's last value.
    fn taken(read: ReadResult, block: &[u8]) -> (KeptRead, u32, bool) {
        let applied = Cell::new(0);
        let loaded = Cell::new(false);
        let cars = RefCell::new(0);
        let set_loaded = |value: bool| loaded.set(value);
        let mut apply = |_: &Options| {
            applied.set(applied.get() + 1);
            Ok(())
        };
        let mut rebuild = || {
            *cars.borrow_mut() += 1;
            Ok(())
        };
        let buffer = PlainBuffer::new([0; 65536]);
        let mut places = Places {
            file: &buffer,
            set_loaded: &set_loaded,
            apply: &mut apply,
            rebuild_car_lists: &mut rebuild,
        };
        let answer = take_options(read, block, &mut places).unwrap();
        (answer, applied.get(), loaded.get())
    }

    fn read(bytes_read: Option<u32>, ok: bool) -> ReadResult {
        ReadResult { ok, bytes_read }
    }

    /// A buffer of `len` bytes holding `file` at its start and `stale` after it.
    fn buffer_of(file: &[u8], stale: u8) -> Vec<u8> {
        let mut block = vec![stale; 65536];
        block[..file.len()].copy_from_slice(file);
        block
    }

    /// A whole file is applied; none of a cut, garbled or out-of-date one is, whatever the
    /// buffer still holds after the file's end; no file is nothing.
    #[test]
    fn only_a_whole_file_is_applied() {
        let whole = file(7);
        let len = whole.len() as u32;
        assert_eq!(
            taken(read(Some(len), true), &buffer_of(&whole, 0)),
            (KeptRead::Taken, 1, true)
        );
        // The buffer holds a whole file's bytes and the read gave less of the new file.
        for cut in [0, 1, kept::HEAD_LEN as u32, len / 2, len - 1] {
            assert_eq!(
                taken(read(Some(cut), true), &buffer_of(&whole, 0)),
                (KeptRead::Damaged, 0, false),
                "cut at {cut}"
            );
        }
        assert_eq!(
            taken(read(Some(len), false), &buffer_of(&whole, 0)),
            (KeptRead::Damaged, 0, false)
        );
        assert_eq!(
            taken(read(None, false), &buffer_of(&whole, 0)),
            (KeptRead::Absent, 0, false)
        );
        let mut garbled = whole.clone();
        garbled[..4].copy_from_slice(b"JUNK");
        assert_eq!(
            taken(read(Some(len), true), &buffer_of(&garbled, 0)),
            (KeptRead::Damaged, 0, false)
        );
        let mut out_of_date = whole.clone();
        let end = out_of_date.len() - 4;
        out_of_date[end..].copy_from_slice(b"????");
        assert_eq!(
            taken(read(Some(len), true), &buffer_of(&out_of_date, 0)),
            (KeptRead::Damaged, 0, false)
        );
        assert_eq!(
            taken(read(Some(64), true), &vec![0xAB; 65536]),
            (KeptRead::Damaged, 0, false)
        );
    }
}
