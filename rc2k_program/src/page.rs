//! Pages as data: a title and widgets. No pixels and no positions: the game lays the page out in
//! its own menu style, with the mod's name in the page's frame so a mod's page cannot pass for the
//! game's. Text input is not a widget.

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// A row of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    pub label: String,
    pub value: String,
    pub enabled: bool,
    /// What the game echoes back when the player picks the row.
    pub token: u32,
}

/// A widget of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Widget {
    /// A paragraph.
    Text(String),
    List(Vec<ListItem>),
    /// One of a few options. A `label` (the second version of its record) names the setting and
    /// the row shows the option as its value; without one the row shows the option and its place.
    Choice {
        token: u32,
        label: String,
        options: Vec<String>,
        selected: u32,
    },
    Toggle {
        token: u32,
        label: String,
        on: bool,
    },
    /// A whole number in a range, shown with `decimals` decimals: `min`, `max`, `step` and `value`
    /// are counts of the least unit shown (a length of 12.50 metres with 2 decimals is 1250), so
    /// no float crosses the wire.
    Number {
        token: u32,
        label: String,
        min: i32,
        max: i32,
        step: i32,
        value: i32,
        decimals: u8,
    },
    Button {
        token: u32,
        label: String,
    },
    /// A two-column line: a label and a value that cannot be changed.
    Fact {
        label: String,
        value: String,
    },
    /// A whole number in a range shown as a bar with a marker, as the game's setup bars are; the
    /// left and right keys move it by `step`.
    Slider {
        token: u32,
        label: String,
        min: i32,
        max: i32,
        step: i32,
        value: i32,
    },
    /// Ends the page's header: the widgets before it (at most one divider to a page) are shown on
    /// every screen of a page too long for one, the rest are shared among the screens. It shows
    /// nothing itself.
    Divider,
}

/// The most decimals a number shows.
pub const MAX_NUMBER_DECIMALS: u8 = 6;

/// A page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub title: String,
    pub widgets: Vec<Widget>,
}

impl Page {
    /// Adds the page's records to a block: the title, then the widgets in order.
    pub fn write(&self, block: &mut BlockWriter) -> Result<(), BlockError> {
        let mut title = Out::new(1);
        title.text(&self.title);
        block.record_out(tag::OUT_PAGE_TITLE, title)?;
        for widget in &self.widgets {
            let mut out = Out::new(widget.record_version());
            widget.write(&mut out);
            block.record_out(widget.tag(), out)?;
        }
        Ok(())
    }
}

impl Widget {
    /// The record tag the widget is output under.
    pub fn tag(&self) -> u16 {
        match self {
            Widget::Text(_) => tag::OUT_WIDGET_TEXT,
            Widget::List(_) => tag::OUT_WIDGET_LIST,
            Widget::Choice { .. } => tag::OUT_WIDGET_CHOICE,
            Widget::Toggle { .. } => tag::OUT_WIDGET_TOGGLE,
            Widget::Number { .. } => tag::OUT_WIDGET_NUMBER,
            Widget::Button { .. } => tag::OUT_WIDGET_BUTTON,
            Widget::Fact { .. } => tag::OUT_WIDGET_FACT,
            Widget::Slider { .. } => tag::OUT_WIDGET_SLIDER,
            Widget::Divider => tag::OUT_WIDGET_DIVIDER,
        }
    }

    /// The version its record is written in: a number's second version appends its decimals.
    pub fn record_version(&self) -> u16 {
        Self::version_of(self.tag())
    }

    /// The newest version of the record under `record_tag` this crate knows.
    pub fn version_of(record_tag: u16) -> u16 {
        if record_tag == tag::OUT_WIDGET_NUMBER || record_tag == tag::OUT_WIDGET_CHOICE {
            2
        } else {
            1
        }
    }

    pub fn write(&self, out: &mut Out) {
        match self {
            Widget::Text(text) => {
                out.text(text);
            }
            Widget::List(items) => {
                out.count(items.len());
                for item in items {
                    out.text(&item.label)
                        .text(&item.value)
                        .bool(item.enabled)
                        .u32(item.token);
                }
            }
            Widget::Choice {
                token,
                label,
                options,
                selected,
            } => {
                out.u32(*token).u32(*selected).count(options.len());
                for option in options {
                    out.text(option);
                }
                out.text(label);
            }
            Widget::Toggle { token, label, on } => {
                out.u32(*token).text(label).bool(*on);
            }
            Widget::Number {
                token,
                label,
                min,
                max,
                step,
                value,
                decimals,
            } => {
                out.u32(*token)
                    .text(label)
                    .i32(*min)
                    .i32(*max)
                    .i32(*step)
                    .i32(*value)
                    .u8(*decimals);
            }
            Widget::Button { token, label } => {
                out.u32(*token).text(label);
            }
            Widget::Fact { label, value } => {
                out.text(label).text(value);
            }
            Widget::Slider {
                token,
                label,
                min,
                max,
                step,
                value,
            } => {
                out.u32(*token)
                    .text(label)
                    .i32(*min)
                    .i32(*max)
                    .i32(*step)
                    .i32(*value);
            }
            Widget::Divider => {}
        }
    }

    /// Reads the widget a record of `record_tag` and `version` holds.
    pub fn read(record_tag: u16, version: u16, f: &mut Fields<'_>) -> Option<Widget> {
        Some(match record_tag {
            tag::OUT_WIDGET_TEXT => Widget::Text(String::from(f.text()?)),
            tag::OUT_WIDGET_LIST => {
                let n = usize::from(f.u16()?);
                let mut items = Vec::new();
                for _ in 0..n {
                    items.push(ListItem {
                        label: String::from(f.text()?),
                        value: String::from(f.text()?),
                        enabled: f.bool()?,
                        token: f.u32()?,
                    });
                }
                Widget::List(items)
            }
            tag::OUT_WIDGET_CHOICE => {
                let token = f.u32()?;
                let selected = f.u32()?;
                let n = usize::from(f.u16()?);
                let mut options = Vec::new();
                for _ in 0..n {
                    options.push(String::from(f.text()?));
                }
                let label = if version >= 2 {
                    String::from(f.text()?)
                } else {
                    String::new()
                };
                Widget::Choice {
                    token,
                    label,
                    options,
                    selected,
                }
            }
            tag::OUT_WIDGET_TOGGLE => Widget::Toggle {
                token: f.u32()?,
                label: String::from(f.text()?),
                on: f.bool()?,
            },
            tag::OUT_WIDGET_NUMBER => Widget::Number {
                token: f.u32()?,
                label: String::from(f.text()?),
                min: f.i32()?,
                max: f.i32()?,
                step: f.i32()?,
                value: f.i32()?,
                decimals: if version >= 2 { f.u8()? } else { 0 },
            },
            tag::OUT_WIDGET_FACT => Widget::Fact {
                label: String::from(f.text()?),
                value: String::from(f.text()?),
            },
            tag::OUT_WIDGET_SLIDER => Widget::Slider {
                token: f.u32()?,
                label: String::from(f.text()?),
                min: f.i32()?,
                max: f.i32()?,
                step: f.i32()?,
                value: f.i32()?,
            },
            tag::OUT_WIDGET_DIVIDER => Widget::Divider,
            tag::OUT_WIDGET_BUTTON => Widget::Button {
                token: f.u32()?,
                label: String::from(f.text()?),
            },
            _ => return None,
        })
    }
}

/// The value a widget changed to, for `page.event`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageValue {
    /// A button, nothing else.
    None,
    /// A list row or a choice's option, by index.
    Index(u32),
    Bool(bool),
    Int(i32),
}

/// A change the player made on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageEventIn {
    pub page: u32,
    pub token: u32,
    pub value: PageValue,
}

impl PageEventIn {
    pub fn write(&self, out: &mut Out) {
        out.u32(self.page).u32(self.token);
        match self.value {
            PageValue::None => out.u8(0).u32(0),
            PageValue::Index(i) => out.u8(1).u32(i),
            PageValue::Bool(b) => out.u8(2).u32(u32::from(b)),
            PageValue::Int(i) => out.u8(3).i32(i),
        };
    }

    pub fn read(f: &mut Fields<'_>) -> Option<PageEventIn> {
        let page = f.u32()?;
        let token = f.u32()?;
        let kind = f.u8()?;
        let raw = f.u32()?;
        let value = match (kind, raw) {
            (0, 0) => PageValue::None,
            (1, i) => PageValue::Index(i),
            (2, 0) => PageValue::Bool(false),
            (2, 1) => PageValue::Bool(true),
            (3, i) => PageValue::Int(i as i32),
            _ => return None,
        };
        Some(PageEventIn { page, token, value })
    }
}

/// What `page.build` is told: the number of the page to build (the one `OpenPage` named).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageBuildIn {
    pub page: u32,
}

impl PageBuildIn {
    /// The input block of a `page.build` call (the game's side).
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        let mut out = Out::new(1);
        out.u32(self.page);
        block.record(tag::IN_PAGE_BUILD, &out.finish()?)?;
        Ok(block.finish())
    }

    /// The input a `page.build` call got, read back (a program's side).
    pub fn parse(bytes: &[u8]) -> Option<PageBuildIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_PAGE_BUILD).ok()?)?;
        Some(PageBuildIn {
            page: rec.fields.u32()?,
        })
    }
}

impl PageEventIn {
    /// The input block of a `page.event` call (the game's side).
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        let mut out = Out::new(1);
        self.write(&mut out);
        block.record(tag::IN_PAGE_EVENT, &out.finish()?)?;
        Ok(block.finish())
    }

    /// The input a `page.event` call got, read back (a program's side).
    pub fn parse(bytes: &[u8]) -> Option<PageEventIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_PAGE_EVENT).ok()?)?;
        PageEventIn::read(&mut rec.fields)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::wire::Rec;
    use alloc::vec;

    pub(crate) fn sample_widgets() -> Vec<Widget> {
        vec![
            Widget::Text("A paragraph".into()),
            Widget::List(vec![
                ListItem {
                    label: "Car".into(),
                    value: "4000".into(),
                    enabled: true,
                    token: 1,
                },
                ListItem {
                    label: "Part".into(),
                    value: "".into(),
                    enabled: false,
                    token: 2,
                },
            ]),
            Widget::Choice {
                token: 3,
                label: "Pick".into(),
                options: vec!["a".into(), "b".into()],
                selected: 1,
            },
            Widget::Toggle {
                token: 4,
                label: "Tyres".into(),
                on: true,
            },
            Widget::Slider {
                token: 8,
                label: "Ride height".into(),
                min: 0,
                max: 100,
                step: 1,
                value: 70,
            },
            Widget::Divider,
            Widget::Number {
                token: 5,
                label: "Laps".into(),
                min: -2,
                max: 9,
                step: 1,
                value: 3,
                decimals: 0,
            },
            Widget::Number {
                token: 7,
                label: "Height".into(),
                min: 0,
                max: 50_000,
                step: 250,
                value: 1250,
                decimals: 2,
            },
            Widget::Button {
                token: 6,
                label: "Buy".into(),
            },
            Widget::Fact {
                label: "Origin".into(),
                value: "stage 41".into(),
            },
        ]
    }

    #[test]
    fn every_widget_round_trips_under_its_tag() {
        for widget in sample_widgets() {
            let mut out = Out::new(widget.record_version());
            widget.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(
                Widget::read(widget.tag(), rec.version, &mut rec.fields),
                Some(widget.clone())
            );
            assert!(rec.ends(Widget::version_of(widget.tag())));
        }
        assert_eq!(Widget::read(0x0201, 1, &mut Fields::new(&[])), None);
    }

    #[test]
    fn truncated_widgets_are_refused() {
        for widget in sample_widgets() {
            let mut out = Out::new(widget.record_version());
            widget.write(&mut out);
            let bytes = out.finish().unwrap();
            for cut in 2..bytes.len() {
                let mut rec = Rec::open(&bytes[..cut]).unwrap();
                assert_eq!(
                    Widget::read(widget.tag(), rec.version, &mut rec.fields),
                    None
                );
            }
        }
    }

    #[test]
    fn a_numbers_first_version_has_no_decimals() {
        let mut out = Out::new(1);
        out.u32(5).text("Laps").i32(1).i32(9).i32(1).i32(3);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        assert_eq!(
            Widget::read(tag::OUT_WIDGET_NUMBER, rec.version, &mut rec.fields),
            Some(Widget::Number {
                token: 5,
                label: "Laps".into(),
                min: 1,
                max: 9,
                step: 1,
                value: 3,
                decimals: 0,
            })
        );
    }

    #[test]
    fn a_page_event_round_trips_and_odd_values_are_refused() {
        for value in [
            PageValue::None,
            PageValue::Index(7),
            PageValue::Bool(true),
            PageValue::Bool(false),
            PageValue::Int(-4),
        ] {
            let event = PageEventIn {
                page: 3,
                token: 9,
                value,
            };
            let mut out = Out::new(1);
            event.write(&mut out);
            let bytes = out.finish().unwrap();
            assert_eq!(
                PageEventIn::read(&mut Rec::open(&bytes).unwrap().fields),
                Some(event)
            );
        }
        let odd = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 5, 0, 0, 0];
        assert_eq!(
            PageEventIn::read(&mut Rec::open(&odd).unwrap().fields),
            None
        );
    }

    #[test]
    fn the_inputs_of_a_page_call_round_trip_as_blocks() {
        let build = PageBuildIn { page: 12 };
        assert_eq!(PageBuildIn::parse(&build.block().unwrap()), Some(build));
        let event = PageEventIn {
            page: 12,
            token: 3,
            value: PageValue::Int(-8),
        };
        assert_eq!(PageEventIn::parse(&event.block().unwrap()), Some(event));
        // Each call's input is its own record, not the other's.
        assert_eq!(PageEventIn::parse(&build.block().unwrap()), None);
        assert_eq!(PageBuildIn::parse(&event.block().unwrap()), None);
        assert_eq!(PageBuildIn::parse(&[]), None);
    }
}
