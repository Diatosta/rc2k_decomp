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
use rc2k_program::page::{Page, PageValue, Widget};

/// How many rows a page of the screen shows. A longer page has more screens, turned by a button.
pub const ROWS_PER_SCREEN: usize = crate::options::advanced::MODS_PER_PAGE;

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
    /// A bar: the keys move it as they do a number; Enter does nothing.
    Slider {
        token: u32,
        min: i32,
        max: i32,
        step: i32,
        value: i32,
    },
}

/// A line of the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub left: String,
    pub right: String,
    pub act: Act,
    /// Whether the row can be worked: a list row the program switched off cannot.
    pub enabled: bool,
}

/// What a change tells the program: the widget's token and its new value.
pub type Event = (u32, PageValue);

impl Row {
    /// Whether the moves up and down stop on the row.
    pub fn is_static(&self) -> bool {
        self.act == Act::None || !self.enabled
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
            Act::Slider { .. } => None,
        }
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
    widget_rows(&page.widgets, room, width)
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
const MIN_BODY_ROWS: usize = 3;

fn widget_rows(widgets: &[Widget], room: i32, width: &dyn Fn(&str) -> i32) -> Vec<Row> {
    let mut rows = Vec::new();
    let told = |left: &str, right: &str| Row {
        left: left.to_owned(),
        right: right.to_owned(),
        act: Act::None,
        enabled: true,
    };
    for widget in widgets {
        match widget {
            Widget::Divider => {}
            Widget::Slider {
                token,
                label,
                min,
                max,
                step,
                value,
            } => rows.push(Row {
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
            Widget::List(items) => {
                for (index, item) in items.iter().enumerate() {
                    rows.push(Row {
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
                left: label.clone(),
                right: String::new(),
                act: Act::Button { token: *token },
                enabled: true,
            }),
            Widget::Toggle { token, label, on } => rows.push(Row {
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
    rows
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

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::page::ListItem;

    fn chars(text: &str) -> i32 {
        text.chars().count() as i32
    }

    fn page(widgets: Vec<Widget>) -> Page {
        Page {
            title: "Career".into(),
            widgets,
        }
    }

    fn number(value: i32) -> Row {
        Row {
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
                label: "Money".into(),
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
                label: "Buy".into(),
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
                ("Money", "4000"),
                ("Car", "100"),
                ("Part", ""),
                ("b", "2/2"),
                ("Tyres", ""),
                ("Buy", ""),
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
            left: "Buy".into(),
            right: String::new(),
            act: Act::Button { token: 6 },
            enabled: true,
        };
        assert_eq!(button.pick(), Some((6, PageValue::None)));
        assert_eq!(button.step(true), None);
        let list = Row {
            act: Act::ListRow { token: 8, index: 3 },
            ..button.clone()
        };
        assert_eq!(list.pick(), Some((8, PageValue::Index(3))));
        assert_eq!(
            Row {
                enabled: false,
                ..list
            }
            .pick(),
            None
        );
        let toggle = Row {
            act: Act::Toggle { token: 4, on: true },
            ..button.clone()
        };
        for event in [toggle.pick(), toggle.step(true), toggle.step(false)] {
            assert_eq!(event, Some((4, PageValue::Bool(false))));
        }
        let choice = |selected| Row {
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
}
