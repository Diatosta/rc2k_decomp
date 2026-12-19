//! The menu pages' small steps: the options pages' volumes, screen mode, textures and colours,
//! the controller pages' choices, the event pages' rows, the stage choice's and stage pages'
//! moves, and applying the screen mode.

/// A volume one less (below 0: 0) or one more (above 0x40: 0x40), signed.
pub fn volume(value: i32, up: bool) -> i32 {
    if up {
        value.wrapping_add(1).min(0x40)
    } else {
        value.wrapping_sub(1).max(0)
    }
}

/// The screen mode chosen one more, 0 past the last (`count` - 1, compared signed).
pub fn next_mode(mode: u32, count: u32) -> u32 {
    let next = mode.wrapping_add(1);
    if next as i32 > count.wrapping_sub(1) as i32 {
        0
    } else {
        next
    }
}

/// The texture setting cycled through 0 .. 2 (a value past 2 just moves on by one).
pub fn texture(value: u32, up: bool) -> u32 {
    match (up, value) {
        (false, 0) => 2,
        (false, v) => v.wrapping_sub(1),
        (true, 2) => 0,
        (true, v) => v.wrapping_add(1),
    }
}

/// A start-section pick cycled through 0 .. 6 (signed: a number past 6 going up is 0, one below 0
/// going down 6).
pub fn colour(n: i32, up: bool) -> i32 {
    if up {
        let n = n.wrapping_add(1);
        if n < 7 { n } else { 0 }
    } else {
        let n = n.wrapping_sub(1);
        if n >= 0 { n } else { 6 }
    }
}

/// The controller after `c` (after the `count` listed ones, 0: none).
pub fn next_controller(c: u32, count: u32) -> u32 {
    if c == count { 0 } else { c.wrapping_add(1) }
}

/// The controller before `c` (0 or less, signed: the last listed).
pub fn previous_controller(c: u32, count: u32) -> u32 {
    if c as i32 <= 0 { count } else { c - 1 }
}

/// Whether controller `c` is a listed one (`c - 1` below the count, unsigned).
pub fn listed(c: u32, count: u32) -> bool {
    c.wrapping_sub(1) < count
}

/// `menu::lower_controller_sensitivity`: with a controller and the sensitivity above 0
/// (signed), one less; `None` when it stays.
pub fn lower_sensitivity(controller: u32, s: u32) -> Option<u32> {
    (controller != 0 && s as i32 > 0).then(|| s - 1)
}

/// `menu::raise_controller_sensitivity`: below 3 (signed), one more; `None` when it stays.
pub fn raise_sensitivity(s: u32) -> Option<u32> {
    ((s as i32) < 3).then(|| s.wrapping_add(1))
}

/// `menu::drop_missing_controllers`: a controller past the `count` listed (unsigned) is
/// none.
pub fn kept_controller(c: u32, count: u32) -> u32 {
    if c > count { 0 } else { c }
}

#[cfg(test)]
/// What the two dead zones leave of 100, and whether a third may grow (above 10, signed).
pub(crate) fn dead_zone_room(a: u32, b: u32) -> (u32, bool) {
    let room = 100u32.wrapping_sub(a).wrapping_sub(b);
    (room, room as i32 > 10)
}

/// Rows a results page shows.
pub const PAGE_ROWS: u32 = 10;

/// The first row shown after the page arrows: ten back (at 10 or below: the last window, from
/// `count` less 9) or on (at that window or past it: 1). `count` is the rows the page's table
/// has; a table that fits one page keeps the first row, so the arrows do nothing there.
pub fn rows(row: u32, count: u32, on: bool) -> u32 {
    if count <= PAGE_ROWS {
        return 1;
    }
    let last = count - (PAGE_ROWS - 1);
    if on {
        if row >= last { 1 } else { row + PAGE_ROWS }
    } else if row <= PAGE_ROWS {
        last
    } else {
        row - PAGE_ROWS
    }
}

/// The stage choice's sub-table on (the last of the `rallies`, or past it, unsigned, to 0) or
/// back (below 1, signed, to the last). A group has the game's six rallies and the mods' after
/// them.
pub fn stage_sub(s: u32, up: bool, rallies: u32) -> u32 {
    let last = rallies.wrapping_sub(1);
    if up {
        if s >= last { 0 } else { s + 1 }
    } else if (s as i32) < 1 {
        last
    } else {
        s - 1
    }
}

/// The stage choice's number on (`stages` or more, unsigned, to 1) or back (below 2, signed, to
/// `stages`): a rally has six stages, a mod's rally of one drive has one.
pub fn stage_number(n: u32, up: bool, stages: u32) -> u32 {
    if up {
        if n >= stages { 1 } else { n + 1 }
    } else if (n as i32) >= 2 {
        n - 1
    } else {
        stages
    }
}

/// The stage choice's number kept within the rally's `stages`: a rally of fewer stages than the
/// one the choice was on takes the first.
pub fn stage_number_within(n: u32, stages: u32) -> u32 {
    if (1..=stages).contains(&n) { n } else { 1 }
}

/// The stage's page on (past `pages`, signed: 0) or back (from 0: `pages`).
pub fn stage_page(page: u32, pages: u32, up: bool) -> u32 {
    if up {
        if (page as i32) < pages as i32 {
            page.wrapping_add(1)
        } else {
            0
        }
    } else if page == 0 {
        pages
    } else {
        page - 1
    }
}

/// A switch flipped (`xor 1`: only bit 0 changes).
pub fn flip(value: u32) -> u32 {
    value ^ 1
}

/// The advanced audio page's quality on (0 after 3) or back (3 before 0); other values
/// just move by one.
pub fn quality(q: u32, up: bool) -> u32 {
    match (up, q) {
        (true, 3) => 0,
        (true, q) => q.wrapping_add(1),
        (false, 0) => 3,
        (false, q) => q.wrapping_sub(1),
    }
}

/// A counter between `low` and `high` one on or back, past an end the other end (signed).
pub fn counter(value: i32, up: bool, low: i32, high: i32) -> i32 {
    if up {
        let n = value.wrapping_add(1);
        if n > high { low } else { n }
    } else {
        let n = value.wrapping_sub(1);
        if n < low { high } else { n }
    }
}

/// The screen mode chosen one back, before 0 (signed) the last (`count` - 1).
pub fn previous_mode(mode: i32, count: i32) -> i32 {
    let n = mode.wrapping_sub(1);
    if n < 0 { count.wrapping_sub(1) } else { n }
}

/// The best scores screen's pages the game has: five of best scores, then six levels' scores.
pub const GAME_SCORES_PAGES: u32 = 11;

/// The best scores' page on (past the last back to 0) or back (below 0 to the last), signed, with
/// `mod_pages` pages after the game's (the mods' rallies', then their series' best scores).
pub fn scores_page_among(page: u32, up: bool, mod_pages: usize) -> u32 {
    let pages = GAME_SCORES_PAGES + mod_pages as u32;
    if up {
        let v = page.wrapping_add(1);
        if (v as i32) < pages as i32 { v } else { 0 }
    } else {
        let v = page.wrapping_sub(1);
        if (v as i32) < 0 { pages - 1 } else { v }
    }
}

/// The rally of the mods a best scores page shows (its place among them), when it is one of the
/// pages after the game's.
pub fn mod_rally_of_scores_page(page: u32, mod_rallies: usize) -> Option<usize> {
    let k = page.checked_sub(GAME_SCORES_PAGES)? as usize;
    (k < mod_rallies).then_some(k)
}

/// The page of the mods' series' best scores a best scores page shows (its place among them),
/// when it is one of the pages after the game's and the mods' rallies'.
pub fn series_of_scores_page(page: u32, mod_rallies: usize, series_pages: usize) -> Option<usize> {
    let k = page.checked_sub(GAME_SCORES_PAGES + mod_rallies as u32)? as usize;
    (k < series_pages).then_some(k)
}

/// A best scores page kept to the pages there are (`mod_pages` after the game's): a page of the
/// mods that are no longer in force is the first page.
pub fn kept_scores_page(page: u32, mod_pages: usize) -> u32 {
    if page < GAME_SCORES_PAGES + mod_pages as u32 {
        page
    } else {
        0
    }
}

/// The game's rallies a stage group counter of the best times screen counts (0 .. 5).
pub const GAME_RALLIES: u32 = 6;

/// The highest rally the best times screen shows: the game's six, then the mods' (from 0).
pub fn highest_rally(mod_rallies: usize) -> u32 {
    GAME_RALLIES - 1 + mod_rallies as u32
}

/// The best times screen's rally kept to the rallies there are: past the last is the first.
pub fn kept_rally(rally: u32, mod_rallies: usize) -> u32 {
    if rally > highest_rally(mod_rallies) {
        0
    } else {
        rally
    }
}

/// The best times screen's stage (from 1) kept to its rally's `stages` (at least one): past the
/// last is the last.
pub fn kept_stage(stage: u32, stages: u32) -> u32 {
    stage.clamp(1, stages.max(1))
}

/// A list's pages (0 .. `pages`) on (past the last to 0) or back (below 0 to the last): a list
/// that ends at its last entry on the replays' screen.
pub fn list_page(page: u32, up: bool, pages: u32) -> u32 {
    let last = pages.saturating_sub(1);
    if up {
        if page >= last { 0 } else { page + 1 }
    } else if page == 0 || page > last {
        last
    } else {
        page - 1
    }
}

/// `menu::flip_gearing`'s text: string 0x221 when the switch is then 0, else 0x21F.
pub fn gearing_switch_text(switch: u32) -> u32 {
    if switch == 0 { 0x221 } else { 0x21F }
}

/// `menu::apply_screen_mode`: what the screen mode's setting (`gfx::screen_mode_choices`) is asked:
/// 1 the mode chosen, then, refused, 0 the list made again from the race screen mode (the
/// mode before).
pub const TRY_CHOSEN_MODE: u32 = 1;
pub const BACK_TO_MODE: u32 = 0;

/// What the graphics page's "apply" leaves: the highlighted item and `ScreenItems.current[47]`, and
/// the menu's sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Applied {
    pub item: u32,
    pub sound: u32,
}

/// The mode taken: item 1 and the sound 2; refused: item 3 and the sound 8.
pub fn applied_mode(taken: bool) -> Applied {
    if taken {
        Applied { item: 1, sound: 2 }
    } else {
        Applied { item: 3, sound: 8 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controllers() {
        assert_eq!(lower_sensitivity(0, 2), None);
        assert_eq!(lower_sensitivity(1, 0), None);
        assert_eq!(lower_sensitivity(1, u32::MAX), None);
        assert_eq!(lower_sensitivity(1, 3), Some(2));
        assert_eq!(raise_sensitivity(3), None);
        assert_eq!(raise_sensitivity(u32::MAX), Some(0));
        assert_eq!(raise_sensitivity(2), Some(3));
        assert_eq!((kept_controller(3, 2), kept_controller(2, 2)), (0, 2));
    }

    #[test]
    fn the_mods_rallies_follow_the_games_six() {
        assert_eq!(stage_sub(5, true, 8), 6);
        assert_eq!(stage_sub(7, true, 8), 0);
        assert_eq!(stage_sub(0, false, 8), 7);
        assert_eq!(stage_sub(6, false, 8), 5);
    }

    #[test]
    fn a_rally_of_one_drive_has_one_stage_number() {
        assert_eq!(
            (stage_number(1, true, 1), stage_number(1, false, 1)),
            (1, 1)
        );
        assert_eq!(stage_number(3, true, 6), 4);
        assert_eq!(
            [4, 1, 0, 7].map(|n| stage_number_within(n, 1)),
            [1, 1, 1, 1]
        );
        assert_eq!([4, 6, 7].map(|n| stage_number_within(n, 6)), [4, 6, 1]);
    }

    #[test]
    fn controllers_and_rows() {
        assert_eq!(
            (
                stage_page(2, 2, true),
                stage_page(0, 2, false),
                stage_page(1, 2, true)
            ),
            (0, 2, 2)
        );
        assert_eq!(
            (
                stage_sub(5, true, 6),
                stage_sub(0, false, 6),
                stage_number(6, true, 6),
                stage_number(1, false, 6)
            ),
            (0, 5, 1, 6)
        );
        assert_eq!(
            (
                stage_sub(u32::MAX, true, 6),
                stage_number(u32::MAX, false, 6)
            ),
            (0, 6)
        );
        assert_eq!(
            (
                next_controller(3, 3),
                previous_controller(0, 3),
                listed(0, 3),
                listed(3, 3)
            ),
            (0, 3, false, true)
        );
        assert_eq!(dead_zone_room(40, 50), (10, false));
        assert_eq!(
            (
                rows(81, 90, true),
                rows(71, 90, true),
                rows(10, 90, false),
                rows(21, 90, false)
            ),
            (1, 81, 81, 11)
        );
    }

    #[test]
    fn a_table_of_one_page_keeps_its_first_row() {
        for count in 0..=PAGE_ROWS {
            assert_eq!(rows(1, count, false), 1, "back, {count} rows");
            assert_eq!(rows(1, count, true), 1, "on, {count} rows");
        }
        // More: the first row stays within 1 and the count, never below 1.
        assert_eq!(rows(1, 11, false), 2);
        assert_eq!(rows(2, 11, true), 1);
        assert_eq!(rows(1, 11, true), 11);
        for count in 11..=171 {
            let mut row = 1;
            for _ in 0..40 {
                row = rows(row, count, true);
                assert!((1..=count).contains(&row));
                row = rows(rows(row, count, false), count, false);
                assert!((1..=count).contains(&row));
            }
        }
    }

    #[test]
    fn steps() {
        assert_eq!(
            (
                volume(0x40, true),
                volume(0, false),
                volume(i32::MIN, false)
            ),
            (0x40, 0, i32::MAX)
        );
        assert_eq!(volume(i32::MAX, true), i32::MIN);
        assert_eq!(
            (next_mode(3, 4), next_mode(2, 4), next_mode(0, 0)),
            (0, 3, 0)
        );
        assert_eq!(
            (texture(0, false), texture(2, true), texture(5, true)),
            (2, 0, 6)
        );
        assert_eq!(
            (colour(6, true), colour(0, false), colour(9, true)),
            (0, 6, 0)
        );
    }

    #[test]
    fn option_items() {
        assert_eq!((flip(0), flip(1), flip(2)), (1, 0, 3));
        assert_eq!(
            (
                quality(3, true),
                quality(0, false),
                quality(1, true),
                quality(7, false)
            ),
            (0, 3, 2, 6)
        );
        assert_eq!(
            (
                counter(5, true, 0, 5),
                counter(0, false, 0, 5),
                counter(3, true, 1, 6)
            ),
            (0, 5, 4)
        );
        assert_eq!(counter(-4, false, 1, 6), 6);
        assert_eq!(
            (
                previous_mode(0, 7),
                previous_mode(3, 7),
                previous_mode(-2, 7)
            ),
            (6, 2, 6)
        );
    }

    #[test]
    fn a_list_wraps_at_its_last_page() {
        assert_eq!(list_page(0, true, 3), 1);
        assert_eq!(list_page(2, true, 3), 0);
        assert_eq!(list_page(0, false, 3), 2);
        assert_eq!(list_page(1, false, 3), 0);
        assert_eq!(list_page(0, true, 1), 0);
        assert_eq!(list_page(0, false, 1), 0);
    }

    #[test]
    fn pages_and_ranges() {
        assert_eq!(
            (
                scores_page_among(10, true, 0),
                scores_page_among(0, false, 0),
                scores_page_among(3, true, 0)
            ),
            (0, 10, 4)
        );
        assert_eq!(scores_page_among(0x8000_0000, false, 0), 0x7FFF_FFFF);
    }

    #[test]
    fn the_mods_rallies_add_scores_pages() {
        assert_eq!(scores_page_among(10, true, 2), 11);
        assert_eq!(scores_page_among(12, true, 2), 0);
        assert_eq!(scores_page_among(0, false, 2), 12);
        assert_eq!(scores_page_among(11, false, 2), 10);
        assert_eq!(scores_page_among(10, true, 0), 0);
        assert_eq!(mod_rally_of_scores_page(10, 2), None);
        assert_eq!(mod_rally_of_scores_page(11, 2), Some(0));
        assert_eq!(mod_rally_of_scores_page(12, 2), Some(1));
        assert_eq!(mod_rally_of_scores_page(13, 2), None);
        assert_eq!(kept_scores_page(12, 2), 12);
        assert_eq!(kept_scores_page(12, 1), 0);
        assert_eq!(kept_scores_page(10, 0), 10);
        // The series' pages follow the rallies'.
        assert_eq!(series_of_scores_page(12, 2, 3), None);
        assert_eq!(series_of_scores_page(13, 2, 3), Some(0));
        assert_eq!(series_of_scores_page(15, 2, 3), Some(2));
        assert_eq!(series_of_scores_page(16, 2, 3), None);
        assert_eq!(series_of_scores_page(11, 0, 1), Some(0));
    }

    #[test]
    fn the_best_times_screen_keeps_to_what_there_is() {
        assert_eq!(highest_rally(0), 5);
        assert_eq!(highest_rally(3), 8);
        assert_eq!(kept_rally(8, 3), 8);
        assert_eq!(kept_rally(8, 2), 0);
        assert_eq!(kept_rally(5, 0), 5);
        assert_eq!(kept_stage(4, 6), 4);
        assert_eq!(kept_stage(5, 2), 2);
        assert_eq!(kept_stage(0, 1), 1);
        assert_eq!(kept_stage(3, 0), 1);
    }

    #[test]
    fn savegame_pages() {
        assert_eq!(
            (gearing_switch_text(0), gearing_switch_text(1)),
            (0x221, 0x21F)
        );
    }

    #[test]
    fn applied() {
        assert_eq!(applied_mode(true), Applied { item: 1, sound: 2 });
        assert_eq!(applied_mode(false), Applied { item: 3, sound: 8 });
    }
}
