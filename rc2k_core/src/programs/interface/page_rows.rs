//! A program's page laid out as the rows of one of the game's list screens: what each widget
//! shows on its line, what Enter and the left and right keys on it tell the program (`page.event`),
//! and the pages the rows are cut into. The game owns the layout, the program only says what is on
//! the page (`rc2k_program::page`).
//!
//! A line told and not picked (a paragraph's lines, a fact, a row of a list that is switched off)
//! is *static*: the moves up and down pass it by. Every other row is a widget the player works
//! with keys: Enter presses a button, picks a list row, turns a switch over and takes a choice to
//! its next option or a number one step up (round to the lowest at the top); left and right step a
//! choice or a number down and up (round the ends for a choice, held at the ends for a number) and
//! turn a switch over.

use rc2k_program::limits::MAX_OPEN_PAGES;
use rc2k_program::page::{ColumnColor, ColumnKind, Page, PageValue, PictureSource, Widget};

/// How many rows a page of the screen shows. A longer page has more screens, turned by a button.
pub const ROWS_PER_SCREEN: usize = rc2k_program::limits::PAGE_ROWS_PER_SCREEN;

// A program's page is laid out as the Mods page is: the same rows to a screen.
const _: () = assert!(ROWS_PER_SCREEN == crate::options::advanced::MODS_PER_PAGE);

/// The pages of a program that are open, the one shown last. A program opens one with
/// `OpenPage`, which puts it on the trail and shows it, and closes the one shown with `ClosePage`
/// (or the player's Escape), which shows the one before. Opening a page that is on the trail
/// already goes back to it, closing what was opened after it, so a program that always opens its
/// home page from a deeper one does not pile pages up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trail(Vec<u32>);

/// A trail with `MAX_OPEN_PAGES` pages cannot take another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooDeep;

impl Trail {
    pub fn new(first: u32) -> Trail {
        Trail(vec![first])
    }

    /// The page shown.
    pub fn shown(&self) -> u32 {
        *self.0.last().expect("a trail has a page")
    }

    pub fn depth(&self) -> usize {
        self.0.len()
    }

    /// `OpenPage(page)`.
    pub fn open(&mut self, page: u32) -> Result<(), TooDeep> {
        if let Some(at) = self.0.iter().position(|&p| p == page) {
            self.0.truncate(at + 1);
            return Ok(());
        }
        if self.0.len() == MAX_OPEN_PAGES {
            return Err(TooDeep);
        }
        self.0.push(page);
        Ok(())
    }

    /// `ClosePage`: the page shown is closed. False when it is the only one (nothing is closed:
    /// the screen of the pages ends instead).
    pub fn close(&mut self) -> bool {
        if self.0.len() == 1 {
            return false;
        }
        self.0.pop();
        true
    }
}

/// What a row does when the player works it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Nothing: the line is told, not picked.
    None,
    /// A button.
    Button {
        token: u32,
    },
    /// A row of a list: its token and its place in its list.
    ListRow {
        token: u32,
        index: u32,
    },
    Toggle {
        token: u32,
        on: bool,
    },
    Choice {
        token: u32,
        options: u32,
        selected: u32,
    },
    Number {
        token: u32,
        min: i32,
        max: i32,
        step: i32,
        value: i32,
    },
    /// A question asked when the row is picked (`Row::question`); the answer is the event.
    Ask {
        token: u32,
        question: String,
    },
    /// A text the player types: Enter starts the typing (`Row::entry`).
    Entry {
        token: u32,
        max: u8,
    },
    /// A bar: the keys move it as they do a number; Enter does nothing.
    Slider {
        token: u32,
        min: i32,
        max: i32,
        step: i32,
        value: i32,
    },
}

/// How a line is drawn beyond its two texts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// The label on the left, the value on the right.
    #[default]
    Plain,
    /// The game's heading style, over the rows that follow.
    Heading,
    /// The label, then a bar filled to `percent` (0 to 100).
    Gauge { percent: u8 },
    /// Cells in columns; the head row of a table or one of its rows.
    Cells(Cells),
    /// The first of the `rows` rows a picture lies over (the rest are blank lines). A carousel's
    /// first row has the caption of its chosen item, which the screen puts on the caption button
    /// while the row is the one chosen.
    Picture {
        source: PictureSource,
        rows: u8,
        caption: Option<String>,
        /// A carousel's items: the screen turns them on the game's own ring over the rows, and
        /// `source` is the front one's.
        ring: Option<Ring>,
    },
}

/// The items of a carousel and the one in front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ring {
    pub items: Vec<PictureSource>,
    pub selected: u32,
}

/// A table line's cells and how they are set in the columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cells {
    /// Each column's weight and whether its cells end at the column's right edge.
    pub columns: Vec<(u8, bool)>,
    pub texts: Vec<String>,
    /// What each column holds: text, or the number of a flag or a car picture.
    pub kinds: Vec<ColumnKind>,
    /// The colour each column's texts are drawn in.
    pub colours: Vec<ColumnColor>,
    /// The table's head: drawn in the heading's style, never picked.
    pub head: bool,
    /// The row is drawn in the colour of the player's own row.
    pub highlight: bool,
}

/// How a row is shown beyond its look: what a `State` of the page set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// In the colour of the player's own row.
    pub highlight: bool,
    /// A switch as a tick or a cross.
    pub tick: bool,
    /// A line of help while the row is the one chosen.
    pub help: String,
}

/// A line of the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub look: Look,
    pub shown: Shown,
    pub left: String,
    pub right: String,
    pub act: Act,
    /// Whether the row can be worked: a list row the program switched off cannot.
    pub enabled: bool,
}

/// What a change tells the program: the widget's token and its new value.
pub type Event = (u32, PageValue);

impl Act {
    /// The token of the widget, list item or table row the row works (0: none).
    pub fn token(&self) -> u32 {
        match *self {
            Act::None => 0,
            Act::Button { token }
            | Act::ListRow { token, .. }
            | Act::Toggle { token, .. }
            | Act::Choice { token, .. }
            | Act::Number { token, .. }
            | Act::Slider { token, .. }
            | Act::Entry { token, .. }
            | Act::Ask { token, .. } => token,
        }
    }
}

impl Row {
    /// Whether the moves up and down stop on the row.
    pub fn is_static(&self) -> bool {
        self.act == Act::None || !self.enabled
    }

    /// Whether the row is a carousel's, whose items the screen turns on a ring.
    pub fn is_ring(&self) -> bool {
        matches!(self.look, Look::Picture { ring: Some(_), .. })
    }

    /// Enter on the row.
    pub fn pick(&self) -> Option<Event> {
        if !self.enabled {
            return None;
        }
        match self.act {
            Act::None => None,
            Act::Button { token } => Some((token, PageValue::None)),
            Act::ListRow { token, index } => Some((token, PageValue::Index(index))),
            Act::Toggle { token, on } => Some((token, PageValue::Bool(!on))),
            Act::Choice {
                token,
                options,
                selected,
            } => Some((token, PageValue::Index(wrapped(selected, options, true)))),
            Act::Number {
                token,
                min,
                max,
                step,
                value,
            } => Some((
                token,
                PageValue::Int(if value >= max {
                    min
                } else {
                    nudged(value, step, true, min, max)
                }),
            )),
            Act::Slider { .. } | Act::Entry { .. } | Act::Ask { .. } => None,
        }
    }

    /// The row's question, when it is one that can be asked: its token and the question.
    pub fn question(&self) -> Option<(u32, &str)> {
        match &self.act {
            Act::Ask { token, question } if self.enabled => Some((*token, question)),
            _ => None,
        }
    }

    /// The row's text entry, when it is one that can be used: its token and the most characters.
    pub fn entry(&self) -> Option<(u32, u8)> {
        match self.act {
            Act::Entry { token, max } if self.enabled => Some((token, max)),
            _ => None,
        }
    }

    /// Whether the left and right keys on the row turn the page's screens: a row they change
    /// nothing on (a line to pick, a button, a question, a text) leaves them to the page; a switch,
    /// a choice, a number or a slider keeps them even at the end of its range.
    pub fn turns_screens(&self) -> bool {
        matches!(
            self.act,
            Act::None
                | Act::Button { .. }
                | Act::ListRow { .. }
                | Act::Ask { .. }
                | Act::Entry { .. }
        )
    }

    /// The left key (`up` false) or the right key on the row. Nothing when the key changes
    /// nothing: a number at the end it is stepped towards, a button or a list row.
    pub fn step(&self, up: bool) -> Option<Event> {
        if !self.enabled {
            return None;
        }
        match self.act {
            Act::Toggle { token, on } => Some((token, PageValue::Bool(!on))),
            Act::Choice {
                token,
                options,
                selected,
            } => Some((token, PageValue::Index(wrapped(selected, options, up)))),
            Act::Number {
                token,
                min,
                max,
                step,
                value,
            }
            | Act::Slider {
                token,
                min,
                max,
                step,
                value,
            } => {
                let next = nudged(value, step, up, min, max);
                (next != value).then_some((token, PageValue::Int(next)))
            }
            _ => None,
        }
    }
}

/// `selected` one option on (`up`) or back among `options`, round the ends.
fn wrapped(selected: u32, options: u32, up: bool) -> u32 {
    if options == 0 {
        return 0;
    }
    if up {
        (selected + 1) % options
    } else {
        (selected + options - 1) % options
    }
}

/// `value` one `step` up or down, held within `min` and `max`.
fn nudged(value: i32, step: i32, up: bool, min: i32, max: i32) -> i32 {
    let step = i64::from(step.max(1));
    let moved = i64::from(value) + if up { step } else { -step };
    moved.clamp(i64::from(min), i64::from(max)) as i32
}

/// A number as the page shows it: the count of least units with the point `decimals` places from
/// the right (1250 with 2 decimals is `12.50`).
pub fn number_text(value: i32, decimals: u8) -> String {
    if decimals == 0 {
        return value.to_string();
    }
    let scale = 10u64.pow(u32::from(decimals));
    let magnitude = u64::from(value.unsigned_abs());
    format!(
        "{}{}.{:0width$}",
        if value < 0 { "-" } else { "" },
        magnitude / scale,
        magnitude % scale,
        width = usize::from(decimals)
    )
}

/// The rows of `page`: each widget on its lines in order. A switch's right side is left empty:
/// the screen says on or off in the game's language. `room` is what a paragraph's line has and
/// `width` measures a text, in the same unit (pixels, as the screen's font does).
pub fn rows(page: &Page, room: i32, width: &dyn Fn(&str) -> i32) -> Vec<Row> {
    let header = header_rows(page, room, width);
    keep_blocks_whole(widget_rows(&page.widgets, room, width), header)
}

/// `rows` with blank rows put before every block of the body that a screen's end would cut, so
/// that it starts the next screen instead (a block taller than a screen's body is left: it is
/// cut). A block is a picture, or a table with the heading right before it. The first `header`
/// rows are on every screen and are not moved.
fn keep_blocks_whole(rows: Vec<Row>, header: usize) -> Vec<Row> {
    let per_screen = ROWS_PER_SCREEN.saturating_sub(header);
    let mut out = Vec::with_capacity(rows.len());
    let mut at = 0;
    while at < rows.len() {
        let count = block_len(&rows[at..]);
        if out.len() >= header && per_screen > 0 && count > 1 {
            let used = (out.len() - header) % per_screen;
            if count <= per_screen && used + count > per_screen {
                out.extend((0..per_screen - used).map(|_| blank_row()));
            }
        }
        out.extend_from_slice(&rows[at..at + count]);
        at += count;
    }
    out
}

/// How many of the rows given belong with the first: a picture's rows, or a table's head and rows
/// (and the heading before them); one for any other.
fn block_len(rows: &[Row]) -> usize {
    let head_of_table = |row: &Row| matches!(&row.look, Look::Cells(cells) if cells.head);
    let table_len = |rows: &[Row]| {
        1 + rows[1..]
            .iter()
            .take_while(|row| matches!(&row.look, Look::Cells(cells) if !cells.head))
            .count()
    };
    match &rows[0].look {
        Look::Picture { rows: count, .. } => usize::from(*count).min(rows.len()),
        Look::Heading if rows.get(1).is_some_and(head_of_table) => 1 + table_len(&rows[1..]),
        Look::Cells(cells) if cells.head => table_len(rows),
        _ => 1,
    }
}

/// A line with nothing in it that cannot be worked.
fn blank_row() -> Row {
    Row {
        look: Look::Plain,
        shown: Shown::default(),
        left: String::new(),
        right: String::new(),
        act: Act::None,
        enabled: true,
    }
}

/// How many of the rows of `page` are its header: those of the widgets before its divider (none
/// without one, and none when the header would leave the screen no room for the rest).
pub fn header_rows(page: &Page, room: i32, width: &dyn Fn(&str) -> i32) -> usize {
    let Some(end) = page.widgets.iter().position(|w| *w == Widget::Divider) else {
        return 0;
    };
    let header = widget_rows(&page.widgets[..end], room, width).len();
    if header + MIN_BODY_ROWS > ROWS_PER_SCREEN {
        0
    } else {
        header
    }
}

/// The fewest rows of the page's body a screen keeps beside the header.
const MIN_BODY_ROWS: usize = rc2k_program::limits::MIN_PAGE_BODY_ROWS;

fn widget_rows(widgets: &[Widget], room: i32, width: &dyn Fn(&str) -> i32) -> Vec<Row> {
    let mut rows = Vec::new();
    let told = |left: &str, right: &str| Row {
        look: Look::Plain,
        shown: Shown::default(),
        left: left.to_owned(),
        right: right.to_owned(),
        act: Act::None,
        enabled: true,
    };
    for widget in widgets {
        match widget {
            Widget::Divider | Widget::Backdrop(_) | Widget::Layout(_) => {}
            Widget::Picture {
                source,
                rows: count,
            } => {
                for at in 0..*count {
                    rows.push(Row {
                        look: if at == 0 {
                            Look::Picture {
                                source: source.clone(),
                                rows: *count,
                                caption: None,
                                ring: None,
                            }
                        } else {
                            Look::Plain
                        },
                        ..told("", "")
                    });
                }
            }
            Widget::Carousel {
                token,
                items,
                selected,
                rows: count,
            } => {
                // The chosen item's picture over the rows; the first row is the one the keys work.
                let Some(shown) = items.get(*selected as usize) else {
                    continue;
                };
                for at in 0..*count {
                    let mut row = Row {
                        look: if at == 0 {
                            Look::Picture {
                                source: shown.source.clone(),
                                rows: *count,
                                caption: Some(shown.caption.clone()),
                                ring: Some(Ring {
                                    items: items.iter().map(|item| item.source.clone()).collect(),
                                    selected: *selected,
                                }),
                            }
                        } else {
                            Look::Plain
                        },
                        ..told("", "")
                    };
                    if at == 0 {
                        row.act = Act::Choice {
                            token: *token,
                            options: items.len() as u32,
                            selected: *selected,
                        };
                    }
                    rows.push(row);
                }
            }
            Widget::Ask {
                token,
                label,
                question,
            } => rows.push(Row {
                look: Look::Plain,
                shown: Shown::default(),
                left: label.clone(),
                right: String::new(),
                act: Act::Ask {
                    token: *token,
                    question: question.clone(),
                },
                enabled: true,
            }),
            Widget::Entry {
                token,
                label,
                text,
                max,
            } => rows.push(Row {
                act: Act::Entry {
                    token: *token,
                    max: *max,
                },
                ..told(label, text)
            }),
            Widget::Slider {
                token,
                label,
                min,
                max,
                step,
                value,
            } => rows.push(Row {
                look: Look::Plain,
                shown: Shown::default(),
                left: label.clone(),
                right: value.to_string(),
                act: Act::Slider {
                    token: *token,
                    min: *min,
                    max: *max,
                    step: *step,
                    value: *value,
                },
                enabled: true,
            }),
            Widget::Text(text) => {
                for line in crate::fatal::wrap_lines(text, room, width) {
                    rows.push(told(&line, ""));
                }
            }
            Widget::Fact { label, value } => rows.push(told(label, value)),
            Widget::State { .. } => {}
            Widget::Heading(text) => rows.push(Row {
                look: Look::Heading,
                ..told(text, "")
            }),
            Widget::Gauge { label, value, max } => rows.push(Row {
                look: Look::Gauge {
                    percent: gauge_percent(*value, *max),
                },
                ..told(label, "")
            }),
            Widget::Table {
                columns,
                rows: table_rows,
            } => {
                let kinds: Vec<ColumnKind> = columns.iter().map(|c| c.kind).collect();
                let colours: Vec<ColumnColor> = columns.iter().map(|c| c.color).collect();
                let layout: Vec<(u8, bool)> = columns
                    .iter()
                    .map(|c| (c.weight, c.right || c.kind == ColumnKind::Figures))
                    .collect();
                let line = |texts: Vec<String>, head: bool, highlight: bool| Row {
                    look: Look::Cells(Cells {
                        columns: layout.clone(),
                        texts: texts.clone(),
                        kinds: kinds.clone(),
                        colours: colours.clone(),
                        head,
                        highlight,
                    }),
                    ..told(texts.first().map_or("", String::as_str), "")
                };
                rows.push(line(
                    columns.iter().map(|c| c.head.clone()).collect(),
                    true,
                    false,
                ));
                for (index, row) in table_rows.iter().enumerate() {
                    let mut line = line(row.cells.clone(), false, row.highlight);
                    if row.token != 0 {
                        line.act = Act::ListRow {
                            token: row.token,
                            index: index as u32,
                        };
                    }
                    rows.push(line);
                }
            }
            Widget::List(items) => {
                for (index, item) in items.iter().enumerate() {
                    rows.push(Row {
                        look: Look::Plain,
                        shown: Shown::default(),
                        left: item.label.clone(),
                        right: item.value.clone(),
                        act: Act::ListRow {
                            token: item.token,
                            index: index as u32,
                        },
                        enabled: item.enabled,
                    });
                }
            }
            Widget::Button { token, label } => rows.push(Row {
                look: Look::Plain,
                shown: Shown::default(),
                left: label.clone(),
                right: String::new(),
                act: Act::Button { token: *token },
                enabled: true,
            }),
            Widget::Toggle { token, label, on } => rows.push(Row {
                look: Look::Plain,
                shown: Shown::default(),
                left: label.clone(),
                // The screen words the state in the game's language.
                right: String::new(),
                act: Act::Toggle {
                    token: *token,
                    on: *on,
                },
                enabled: true,
            }),
            Widget::Choice {
                token,
                label,
                options,
                selected,
            } => rows.push(Row {
                look: Look::Plain,
                shown: Shown::default(),
                left: if label.is_empty() {
                    options.get(*selected as usize).cloned().unwrap_or_default()
                } else {
                    label.clone()
                },
                right: if label.is_empty() {
                    format!("{}/{}", selected + 1, options.len())
                } else {
                    options.get(*selected as usize).cloned().unwrap_or_default()
                },
                act: Act::Choice {
                    token: *token,
                    options: options.len() as u32,
                    selected: *selected,
                },
                enabled: true,
            }),
            Widget::Number {
                token,
                label,
                min,
                max,
                step,
                value,
                decimals,
            } => rows.push(Row {
                look: Look::Plain,
                shown: Shown::default(),
                left: label.clone(),
                right: number_text(*value, *decimals),
                act: Act::Number {
                    token: *token,
                    min: *min,
                    max: *max,
                    step: *step,
                    value: *value,
                },
                enabled: true,
            }),
        }
    }
    for widget in widgets {
        let Widget::State {
            token,
            enabled,
            highlight,
            tick,
            help,
            tip: _,
        } = widget
        else {
            continue;
        };
        for row in rows.iter_mut().filter(|r| r.act.token() == *token) {
            row.enabled &= *enabled;
            row.shown = Shown {
                highlight: *highlight,
                tick: *tick,
                help: help.clone(),
            };
        }
    }
    rows
}

/// The highest car number the page's `Car` columns name (none when it has none): the cars a page
/// shows must all be in force, so the screen refuses the page when this is not below their count.
pub fn highest_car(page: &Page) -> Option<u32> {
    let in_tables = page
        .widgets
        .iter()
        .filter_map(|widget| match widget {
            Widget::Table { columns, rows } => Some((columns, rows)),
            _ => None,
        })
        .flat_map(|(columns, rows)| {
            rows.iter().flat_map(move |row| {
                columns
                    .iter()
                    .zip(&row.cells)
                    .filter(|(column, _)| column.kind == ColumnKind::Car)
                    .filter_map(|(_, cell)| cell.parse::<u32>().ok())
            })
        });
    let in_carousels = page
        .widgets
        .iter()
        .filter_map(|widget| match widget {
            Widget::Carousel { items, .. } => Some(items),
            _ => None,
        })
        .flatten()
        .filter_map(|item| match item.source {
            PictureSource::Car(car) => Some(u32::from(car)),
            _ => None,
        });
    in_tables.chain(in_carousels).max()
}

/// A gauge's fill: `value` of `max` as a whole percent, held within 0 to 100.
pub fn gauge_percent(value: i32, max: i32) -> u8 {
    if max <= 0 {
        return 0;
    }
    (i64::from(value.max(0)) * 100 / i64::from(max)).min(100) as u8
}

/// Where a table's columns lie between `left` and `right`: each column's start and end, the
/// width shared by the weights; `gap` is kept between neighbours.
pub fn column_spans(columns: &[(u8, bool)], left: i32, right: i32, gap: i32) -> Vec<(i32, i32)> {
    let total: i32 = columns.iter().map(|&(w, _)| i32::from(w)).sum();
    if total == 0 {
        return Vec::new();
    }
    let room = (right - left - gap * (columns.len() as i32 - 1)).max(0);
    let mut spans = Vec::with_capacity(columns.len());
    let (mut taken, mut x) = (0, left);
    for &(weight, _) in columns {
        taken += i32::from(weight);
        // The edge of the share so far, so the last column ends exactly at `right`.
        let end = left + room * taken / total + gap * spans.len() as i32;
        spans.push((x, end));
        x = end + gap;
    }
    spans
}

/// The number of screens `rows` rows make when the first `header` of them are on every screen
/// (one, even when there are none).
pub fn screens(rows: usize, header: usize) -> usize {
    crate::menu::places::pages(
        rows.saturating_sub(header),
        ROWS_PER_SCREEN.saturating_sub(header),
    )
}

/// The places among the page's rows of the rows of screen `screen`: the header's, then the
/// screen's share of the rest.
pub fn screen_rows(screen: usize, rows: usize, header: usize) -> Vec<usize> {
    let header = header.min(rows);
    let body = crate::menu::places::page_rows(
        screen,
        rows - header,
        ROWS_PER_SCREEN.saturating_sub(header),
    );
    (0..header).chain(body.map(|at| header + at)).collect()
}

/// The screen the page arrows turn to from `screen` of `screens`: the next (`on`) or the one
/// before, round the end; a page of one screen stays on it.
pub fn screen_after(screen: usize, screens: usize, on: bool) -> usize {
    let screens = screens.max(1);
    let screen = screen.min(screens - 1);
    if on {
        (screen + 1) % screens
    } else {
        (screen + screens - 1) % screens
    }
}

/// The page selector's caption for the screen `screen` of `rows` rows with `header` on every
/// screen: the name of the screen when its first body row is a heading (the page's own name for
/// that part), else `page_of` ("Page {} of {}" in the player's language) with the screen's number
/// and the count. `None` when the page has one screen or the screen is not one.
pub fn screen_caption(screen: usize, rows: &[Row], header: usize, page_of: &str) -> Option<String> {
    let count = screens(rows.len(), header);
    if count < 2 || screen >= count {
        return None;
    }
    let first = screen_rows(screen, rows.len(), header)
        .into_iter()
        .find(|&at| at >= header.min(rows.len()))
        .and_then(|at| rows.get(at));
    Some(match first {
        Some(row) if row.look == Look::Heading && !row.left.is_empty() => row.left.clone(),
        _ => page_of
            .replacen("{}", &(screen + 1).to_string(), 1)
            .replacen("{}", &count.to_string(), 1),
    })
}

/// The pictures the rows of a page show, each source once (a carousel's items included): what a
/// page that was set aside must have read again before it is shown.
pub fn picture_sources(rows: &[Row]) -> Vec<&PictureSource> {
    let mut sources: Vec<&PictureSource> = Vec::new();
    for row in rows {
        let Look::Picture { source, ring, .. } = &row.look else {
            continue;
        };
        for one in std::iter::once(source).chain(ring.iter().flat_map(|r| r.items.iter())) {
            if !sources.contains(&one) {
                sources.push(one);
            }
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::page::ListItem;

    #[test]
    fn the_pictures_a_page_shows_are_listed_once_with_its_carousels_items() {
        let slide = |number| PictureSource::Slide { car: 1, number };
        let row = |look| Row {
            look,
            ..blank_row()
        };
        let rows = [
            row(Look::Plain),
            row(Look::Picture {
                source: slide(1),
                rows: 2,
                caption: None,
                ring: None,
            }),
            row(Look::Picture {
                source: slide(2),
                rows: 2,
                caption: None,
                ring: Some(Ring {
                    items: vec![slide(2), slide(3), slide(1)],
                    selected: 0,
                }),
            }),
        ];
        assert_eq!(
            picture_sources(&rows),
            vec![&slide(1), &slide(2), &slide(3)]
        );
        assert!(picture_sources(&[row(Look::Plain)]).is_empty());
    }

    #[test]
    fn a_picture_never_straddles_a_screens_end() {
        let fact = |n: usize| Widget::Fact {
            label: format!("f{n}"),
            value: String::new(),
        };
        let picture = |rows| Widget::Picture {
            source: PictureSource::Slide { car: 1, number: 1 },
            rows,
        };
        let starts = |rows: &[Row]| {
            rows.iter()
                .position(|r| matches!(r.look, Look::Picture { .. }))
                .unwrap()
        };
        // Seven rows, then a picture of four: it would cross the end of the screen at ten, so it
        // starts the next screen.
        let mut widgets: Vec<Widget> = (0..7).map(fact).collect();
        widgets.push(picture(4));
        let made = rows(&page(widgets), 40, &chars);
        assert_eq!(starts(&made), ROWS_PER_SCREEN);
        assert!(made[7..ROWS_PER_SCREEN].iter().all(Row::is_static));
        // One that fits is not moved.
        let mut widgets: Vec<Widget> = (0..6).map(fact).collect();
        widgets.push(picture(4));
        assert_eq!(starts(&rows(&page(widgets), 40, &chars)), 6);
        // With a header on every screen the screens are shorter: header of two, body of eight.
        let mut widgets = vec![fact(0), fact(1), Widget::Divider];
        widgets.extend((0..6).map(fact));
        widgets.push(picture(3));
        let paged = page(widgets);
        assert_eq!(header_rows(&paged, 40, &chars), 2);
        assert_eq!(starts(&rows(&paged, 40, &chars)), ROWS_PER_SCREEN);
        // A picture in the header stays where it is.
        let paged = page(vec![picture(3), Widget::Divider, fact(0)]);
        assert_eq!(starts(&rows(&paged, 40, &chars)), 0);
    }

    #[test]
    fn a_table_with_its_heading_is_never_split_by_a_screens_end() {
        use rc2k_program::page::{Column, TableRow};
        let fact = |n: usize| Widget::Fact {
            label: format!("f{n}"),
            value: String::new(),
        };
        let table = |count: usize| Widget::Table {
            columns: vec![Column {
                kind: ColumnKind::Text,
                head: "A".into(),
                weight: 1,
                right: false,
                color: Default::default(),
            }],
            rows: (0..count)
                .map(|n| TableRow {
                    cells: vec![format!("r{n}")],
                    highlight: false,
                    token: n as u32 + 1,
                })
                .collect(),
        };
        let heading_at = |rows: &[Row]| rows.iter().position(|r| r.look == Look::Heading).unwrap();
        // Seven rows, a heading and a table of four rows with its head: eleven rows would cross
        // the screen's end, so the heading starts the next screen.
        let mut widgets: Vec<Widget> = (0..7).map(fact).collect();
        widgets.push(Widget::Heading("Standings".into()));
        widgets.push(table(4));
        let made = rows(&page(widgets), 40, &chars);
        assert_eq!(heading_at(&made), ROWS_PER_SCREEN);
        // A table that fits is not moved.
        let mut widgets: Vec<Widget> = (0..3).map(fact).collect();
        widgets.push(Widget::Heading("Standings".into()));
        widgets.push(table(4));
        assert_eq!(heading_at(&rows(&page(widgets), 40, &chars)), 3);
        // A table longer than a screen is cut where it must be.
        let mut widgets: Vec<Widget> = (0..3).map(fact).collect();
        widgets.push(table(ROWS_PER_SCREEN));
        assert_eq!(
            rows(&page(widgets), 40, &chars).len(),
            3 + 1 + ROWS_PER_SCREEN
        );
    }

    #[test]
    fn a_picture_takes_its_rows_and_marks_the_first() {
        let page = page(vec![
            Widget::Heading("h".into()),
            Widget::Picture {
                source: PictureSource::Slide { car: 1, number: 1 },
                rows: 3,
            },
            Widget::Fact {
                label: "a".into(),
                value: "b".into(),
            },
        ]);
        let rows = rows(&page, 40, &chars);
        assert_eq!(rows.len(), 5);
        assert!(matches!(rows[1].look, Look::Picture { rows: 3, .. }));
        assert!(
            rows[2..4]
                .iter()
                .all(|r| r.look == Look::Plain && r.is_static())
        );
        assert_eq!(rows[4].left, "a");
    }

    #[test]
    fn a_carousel_is_its_chosen_pictures_rows_the_first_stepped_by_the_keys() {
        use rc2k_program::page::CarouselItem;
        let item = |caption: &str, car| CarouselItem {
            caption: caption.into(),
            source: PictureSource::Slide { car, number: 1 },
        };
        let page = page(vec![Widget::Carousel {
            token: 7,
            items: vec![item("A", 1), item("B", 2), item("C", 3)],
            selected: 2,
            rows: 3,
        }]);
        let rows = rows(&page, 40, &chars);
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[0].look,
            Look::Picture {
                source: PictureSource::Slide { car: 3, number: 1 },
                rows: 3,
                caption: Some("C".into()),
                ring: Some(Ring {
                    items: (1..=3)
                        .map(|car| PictureSource::Slide { car, number: 1 })
                        .collect(),
                    selected: 2,
                }),
            }
        );
        assert!(rows[1..].iter().all(Row::is_static));
        // The keys step round the ends and tell the program the item's place.
        assert_eq!(rows[0].step(true), Some((7, PageValue::Index(0))));
        assert_eq!(rows[0].step(false), Some((7, PageValue::Index(1))));
    }

    #[test]
    fn the_page_arrows_turn_round_and_a_single_screen_stays() {
        assert_eq!(screen_after(0, 1, true), 0);
        assert_eq!(screen_after(0, 1, false), 0);
        assert_eq!(screen_after(0, 3, true), 1);
        assert_eq!(screen_after(2, 3, true), 0);
        assert_eq!(screen_after(0, 3, false), 2);
        assert_eq!(screen_after(1, 3, false), 0);
        // A screen number past the end (the page got shorter) is taken as the last.
        assert_eq!(screen_after(9, 3, true), 0);
        assert_eq!(screen_after(0, 0, true), 0);
    }

    fn chars(text: &str) -> i32 {
        text.chars().count() as i32
    }

    fn page(widgets: Vec<Widget>) -> Page {
        Page {
            title: "Page".into(),
            widgets,
        }
    }

    fn number(value: i32) -> Row {
        Row {
            look: Look::Plain,
            shown: Shown::default(),
            left: "Laps".into(),
            right: number_text(value, 0),
            act: Act::Number {
                token: 5,
                min: 1,
                max: 9,
                step: 2,
                value,
            },
            enabled: true,
        }
    }

    #[test]
    fn numbers_show_their_point_and_sign() {
        assert_eq!(number_text(1250, 2), "12.50");
        assert_eq!(number_text(5, 3), "0.005");
        assert_eq!(number_text(-5, 3), "-0.005");
        assert_eq!(number_text(-1250, 0), "-1250");
        assert_eq!(number_text(i32::MIN, 6), "-2147.483648");
        assert_eq!(number_text(0, 2), "0.00");
    }

    #[test]
    fn each_widget_makes_its_rows_and_a_paragraph_wraps() {
        let p = page(vec![
            Widget::Text("one two three four".into()),
            Widget::Fact {
                label: "Total".into(),
                value: "4000".into(),
            },
            Widget::List(vec![
                ListItem {
                    label: "Car".into(),
                    value: "100".into(),
                    enabled: true,
                    token: 1,
                },
                ListItem {
                    label: "Part".into(),
                    value: String::new(),
                    enabled: false,
                    token: 2,
                },
            ]),
            Widget::Choice {
                token: 3,
                label: String::new(),
                options: vec!["a".into(), "b".into()],
                selected: 1,
            },
            Widget::Toggle {
                token: 4,
                label: "Tyres".into(),
                on: false,
            },
            Widget::Button {
                token: 6,
                label: "Go".into(),
            },
        ]);
        let got = rows(&p, 9, &chars);
        let texts: Vec<(&str, &str)> = got
            .iter()
            .map(|r| (r.left.as_str(), r.right.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                ("one two", ""),
                ("three", ""),
                ("four", ""),
                ("Total", "4000"),
                ("Car", "100"),
                ("Part", ""),
                ("b", "2/2"),
                ("Tyres", ""),
                ("Go", ""),
            ]
        );
        let statics: Vec<bool> = got.iter().map(Row::is_static).collect();
        assert_eq!(
            statics,
            [true, true, true, true, false, true, false, false, false]
        );
    }

    #[test]
    fn enter_and_the_arrows_tell_the_program_what_the_widget_became() {
        let button = Row {
            look: Look::Plain,
            shown: Shown::default(),
            left: "Go".into(),
            right: String::new(),
            act: Act::Button { token: 6 },
            enabled: true,
        };
        assert_eq!(button.pick(), Some((6, PageValue::None)));
        assert_eq!(button.step(true), None);
        let list = Row {
            look: Look::Plain,
            shown: Shown::default(),
            act: Act::ListRow { token: 8, index: 3 },
            ..button.clone()
        };
        assert_eq!(list.pick(), Some((8, PageValue::Index(3))));
        assert_eq!(
            Row {
                look: Look::Plain,
                shown: Shown::default(),
                enabled: false,
                ..list
            }
            .pick(),
            None
        );
        let toggle = Row {
            look: Look::Plain,
            shown: Shown::default(),
            act: Act::Toggle { token: 4, on: true },
            ..button.clone()
        };
        for event in [toggle.pick(), toggle.step(true), toggle.step(false)] {
            assert_eq!(event, Some((4, PageValue::Bool(false))));
        }
        let choice = |selected| Row {
            look: Look::Plain,
            shown: Shown::default(),
            act: Act::Choice {
                token: 3,
                options: 3,
                selected,
            },
            ..button.clone()
        };
        assert_eq!(choice(2).pick(), Some((3, PageValue::Index(0))));
        assert_eq!(choice(0).step(false), Some((3, PageValue::Index(2))));
        assert_eq!(choice(1).step(true), Some((3, PageValue::Index(2))));
        assert_eq!(
            Row {
                look: Look::Plain,
                shown: Shown::default(),
                act: Act::None,
                ..button
            }
            .pick(),
            None
        );
    }

    #[test]
    fn a_number_is_held_in_its_range_and_enter_goes_round() {
        assert_eq!(number(3).step(true), Some((5, PageValue::Int(5))));
        assert_eq!(number(3).step(false), Some((5, PageValue::Int(1))));
        // A step that overshoots stops at the end; at the end the key changes nothing.
        assert_eq!(number(8).step(true), Some((5, PageValue::Int(9))));
        assert_eq!(number(9).step(true), None);
        assert_eq!(number(1).step(false), None);
        assert_eq!(number(8).pick(), Some((5, PageValue::Int(9))));
        assert_eq!(number(9).pick(), Some((5, PageValue::Int(1))));
        // A step of 0 or less still moves by one.
        let zero = Row {
            look: Look::Plain,
            shown: Shown::default(),
            act: Act::Number {
                token: 1,
                min: 0,
                max: 5,
                step: 0,
                value: 2,
            },
            ..number(2)
        };
        assert_eq!(zero.step(true), Some((1, PageValue::Int(3))));
        // The extremes of the range do not overflow.
        let wide = Row {
            look: Look::Plain,
            shown: Shown::default(),
            act: Act::Number {
                token: 1,
                min: i32::MIN,
                max: i32::MAX,
                step: i32::MAX,
                value: i32::MAX - 1,
            },
            ..number(2)
        };
        assert_eq!(wide.step(true), Some((1, PageValue::Int(i32::MAX))));
    }

    #[test]
    fn pages_open_on_a_trail_that_goes_back_to_a_page_opened_again() {
        let mut trail = Trail::new(1);
        assert_eq!((trail.shown(), trail.depth()), (1, 1));
        assert!(!trail.close(), "the first page stays");
        trail.open(2).unwrap();
        trail.open(3).unwrap();
        assert_eq!((trail.shown(), trail.depth()), (3, 3));
        // Opening the home page from a deeper one goes back to it.
        trail.open(1).unwrap();
        assert_eq!((trail.shown(), trail.depth()), (1, 1));
        trail.open(2).unwrap();
        trail.open(2).unwrap();
        assert_eq!(trail.depth(), 2);
        assert!(trail.close());
        assert_eq!(trail.shown(), 1);
    }

    #[test]
    fn a_trail_has_a_depth_limit() {
        let mut trail = Trail::new(0);
        for page in 1..MAX_OPEN_PAGES as u32 {
            trail.open(page).unwrap();
        }
        assert_eq!(trail.depth(), MAX_OPEN_PAGES);
        assert_eq!(trail.open(1000), Err(TooDeep));
        // A page on the trail is still reachable at the limit.
        trail.open(3).unwrap();
        assert_eq!(trail.depth(), 4);
    }

    #[test]
    fn long_pages_have_screens_of_ten_rows() {
        assert_eq!(screens(0, 0), 1);
        assert_eq!(screens(10, 0), 1);
        assert_eq!(screens(11, 0), 2);
        assert_eq!(screen_rows(1, 11, 0), vec![10]);
        assert!(screen_rows(5, 11, 0).is_empty());
    }

    #[test]
    fn the_selector_names_the_screen() {
        let row = |look, left: &str| Row {
            look,
            shown: Shown::default(),
            left: left.to_owned(),
            right: String::new(),
            act: Act::None,
            enabled: true,
        };
        let plain = |n: usize| (0..n).map(|_| row(Look::Plain, "x")).collect::<Vec<_>>();
        let caption = |screen, rows: &[Row]| screen_caption(screen, rows, 0, "Sheet {} / {}");
        assert_eq!(caption(0, &plain(5)), None);
        let mut rows = plain(25);
        assert_eq!(caption(1, &rows).as_deref(), Some("Sheet 2 / 3"));
        assert_eq!(caption(3, &rows), None);
        rows[ROWS_PER_SCREEN] = row(Look::Heading, "Standings");
        assert_eq!(caption(1, &rows).as_deref(), Some("Standings"));
    }

    #[test]
    fn a_header_is_on_every_screen() {
        // 3 header rows, 7 rows a screen for the 17 others: three screens.
        assert_eq!(screens(20, 3), 3);
        assert_eq!(screen_rows(0, 20, 3), vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(
            screen_rows(1, 20, 3),
            vec![0, 1, 2, 10, 11, 12, 13, 14, 15, 16]
        );
        assert_eq!(screen_rows(2, 20, 3), vec![0, 1, 2, 17, 18, 19]);
        assert_eq!(screens(10, 3), 1);
    }

    #[test]
    fn the_divider_ends_the_header_and_a_slider_moves_with_the_keys() {
        let wide = |t: &str| t.chars().count() as i32;
        let fact = |l: &str| Widget::Fact {
            label: l.into(),
            value: "1".into(),
        };
        let page = Page {
            title: "t".into(),
            widgets: vec![
                fact("a"),
                fact("b"),
                Widget::Divider,
                Widget::Slider {
                    token: 1,
                    label: "Height".into(),
                    min: 0,
                    max: 100,
                    step: 1,
                    value: 100,
                },
            ],
        };
        assert_eq!(header_rows(&page, 40, &wide), 2);
        let rows = rows(&page, 40, &wide);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].right, "100");
        assert_eq!(rows[2].step(true), None);
        assert_eq!(rows[2].step(false), Some((1, PageValue::Int(99))));
        assert_eq!(rows[2].pick(), None);
        assert!(!rows[2].is_static());
        let none = Page {
            title: "t".into(),
            widgets: vec![fact("a")],
        };
        assert_eq!(header_rows(&none, 40, &wide), 0);
    }

    #[test]
    fn the_highest_car_named_is_found_in_the_car_columns_only() {
        use rc2k_program::page::{Column, TableRow};
        let column = |kind| Column {
            kind,
            head: String::new(),
            weight: 1,
            right: false,
            color: Default::default(),
        };
        let row = |cells: [&str; 2]| TableRow {
            cells: cells.map(str::to_owned).to_vec(),
            highlight: false,
            token: 0,
        };
        let table = Widget::Table {
            columns: vec![column(ColumnKind::Car), column(ColumnKind::Flag)],
            rows: vec![row(["3", "39"]), row(["34", "2"])],
        };
        assert_eq!(highest_car(&page(vec![table])), Some(34));
        assert_eq!(highest_car(&page(vec![])), None);
    }

    #[test]
    fn gauge_percent_is_held_within_the_bar() {
        assert_eq!(gauge_percent(30, 120), 25);
        assert_eq!(gauge_percent(0, 10), 0);
        assert_eq!(gauge_percent(15, 10), 100);
        assert_eq!(gauge_percent(-4, 10), 0);
        assert_eq!(gauge_percent(4, 0), 0);
    }

    #[test]
    fn the_highest_car_counts_a_carousels_cars_too() {
        use rc2k_program::page::CarouselItem;
        let item = |source| CarouselItem {
            caption: String::new(),
            source,
        };
        let carousel = Widget::Carousel {
            token: 1,
            items: vec![
                item(PictureSource::Car(7)),
                item(PictureSource::Slide { car: 40, number: 1 }),
                item(PictureSource::Car(12)),
            ],
            selected: 0,
            rows: 4,
        };
        assert_eq!(highest_car(&page(vec![carousel])), Some(12));
    }

    #[test]
    fn columns_share_the_width_by_weight_and_fill_it() {
        let spans = column_spans(&[(3, false), (1, true)], 40, 440, 8);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].0, 40);
        assert_eq!(spans[1].1, 440);
        assert_eq!(spans[1].0 - spans[0].1, 8);
        assert!(spans[0].1 - spans[0].0 > 2 * (spans[1].1 - spans[1].0));
        assert!(column_spans(&[], 0, 100, 4).is_empty());
    }

    #[test]
    fn an_ask_is_a_row_that_holds_its_question_and_is_not_picked() {
        let wide = |t: &str| t.chars().count() as i32;
        let page = Page {
            title: "t".into(),
            widgets: vec![Widget::Ask {
                token: 8,
                label: "Reset".into(),
                question: "Reset the laps?".into(),
            }],
        };
        let mut rows = rows(&page, 40, &wide);
        assert_eq!(rows[0].left, "Reset");
        assert_eq!(rows[0].question(), Some((8, "Reset the laps?")));
        assert_eq!(rows[0].pick(), None);
        assert_eq!(rows[0].step(true), None);
        assert!(!rows[0].is_static());
        rows[0].enabled = false;
        assert_eq!(rows[0].question(), None);
    }

    #[test]
    fn an_entry_is_a_row_that_starts_typing_and_is_not_picked() {
        let wide = |t: &str| t.chars().count() as i32;
        let page = Page {
            title: "t".into(),
            widgets: vec![Widget::Entry {
                token: 4,
                label: "Name".into(),
                text: "Ana".into(),
                max: 12,
            }],
        };
        let rows = rows(&page, 40, &wide);
        assert_eq!(rows[0].left, "Name");
        assert_eq!(rows[0].right, "Ana");
        assert_eq!(rows[0].entry(), Some((4, 12)));
        assert_eq!(rows[0].pick(), None);
        assert_eq!(rows[0].step(true), None);
        assert!(!rows[0].is_static());
        let mut off = rows[0].clone();
        off.enabled = false;
        assert_eq!(off.entry(), None);
    }

    #[test]
    fn a_table_is_a_head_row_then_a_row_each_and_picked_by_token() {
        use rc2k_program::page::{Column, TableRow};
        let page = Page {
            title: "t".into(),
            widgets: vec![Widget::Table {
                columns: vec![Column {
                    kind: ColumnKind::Text,
                    head: "A".into(),
                    weight: 1,
                    right: false,
                    color: Default::default(),
                }],
                rows: vec![
                    TableRow {
                        cells: vec!["x".into()],
                        highlight: true,
                        token: 0,
                    },
                    TableRow {
                        cells: vec!["y".into()],
                        highlight: false,
                        token: 5,
                    },
                ],
            }],
        };
        let rows = rows(&page, 40, &|t| t.len() as i32);
        assert_eq!(rows.len(), 3);
        assert!(rows[0].is_static() && rows[1].is_static());
        assert_eq!(rows[2].pick(), Some((5, PageValue::Index(1))));
        let Look::Cells(cells) = &rows[1].look else {
            panic!("a cells row")
        };
        assert!(cells.highlight && !cells.head);
    }

    #[test]
    fn a_state_switches_off_marks_and_helps_the_row_with_its_token() {
        let page = Page {
            title: "t".into(),
            widgets: vec![
                Widget::Toggle {
                    token: 3,
                    label: "T".into(),
                    on: true,
                },
                Widget::State {
                    token: 3,
                    enabled: false,
                    highlight: true,
                    tick: true,
                    help: "why".into(),
                    tip: String::new(),
                },
            ],
        };
        let rows = rows(&page, 40, &|t| t.len() as i32);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].enabled && rows[0].is_static());
        assert!(rows[0].shown.highlight && rows[0].shown.tick);
        assert_eq!(rows[0].shown.help, "why");
        assert_eq!(rows[0].pick(), None);
    }
}
