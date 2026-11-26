//! Reads the best times and scores, `var\hst.dat`.
//!
//! First `saves::allocate_best_times`; the file is opened (mode 0); its head of 0x10 bytes must
//! start "R5HS" and have 0x50004 at +8; then six of the tables are read straight from the file,
//! each with the size its pair of variables holds (tables 1, 2, 3, 4, 7 and 8 of
//! `allocate_best_times`: 0xBB8 bytes, an entry of 0x618 a stage, 0x15E0, 0xDB60, 0xDB60, an entry
//! a stage again); the file is closed and `loaded` = 1. The tables are put in place only when all
//! of them were read whole: a file that is cut short, fails to read or has another head is damaged,
//! the player is told (`saves::damaged_file`) and every table stays as it was (the defaults).
//! No file is no times, without a word. Refuses what `resolve_path` and `allocate_best_times`
//! refuse.

use crate::errors::Refused;
use crate::files::handle::{close, open_by_mode};
use crate::saves::allocate_best_times::allocate_best_times;
use crate::saves::damaged_file;
use crate::saves::owner::Saves;
use crate::system::owner::System;
use rc2k_core::saves::kept::{KeptRead, why};
use rc2k_core::strings::own::id::DAMAGED_FILE;

/// The best times file's name.
pub static PATH: [u8; 12] = *b"var\\hst.dat\0";
/// The path's length without its NUL.
pub(super) const PATH_LEN: usize = 11;

const HEAD_LEN: usize = rc2k_core::saves::kept::HEAD_LEN;
/// The tables of `allocate_best_times` the file holds, in the file's order.
const READ: [usize; 6] = [1, 2, 3, 4, 7, 8];

/// On the game's own file and tables: what the file came to (the tables are in the game when it
/// was taken).
pub fn load_game_best_times(saves: &Saves, system: &System) -> Result<KeptRead, Refused> {
    let best_times = &saves.best_times;
    allocate_best_times(
        best_times,
        &saves.best_tables,
        &system.records().stage_tables(),
        system.records().stage_tables().championship(), // g_recordTable
    )?;
    let Some(file) = open_by_mode(&PATH[..PATH_LEN], 0)? else {
        return Ok(KeptRead::Absent);
    };
    let read = read_tables(saves, &mut |into| {
        crate::files::handle::read_slice(file, into)
    });
    close(file);
    match read? {
        FileTables::Whole(tables) => {
            for TableBytes { table, bytes } in tables {
                saves.best_tables.typed(table).set_bytes(&bytes)?;
            }
            best_times.state_mut().loaded = true;
            Ok(KeptRead::Taken)
        }
        FileTables::Damaged(why) => {
            damaged_file::tell(DAMAGED_FILE, "hst.dat", why);
            Ok(KeptRead::Damaged)
        }
    }
}

/// One table's bytes as the file holds them.
struct TableBytes {
    /// The table's number among the allocated ones.
    table: usize,
    bytes: Vec<u8>,
}

/// What the file turned out to hold.
enum FileTables {
    /// Every table, read whole.
    Whole(Vec<TableBytes>),
    /// The file is damaged, and why.
    Damaged(&'static str),
}

/// The file's tables, each with its number, read whole; or why the file is damaged.
/// `read_slice` fills a slice from the file: how many bytes it gave and whether the read worked.
fn read_tables(
    saves: &Saves,
    read_slice: &mut dyn FnMut(&mut [u8]) -> (u32, bool),
) -> Result<FileTables, Refused> {
    let mut head = [0; HEAD_LEN];
    let (got, ok) = read_slice(&mut head);
    if !ok {
        return Ok(FileTables::Damaged(why::UNREADABLE));
    }
    if got as usize != HEAD_LEN {
        return Ok(FileTables::Damaged(why::CUT_SHORT));
    }
    if !rc2k_core::saves::kept::head_ok(&head, rc2k_core::saves::kept::BEST_TIMES) {
        return Ok(FileTables::Damaged(why::WRONG_KIND));
    }
    let mut tables = Vec::with_capacity(READ.len());
    for table in READ {
        let mut bytes = saves.best_tables.typed(table).bytes()?;
        let (got, ok) = read_slice(&mut bytes);
        if !ok {
            return Ok(FileTables::Damaged(why::UNREADABLE));
        }
        if got as usize != bytes.len() {
            return Ok(FileTables::Damaged(why::CUT_SHORT));
        }
        tables.push(TableBytes { table, bytes });
    }
    Ok(FileTables::Whole(tables))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::saves::kept;

    /// A file of the six tables as `read_tables` takes them, then the stream of its bytes as a
    /// reader gives them (as many as are left, up to the slice's length).
    fn stream(file: Vec<u8>) -> impl FnMut(&mut [u8]) -> (u32, bool) {
        let mut at = 0;
        move |into: &mut [u8]| {
            let n = into.len().min(file.len() - at);
            into[..n].copy_from_slice(&file[at..at + n]);
            at += n;
            (n as u32, true)
        }
    }

    /// The tables are handed over only when the whole file is there: a file cut anywhere (in the
    /// head, between two tables, inside one), garbage and a failed read give none of them.
    #[test]
    fn the_tables_come_whole_or_not_at_all() {
        let _lock = crate::test_support::test_lock();
        let o = crate::test_support::own::owners();
        allocate_best_times(
            &o.saves.best_times,
            &o.saves.best_tables,
            &o.system.records().stage_tables(),
            o.system.records().stage_tables().championship(),
        )
        .unwrap();
        let mut file = kept::head(kept::BEST_TIMES, 0).to_vec();
        for table in READ {
            file.extend(vec![
                table as u8;
                o.saves.best_tables.typed(table).bytes().unwrap().len()
            ]);
        }
        let FileTables::Whole(tables) = read_tables(o.saves, &mut stream(file.clone())).unwrap()
        else {
            panic!("a whole file reads");
        };
        assert_eq!(tables.len(), READ.len());
        assert!(
            tables
                .iter()
                .all(|t| t.bytes.iter().all(|&b| b == t.table as u8))
        );
        for cut in [0, 5, HEAD_LEN, HEAD_LEN + 1, file.len() / 2, file.len() - 1] {
            let cut_file = file[..cut].to_vec();
            assert!(
                matches!(
                    read_tables(o.saves, &mut stream(cut_file)).unwrap(),
                    FileTables::Damaged(_)
                ),
                "cut at {cut}"
            );
        }
        let mut garbage = file.clone();
        garbage[..4].copy_from_slice(b"JUNK");
        assert!(matches!(
            read_tables(o.saves, &mut stream(garbage)).unwrap(),
            FileTables::Damaged(_)
        ));
        assert!(matches!(
            read_tables(o.saves, &mut |_| (0, false)).unwrap(),
            FileTables::Damaged(_)
        ));
    }
}
