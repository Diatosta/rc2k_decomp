//! The auto-saved replays and saved games, kept apart from the slots the player saves into: ten
//! saved games (`savedata\savegame\auto0` .. `auto9`) and twenty replays (`savedata\replay\auto0`
//! .. `auto19`), as many as a page of their list holds. A save goes to the file after the newest
//! one (an empty one first), so the oldest is the one replaced; the lists show them as one more
//! page, "Auto", newest first. Which file a row of the page shows is worked out from the files'
//! own time stamps (the head's time word, to the minute), and a tie is told apart by the order
//! the files are written in.

use crate::menu::event::EventKind;

/// The most files of a kind.
const MOST: usize = 20;

/// The first listed slot of the Auto page: the lists' names for it follow the player's 100 (a
/// row of the page is a listed slot, whichever file it shows).
pub const FIRST_LISTED: u32 = 100;

/// The saved games' list's last page, the Auto one (pages of ten, counted from 0).
pub const SAVEGAME_PAGE: u32 = 10;

/// The replays' list's last page, the Auto one (pages of twenty, counted from 0).
pub const REPLAY_PAGE: u32 = 5;

/// The saved games' list: the player's slots and the Auto page's rows.
pub const LISTED_SAVEGAMES: u32 = FIRST_LISTED + Kind::Savegame.count() as u32;

/// The replays' list: the player's slots and the Auto page's rows.
pub const LISTED_REPLAYS: u32 = FIRST_LISTED + Kind::Replay.count() as u32;

/// The time stamp of each file's head (as many as the kind has files), none for a file that is
/// not there (or whose head is not a head of its kind).
pub type Stamps = [Option<u32>];

/// What a list screen is for. A saving screen shows the player's pages only: the Auto page is
/// read-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListUse {
    Loading,
    Saving,
}

/// What an auto-saved file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Replay,
    Savegame,
}

impl Kind {
    /// How many auto files the kind has: what a page of its list holds.
    pub const fn count(self) -> usize {
        match self {
            Kind::Replay => 20,
            Kind::Savegame => 10,
        }
    }

    /// The Auto page of the kind's list, which is its last page when loading.
    pub const fn auto_page(self) -> u32 {
        match self {
            Kind::Replay => REPLAY_PAGE,
            Kind::Savegame => SAVEGAME_PAGE,
        }
    }

    /// The last page the kind's list shows on a screen of this use: the Auto page when loading,
    /// the last of the player's pages when saving.
    pub const fn last_page(self, using: ListUse) -> u32 {
        match using {
            ListUse::Loading => self.auto_page(),
            ListUse::Saving => self.auto_page() - 1,
        }
    }

    /// The page a screen of this use opens on when the list remembers `page`: the Auto page is
    /// not opened on a saving screen, the last of the player's pages is.
    pub fn page_to_open(self, page: u32, using: ListUse) -> u32 {
        page.min(self.last_page(using))
    }

    /// The page one on (`up`, past the last page to 0) or back (below 0 to the last page), signed.
    pub fn step_page(self, page: u32, up: bool, using: ListUse) -> u32 {
        let last = self.last_page(using);
        if up {
            let next = page.wrapping_add(1);
            if (next as i32) > last as i32 { 0 } else { next }
        } else {
            let before = page.wrapping_sub(1);
            if (before as i32) < 0 { last } else { before }
        }
    }

    /// The path of auto file `file` (without its end mark; a replay's own-format file has an
    /// extension added, as a slot's has).
    pub fn path(self, file: usize) -> Vec<u8> {
        let folder: &[u8] = match self {
            Kind::Replay => b"savedata\\replay\\auto",
            Kind::Savegame => b"savedata\\savegame\\auto",
        };
        let mut path = folder.to_vec();
        path.extend_from_slice(file.to_string().as_bytes());
        path
    }

    /// The row of the Auto page that a listed slot is, if it is one.
    pub fn row_of(self, listed: u32) -> Option<usize> {
        listed
            .checked_sub(FIRST_LISTED)
            .map(|row| row as usize)
            .filter(|&row| row < self.count())
    }
}

/// The replay slot (`race::viewer::ReplayFile`'s number) that the replays' list's slot `listed`
/// stands for: the slot itself, or for a row of the Auto page the file it shows. "None chosen"
/// stays none.
pub fn replay_slot(listed: Option<u32>, rows: Rows) -> Option<u32> {
    let listed = listed?;
    Some(
        match Kind::Replay.row_of(listed).and_then(|row| rows.file(row)) {
            Some(file) => crate::race::viewer::AUTO_FROM + file as u32,
            None => listed,
        },
    )
}

/// How a damaged slot is named to the player: a slot's number from 1, or the Auto page's row
/// ("auto 3").
pub fn label(kind: Kind, listed: u32) -> String {
    match kind.row_of(listed) {
        Some(row) => format!("auto {}", row + 1),
        None => (listed + 1).to_string(),
    }
}

/// Which file each row of the Auto page shows: row 0 the newest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rows {
    files: [u8; MOST],
    len: usize,
}

impl Rows {
    /// The rows of a kind's files nothing has been saved in yet: in the files' order.
    pub const fn in_order(kind: Kind) -> Rows {
        let mut files = [0; MOST];
        let mut file = 0;
        while file < kind.count() {
            files[file] = file as u8;
            file += 1;
        }
        Rows {
            files,
            len: kind.count(),
        }
    }

    /// The file row `row` shows.
    pub fn file(self, row: usize) -> Option<usize> {
        (row < self.len).then(|| usize::from(self.files[row]))
    }
}

/// The file written last: the one with the latest stamp, and of several with the same stamp
/// (saves in one minute) the last of them in the order the files are written in.
pub fn newest(stamps: &Stamps) -> Option<usize> {
    let count = stamps.len();
    let latest = stamps.iter().flatten().max()?;
    let is_latest = |file: usize| stamps[file] == Some(*latest);
    // The latest files follow each other (round the files); the newest ends the run.
    (0..count)
        .rev()
        .find(|&file| is_latest(file) && !is_latest((file + 1) % count))
        // Every file with one stamp: the last of them in the order is the newest.
        .or(Some(count - 1))
}

/// How many files back from the newest one `file` was written.
fn age(count: usize, newest: usize, file: usize) -> usize {
    (newest + count - file) % count
}

/// The Auto page's rows: the files newest first, the files with nothing in them after.
pub fn rows(stamps: &Stamps) -> Rows {
    let count = stamps.len();
    let newest = newest(stamps).unwrap_or(0);
    let mut files = [0u8; MOST];
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|&file| match stamps[file] {
        Some(stamp) => (false, std::cmp::Reverse(stamp), age(count, newest, file)),
        None => (true, std::cmp::Reverse(0), file),
    });
    for (row, file) in order.into_iter().enumerate() {
        files[row] = file as u8;
    }
    Rows { files, len: count }
}

/// The file the next save goes to: the first one with nothing in it after the newest, else the
/// oldest.
pub fn next_file(stamps: &Stamps) -> usize {
    let count = stamps.len();
    let Some(newest) = newest(stamps) else {
        return 0;
    };
    (1..=count)
        .map(|step| (newest + step) % count)
        .find(|&file| stamps[file].is_none())
        .unwrap_or_else(|| {
            // Every file is in use: the oldest is the last row.
            rows(stamps).file(count - 1).unwrap_or(0)
        })
}

/// The number the name gives the stage in its rally: in a championship (the A8's too), the one
/// after those done so far in the section (counted at the stage's review, before it is counted
/// as done); other events have none. The event is told by its kind: the menus' event type stays
/// the single rally's whatever is played.
pub fn stage_in_rally(event_kind: EventKind, stages_done: u32) -> Option<u32> {
    event_kind.is_championship().then(|| stages_done + 1)
}

/// The longest a name may be, its NUL left out (the slot's 0x20 bytes).
pub const NAME_LEN: usize = 0x1F;

/// The words of an auto save's name.
#[derive(Clone, Copy, Debug)]
pub struct Name<'a> {
    /// The car's short name.
    pub car: &'a [u8],
    /// The stage's name.
    pub place: &'a [u8],
    /// The number of the stage in its rally, in a championship.
    pub stage_in_rally: Option<u32>,
    /// The save's time stamp: its hour and minute are named.
    pub stamp: u32,
}

/// The shortest a part of the name is cut to.
const LEAST: usize = 3;

/// The name of an auto save, "206 WRC Hafren S3 14:07": the car, the stage, the stage's number
/// in the rally (a championship's) and the time of day. `fits` says whether a name is narrow
/// enough for the list's column (or why it cannot say); when it is not, the longer of the car
/// and the stage loses its last letter, until it fits or both are short.
pub fn name<E>(parts: &Name, mut fits: impl FnMut(&[u8]) -> Result<bool, E>) -> Result<Vec<u8>, E> {
    let (hour, minute) = ((parts.stamp >> 6) & 31, parts.stamp & 63);
    let mut tail = Vec::new();
    if let Some(number) = parts.stage_in_rally {
        tail.extend_from_slice(format!(" S{number}").as_bytes());
    }
    tail.extend_from_slice(format!(" {hour:02}:{minute:02}").as_bytes());
    let (mut car, mut place) = (parts.car.to_vec(), parts.place.to_vec());
    loop {
        let mut text = car.clone();
        if !car.is_empty() && !place.is_empty() {
            text.push(b' ');
        }
        text.extend_from_slice(&place);
        text.extend_from_slice(&tail);
        let longer = if car.len() > place.len() {
            &mut car
        } else {
            &mut place
        };
        if (text.len() <= NAME_LEN && fits(&text)?) || longer.len() <= LEAST {
            text.truncate(NAME_LEN);
            return Ok(text);
        }
        // A trailing space is no loss of meaning, but not worth showing.
        longer.pop();
        while longer.last() == Some(&b' ') {
            longer.pop();
        }
    }
}

/// A car's short name: its name without the class mark ("(A8)") and without the make (the first
/// word), when there is more than one word.
pub fn short_car_name(name: &[u8]) -> &[u8] {
    let name = match name.windows(2).rposition(|pair| pair == b" (") {
        Some(at) if name.ends_with(b")") => &name[..at],
        _ => name,
    };
    match name.iter().position(|&b| b == b' ') {
        Some(space) if space + 1 < name.len() => &name[space + 1..],
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 2] = [Kind::Replay, Kind::Savegame];

    #[test]
    fn loading_lists_end_with_the_auto_page() {
        use ListUse::Loading;
        assert_eq!(Kind::Replay.step_page(5, true, Loading), 0);
        assert_eq!(Kind::Replay.step_page(0, false, Loading), 5);
        assert_eq!(Kind::Replay.step_page(2, false, Loading), 1);
        assert_eq!(Kind::Savegame.step_page(10, true, Loading), 0);
        assert_eq!(Kind::Savegame.step_page(0, false, Loading), 10);
        assert_eq!(Kind::Savegame.step_page(4, true, Loading), 5);
    }

    #[test]
    fn saving_lists_stop_at_the_last_ordinary_page() {
        use ListUse::Saving;
        assert_eq!(Kind::Replay.step_page(4, true, Saving), 0);
        assert_eq!(Kind::Replay.step_page(0, false, Saving), 4);
        assert_eq!(Kind::Replay.step_page(3, true, Saving), 4);
        assert_eq!(Kind::Savegame.step_page(9, true, Saving), 0);
        assert_eq!(Kind::Savegame.step_page(0, false, Saving), 9);
        for kind in KINDS {
            assert!(kind.last_page(Saving) < kind.auto_page());
            // No step reaches the Auto page.
            for page in 0..=kind.last_page(Saving) {
                assert!(kind.step_page(page, true, Saving) <= kind.last_page(Saving));
                assert!(kind.step_page(page, false, Saving) <= kind.last_page(Saving));
            }
        }
    }

    #[test]
    fn a_saving_screen_does_not_open_on_the_auto_page() {
        for kind in KINDS {
            let last = kind.last_page(ListUse::Saving);
            assert_eq!(kind.page_to_open(kind.auto_page(), ListUse::Saving), last);
            assert_eq!(kind.page_to_open(2, ListUse::Saving), 2);
            assert_eq!(kind.page_to_open(last, ListUse::Saving), last);
            assert_eq!(
                kind.page_to_open(kind.auto_page(), ListUse::Loading),
                kind.auto_page()
            );
        }
    }

    fn none(kind: Kind) -> Vec<Option<u32>> {
        vec![None; kind.count()]
    }

    fn shown(rows: Rows, count: usize) -> Vec<usize> {
        (0..count).map(|row| rows.file(row).unwrap()).collect()
    }

    #[test]
    fn counts_paths_and_rows_of_the_pages() {
        assert_eq!((Kind::Replay.count(), Kind::Savegame.count()), (20, 10));
        assert_eq!(LISTED_REPLAYS, 120);
        assert_eq!(LISTED_SAVEGAMES, 110);
        assert_eq!(Kind::Replay.path(13), b"savedata\\replay\\auto13");
        assert_eq!(Kind::Savegame.path(9), b"savedata\\savegame\\auto9");
        assert_eq!(Kind::Savegame.row_of(99), None);
        assert_eq!(Kind::Savegame.row_of(109), Some(9));
        assert_eq!(Kind::Savegame.row_of(110), None);
        assert_eq!(Kind::Replay.row_of(100), Some(0));
        assert_eq!(Kind::Replay.row_of(119), Some(19));
        assert_eq!(Kind::Replay.row_of(120), None);
        assert_eq!(label(Kind::Savegame, 4), "5");
        assert_eq!(label(Kind::Savegame, 102), "auto 3");
        assert_eq!(label(Kind::Replay, 119), "auto 20");
    }

    #[test]
    fn with_nothing_saved_the_first_file_is_next() {
        for kind in KINDS {
            let none = none(kind);
            assert_eq!(newest(&none), None);
            assert_eq!(next_file(&none), 0);
            assert_eq!(rows(&none), Rows::in_order(kind));
        }
    }

    #[test]
    fn rows_run_newest_first_and_empty_files_last() {
        for kind in KINDS {
            let mut s = none(kind);
            s[0] = Some(100);
            s[1] = Some(300);
            s[2] = Some(200);
            let mut expected = vec![1, 2, 0];
            expected.extend(3..kind.count());
            assert_eq!(shown(rows(&s), kind.count()), expected);
        }
    }

    /// Saves made in one minute still rotate: the file after the newest in the order the files
    /// are written is the next, and the rows run back from it.
    #[test]
    fn saves_of_one_minute_keep_their_order() {
        for kind in KINDS {
            let mut s = none(kind);
            for stamp in &mut s[..4] {
                *stamp = Some(500);
            }
            assert_eq!(newest(&s), Some(3));
            assert_eq!(next_file(&s), 4);
            assert_eq!(&shown(rows(&s), kind.count())[..4], [3, 2, 1, 0]);
        }
    }

    /// The files fill in order and the save after the last file replaces the first, the oldest;
    /// the page then shows the last saves, newest first, whatever the kind's count.
    #[test]
    fn the_save_after_the_last_file_replaces_the_oldest() {
        for kind in KINDS {
            let n = kind.count();
            let mut s = none(kind);
            let mut written = Vec::new();
            for save in 0..2 * n + 5 {
                let file = next_file(&s);
                // Five saves to a minute, so that the stretches of one stamp run round the files.
                s[file] = Some(1000 + (save / 5) as u32);
                written.push(file);
                if save == n - 1 {
                    assert_eq!(written, (0..n).collect::<Vec<_>>());
                }
                if save == n {
                    assert_eq!(file, 0, "{kind:?}");
                }
                let rows = rows(&s);
                assert_eq!(rows.file(0), Some(file), "{kind:?} save {save}");
                if save >= n - 1 {
                    // The row after the newest is the one saved before it.
                    assert_eq!(rows.file(1), Some((file + n - 1) % n), "save {save}");
                    // The last row is the file the next save replaces.
                    assert_eq!(rows.file(n - 1), Some(next_file(&s)), "save {save}");
                }
            }
            assert_eq!(written[2 * n..], [0, 1, 2, 3, 4]);
            // The page shows the last n saves, newest first.
            let mut page = vec![4, 3, 2, 1, 0];
            page.extend((5..n).rev());
            assert_eq!(shown(rows(&s), n), page, "{kind:?}");
        }
    }

    #[test]
    fn a_gap_is_filled_before_the_oldest_is_replaced() {
        for kind in KINDS {
            let n = kind.count();
            let mut s: Vec<_> = (0..n).map(|file| Some(10 + file as u32)).collect();
            s[4] = None;
            assert_eq!(newest(&s), Some(n - 1));
            assert_eq!(next_file(&s), 4);
        }
    }

    #[test]
    fn names_fit_their_column() {
        let stamp = (14 << 6) | 7;
        let parts = Name {
            car: b"206 WRC",
            place: b"Hafren",
            stage_in_rally: Some(3),
            stamp,
        };
        let always = |_: &[u8]| Ok::<_, ()>(true);
        assert_eq!(name(&parts, always).unwrap(), b"206 WRC Hafren S3 14:07");
        // A column that takes ten letters: the longer part is cut, letter by letter, then the
        // other; the time and the stage's number stay.
        let narrow = |text: &[u8]| Ok::<_, ()>(text.len() <= 16);
        let cut = name(&parts, narrow).unwrap();
        assert!(cut.len() <= 16);
        assert!(
            cut.ends_with(b" S3 14:07"),
            "{}",
            String::from_utf8_lossy(&cut)
        );
        // Nothing fits: the parts stop at three letters.
        let never = name(&parts, |_| Ok::<_, ()>(false)).unwrap();
        assert_eq!(never, b"206 Haf S3 14:07");
        // A long name is held to the slot.
        let long = Name {
            car: &[b'A'; 40],
            place: &[b'B'; 40],
            stage_in_rally: None,
            stamp,
        };
        assert!(name(&long, always).unwrap().len() <= NAME_LEN);
        // What cannot be measured is passed on.
        assert_eq!(name(&parts, |_| Err("no font")), Err("no font"));
    }

    #[test]
    fn the_replays_list_names_its_slots() {
        let mut s = none(Kind::Replay);
        s[3] = Some(7);
        let rows = rows(&s);
        // A slot of the player's: as it is, and the answer "none".
        assert_eq!(replay_slot(Some(44), rows), Some(44));
        assert_eq!(replay_slot(None, rows), None);
        // The Auto page: the file of the row, in both columns.
        let auto = crate::race::viewer::AUTO_FROM;
        assert_eq!(replay_slot(Some(FIRST_LISTED), rows), Some(auto + 3));
        assert_eq!(replay_slot(Some(FIRST_LISTED + 1), rows), Some(auto));
        assert_eq!(replay_slot(Some(FIRST_LISTED + 11), rows), Some(auto + 11));
        assert_eq!(replay_slot(Some(FIRST_LISTED + 19), rows), Some(auto + 19));
    }

    #[test]
    fn only_a_championship_counts_its_stages() {
        assert_eq!(stage_in_rally(EventKind::ChampionshipOne, 4), Some(5));
        assert_eq!(stage_in_rally(EventKind::ChampionshipFour, 0), Some(1));
        assert_eq!(stage_in_rally(EventKind::SingleRallyOne, 4), None);
        assert_eq!(stage_in_rally(EventKind::TimeTrialOne, 0), None);
        assert_eq!(stage_in_rally(EventKind::Arcade, 0), None);
    }

    #[test]
    fn short_car_names() {
        assert_eq!(short_car_name(b"Peugeot 206 WRC (A8)"), b"206 WRC");
        assert_eq!(short_car_name(b"Tractor (A5)"), b"Tractor");
        assert_eq!(short_car_name(b"Skip"), b"Skip");
        assert_eq!(short_car_name(b"Land Rover"), b"Rover");
    }
}
