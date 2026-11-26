//! The installer's variables that stand outside the run's own state:
//! - `InstallVars`: run from the CD and the Clio's car found;
//! - the drive page's rows (`DriveRows`);
//! - the credits' texts (`CREDIT_TEXTS`).

use std::cell::{Cell, RefCell};

/// The Clio's car file, `files\b\obj0570.ro3`.
pub const CLIO_FILE: &[u8] = b"files\\b\\obj0570.ro3";

/// The credits' texts the strings name, by number: the first texts, the Clio's name and its
/// descriptions in the languages.
pub const CREDIT_TEXTS: [&[u8]; 12] = [
    b"\xe5",
    b"umlaut",
    b"\xa7",
    b"Craig Griffiths",
    b"renault clio sport V6 (A7)",
    b"solution F tuned V6\nRS 24 valves",
    b"V6 24 soupapes\n\tde\x02v\x02eloppe par sol\x01ution F",
    b"11.2:1",
    b"rear wheel",
    b"traction arri\xe8re",
    b"\xb7 Renault Sport developed chassis and\n  engine rekindles the spirit of the\n  legendary mid-engined Renault 5 turbo\n\n\xb7 mid-engine layout for optimal weight\n  distribution and dynamic performance\n\n\xb7 the 3 litre V6 24V engine delivers\n  over 280bhp in race trim\n\n\xb7 developed for a one-make racing\n  series with a limited production\n  run of road-going models\n\n",
    b"\xb7 les ch\xe2ssis et moteur d\xe9velopp\xe9s par\n  Renault Sport reprennent l'esprit du\n  l\xe9gendaire moteur central de la\n  Renault 5 turbo\n\n\xb7 support moteur central pour une\n  parfaite r\xe9partition du poids et des\n  performances optimales\n\n\xb7 le moteur 3 litres, V6 24 soupapes\n  produit plus de 280 ch. en course\n\n\xb7 d\xe9velopp\xe9e pour des courses\n  exclusives et en serie limit\xe9e",
];

pub struct InstallVars {
    /// The game runs from the CD (`install::check_at_start`).
    pub running_from_cd: Cell<bool>,
    /// The Clio's car file is there.
    pub has_clio: Cell<bool>,
}

impl InstallVars {
    pub const fn new() -> Self {
        InstallVars {
            running_from_cd: Cell::new(false),
            has_clio: Cell::new(false),
        }
    }
}

/// The rows of the drive page: one per drive letter.
pub const DRIVE_ROW_COUNT: usize = 26;

/// A drive page row: the drive's letter (the row's text is the letter, a colon, then `free`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct DriveRow {
    letter: u8,
    free: Vec<u8>,
}

/// The drive page's rows. A row starts as its own letter alone; the drives found take the first
/// rows, in order, each with its free space's text.
pub struct DriveRows(RefCell<[DriveRow; DRIVE_ROW_COUNT]>);

impl DriveRows {
    pub const fn new() -> Self {
        let mut rows = [const {
            DriveRow {
                letter: 0,
                free: Vec::new(),
            }
        }; DRIVE_ROW_COUNT];
        let mut n = 0;
        while n < DRIVE_ROW_COUNT {
            rows[n].letter = b'a' + n as u8;
            n += 1;
        }
        Self(RefCell::new(rows))
    }

    /// Row `row` made the drive `letter` with `free` after its colon. A row past the page's
    /// is left out.
    pub fn set(&self, row: usize, letter: u8, free: &[u8]) {
        if let Some(row) = self.0.borrow_mut().get_mut(row) {
            *row = DriveRow {
                letter,
                free: free.to_vec(),
            };
        }
    }

    /// Row `row`'s drive letter; `None` for a row past the page's.
    pub fn letter(&self, row: usize) -> Option<u8> {
        self.0.borrow().get(row).map(|row| row.letter)
    }

    /// Row `row`'s text: the letter, a colon and the free space's text; `None` for a row past
    /// the page's.
    pub fn text(&self, row: usize) -> Option<Vec<u8>> {
        self.0.borrow().get(row).map(|row| {
            let mut text = vec![row.letter, b':'];
            text.extend_from_slice(&row.free);
            text
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_its_letter_until_a_drive_takes_it() {
        let rows = DriveRows::new();
        assert_eq!(rows.text(0).unwrap(), b"a:");
        assert_eq!(rows.text(25).unwrap(), b"z:");
        assert!(rows.text(26).is_none());
        rows.set(0, b'c', b" 2MB");
        assert_eq!(rows.text(0).unwrap(), b"c: 2MB");
        assert_eq!(rows.letter(0), Some(b'c'));
        assert_eq!(rows.text(1).unwrap(), b"b:");
        rows.set(40, b'q', b"");
        assert_eq!(rows.letter(40), None);
    }

    #[test]
    fn the_credits_end_at_their_own_nul() {
        assert!(CREDIT_TEXTS.iter().all(|text| !text.contains(&0)));
        assert_eq!(CREDIT_TEXTS[3], b"Craig Griffiths");
    }
}
