//! Writes the best times and scores, `var\hst.dat`.
//!
//! Only when the tables' memory is taken and they are filled (the allocated and loaded flags both
//! 1). A head of 0x10 bytes is made ("R5HS", 0, 0x50004, the time), then the six tables
//! `saves::load_best_times` reads, each with the size its pair of variables holds; the file is
//! written whole or not at all (`files::write_file`), so a save that is cut leaves the times
//! that were kept. Refuses what `resolve_path` refuses.

use crate::clock::packed_local_time::packed_local_time;
use crate::errors::Refused;
use crate::files::write_file::write_file_or_why;
use crate::saves::owner::Saves;

/// The tables of `allocate_best_times` the file holds, in the file's order.
const WRITTEN: [usize; 6] = [1, 2, 3, 4, 7, 8];

/// What became of a save of the best times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BestTimesSave {
    /// The file was written whole.
    Written,
    /// The tables are not taken and filled yet: nothing was written.
    NotReady,
    /// The file could not be written (told, `saves::not_saved`): the one from before is kept.
    NotWritten,
}

impl BestTimesSave {
    /// Whether the file was written whole.
    pub fn is_written(self) -> bool {
        self == BestTimesSave::Written
    }
}

/// On the game's own file and tables: what became of the write.
pub fn in_game(o: crate::owners::Owners<'static>) -> Result<BestTimesSave, Refused> {
    crate::saves::game_records::as_the_game(o, || write_tables(o.saves))
}

fn write_tables(saves: &Saves) -> Result<BestTimesSave, Refused> {
    let best_times = &saves.best_times;
    if !best_times.is_ready() {
        return Ok(BestTimesSave::NotReady);
    }
    let head =
        rc2k_core::saves::kept::head(rc2k_core::saves::kept::BEST_TIMES, packed_local_time());
    let mut file = head.to_vec();
    for table in WRITTEN {
        file.extend(saves.best_tables.typed(table).bytes()?);
    }
    let path = crate::saves::load_best_times::PATH;
    Ok(match write_file_or_why(path, &file)? {
        Ok(()) => BestTimesSave::Written,
        Err(why) => {
            crate::saves::not_saved::tell(&crate::files::ansi_text(path), &why.to_string());
            BestTimesSave::NotWritten
        }
    })
}
