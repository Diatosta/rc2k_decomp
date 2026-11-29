//! What the installer's pages set up at their start and take at their end: the drive page's
//! highlight and chosen drive, and when the language page is not shown. The items and their marks:
//! `install::model`. Where the pages' answers lead: `install::flow`.

use crate::Invalid;

/// The rows of the drive page: one per drive letter.
pub const DRIVE_ROWS: usize = 26;

/// The drive page at its start: the highlight on the row of the typed drive letter (lowered)
/// when that row is one of the page's `items` (the rows come after two items). The rows' letters
/// are asked in order from the first (`letter_at`); refused: the letter is on none of them.
pub fn drive_highlight(
    letter: u8,
    letter_at: impl Fn(usize) -> Option<u8>,
    items: usize,
) -> Result<Option<usize>, Invalid> {
    let mut row = 0;
    loop {
        match letter_at(row) {
            Some(at) if at == letter => break,
            Some(_) if row < DRIVE_ROWS => row += 1,
            _ => return Err(Invalid("a drive letter that is on no drive row")),
        }
    }
    let highlight = row + FIRST_DRIVE_ITEM;
    Ok((highlight < items).then_some(highlight))
}

/// The items before the drives on the drive page: its heading and its back.
const FIRST_DRIVE_ITEM: usize = 2;

/// The drive page at its end: the row of the highlighted drive, unless the highlight is on one
/// of the two items before the drives.
pub fn chosen_drive(highlight: usize) -> Option<usize> {
    highlight.checked_sub(FIRST_DRIVE_ITEM)
}

/// Whether the language page is not shown: this version installed already,
/// or at most one language (unsigned).
pub fn language_page_skipped(same_version: bool, languages: u32) -> bool {
    same_version || languages <= 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages() {
        let letters = |n: usize| b"cdf".get(n).copied();
        assert_eq!(drive_highlight(b'd', letters, 10), Ok(Some(3)));
        assert_eq!(drive_highlight(b'd', letters, 3), Ok(None));
        assert!(drive_highlight(b'z', letters, 0xFF).is_err());
        assert_eq!(chosen_drive(3), Some(1));
        assert_eq!(chosen_drive(1), None);
        assert!(language_page_skipped(false, 1));
        assert!(!language_page_skipped(false, 2));
    }
}
