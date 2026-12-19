//! The settings pages' drawing (sound, graphics, visual preferences, volume, options
//! checklist): each setting's name (a string by the setting's value) in its place, the volume
//! bars, the options' check marks.

use crate::screens::page_spots::Spot;
use crate::screens::screen::{BAR_HAS_NO_LENGTH, Bar, Buffer, Drawn, Screen};
use crate::screens::service::DAMAGE_BAR;
use crate::strings::format::{Pad, decimal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// The settings' names.
    Value,
    /// The volume page's ends.
    Small,
    /// The checklist's title.
    Title,
    /// The checklist's heads.
    Head,
    /// The checklist's lines.
    Line,
    /// A row that cannot be used (a program's page: a list row it switched off).
    Grey,
    /// A program's table cell.
    Cell,
    /// The player's own row (a program's table row it marked).
    Marked,
    /// A list row a program marked: the list's own size, in the own row's red.
    ListMarked,
    /// A question's text (the game's own questions' font).
    Question,
    /// The caption button's text, in its two looks and the one blended from them by the time since
    /// the last key.
    CaptionA,
    CaptionB,
    Caption,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {}

/// The names: each string `id` kept and drawn at (0x1D1, y). What the last one leaves.
fn names<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    rows: impl IntoIterator<Item = (u32, i32)>,
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (id, y) in rows {
        last = s.string(Font::Value, id, 0x1D1, y)?;
    }
    Ok(last)
}

/// The sound page's four names (each a string id), from y 0x10B every 0x1B.
pub fn sound<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    ids: [u32; 4],
) -> Result<Drawn, S::Error> {
    names(s, ids.into_iter().zip((0..).map(|n| 0x10B + 0x1B * n)))
}

/// The graphics page's first row (y 0xDC moved up three rows for the rows below the
/// last row, so none lies over the page's buttons).
const GRAPHICS_TOP: i32 = 0xDC - 3 * 0x1B;

/// The graphics page: eight names at rows 0, 2 .. 8 (y 0xDC every 0x1B); after the first,
/// the screen mode "w x h x depth" in the text buffer at (0x1D1, 0xF7). The first name is
/// `card` (the video card's own name, no NUL) where given, else its string.
pub fn graphics<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    ids: [u32; 8],
    card: Option<&[u8]>,
    mode: &[u8],
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (n, (id, row)) in ids.into_iter().zip([0, 2, 3, 4, 5, 6, 7, 8]).enumerate() {
        last = match card {
            Some(text) if n == 0 => s.line(Font::Value, text, 0x1D1, GRAPHICS_TOP + 0x1B * row)?,
            _ => names(s, [(id, GRAPHICS_TOP + 0x1B * row)])?,
        };
        if n == 0 {
            let mut line = mode.to_vec();
            line.push(0);
            s.store(Buffer::Text, &line)?;
            s.draw(Font::Value, Buffer::Text, 0x1D1, GRAPHICS_TOP + 0x1B)?;
        }
    }
    Ok(last)
}

/// A value on the graphics page, `text` (no NUL) in the names' column on `row` (counted as
/// `graphics` counts them: row 0 is the first name's, a row every 0x1B pixels). The first part of
/// the page has the screen mode's there, the second its rain and snow, frame limit, 3D
/// resolution, HUD area, anisotropic filtering and anti-aliasing.
pub fn graphics_value<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    row: i32,
    text: &[u8],
) -> Result<Drawn, S::Error> {
    s.line(Font::Value, text, 0x1D1, GRAPHICS_TOP + 0x1B * row)
}

/// The advanced page's values: `texts[n]` (no NUL) in the names' column on row `n`.
pub fn advanced<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    texts: &[Vec<u8>],
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (row, text) in texts.iter().enumerate() {
        last = s.line(Font::Value, text, 0x1D1, 0xBE + 0x1B * row as i32)?;
    }
    Ok(last)
}

/// The x of the left texts of `advanced_split` and the most characters one holds: the room before
/// the arrows of the highlighted row (the right texts begin at the names' column).
pub const SPLIT_LEFT_X: i32 = 0x28;
pub const SPLIT_LEFT_CHARS: usize = 30;

/// The x of the right texts of `advanced_split` (the names' column) and the pixels the arrows of the
/// highlighted row take before it.
pub const SPLIT_VALUE_X: i32 = 0x1D1;
pub const SPLIT_ARROWS_SPAN: i32 = 0x2C;
/// The pixels kept clear between a label and the arrows, and between a value and the page's right
/// margin.
pub const SPLIT_GAP: i32 = 12;
/// The x the right texts of `advanced_split` may reach (the page's right margin less the gap).
const SPLIT_RIGHT_END: i32 = crate::options::advanced::MENU_CARET_X as i32 - SPLIT_GAP;

/// How a settings page with long labels lays out its two columns: the value column (and the
/// arrows before it) moves right by `shift` pixels, as far as the widest value still fits, and the
/// texts get the room that is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitColumns {
    /// How far the value column and the arrows are moved from the names' column.
    pub shift: i32,
    /// The pixels a label may take, from `SPLIT_LEFT_X`, clear of the arrows.
    pub label_room: i32,
    /// The pixels a value may take, from its column.
    pub value_room: i32,
}

/// The columns for labels up to `widest_label` pixels wide and values up to `widest_value`: the
/// names' column while the labels fit before the arrows, else moved right just enough for the widest
/// label (never so far that the widest value would not fit).
pub fn split_columns(widest_label: i32, widest_value: i32) -> SplitColumns {
    let label_room =
        |shift: i32| SPLIT_VALUE_X + shift - SPLIT_ARROWS_SPAN - SPLIT_GAP - SPLIT_LEFT_X;
    let most = (SPLIT_RIGHT_END - SPLIT_VALUE_X - widest_value).max(0);
    let wanted = (widest_label - label_room(0)).max(0);
    let shift = wanted.min(most);
    SplitColumns {
        shift,
        label_room: label_room(shift),
        value_room: SPLIT_RIGHT_END - SPLIT_VALUE_X - shift,
    }
}

/// `advanced_split` with the value column moved `shift` pixels to the right.
pub fn advanced_split_shifted<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    rows: &[(Vec<u8>, Vec<u8>)],
    shift: i32,
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (row, (left, right)) in rows.iter().enumerate() {
        let y = 0xBE + 0x1B * row as i32;
        s.line(Font::Value, left, SPLIT_LEFT_X, y)?;
        last = s.line(Font::Value, right, SPLIT_VALUE_X + shift, y)?;
    }
    Ok(last)
}

/// The advanced page's rows with a text on each side of the arrows: `rows[n].0` (no NUL) from
/// `SPLIT_LEFT_X` and `rows[n].1` in the names' column, on row `n`. The mods' rows use it, so a
/// long name has the room the names' column alone does not give.
pub fn advanced_split<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    rows: &[(Vec<u8>, Vec<u8>)],
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (row, (left, right)) in rows.iter().enumerate() {
        let y = 0xBE + 0x1B * row as i32;
        s.line(Font::Value, left, SPLIT_LEFT_X, y)?;
        last = s.line(Font::Value, right, 0x1D1, y)?;
    }
    Ok(last)
}

/// `advanced_split`'s rows, those of `grey` in the grey font: a page's rows that cannot be used.
/// `grey[n]` is `Some((left, right))` for a grey row, the widths of its two texts in the grey
/// font: that font ends its text at the x it is given (the other rows' fonts start theirs), so a
/// grey row's texts are drawn that far to the right to start where the others do.
pub fn advanced_split_marked<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    rows: &[(Vec<u8>, Vec<u8>)],
    grey: &[Option<(i32, i32)>],
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (row, (left, right)) in rows.iter().enumerate() {
        let y = 0xBE + 0x1B * row as i32;
        match grey.get(row).copied().flatten() {
            Some((left_width, right_width)) => {
                s.line(Font::Grey, left, SPLIT_LEFT_X + left_width, y)?;
                last = s.line(Font::Grey, right, 0x1D1 + right_width, y)?;
            }
            None => {
                s.line(Font::Value, left, SPLIT_LEFT_X, y)?;
                last = s.line(Font::Value, right, 0x1D1, y)?;
            }
        }
    }
    Ok(last)
}

/// A line of a program's page, as the screen draws it.
pub enum PageLine {
    /// Texts in the two columns, the grey widths of a row that cannot be used.
    Split {
        left: Vec<u8>,
        right: Vec<u8>,
        grey: Option<(i32, i32)>,
        /// In the list's size and the player's own row's colour.
        marked: bool,
        /// A switch's state drawn as the checklist's tick (true) or cross in place of the right text.
        tick: Option<bool>,
    },
    /// A label, a bar filled to `percent` and the value's number beside the bar.
    Slider {
        label: Vec<u8>,
        number: Vec<u8>,
        percent: u8,
        grey: Option<(i32, i32)>,
        marked: bool,
    },
    /// A heading over the rows that follow, with its width in its font (which centres its
    /// text on the x it is given).
    Heading(Vec<u8>, i32),
    /// A label and a bar filled to `percent`.
    Gauge { label: Vec<u8>, percent: u8 },
    /// A table's cells, each at its own x; `head` draws them as column heads, `marked` in the
    /// player's own row's font.
    Cells {
        cells: Vec<PageCell>,
        head: bool,
        marked: bool,
    },
}

/// A colour a table column asks for in place of the row's.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Row,
    Own,
    Grey,
}

/// A table cell, placed at its x.
pub enum PageCell {
    /// A text at its x, in the row's font or (`tint`) in the colour its column asks for.
    Text(Vec<u8>, i32, Tint),
    /// A flag or a car's picture: the number of the sprite (see `best_scores`).
    Sprite(u32, i32),
}

/// A nationality's flag sprite and a car's, as the game's tables draw them.
pub fn flag_sprite(nation: u32) -> u32 {
    crate::screens::best_scores::flag_glyph(nation)
}

pub fn car_sprite(car: u32) -> u32 {
    crate::screens::best_scores::car_glyph(car)
}

/// The cross's sprite; the tick is the next.
const CROSS_SPRITE: u32 = 0x9E;

/// How far below its row the tables' pictures lie.
const PICTURE_DROP: i32 = 4;

/// How far below its row a gauge's bar lies.
const GAUGE_DROP: i32 = 3;
/// Where a table's columns end at the right and the space kept between them.
pub const TABLE_RIGHT: i32 = 0x2F0;
pub const TABLE_GAP: i32 = 12;

/// A program's page's lines, each at its row's spot (`spots[n]` for line `n`: the layout's places).
pub fn program_page_lines<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    lines: &[PageLine],
    spots: &[Spot],
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (line, spot) in lines.iter().zip(spots) {
        let y = spot.y;
        match line {
            PageLine::Split {
                left,
                right,
                grey,
                marked,
                tick,
            } => {
                let (font, left_x, right_x) = match (grey, marked) {
                    (Some((l, r)), _) => (Font::Grey, spot.left + l, spot.value + r),
                    (None, true) => (Font::ListMarked, spot.left, spot.value),
                    (None, false) => (Font::Value, spot.left, spot.value),
                };
                last = s.line(font, left, left_x, y)?;
                match tick {
                    Some(on) => {
                        s.sprite(CROSS_SPRITE + u32::from(*on), spot.value, y + PICTURE_DROP)?;
                    }
                    None => last = s.line(font, right, right_x, y)?,
                }
            }
            PageLine::Slider {
                label,
                number,
                percent,
                grey,
                marked,
            } => {
                let font = match (grey, marked) {
                    (Some(_), _) => Font::Grey,
                    (None, true) => Font::ListMarked,
                    (None, false) => Font::Value,
                };
                let (left_shift, number_shift) = grey.unwrap_or((0, 0));
                s.line(font, label, spot.left + left_shift, y)?;
                s.sprite(0x19, spot.value + 1, y + SLIDER_DY)?;
                s.bar(Bar {
                    x: spot.value,
                    y: y + SLIDER_DY,
                    width: 0x76,
                    fill_glyph: 0x18,
                    end_glyph: 0x87,
                    percent: i32::from(*percent),
                })?;
                last = s.line(
                    font,
                    number,
                    spot.value + 0x76 + SLIDER_GAP + number_shift,
                    y,
                )?;
            }
            PageLine::Heading(text, width) => {
                // The font centres its text on the x it is given.
                last = s.line(Font::Title, text, spot.left + width / 2, y)?;
            }
            PageLine::Gauge { label, percent } => {
                s.line(Font::Value, label, spot.left, y)?;
                // The service area's own condition bar.
                let (width, fill_glyph, end_glyph) = DAMAGE_BAR;
                s.bar(Bar {
                    x: spot.value,
                    y: y + GAUGE_DROP,
                    width,
                    fill_glyph,
                    end_glyph,
                    percent: i32::from(*percent),
                })?;
                last = Drawn { y, too_wide: false };
            }
            PageLine::Cells {
                cells,
                head,
                marked,
            } => {
                let font = match (head, marked) {
                    (true, _) => Font::Small,
                    (_, true) => Font::Marked,
                    _ => Font::Cell,
                };
                for cell in cells {
                    match cell {
                        PageCell::Text(text, x, tint) => {
                            let font = match (tint, head) {
                                (Tint::Own, false) => Font::Marked,
                                (Tint::Grey, false) => Font::Grey,
                                _ => font,
                            };
                            last = s.line(font, text, *x, y)?;
                        }
                        PageCell::Sprite(glyph, x) => s.sprite(*glyph, *x, y + PICTURE_DROP)?,
                    }
                }
            }
        }
    }
    Ok(last)
}

/// How far under a row's text line a slider's bar sits (the bar is the volume page's, so it looks
/// as the game's own sliders do).
const SLIDER_DY: i32 = 0x02;
/// The gap between the bar and the number beside it.
const SLIDER_GAP: i32 = 0x0C;

/// A slider's fill: `value`'s place between `min` and `max` as a whole percent.
pub fn slider_percent(min: i32, max: i32, value: i32) -> u8 {
    let span = i64::from(max) - i64::from(min);
    if span <= 0 {
        return 0;
    }
    ((i64::from(value) - i64::from(min)) * 100 / span).clamp(0, 100) as u8
}

/// The advanced page's notes (mods: why one was refused, what the keys do): `lines` (no NUL) in
/// the small font from the left, under the six rows.
pub fn advanced_notes<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    lines: &[Vec<u8>],
) -> Result<Drawn, S::Error> {
    advanced_notes_below(s, lines, 0)
}

/// The same, `rows` rows of the page lower (the mods' page has rows of actions under the mods).
pub fn advanced_notes_below<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    lines: &[Vec<u8>],
    rows: usize,
) -> Result<Drawn, S::Error> {
    // Under the last row, which ends a little above the next row's place.
    let shift = if rows == 0 {
        0
    } else {
        0x1B * rows as i32 - 0x0E
    };
    advanced_notes_at(s, lines, 0x170 + shift)
}

/// The notes' lines, the first at `y`.
pub fn advanced_notes_at<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    lines: &[Vec<u8>],
    y: i32,
) -> Result<Drawn, S::Error> {
    let mut last = Drawn::default();
    for (n, text) in lines.iter().enumerate() {
        last = s.line(Font::Small, text, 0x190, y + 0x16 * n as i32)?;
    }
    Ok(last)
}

/// Where a program's page draws its title (in the head font, as the screens' own titles are) and
/// the line that names the mod, under it in the small font: both end at `PAGE_HEAD_RIGHT`.
pub const PAGE_HEAD_RIGHT: i32 = 0x310;
pub const PAGE_TITLE_Y: i32 = 0x30;
pub const PAGE_MOD_Y: i32 = 0x7A;
/// The most pixels the title may take.
pub const PAGE_TITLE_ROOM: i32 = 0x1E0;

/// A program's page's title and the mod's line (at `by_y`), each starting at its own x (the screen
/// measures them to end at `PAGE_HEAD_RIGHT`).
pub fn page_head<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    title: (&[u8], i32),
    by: (&[u8], i32),
    by_y: i32,
) -> Result<Drawn, S::Error> {
    s.line(Font::Head, title.0, title.1, PAGE_TITLE_Y)?;
    s.line(Font::Small, by.0, by.1, by_y)
}

/// Where a program's page puts a yes or no question (it takes the rows' place): the question in
/// the title font in the middle of the screen, as the game's own questions are, and the answer
/// chosen on the caption button.
pub const QUESTION_CENTRE: i32 = 0x197;
pub const QUESTION_Y: i32 = 0x122;

/// The caption button of the game's own screens (the highlighted entry's caption, the answer of a
/// question, the page numbers of a table): centred on x `CAPTION_CENTRE`, its left end (with the
/// left arrow), whole middle pieces, a last one overlapping them, its right end.
pub const CAPTION_CENTRE: i32 = 0x197;
pub const CAPTION_BUTTON_Y: i32 = 0x1FE;
pub const CAPTION_TEXT_Y: i32 = 0x1FB;
/// Where the caption's text is drawn from: the caption fonts centre their text on it.
pub const CAPTION_TEXT_X: i32 = 0x195;
const CAPTION_LEFT_END: u32 = 0x0F;
const CAPTION_MIDDLE: u32 = 0x0B;
const CAPTION_RIGHT_END: u32 = 0x10;
/// The width an end piece takes, a middle piece, and the room the caption's text keeps beyond its
/// measured width.
const CAPTION_END_WIDTH: i32 = 0x22;
const CAPTION_MIDDLE_WIDTH: i32 = 32;
const CAPTION_PADDING: i32 = 12;

/// The caption button's pieces for a text `text_width` wide: the x of the left end, of each middle
/// piece and of the right end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptionButton {
    pub left: i32,
    pub middles: Vec<i32>,
    pub right: i32,
}

pub fn caption_button(text_width: i32) -> CaptionButton {
    let width = text_width.max(0) + CAPTION_PADDING;
    let left = CAPTION_CENTRE - (width / 2 + CAPTION_END_WIDTH);
    let mut x = left + CAPTION_END_WIDTH;
    let (wholes, rest) = (
        (width / CAPTION_MIDDLE_WIDTH).max(1),
        width % CAPTION_MIDDLE_WIDTH,
    );
    let mut middles = Vec::new();
    for _ in 0..wholes {
        middles.push(x);
        x += CAPTION_MIDDLE_WIDTH;
    }
    if rest != 0 && width >= CAPTION_MIDDLE_WIDTH {
        // The last piece is put so that it ends where the button does.
        x = x - CAPTION_MIDDLE_WIDTH + rest;
        middles.push(x);
        x += CAPTION_MIDDLE_WIDTH;
    }
    CaptionButton {
        left,
        middles,
        right: x,
    }
}

/// The caption button with `text` (`text_width` wide, measured in the measuring font) on it, its
/// colour pulsing with the time since the last key (`since_key`).
pub fn caption_button_with<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    text: &[u8],
    text_width: i32,
    since_key: u32,
) -> Result<Drawn, S::Error> {
    let button = caption_button(text_width);
    s.sprite(CAPTION_LEFT_END, button.left, CAPTION_BUTTON_Y)?;
    for x in &button.middles {
        s.sprite(CAPTION_MIDDLE, *x, CAPTION_BUTTON_Y)?;
    }
    s.sprite(CAPTION_RIGHT_END, button.right, CAPTION_BUTTON_Y)?;
    s.blend(since_key, Font::CaptionA, Font::CaptionB)?;
    s.line(Font::Caption, text, CAPTION_TEXT_X, CAPTION_TEXT_Y)
}

/// The question's text and the x it starts at, and the text of the answer chosen with its width.
pub struct PageQuestion<'a> {
    pub question: (&'a [u8], i32),
    pub answer: (&'a [u8], i32),
    /// The time since the last key.
    pub since_key: u32,
}

/// Where the question starts, given its width: centred.
pub fn question_place(question: i32) -> i32 {
    QUESTION_CENTRE - question / 2
}

/// A program's page asking a yes or no question.
pub fn program_page_question<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    q: &PageQuestion<'_>,
) -> Result<Drawn, S::Error> {
    s.line(Font::Question, q.question.0, q.question.1, QUESTION_Y)?;
    caption_button_with(s, q.answer.0, q.answer.1, q.since_key)
}

/// Where a page's picture lies: its rows' lines start at y `PICTURE_TOP` and come every
/// `PICTURE_ROW`; the picture is fitted into the rows' height (less a margin) and at most
/// `PICTURE_MAX_WIDTH` wide, in its own proportions, at the left.
pub const PICTURE_TOP: i32 = 0xBE - 2;
pub const PICTURE_ROW: i32 = 0x1B;
pub const PICTURE_MAX_WIDTH: i32 = 0x140;
const PICTURE_MARGIN: i32 = 4;

/// The room a picture over `rows` rows from row `slot` is fitted into: its x and y and its width
/// and height (the box of a picture that fills it). None for no rows.
pub fn picture_room(slot: usize, rows: usize) -> Option<(i32, i32, i32, i32)> {
    let height = PICTURE_ROW * i32::try_from(rows).ok()? - PICTURE_MARGIN;
    (height > 0).then_some((
        SPLIT_LEFT_X,
        PICTURE_TOP + PICTURE_ROW * i32::try_from(slot).ok()?,
        PICTURE_MAX_WIDTH,
        height,
    ))
}

/// A picture's box: its x and y and its width and height, for a picture of `size` (width,
/// height) laid over `rows` rows from row `slot`; none for a picture with no size or no rows.
pub fn picture_box(slot: usize, rows: usize, size: (usize, usize)) -> Option<(i32, i32, i32, i32)> {
    let (width, height) = (i64::try_from(size.0).ok()?, i64::try_from(size.1).ok()?);
    let room_height =
        i64::from(PICTURE_ROW) * i64::try_from(rows).ok()? - i64::from(PICTURE_MARGIN);
    let room_width = i64::from(PICTURE_MAX_WIDTH);
    if width == 0 || height == 0 || room_height <= 0 {
        return None;
    }
    // The scale that fits both ways, as a fraction: the smaller of the two.
    let (w, h) = if room_width * height <= room_height * width {
        (room_width, (height * room_width / width).max(1))
    } else {
        ((width * room_height / height).max(1), room_height)
    };
    Some((
        SPLIT_LEFT_X,
        PICTURE_TOP + PICTURE_ROW * i32::try_from(slot).ok()?,
        i32::try_from(w).ok()?,
        i32::try_from(h).ok()?,
    ))
}

/// The visual preferences page: nine names from y 0xC8 every 0x1D. Returns the last name's
/// `too_wide`.
pub fn visual_preferences<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    ids: [u32; 9],
) -> Result<bool, S::Error> {
    Ok(names(s, ids.into_iter().zip((0..).map(|n| 0xC8 + 0x1D * n)))?.too_wide)
}

/// The volume page: the race music's switch name `id` at (0x1EA, 0x1CF), in the last row (9); nine
/// bar backgrounds (sprite 0x19 at x 0x222, y 0xDA every 0x1C) for the volumes in rows 0 .. 8, so
/// the sliders are together and the switch is at the bottom; nine bars of the volumes (0 .. 0x40, as
/// percent; a v whose v x 100 wraps to 0 is fatal error 0x80701010); each row's knob (sprite
/// 0x1B) and its two ends (strings 0x547, 0x548).
/// The volume page's rows: the nine volumes (the last the films').
const VOLUME_ROWS: [i32; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 8];

pub fn volume<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    id: u32,
    volumes: [u32; 9],
) -> Result<(), S::Error> {
    s.string(Font::Value, id, 0x1EA, 0x1B3 + 0x1C)?;
    for n in VOLUME_ROWS {
        s.sprite(0x19, 0x222, 0xDA + 0x1C * n)?;
    }
    for (n, v) in VOLUME_ROWS.into_iter().zip(volumes) {
        let percent = if v == 0 {
            0
        } else {
            let p = v.wrapping_mul(100);
            if p == 0 {
                return Err(s.fatal(BAR_HAS_NO_LENGTH, ""));
            }
            p / 0x40
        };
        s.bar(Bar {
            x: 0x221,
            y: 0xDA + 0x1C * n,
            width: 0x76,
            fill_glyph: 0x18,
            end_glyph: 0x87,
            percent: percent as i32,
        })?;
    }
    for n in VOLUME_ROWS {
        let y = 0xD9 + 0x1C * n;
        s.sprite(0x1B, 0x1E6, y)?;
        s.string(Font::Small, 0x547, 0x203, y + 4)?;
        s.string(Font::Small, 0x548, 0x2B7, y + 4)?;
    }
    Ok(())
}

/// The options checklist's lines: string, x, y, font.
pub(crate) const CHECKLIST_LINES: [(u32, i32, i32, Font); 14] = [
    (0x524, 0x190, 0x64, Font::Title),
    (0x525, 0x186, 0x82, Font::Head),
    (0x526, 0x186, 0x9D, Font::Head),
    (0x527, 0x186, 0xB8, Font::Head),
    (0x528, 0x186, 0xD3, Font::Line),
    (0x529, 0x186, 0xEE, Font::Line),
    (0x52A, 0x186, 0x109, Font::Line),
    (0x52B, 0x186, 0x124, Font::Line),
    (0x52C, 0x186, 0x13F, Font::Line),
    (0x52D, 0x186, 0x15A, Font::Line),
    (0x52E, 0x186, 0x175, Font::Line),
    (0x52F, 0x186, 0x190, Font::Line),
    (0x530, 0x186, 0x1AB, Font::Line),
    (0x531, 0x186, 0x1C6, Font::Line),
];

/// The options checklist: the title (string 0x190, " ", the player's number from 1) at (0x190,
/// 0x14), the lines, the progress bar at `percent` with its end sprite 0x88 and labels (0x4AE,
/// 0x4AF), then a check mark (sprite 0x9E + (v ^ 1)) for each of `ticks` from y 0x82 every 0x1B.
pub fn options_checklist<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    player: u32,
    percent: i32,
    ticks: &[u32],
) -> Result<(), S::Error> {
    let mut title = s.string_bytes(0x190);
    title.push(b' ');
    title.extend(decimal(player.wrapping_add(1), Pad::None));
    title.push(0);
    s.store(Buffer::Cells, &title)?;
    s.draw(Font::Title, Buffer::Cells, 0x190, 0x14)?;
    for (id, x, y, font) in CHECKLIST_LINES {
        s.string(font, id, x, y)?;
    }
    s.bar(Bar {
        x: 0x128,
        y: 0x1E3,
        width: 0xD0,
        fill_glyph: 0x89,
        end_glyph: 0x87,
        percent,
    })?;
    s.sprite(0x88, 0xEC, 0x1E2)?;
    s.string(Font::Small, 0x4AE, 0x10A, 0x1E6)?;
    s.string(Font::Small, 0x4AF, 0x217, 0x1E6)?;
    let mut y = 0x82u32;
    for &t in ticks {
        let v = t ^ 1;
        let glyph = 0x9E_u32.wrapping_add(v);
        s.sprite(glyph, 0x190, y as i32)?;
        y += 0x1B;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Invalid;

    #[test]
    fn short_labels_keep_the_names_column() {
        let c = split_columns(200, 120);
        assert_eq!(c.shift, 0);
        assert_eq!(c.value_room, SPLIT_RIGHT_END - SPLIT_VALUE_X);
    }

    #[test]
    fn a_long_label_moves_the_values_and_the_arrows_right() {
        let c = split_columns(480, 150);
        assert!(c.shift > 0);
        assert!(c.label_room >= 480, "the label fits whole");
        assert!(c.value_room >= 150, "so does the value");
        // The arrows still end before the value column.
        assert!(
            SPLIT_LEFT_X + c.label_room + SPLIT_GAP + SPLIT_ARROWS_SPAN <= SPLIT_VALUE_X + c.shift
        );
    }

    #[test]
    fn the_widest_value_is_never_pushed_off_the_page() {
        let c = split_columns(900, 200);
        assert_eq!(c.value_room, 200);
        assert!(c.label_room < 900);
        assert_eq!(split_columns(900, 2000).shift, 0);
    }

    #[derive(Default)]
    struct Record(Vec<String>, Vec<u8>);

    impl Screen for Record {
        type Font = Font;
        type Text = u32;
        type Work = Work;
        type Error = Invalid;
        fn text(&mut self, _: Font, _: u32, _: i32, _: i32) -> Result<Drawn, Invalid> {
            unreachable!()
        }
        fn store(&mut self, _: Buffer, b: &[u8]) -> Result<(), Invalid> {
            self.1 = b.to_vec();
            Ok(())
        }
        fn draw(&mut self, f: Font, _: Buffer, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!(
                "{f:?} {:?} {x:#x} {y:#x}",
                String::from_utf8_lossy(&self.1)
            ));
            Ok(Drawn::default())
        }
        fn draw_time(&mut self, _: Font, _: Buffer, _: i32, _: i32) -> Result<(), Invalid> {
            unreachable!()
        }
        fn draw_clock(&mut self, _: Font, _: Buffer, _: i32, _: i32) -> Result<(), Invalid> {
            unreachable!()
        }
        fn string(&mut self, f: Font, id: u32, x: i32, y: i32) -> Result<Drawn, Invalid> {
            self.0.push(format!("{f:?} s{id:x} {x:#x} {y:#x}"));
            Ok(Drawn { ..Drawn::default() })
        }
        fn string_bytes(&mut self, id: u32) -> Vec<u8> {
            format!("<{id:x}>").into_bytes()
        }
        fn strings(&mut self, _: u32, _: u32) -> Result<Vec<u8>, Invalid> {
            unreachable!()
        }
        fn sprite(&mut self, g: u32, x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!("sprite {g:#x} {x:#x} {y:#x}"));
            Ok(())
        }
        fn keep(&mut self, w: Work, v: u32) {
            self.0.push(format!("keep {w:?} {v:#x}"));
        }
        fn bar(&mut self, b: Bar) -> Result<(), Invalid> {
            self.0.push(format!("bar {} {}", b.y, b.percent));
            Ok(())
        }
        fn spaced(&mut self, f: Font, b: &[u8], x: i32, y: i32) -> Result<(), Invalid> {
            self.0.push(format!(
                "spaced {f:?} {:?} {x:#x} {y:#x}",
                String::from_utf8_lossy(b)
            ));
            Ok(())
        }
        fn fatal(&mut self, _: u32, m: &'static str) -> Invalid {
            Invalid(m)
        }
    }

    #[test]
    fn a_slider_row_has_its_bar_at_the_value_and_its_number() {
        let mut s = Record::default();
        let line = |percent| PageLine::Slider {
            label: b"a".to_vec(),
            number: b"1".to_vec(),
            percent,
            grey: None,
            marked: false,
        };
        let gap = PageLine::Gauge {
            label: Vec::new(),
            percent: 0,
        };
        program_page_lines(
            &mut s,
            &[
                gap,
                line(slider_percent(0, 100, 70)),
                line(slider_percent(0, 4, 1)),
            ],
            &(0..3)
                .map(|n| crate::screens::page_spots::spot(rc2k_program::page::PageLayout::List, n))
                .collect::<Vec<_>>(),
        )
        .unwrap();
        // Rows 1 and 2 are 0x1B lines apart from 0xBE; the bar sits a little under the line.
        assert!(s.0.contains(&"bar 219 70".to_string()));
        assert!(s.0.contains(&"bar 246 25".to_string()));
        assert!(!s.0.iter().any(|l| l.starts_with("bar 190 ")));
    }

    #[test]
    fn a_picture_is_fitted_into_its_rows_in_its_proportions() {
        // 640 x 480 over 6 rows: the height (158) decides.
        let (x, y, w, h) = picture_box(2, 6, (640, 480)).unwrap();
        assert_eq!((x, y), (SPLIT_LEFT_X, PICTURE_TOP + 2 * PICTURE_ROW));
        assert_eq!(h, 6 * PICTURE_ROW - 4);
        assert_eq!(w, 640 * h / 480);
        // A wide picture over many rows: the width decides.
        let (_, _, w, h) = picture_box(0, 8, (1000, 100)).unwrap();
        assert_eq!((w, h), (PICTURE_MAX_WIDTH, 32));
        assert!(picture_box(0, 4, (0, 10)).is_none() && picture_box(0, 0, (10, 10)).is_none());
        // Never past the box, however small the picture.
        let (_, _, w, h) = picture_box(0, 3, (1, 1)).unwrap();
        assert!(w <= PICTURE_MAX_WIDTH && h <= 3 * PICTURE_ROW);
    }

    #[test]
    fn the_room_of_a_picture_is_the_box_one_that_fills_it_has() {
        assert_eq!(
            picture_room(2, 6),
            Some((
                SPLIT_LEFT_X,
                PICTURE_TOP + 2 * PICTURE_ROW,
                PICTURE_MAX_WIDTH,
                6 * PICTURE_ROW - 4
            ))
        );
        assert_eq!(picture_room(0, 0), None);
        let (x, y, ..) = picture_box(2, 6, (1000, 1000)).unwrap();
        assert_eq!((x, y), picture_room(2, 6).map(|r| (r.0, r.1)).unwrap());
    }

    #[test]
    fn a_question_is_centred() {
        assert_eq!(question_place(200), QUESTION_CENTRE - 100);
    }

    #[test]
    fn the_caption_button_is_centred_on_its_text() {
        // Narrow text: one middle piece; the ends beside it.
        let narrow = caption_button(10);
        assert_eq!(narrow.middles.len(), 1);
        assert_eq!(
            narrow.right,
            narrow.left + CAPTION_END_WIDTH + CAPTION_MIDDLE_WIDTH
        );
        for width in [0, 1, 20, 31, 32, 33, 64, 100, 200] {
            let button = caption_button(width);
            let inside = width + CAPTION_PADDING;
            // The pieces run without a gap from the left end to the right end, which stands
            // where the room for the text ends (at least one middle piece wide).
            assert_eq!(
                button.left,
                CAPTION_CENTRE - (inside / 2 + CAPTION_END_WIDTH)
            );
            assert_eq!(
                button.right,
                button.left + CAPTION_END_WIDTH + inside.max(CAPTION_MIDDLE_WIDTH),
                "{width}"
            );
        }
    }

    #[test]
    fn pages() {
        let mut s = Record::default();
        sound(&mut s, [1, 2, 3, 4]).unwrap();
        assert_eq!(s.0[3], "Value s4 0x1d1 0x15c");
        let mut s = Record::default();
        graphics(&mut s, [1, 2, 3, 4, 5, 6, 7, 8], None, b"640 x 480 (4:3)").unwrap();
        assert_eq!(s.0[1], "Value \"640 x 480 (4:3)\\0\" 0x1d1 0xa6");
        assert_eq!(s.0[2], "Value s2 0x1d1 0xc1");
        // The card's own name takes the first row in place of its string.
        let mut s = Record::default();
        graphics(&mut s, [1, 2, 3, 4, 5, 6, 7, 8], Some(b"GeForce"), b"640").unwrap();
        assert_eq!(s.0[0], "Value \"GeForce\\0\" 0x1d1 0x8b");
        let mut s = Record::default();
        volume(&mut s, 0x56D, [0x40, 0, 0x20, 0, 0, 0, 0, 1, 0x10]).unwrap();
        assert!(s.0.contains(&"bar 218 100".to_string()));
        assert!(s.0.contains(&"bar 274 50".to_string()));
        assert!(s.0.contains(&"bar 414 1".to_string()));
        // The films' volume is the last slider (row 8); the music switch's row 9 has no bar.
        assert!(s.0.contains(&"bar 442 25".to_string()));
        assert!(!s.0.iter().any(|l| l.starts_with("bar 470")));
        let mut s = Record::default();
        assert!(volume(&mut s, 0, [0x0290_0000, 0, 0, 0, 0, 0, 0, 0, 0]).is_ok());
        let mut s = Record::default();
        options_checklist(&mut s, 1, 30, &[1, 0]).unwrap();
        assert_eq!(s.0[0], "Title \"<190> 2\\0\" 0x190 0x14");
        assert!(s.0.contains(&"sprite 0x9e 0x190 0x82".to_string()));
        assert!(s.0.contains(&"sprite 0x9f 0x190 0x9d".to_string()));
    }
}
