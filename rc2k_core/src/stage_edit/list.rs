//! The words of the editor's list of stages: one name to a slot of the replays' screen, whose
//! columns have room for about twenty characters of the list's font.

/// The most characters of a name.
pub const ROOM: usize = 20;

/// The room of a mod's id beside its stage's name.
const MOD_ROOM: usize = 7;

/// `text` cut to `most` bytes, with `..` at the end of a cut one.
fn fit(text: &[u8], most: usize) -> Vec<u8> {
    if text.len() <= most {
        return text.to_vec();
    }
    let mut kept = text[..most.saturating_sub(2)].to_vec();
    kept.extend(b"..");
    kept
}

/// A stage of the game: its course number (its rally's number and the stage's place in it) and
/// its name.
pub fn game_label(course: u32, name: &[u8]) -> Vec<u8> {
    let mut text = format!("{course} ").into_bytes();
    text.extend(name);
    fit(&text, ROOM)
}

/// A stage of a mod: its name and the mod's id after it, the id cut first.
pub fn mod_label(name: &[u8], mod_id: &[u8]) -> Vec<u8> {
    let id = fit(mod_id, MOD_ROOM);
    // " (" and ")" around the id.
    let room = ROOM.saturating_sub(id.len() + 3).max(1);
    let mut text = fit(name, room);
    text.extend(b" (");
    text.extend(id);
    text.push(b')');
    text
}

/// A stage of a refused mod, opened to be put right: `word` (the list's word for it) and the stage's
/// name after it.
pub fn repair_label(word: &[u8], name: &[u8]) -> Vec<u8> {
    let mut text = word.to_vec();
    text.push(b' ');
    text.extend(name);
    fit(&text, ROOM)
}

/// What the list shows for a target of a mod's editor mode: the mode's last word (a mode called
/// "Connected rally joins" is "Joins") and the document's title after the rally's name, as in
/// "Joins: Wales, forwards". A title with no rally name before a colon stays whole.
pub fn target_label(title: &str, mode_label: &str) -> String {
    let drive = title.split_once(": ").map_or(title, |(_, drive)| drive);
    let word = mode_label.split_whitespace().next_back().unwrap_or("");
    let mut chars = word.chars();
    let word: String = chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(chars)
        .collect();
    if word.is_empty() {
        drive.to_owned()
    } else {
        format!("{word}: {drive}")
    }
}

/// The room, in pixels, of a name of the list's column `column` (0 or 1): up to the arrow of the
/// second column, or to the page's right margin; a first column name with no name beside it (in the same row of the
/// second column) has the whole width, on every page alike.
pub fn column_room(column: usize, neighbour_used: bool) -> i32 {
    use crate::screens::slot_lists::REPLAYS;
    // The arrow of a highlighted name sits this far left of it.
    const ARROW: i32 = 36;
    const RIGHT_MARGIN: i32 = 0x31A;
    let x = REPLAYS.columns[column.min(1)];
    if column == 0 && neighbour_used {
        REPLAYS.columns[1] - ARROW - x
    } else {
        RIGHT_MARGIN - x
    }
}

/// Where the list opens: the page and the highlighted item (counted from 1 on the page) for the
/// stage at `position` of the whole list, `per_page` rows to a page. A stage that is not in the
/// list (it went away) opens the first page on its first row.
pub fn opening_place(position: Option<usize>, per_page: usize) -> (u32, u32) {
    let at = position.unwrap_or(0);
    ((at / per_page) as u32, (at % per_page) as u32 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_is_its_mode_and_drive() {
        assert_eq!(
            target_label("Connected: Wales, forwards", "Connected rally joins"),
            "Joins: Wales, forwards"
        );
        assert_eq!(target_label("Plain", "Edit"), "Edit: Plain");
        assert_eq!(target_label("Plain", ""), "Plain");
    }

    #[test]
    fn the_columns_share_the_page() {
        assert!(column_room(0, true) < column_room(0, false));
        assert!(column_room(1, false) > 200);
        assert_eq!(column_room(1, true), column_room(1, false));
    }

    #[test]
    fn a_game_stage_is_its_number_and_name() {
        assert_eq!(game_label(41, b"Clocaenog"), b"41 Clocaenog");
        let long = game_label(41, b"A very long stage name indeed");
        assert_eq!(long.len(), ROOM);
        assert!(long.ends_with(b".."));
    }

    #[test]
    fn a_mod_stage_shows_its_mod_within_the_room() {
        assert_eq!(mod_label(b"Flat", b"sample"), b"Flat (sample)");
        let cut = mod_label(b"Flat Sample Stage One", b"sample_track");
        assert!(cut.len() <= ROOM, "{}", String::from_utf8_lossy(&cut));
        assert!(cut.ends_with(b"(sampl..)"));
    }

    #[test]
    fn a_stage_to_repair_says_so_before_its_name() {
        assert_eq!(repair_label(b"repair", b"Flat"), b"repair Flat");
        let cut = repair_label(b"repair", b"A very long stage name indeed");
        assert!(cut.len() <= ROOM && cut.starts_with(b"repair A very"));
    }

    #[test]
    fn the_list_opens_with_the_remembered_stage_highlighted() {
        assert_eq!(opening_place(Some(0), 20), (0, 1));
        assert_eq!(opening_place(Some(19), 20), (0, 20));
        assert_eq!(opening_place(Some(20), 20), (1, 1));
        assert_eq!(opening_place(Some(47), 20), (2, 8));
        assert_eq!(opening_place(None, 20), (0, 1));
    }
}
