//! The load screen's Mods pages: the saved states the mods' programs can go on from (their entries
//! of `Place::SavedGames`), listed after the saved games' Auto page, ten to a page as the game's
//! own pages list its saved games. With no entry there is no Mods page, and the list's pages are
//! the game's. A saving screen never shows them, as it never shows the Auto page.

use crate::saves::auto_slots::{Kind, ListUse, SAVEGAME_PAGE};
use crate::screens::captions::two_digits;

/// The rows of a page: the game's ten saved games' rows.
pub const PER_PAGE: usize = 10;

/// The first Mods page: the one after the Auto page.
pub const FIRST_PAGE: u32 = SAVEGAME_PAGE + 1;

/// How many Mods pages `entries` entries fill: none for none.
pub fn pages(entries: usize) -> u32 {
    entries.div_ceil(PER_PAGE) as u32
}

/// The last page of the saved games' list on a screen for `using`: on a loading screen the last
/// Mods page (the Auto page when there are none), on a saving screen the player's last page.
pub fn last_page(using: ListUse, entries: usize) -> u32 {
    match using {
        ListUse::Loading => SAVEGAME_PAGE + pages(entries),
        ListUse::Saving => Kind::Savegame.last_page(using),
    }
}

/// The saved games' list's page one on (`up`, past the last to the first) or back (before the
/// first to the last), on a screen for `using` with `entries` Mods entries.
pub fn step_page(page: u32, up: bool, using: ListUse, entries: usize) -> u32 {
    let last = last_page(using, entries);
    if up {
        if page >= last { 0 } else { page + 1 }
    } else if page == 0 || page > last {
        last
    } else {
        page - 1
    }
}

/// The page a screen for `using` opens on when the list remembers `page`: a page that is gone (the
/// Mods entries are fewer than when it was left) is the last there is.
pub fn page_to_open(page: u32, using: ListUse, entries: usize) -> u32 {
    page.min(last_page(using, entries))
}

/// The Mods page `page` is, counted from 0; none for the game's own pages.
pub fn mods_page(page: u32) -> Option<u32> {
    page.checked_sub(FIRST_PAGE)
}

/// The entry that row `item` (the menu's item, 1 to 10) of page `page` shows: its place in the
/// list of the mods' entries. None for a page of the game's, a row past the page's, or a row past
/// the entries.
pub fn entry_of(page: u32, item: u32, entries: usize) -> Option<usize> {
    let k = mods_page(page)? as usize;
    let row = (item as usize).checked_sub(1).filter(|&r| r < PER_PAGE)?;
    let at = k * PER_PAGE + row;
    (at < entries).then_some(at)
}

/// The caption and the rows' ten numbers of Mods page `page`: `caption` (the word in the game's
/// language) alone when there is one Mods page, with the page's number and how many after it when
/// there are more ("Mods 2/3"); the rows numbered on from the first page's 00. None for a page of
/// the game's.
pub fn numbers(page: u32, entries: usize, caption: &[u8]) -> Option<(Vec<u8>, Vec<Vec<u8>>)> {
    let k = mods_page(page)?;
    let mut text = caption.to_vec();
    let count = pages(entries);
    if count > 1 {
        text.extend_from_slice(format!(" {}/{count}", k + 1).as_bytes());
    }
    text.push(0);
    let first = k * PER_PAGE as u32;
    Some((
        text,
        (first..first + PER_PAGE as u32).map(two_digits).collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ListUse::{Loading, Saving};

    #[test]
    fn with_no_entry_the_list_is_the_games() {
        for page in 0..=SAVEGAME_PAGE {
            for up in [false, true] {
                for using in [Loading, Saving] {
                    assert_eq!(
                        step_page(page, up, using, 0),
                        Kind::Savegame.step_page(page, up, using),
                        "{page} {up} {using:?}"
                    );
                }
            }
            assert_eq!(
                page_to_open(page, Saving, 0),
                Kind::Savegame.page_to_open(page, Saving)
            );
            assert_eq!(entry_of(page, 1, 5), None);
            assert_eq!(numbers(page, 5, b"Mods"), None);
        }
        assert_eq!(last_page(Loading, 0), SAVEGAME_PAGE);
    }

    #[test]
    fn the_mods_pages_follow_the_auto_page_when_loading_only() {
        assert_eq!(pages(1), 1);
        assert_eq!(pages(10), 1);
        assert_eq!(pages(11), 2);
        assert_eq!(step_page(SAVEGAME_PAGE, true, Loading, 3), FIRST_PAGE);
        assert_eq!(step_page(FIRST_PAGE, true, Loading, 3), 0);
        assert_eq!(step_page(0, false, Loading, 3), FIRST_PAGE);
        assert_eq!(step_page(FIRST_PAGE, true, Loading, 15), FIRST_PAGE + 1);
        assert_eq!(step_page(0, false, Loading, 15), FIRST_PAGE + 1);
        assert_eq!(step_page(FIRST_PAGE + 1, false, Loading, 15), FIRST_PAGE);
        // A saving screen never reaches them.
        assert_eq!(step_page(SAVEGAME_PAGE - 1, true, Saving, 15), 0);
        assert_eq!(step_page(0, false, Saving, 15), SAVEGAME_PAGE - 1);
        // A page left that is gone opens as the last there is; one that is there as itself.
        assert_eq!(page_to_open(FIRST_PAGE + 1, Loading, 3), FIRST_PAGE);
        assert_eq!(page_to_open(FIRST_PAGE, Loading, 0), SAVEGAME_PAGE);
        assert_eq!(page_to_open(FIRST_PAGE, Loading, 3), FIRST_PAGE);
        assert_eq!(page_to_open(4, Loading, 0), 4);
        // A page remembered past the list steps back onto it.
        assert_eq!(step_page(FIRST_PAGE + 4, false, Loading, 3), FIRST_PAGE);
    }

    #[test]
    fn a_row_shows_its_entry_and_the_numbers_go_on_from_page_to_page() {
        assert_eq!(entry_of(FIRST_PAGE, 1, 3), Some(0));
        assert_eq!(entry_of(FIRST_PAGE, 3, 3), Some(2));
        assert_eq!(entry_of(FIRST_PAGE, 4, 3), None);
        assert_eq!(entry_of(FIRST_PAGE, 0, 3), None);
        assert_eq!(entry_of(FIRST_PAGE, 11, 30), None);
        assert_eq!(entry_of(FIRST_PAGE + 1, 2, 15), Some(11));
        let (caption, numbers) = numbers(FIRST_PAGE, 3, b"Mods").unwrap();
        assert_eq!(caption, b"Mods\0");
        assert_eq!((&numbers[0][..], &numbers[9][..]), (&b"00"[..], &b"09"[..]));
        let (caption, numbers) = super::numbers(FIRST_PAGE + 1, 25, b"Mods").unwrap();
        assert_eq!(caption, b"Mods 2/3\0");
        assert_eq!((&numbers[0][..], &numbers[9][..]), (&b"10"[..], &b"19"[..]));
        // Every number of the most entries fits its four bytes.
        let most = rc2k_program::limits::MAX_SAVED_GAME_ENTRIES;
        let last = FIRST_PAGE + pages(most) - 1;
        assert!(
            super::numbers(last, most, b"Mods")
                .unwrap()
                .1
                .iter()
                .all(|n| n.len() < 4)
        );
    }
}
