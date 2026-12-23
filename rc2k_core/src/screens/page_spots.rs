//! Where the rows of a program's page lie on the screen, for each of the page's layouts: the
//! list screen's own rows, the rows of the results and standings pages and the two-column pages'.

use crate::screens::panels::{
    BLUE, COLUMNS, GREY, Quad, ROW_STEP, ROWS, bottom_panel, column_rules, two_column_panel,
};
use crate::screens::settings_pages::TABLE_RIGHT;
use rc2k_program::page::PageLayout;

/// The rows a screen of a page holds (the list screen's ten).
pub const SCREEN_ROWS: usize = crate::programs::interface::page_rows::ROWS_PER_SCREEN;

/// How many rows a column holds in the two-column layout.
pub const COLUMN_ROWS: usize = SCREEN_ROWS / 2;

/// The y of the list layout's first row: the first row of the game's settings pages with a list
/// of values (the advanced options' list).
pub const LIST_TOP: i32 = 0xBE;

/// The y of the results layout's first row, the table's head: the heads of the game's results and
/// standings pages.
pub const RESULTS_TOP: i32 = 0xE7;

/// The y of the first row of the two-column layout: the first name of the game's saved-games page,
/// the two-column page with five rows in a column under its title band.
pub const COLUMNS_TOP: i32 = crate::screens::slot_lists::SAVED_GAMES.first_y;

/// The y of the first row of the game's setups page, whose frame and rules are drawn for rows at
/// that height: the two-column frame is moved down by what `COLUMNS_TOP` lies below it.
const FRAME_ROWS_TOP: i32 = crate::screens::slot_lists::SETUPS.first_y;

/// How far the game's two-column frame and rules are moved down to meet `COLUMNS_TOP`.
const COLUMNS_SHIFT: u32 = (COLUMNS_TOP - FRAME_ROWS_TOP) as u32;

/// The title band's first row and height in the menus' background picture (black behind the page's
/// title), and the page bar's first row (black along the bottom): a backdrop leaves both alone.
const TITLE_BAND: (u32, u32) = (0x32, 0x17);
const PAGE_BAR_Y: u32 = 0x24C;

/// The x the list layout's rows start at: well in from the page's edge, as the game's own menus'
/// rows are, so that the caret and the text are easy to follow.
pub const LIST_LEFT_X: i32 = 0x58;

/// The width of a column of the two-column pages (a rule's length).
const COLUMN_WIDTH: i32 = 0x14C;

/// Where one row of a page lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// The y of the row's line.
    pub y: i32,
    /// The x its label (and a table's first column) starts at.
    pub left: i32,
    /// The x its value column (a bar, a right text) starts at.
    pub value: i32,
    /// The x its table's last column ends at.
    pub right: i32,
    /// The x its caret is drawn at when it is the row chosen.
    pub caret: i32,
}

/// The spot of row `row` (counted from the top of the screen) in `layout`.
pub fn spot(layout: PageLayout, row: usize) -> Spot {
    match layout {
        PageLayout::List => Spot {
            y: LIST_TOP + 0x1B * row as i32,
            left: LIST_LEFT_X,
            value: crate::options::advanced::MENU_RIGHT_X,
            // A table keeps clear of the caret, which stands at the row's right end.
            right: TABLE_RIGHT - 2 * crate::options::advanced::MENU_CARET_GAP,
            caret: crate::options::advanced::MENU_CARET_X as i32,
        },
        // The results pages' rows: the heads at `RESULTS_TOP`, a row each 0x17 lower.
        PageLayout::Results => Spot {
            y: RESULTS_TOP + 0x17 * row as i32,
            left: 0x55,
            value: crate::options::advanced::MENU_RIGHT_X,
            right: 0x2EB,
            caret: crate::options::advanced::MENU_CARET_X as i32,
        },
        // The two-column pages' rows: a box (and its rule) every `ROW_STEP` from the top bar's
        // end, the text a little inside it.
        PageLayout::Columns => {
            let column = (row / COLUMN_ROWS).min(1);
            let edge = COLUMNS[column] as i32;
            Spot {
                y: COLUMNS_TOP + ROW_STEP as i32 * (row % COLUMN_ROWS) as i32,
                left: edge + 8,
                value: edge + 0x90,
                right: edge + COLUMN_WIDTH - 0x18,
                caret: edge + COLUMN_WIDTH - 0x14,
            }
        }
    }
}

/// The least x the list layout's value column may start at, and the space kept between the widest
/// label and the values.
const LIST_VALUE_MIN_X: i32 = 0x120;
const LIST_VALUE_GAP: i32 = 0x20;

/// Where the list layout's value column starts when the widest label is `widest` wide: just after
/// the labels, never before `LIST_VALUE_MIN_X` and never after the game's own column `fixed`.
pub fn list_value_x(left: i32, fixed: i32, widest: i32) -> i32 {
    (left + widest + LIST_VALUE_GAP).clamp(LIST_VALUE_MIN_X.min(fixed), fixed)
}

impl Spot {
    /// The pixels a row's left text may take (`has_right`: the row has a right text, which keeps its
    /// column) and the right text may take; both keep clear of the caret.
    pub fn text_room(&self, has_right: bool) -> (i32, i32) {
        let gap = crate::options::advanced::MENU_CARET_GAP;
        let end = self.caret - gap;
        let left_end = if has_right { self.value - gap } else { end };
        (left_end - self.left, end - self.value)
    }
}

/// The y of the notes' first line on a page with a carousel: over the ring, where the page has
/// room, so that nothing of them lies behind the ring's items.
pub const RING_NOTES_Y: i32 = 0xA0;

/// How far the notes' first line is above the next row's place under a list's last row: a gap is
/// left between the row and the notes.
const NOTES_UNDER_LAST_ROW: i32 = 0x04;

/// The y of the notes' first line under `rows` rows of the screen, in the rows' layout. The
/// list's notes lie under its rows, `base_rows` of which they leave room for.
pub fn notes_y(layout: PageLayout, rows: usize, base_rows: usize) -> i32 {
    match layout {
        PageLayout::List => {
            let under = rows.saturating_sub(base_rows);
            0x170
                + if under == 0 {
                    0
                } else {
                    0x1B * under as i32 - NOTES_UNDER_LAST_ROW
                }
        }
        // Under the last row, kept above the bottom bar's caption.
        PageLayout::Results => (spot(layout, rows).y + 4).min(0x1D8),
        PageLayout::Columns => COLUMNS_TOP + ROW_STEP as i32 * rows.min(COLUMN_ROWS) as i32 + 8,
    }
}

/// The y of the line that names the mod: under the title, but above the top of the two-column
/// pages' rows, where it goes in the page's top corner.
pub fn mod_line_y(layout: PageLayout) -> i32 {
    match layout {
        PageLayout::List | PageLayout::Results | PageLayout::Columns => {
            crate::screens::settings_pages::PAGE_MOD_Y
        }
    }
}

/// The backdrop a layout has when the page names none, the page's own look.
pub fn implied_backdrop(layout: PageLayout) -> Option<rc2k_program::page::Backdrop> {
    use rc2k_program::page::Backdrop;
    match layout {
        // A clean panel: the menus' picture behind a page is a screen of options text.
        PageLayout::List => Some(Backdrop::Panel),
        PageLayout::Results => Some(Backdrop::Panel),
        PageLayout::Columns => Some(Backdrop::Frame),
    }
}

/// The quads of a page's backdrop: the one it names, else its layout's own; the two-column
/// layout has the rule under each of its rows as well. The game's panels are made for pictures
/// without a title band, so the two-column frame is moved down under it, and every quad leaves the
/// black title band and page bar of the menus' picture untouched. The grey strip of the bottom
/// panel (a button's rest in the game's pages) is left out and its place filled with blue.
pub fn backdrop_quads(
    layout: PageLayout,
    named: Option<rc2k_program::page::Backdrop>,
    see: u32,
) -> Vec<Quad> {
    use rc2k_program::page::Backdrop;
    let mut quads = match named.or_else(|| implied_backdrop(layout)) {
        Some(Backdrop::Panel) => bottom_panel(see)
            .into_iter()
            .filter(|quad| quad.colour != GREY)
            .chain([bar_middle_fill(see)])
            .collect(),
        Some(Backdrop::Frame) => {
            let mut frame = moved_down(two_column_panel(see));
            // The rule between the columns belongs to the two-column layout alone.
            if layout != PageLayout::Columns {
                frame.pop();
            }
            frame
        }
        None => Vec::new(),
    };
    if layout == PageLayout::Columns {
        // The frame leaves the page between its rows and its bottom bar as the menus' picture has
        // it (a screen of options text): a clean panel goes under it.
        let under = bottom_panel(see)
            .into_iter()
            .filter(|quad| quad.colour != GREY)
            .chain([bar_middle_fill(see)]);
        quads.splice(0..0, under);
        quads.extend(moved_down(
            column_rules(see)
                .into_iter()
                .enumerate()
                .filter(|(at, _)| at % (ROWS as usize) < COLUMN_ROWS)
                .map(|(_, quad)| quad),
        ));
    }
    quads.into_iter().flat_map(clear_of_bands).collect()
}

/// The blue that fills the gap the panel leaves between its page and its bottom bar, where the game
/// lays a dark grey strip (a button rests on it): there the menus' picture would show through.
fn bar_middle_fill(see: u32) -> Quad {
    Quad {
        x: 0xED,
        y: 0x1E3,
        w: 0x146,
        h: 0x13,
        colour: BLUE,
        see,
    }
}

/// The quads moved down to the two-column layout's first row.
fn moved_down(quads: impl IntoIterator<Item = Quad>) -> Vec<Quad> {
    quads
        .into_iter()
        .map(|quad| Quad {
            y: quad.y + COLUMNS_SHIFT,
            ..quad
        })
        .collect()
}

/// A quad cut into the parts that lie outside the title band and below the page bar's top.
fn clear_of_bands(quad: Quad) -> Vec<Quad> {
    let (band_y, band_h) = TITLE_BAND;
    let spans = [(0, band_y), (band_y + band_h, PAGE_BAR_Y)];
    spans
        .into_iter()
        .filter_map(|(from, to)| {
            let top = quad.y.max(from);
            let bottom = (quad.y + quad.h).min(to);
            (top < bottom).then(|| Quad {
                y: top,
                h: bottom - top,
                ..quad
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_layout_is_the_list_screens_rows() {
        let first = spot(PageLayout::List, 0);
        assert_eq!(
            (first.y, first.left, first.value),
            (LIST_TOP, LIST_LEFT_X, 0x1D1)
        );
        assert_eq!(spot(PageLayout::List, 3).y, LIST_TOP + 3 * 0x1B);
    }

    #[test]
    fn each_layout_starts_where_its_game_screen_does() {
        assert_eq!(spot(PageLayout::Columns, 0).y, 0xB5);
        assert_eq!(spot(PageLayout::Columns, COLUMN_ROWS).y, 0xB5);
        assert_eq!(spot(PageLayout::Results, 0).y, RESULTS_TOP);
        assert_eq!(spot(PageLayout::List, 0).y, LIST_TOP);
    }

    #[test]
    fn the_lists_value_column_follows_its_labels() {
        let fixed = spot(PageLayout::List, 0).value;
        assert_eq!(list_value_x(LIST_LEFT_X, fixed, 0), LIST_VALUE_MIN_X);
        assert_eq!(
            list_value_x(LIST_LEFT_X, fixed, 0x100),
            LIST_LEFT_X + 0x100 + LIST_VALUE_GAP
        );
        assert_eq!(list_value_x(LIST_LEFT_X, fixed, 0x400), fixed);
    }

    #[test]
    fn the_lists_text_room_is_the_mod_pages_less_its_indent() {
        let list = spot(PageLayout::List, 0);
        let indent = LIST_LEFT_X - crate::screens::settings_pages::SPLIT_LEFT_X;
        for has_right in [false, true] {
            let (left, right) = crate::options::advanced::menu_text_room(has_right);
            assert_eq!(list.text_room(has_right), (left - indent, right));
        }
    }

    #[test]
    fn the_notes_lie_under_the_rows() {
        assert_eq!(notes_y(PageLayout::List, 6, 6), 0x170);
        assert_eq!(
            notes_y(PageLayout::List, 10, 6),
            0x170 + 4 * 0x1B - NOTES_UNDER_LAST_ROW
        );
        assert!(notes_y(PageLayout::Results, 10, 6) <= 0x1D8);
        assert!(notes_y(PageLayout::Columns, 10, 6) > spot(PageLayout::Columns, 4).y + 0x1B);
        // The two-column rows start under the title band.
        assert!(spot(PageLayout::Columns, 0).y > 0x32 + 0x17);
    }

    #[test]
    fn the_results_layout_starts_at_the_heads_and_steps_a_results_row() {
        assert_eq!(spot(PageLayout::Results, 0).y, 0xE7);
        assert_eq!(spot(PageLayout::Results, 1).y, 0xFE);
        assert_eq!(spot(PageLayout::Results, 9).y, 0xE7 + 9 * 0x17);
        // The last row clears the bottom bar.
        assert!(spot(PageLayout::Results, SCREEN_ROWS - 1).y + 0x17 < 0x1E3);
    }

    #[test]
    fn the_columns_layout_fills_the_left_column_then_the_right() {
        let left = spot(PageLayout::Columns, COLUMN_ROWS - 1);
        let right = spot(PageLayout::Columns, COLUMN_ROWS);
        assert!(left.left < 0x18F && left.right < 0x18F);
        assert_eq!(right.y, spot(PageLayout::Columns, 0).y);
        assert!(right.left > 0x192 && right.right < 0x2DE);
        assert!(left.y > spot(PageLayout::Columns, 0).y);
        // Every row stays inside its column's text room.
        for row in 0..SCREEN_ROWS {
            let s = spot(PageLayout::Columns, row);
            assert!(s.left < s.value && s.value < s.right && s.right < s.caret);
        }
    }

    #[test]
    fn the_columns_layout_has_its_frame_and_a_rule_under_each_of_its_rows() {
        let quads = backdrop_quads(PageLayout::Columns, None, 0xEE);
        // The frame's top bar is cut by the title band, and so is nothing else.
        let framed = Some(rc2k_program::page::Backdrop::Frame);
        let frame = backdrop_quads(PageLayout::List, framed, 0xEE).len();
        // The frame, the rule between the columns and a rule under each row of each column.
        let panel = backdrop_quads(PageLayout::List, None, 0xEE).len();
        assert_eq!(quads.len(), panel + frame + 1 + 2 * COLUMN_ROWS);
        // A named backdrop wins over the layout's; the list has the panel unless named.
        // The panel has no grey strip, and its big quad and its bottom bar are cut by the bands.
        assert!(
            backdrop_quads(PageLayout::Results, None, 0xEE)
                .iter()
                .all(|quad| quad.colour != GREY)
        );
        assert_eq!(
            backdrop_quads(PageLayout::List, None, 0xEE).len(),
            backdrop_quads(
                PageLayout::List,
                Some(rc2k_program::page::Backdrop::Panel),
                0xEE
            )
            .len()
        );
        let named = Some(rc2k_program::page::Backdrop::Panel);
        assert!(
            backdrop_quads(PageLayout::Columns, named, 0xEE)
                .iter()
                .all(|quad| quad.colour != GREY)
        );
    }

    #[test]
    fn no_backdrop_quad_touches_the_black_bands() {
        for layout in [PageLayout::List, PageLayout::Results, PageLayout::Columns] {
            for named in [
                None,
                Some(rc2k_program::page::Backdrop::Panel),
                Some(rc2k_program::page::Backdrop::Frame),
            ] {
                for quad in backdrop_quads(layout, named, 0xEE) {
                    let (band_y, band_h) = TITLE_BAND;
                    assert!(quad.y + quad.h <= band_y || quad.y >= band_y + band_h);
                    assert!(quad.y + quad.h <= PAGE_BAR_Y);
                }
            }
        }
    }

    #[test]
    fn every_layout_has_a_clean_backdrop() {
        assert!(implied_backdrop(PageLayout::List).is_some());
        assert!(implied_backdrop(PageLayout::Columns).is_some());
    }
}
