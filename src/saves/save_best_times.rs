//! Writes the best times and scores, `var\hst.dat`.
//!
//! Only when the tables' memory is taken and they are filled (the allocated and loaded flags both
//! 1). A head of 0x10 bytes is made ("R5HS", 0, 0x50004, the time); the file is opened (mode 1:
//! made anew); the head and the six tables `saves::load_best_times` reads are written, each with
//! the size its pair of variables holds; the file is closed. A file that cannot be opened, or a write that falls short, is a failure
//! (the result says which; a short write is logged). Refuses what `resolve_path` refuses.

use crate::clock::packed_local_time::packed_local_time;
use crate::errors::Refused;
use crate::files::handle::{close, open_by_mode};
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
    /// The file could not be opened.
    NotOpened,
    /// A write fell short: the file is not whole (logged).
    Incomplete,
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
    let Some(file) = open_by_mode(crate::saves::load_best_times::PATH, 1)? else {
        return Ok(BestTimesSave::NotOpened);
    };
    let mut whole = crate::files::handle::write_slice(file, &head).1;
    for table in WRITTEN {
        let bytes = saves.best_tables.typed(table).bytes()?;
        whole &= crate::files::handle::write_slice(file, &bytes).1;
    }
    close(file);
    if !whole {
        crate::program_log::log("saves: the best times file was not written whole");
        return Ok(BestTimesSave::Incomplete);
    }
    Ok(BestTimesSave::Written)
}
