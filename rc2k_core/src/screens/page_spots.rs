//! Where the rows of a program's page lie on the screen, for each of the page's layouts: the
//! list screen's own rows, the rows of the results and standings pages and the two-column pages'.

use crate::screens::panels::{
    COLUMNS, Quad, ROW_STEP, ROWS, bottom_panel, column_rules, two_column_panel,
};
use crate::screens::settings_pages::{SPLIT_LEFT_X, TABLE_RIGHT};
use rc2k_program::page::PageLayout;

/// The rows a screen of a page holds (the list screen's ten).
pub const SCREEN_ROWS: usize = crate::programs::interface::page_rows::ROWS_PER_SCREEN;

/// How many rows a column holds in the two-column layout.
pub const COLUMN_ROWS: usize = SCREEN_ROWS / 2;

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
            y: 0xBE + 0x1B * row as i32,
            left: SPLIT_LEFT_X,
            value: crate::options::advanced::MENU_RIGHT_X,
            right: TABLE_RIGHT,
            caret: crate::options::advanced::MENU_CARET_X as i32,
        },
        // The results pages' rows: the heads at 0xE7, a row each 0x17 lower.
        PageLayout::Results => Spot {
            y: 0xE7 + 0x17 * row as i32,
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
                y: 0x48 + ROW_STEP as i32 * (row % COLUMN_ROWS) as i32,
                left: edge + 8,
                value: edge + 0x90,
                right: edge + COLUMN_WIDTH - 0x18,
                caret: edge + COLUMN_WIDTH - 0x14,
            }
        }
    }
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
                    0x1B * under as i32 - 0x0E
                }
        }
        // Under the last row, kept above the bottom bar's caption.
        PageLayout::Results => (spot(layout, rows).y + 4).min(0x1D8),
        PageLayout::Columns => 0x48 + ROW_STEP as i32 * rows.min(COLUMN_ROWS) as i32 + 8,
    }
}

/// The y of the line that names the mod: under the title, but above the top of the two-column
/// pages' rows, where it goes in the page's top corner.
pub fn mod_line_y(layout: PageLayout) -> i32 {
    match layout {
        PageLayout::List | PageLayout::Results => crate::screens::settings_pages::PAGE_MOD_Y,
        PageLayout::Columns => 0x1C,
    }
}

/// The backdrop a layout has when the page names none, the page's own look.
pub fn implied_backdrop(layout: PageLayout) -> Option<rc2k_program::page::Backdrop> {
    use rc2k_program::page::Backdrop;
    match layout {
        PageLayout::List => None,
        PageLayout::Results => Some(Backdrop::Panel),
        PageLayout::Columns => Some(Backdrop::Frame),
    }
}

/// The quads of a page's backdrop: the one it names, else its layout's own; the two-column
/// layout has the rule under each of its rows as well.
pub fn backdrop_quads(
    layout: PageLayout,
    named: Option<rc2k_program::page::Backdrop>,
    see: u32,
) -> Vec<Quad> {
    use rc2k_program::page::Backdrop;
    let mut quads = match named.or_else(|| implied_backdrop(layout)) {
        Some(Backdrop::Panel) => bottom_panel(see).to_vec(),
        Some(Backdrop::Frame) => two_column_panel(see).to_vec(),
        None => Vec::new(),
    };
    if layout == PageLayout::Columns {
        quads.extend(
            column_rules(see)
                .into_iter()
                .enumerate()
                .filter(|(at, _)| at % (ROWS as usize) < COLUMN_ROWS)
                .map(|(_, quad)| quad),
        );
    }
    quads
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_layout_is_the_list_screens_rows() {
        let first = spot(PageLayout::List, 0);
        assert_eq!((first.y, first.left, first.value), (0xBE, 0x28, 0x1D1));
        assert_eq!(spot(PageLayout::List, 3).y, 0xBE + 3 * 0x1B);
    }

    #[test]
    fn the_lists_text_room_is_the_mod_pages() {
        let list = spot(PageLayout::List, 0);
        for has_right in [false, true] {
            assert_eq!(
                list.text_room(has_right),
                crate::options::advanced::menu_text_room(has_right)
            );
        }
    }

    #[test]
    fn the_notes_lie_under_the_rows() {
        assert_eq!(notes_y(PageLayout::List, 6, 6), 0x170);
        assert_eq!(notes_y(PageLayout::List, 10, 6), 0x170 + 4 * 0x1B - 0x0E);
        assert!(notes_y(PageLayout::Results, 10, 6) <= 0x1D8);
        assert!(notes_y(PageLayout::Columns, 10, 6) > spot(PageLayout::Columns, 4).y + 0x1B);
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
        let frame = two_column_panel(0xEE).len();
        assert_eq!(quads.len(), frame + 2 * COLUMN_ROWS);
        // A named backdrop wins over the layout's; the list has none unless named.
        assert_eq!(
            backdrop_quads(PageLayout::Results, None, 0xEE).len(),
            bottom_panel(0xEE).len()
        );
        assert!(backdrop_quads(PageLayout::List, None, 0xEE).is_empty());
        let named = Some(rc2k_program::page::Backdrop::Panel);
        assert_eq!(
            backdrop_quads(PageLayout::Columns, named, 0xEE).len(),
            bottom_panel(0xEE).len() + 2 * COLUMN_ROWS
        );
    }

    #[test]
    fn only_the_new_layouts_bring_a_backdrop() {
        assert_eq!(implied_backdrop(PageLayout::List), None);
        assert!(implied_backdrop(PageLayout::Columns).is_some());
    }
}
