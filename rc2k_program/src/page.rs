//! Pages as data: a title and widgets. No pixels and no positions: the game lays the page out in
//! its own menu style, with the mod's name in the page's frame so a mod's page cannot pass for the
//! game's. Text input is not a widget.

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// A row of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ListItem {
    pub label: String,
    pub value: String,
    pub enabled: bool,
    /// What the game echoes back when the player picks the row.
    pub token: u32,
}

impl ListItem {
    /// A row with the words `label` that the player can pick, with no value beside it. `token`
    /// is what the game echoes back when the player picks the row. Set the fields to change it.
    pub fn new(label: impl Into<String>, token: u32) -> ListItem {
        ListItem {
            label: label.into(),
            value: String::new(),
            enabled: true,
            token,
        }
    }
}

/// A widget of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Widget {
    /// A paragraph.
    Text(String),
    List(Vec<ListItem>),
    /// One of a few options. A `label` names the setting and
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
    /// A line in the game's heading style, over the rows that follow.
    Heading(String),
    /// A bar that cannot be changed: `value` of `max` (both whole counts of one unit), the label
    /// on its left.
    Gauge {
        label: String,
        value: i32,
        max: i32,
    },
    /// Rows of cells under column heads. A row with a token can be picked (the program is told
    /// the row's place); one marked `highlight` is drawn in the game's own-row colour.
    Table {
        columns: Vec<Column>,
        rows: Vec<TableRow>,
    },
    /// How the widget, list item or table row with `token` is shown. It is not a row itself.
    State {
        token: u32,
        /// False: the row is grey and the moves pass it.
        enabled: bool,
        /// The row is drawn in the colour of the player's own row.
        highlight: bool,
        /// A switch is drawn as the game's tick or cross, not as words.
        tick: bool,
        /// A line shown under the rows while the row is the one chosen; empty for none.
        help: String,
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
    /// A text the player types, as the game's name fields take one: Enter starts the typing, Enter
    /// ends it and tells the program the text (`PageValue::Text`), Escape gives it up. The text has at
    /// most `max` characters (1 to `MAX_ENTRY_CHARS`).
    Entry {
        token: u32,
        label: String,
        text: String,
        max: u8,
    },
    /// A row that asks a yes or no question when picked, in a box over the page as the game's own
    /// questions are asked; the answer is told to the program (`PageValue::Bool`). Escape answers no.
    Ask {
        token: u32,
        label: String,
        question: String,
    },
    /// A picture laid over `rows` rows of the page (as many rows are taken, blank), at the left:
    /// as large as the rows allow in the picture's own proportions.
    Picture {
        source: PictureSource,
        rows: u8,
    },
    /// Ends the page's header: the widgets before it (at most one divider to a page) are shown on
    /// every screen of a page too long for one, the rest are shared among the screens. It shows
    /// nothing itself.
    Divider,
    /// Puts one of the game's see-through backdrops behind the page's text (at most one to a page);
    /// it shows nothing else and is no row.
    Backdrop(Backdrop),
    /// Picks how the page's rows are laid on the screen (at most one to a page); it shows nothing
    /// itself and is no row.
    Layout(PageLayout),
    /// A choice among pictures: the chosen item's picture is laid over `rows` rows of the page
    /// (as a `Picture` is) and its caption is on the caption button at the foot of the screen with
    /// the arrows while the row is the one chosen; the left and right keys (and Enter) step to
    /// the item before and after, round the ends, and tell the program the item's place.
    Carousel {
        token: u32,
        items: Vec<CarouselItem>,
        selected: u32,
        rows: u8,
    },
}

/// An item of a carousel: the words on the caption button and the picture shown.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarouselItem {
    pub caption: String,
    pub source: PictureSource,
}

impl CarouselItem {
    /// An item with the words `caption` on the caption button and the picture `source`.
    pub fn new(caption: impl Into<String>, source: PictureSource) -> CarouselItem {
        CarouselItem {
            caption: caption.into(),
            source,
        }
    }
}

/// How a page's rows are laid out on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PageLayout {
    /// One list down the screen, as the mods' own list screen has it.
    #[default]
    List,
    /// As the game's results and standings pages set their rows: closer rows lower on the screen,
    /// a table's columns from the left margin to the right (the see-through panel behind it,
    /// unless the page names a backdrop).
    Results,
    /// As the game's two-column pages: the screen's rows in two columns side by side, the first
    /// half down the left column and the rest down the right, under a rule each (the two-column
    /// frame behind them, unless the page names a backdrop).
    Columns,
}

impl PageLayout {
    fn code(self) -> u8 {
        match self {
            PageLayout::List => 0,
            PageLayout::Results => 1,
            PageLayout::Columns => 2,
        }
    }

    fn from_code(code: u8) -> Option<PageLayout> {
        match code {
            0 => Some(PageLayout::List),
            1 => Some(PageLayout::Results),
            2 => Some(PageLayout::Columns),
            _ => None,
        }
    }
}

/// The see-through backdrops of the game's own pages that a program's page may have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Backdrop {
    /// The whole page in see-through blue but for the bottom bar's middle, as the service
    /// area's and the results' pages have it.
    Panel,
    /// The two-column pages' frame: a top bar, two side bars, a bottom bar and a rule down the middle.
    Frame,
}

impl Backdrop {
    fn code(self) -> u8 {
        match self {
            Backdrop::Panel => 0,
            Backdrop::Frame => 1,
        }
    }

    fn from_code(code: u8) -> Option<Backdrop> {
        match code {
            0 => Some(Backdrop::Panel),
            1 => Some(Backdrop::Frame),
            _ => None,
        }
    }
}

/// Where a page's picture comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PictureSource {
    /// A PNG file of the mod's own `programs/` folder, by its path there (`programs/car.png`).
    Own(String),
    /// A picture of the game's car slideshow: car `car` (0 to `MAX_SLIDE_CAR`), picture `number`
    /// (1 to `MAX_SLIDE_NUMBER`) of its pictures.
    Slide { car: u8, number: u8 },
    /// The picture the stage page lays for a stage: its route on the map, as that page draws it.
    /// `place` is the stage's place as the stage records give it (a stage of the game by its
    /// course number, a mod's stage from 1000); with `country` the game's map of the country is
    /// under the route (the whole picture the page shows), without it only the route is drawn.
    Stage { place: u32, country: bool },
    /// A car of the game's (0 to 255; the cars the mods in force add count): in a carousel only, the
    /// item is the car's 3D model turning on the ring as the car choice's cars do.
    Car(u8),
}

impl PictureSource {
    /// Adds the source to a record: its kind, then what names the picture.
    fn write(&self, out: &mut Out) {
        match self {
            PictureSource::Own(file) => {
                out.u8(0).text(file);
            }
            PictureSource::Slide { car, number } => {
                out.u8(1).u8(*car).u8(*number);
            }
            PictureSource::Stage { place, country } => {
                out.u8(2).u32(*place).bool(*country);
            }
            PictureSource::Car(car) => {
                out.u8(3).u8(*car);
            }
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<PictureSource> {
        Some(match f.u8()? {
            0 => PictureSource::Own(String::from(f.text()?)),
            1 => PictureSource::Slide {
                car: f.u8()?,
                number: f.u8()?,
            },
            2 => PictureSource::Stage {
                place: f.u32()?,
                country: f.bool()?,
            },
            3 => PictureSource::Car(f.u8()?),
            _ => return None,
        })
    }
}

/// The fewest and most rows a picture covers, and the most pictures a page holds (a carousel
/// counts as one), and the most items a carousel has.
pub const MIN_PICTURE_ROWS: u8 = 2;
pub const MAX_PICTURE_ROWS: u8 = 8;
pub const MAX_PICTURES: usize = 2;
pub const MAX_CAROUSEL_ITEMS: usize = 12;

/// The three letters the file names of each car's slideshow pictures begin with, by car.
const SLIDE_CARS: [&str; 24] = [
    "mgn", "vxa", "stc", "hyc", "sbi", "pgo", "mxp", "mtl", "vwg", "nsa", "ptw", "cts", "hnc",
    "nsm", "pgt", "frt", "sdo", "sti", "sdf", "ptc", "fmx", "fpm", "osc", "rcl",
];

/// The game's file of slideshow picture `number` of car `car`, as a program's files are keyed
/// (`files/g/slides/ctssl01.png`); none for a car or number past the limits.
pub fn slide_file(car: u8, number: u8) -> Option<String> {
    let letters = SLIDE_CARS.get(usize::from(car))?;
    (1..=MAX_SLIDE_NUMBER)
        .contains(&number)
        .then(|| format!("files/g/slides/{letters}sl{number:02}.png"))
}

/// The last car of the game's slideshow and the most pictures it numbers to a car.
pub const MAX_SLIDE_CAR: u8 = SLIDE_CARS.len() as u8 - 1;
pub const MAX_SLIDE_NUMBER: u8 = 99;

/// What a table column's cells hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ColumnKind {
    /// Text.
    Text,
    /// A nationality's flag: the cell is its number in decimal (0 to `MAX_FLAG`), drawn as the game's
    /// tables draw it.
    Flag,
    /// A car's picture: the cell is the car's number in decimal (0 to `MAX_CAR_NUMBER`; the game's
    /// cars 0 to 33, then the cars the mods in force add, a car with no number refuses the page),
    /// drawn as the game's tables draw it: the small picture a mod's car gave for the results rows,
    /// else its model's.
    Car,
    /// Figures of a time or a speed: the cell is the figures (digits and `:` `.` `,` `-`, 1 to
    /// `MAX_FIGURES` of them), then, after a space, a unit (`1:02.31`, `143 km/h`). A column of
    /// figures ends its cells at its right edge, in the font of the table's other cells.
    Figures,
}

impl ColumnKind {
    pub fn code(self) -> u8 {
        match self {
            ColumnKind::Text => 0,
            ColumnKind::Flag => 1,
            ColumnKind::Car => 2,
            ColumnKind::Figures => 3,
        }
    }

    pub fn from_code(code: u8) -> Option<ColumnKind> {
        Some(match code {
            0 => ColumnKind::Text,
            1 => ColumnKind::Flag,
            2 => ColumnKind::Car,
            3 => ColumnKind::Figures,
            _ => return None,
        })
    }
}

/// The colour a table column's texts are drawn in (a highlighted row is drawn in the own-row
/// colour whatever its columns say).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ColumnColour {
    /// The tables' usual text.
    #[default]
    Plain,
    /// The colour of the player's own row.
    Own,
    /// The grey of a row that cannot be used.
    Grey,
}

impl ColumnColour {
    pub fn code(self) -> u8 {
        match self {
            ColumnColour::Plain => 0,
            ColumnColour::Own => 1,
            ColumnColour::Grey => 2,
        }
    }

    pub fn from_code(code: u8) -> Option<ColumnColour> {
        Some(match code {
            0 => ColumnColour::Plain,
            1 => ColumnColour::Own,
            2 => ColumnColour::Grey,
            _ => return None,
        })
    }
}

/// The last flag the game has and the last car number a page may name (the game has cars 0 to 33;
/// the mods in force add more, and a page naming a car that is not in force is refused when it
/// is shown).
pub const MAX_FLAG: u32 = 39;
pub const MAX_CAR_NUMBER: u32 = 255;

/// A table's column: its head, its share of the width and whether its cells end at the right.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Column {
    pub kind: ColumnKind,
    pub head: String,
    /// A share of the width, 1 to `MAX_COLUMN_WEIGHT`.
    pub weight: u8,
    pub right: bool,
    pub colour: ColumnColour,
}

impl Column {
    /// A column of `kind` with the head `head`: one share of the width, its cells starting at the
    /// left, in the plain colour. Set the fields to change it.
    pub fn new(kind: ColumnKind, head: impl Into<String>) -> Column {
        Column {
            kind,
            head: head.into(),
            weight: 1,
            right: false,
            colour: ColumnColour::Plain,
        }
    }
}

/// A table's row.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TableRow {
    pub cells: Vec<String>,
    pub highlight: bool,
    /// What the game echoes back when the row is picked; 0 for a row that cannot be.
    pub token: u32,
}

impl TableRow {
    /// A row of these cells, one for each column: not highlighted, and it cannot be picked
    /// (token 0). Set the fields to change it.
    pub fn new(cells: Vec<String>) -> TableRow {
        TableRow {
            cells,
            highlight: false,
            token: 0,
        }
    }
}

/// The most columns a table has, and the most a column's weight.
pub const MAX_TABLE_COLUMNS: usize = 6;
pub const MAX_COLUMN_WEIGHT: u8 = 8;
/// The most figures a `Figures` cell has (before its unit).
pub const MAX_FIGURES: usize = 12;
/// The characters the figures are made of.
pub const FIGURE_CHARS: &str = "0123456789:.,-";

/// A `Figures` cell cut into its figures and its unit (the text after the first space, which may
/// be none).
pub fn split_figures(cell: &str) -> (&str, &str) {
    match cell.split_once(' ') {
        Some((figures, unit)) => (figures, unit.trim_start()),
        None => (cell, ""),
    }
}

/// The most characters a text entry holds (the game's names hold 24).
pub const MAX_ENTRY_CHARS: u8 = 24;

/// The most decimals a number shows.
pub const MAX_NUMBER_DECIMALS: u8 = 6;

/// A page.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Page {
    pub title: String,
    pub widgets: Vec<Widget>,
}

impl Page {
    /// A page with the title `title` and these widgets, from the top of the screen down.
    pub fn new(title: impl Into<String>, widgets: Vec<Widget>) -> Page {
        Page {
            title: title.into(),
            widgets,
        }
    }
}

impl Page {
    /// The page as a handler's output block.
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        self.write(&mut block)?;
        Ok(block.finish())
    }

    /// Adds the page's records to a block: the title, then the widgets in order.
    pub fn write(&self, block: &mut BlockWriter) -> Result<(), BlockError> {
        let mut title = Out::new(1);
        title.text(&self.title);
        block.record_out(tag::OUT_PAGE_TITLE, title)?;
        for widget in &self.widgets {
            let mut out = Out::new(Widget::RECORD_VERSION);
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
            Widget::Heading(_) => tag::OUT_WIDGET_HEADING,
            Widget::Gauge { .. } => tag::OUT_WIDGET_GAUGE,
            Widget::Table { .. } => tag::OUT_WIDGET_TABLE,
            Widget::State { .. } => tag::OUT_WIDGET_STATE,
            Widget::Slider { .. } => tag::OUT_WIDGET_SLIDER,
            Widget::Divider => tag::OUT_WIDGET_DIVIDER,
            Widget::Entry { .. } => tag::OUT_WIDGET_ENTRY,
            Widget::Ask { .. } => tag::OUT_WIDGET_ASK,
            Widget::Picture { .. } => tag::OUT_WIDGET_PICTURE,
            Widget::Backdrop(_) => tag::OUT_WIDGET_BACKDROP,
            Widget::Layout(_) => tag::OUT_WIDGET_LAYOUT,
            Widget::Carousel { .. } => tag::OUT_WIDGET_CAROUSEL,
        }
    }

    /// The version every widget's record is written in.
    pub const RECORD_VERSION: u16 = 1;

    #[doc(hidden)]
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
            Widget::Heading(text) => {
                out.text(text);
            }
            Widget::Gauge { label, value, max } => {
                out.text(label).i32(*value).i32(*max);
            }
            Widget::State {
                token,
                enabled,
                highlight,
                tick,
                help,
            } => {
                out.u32(*token)
                    .bool(*enabled)
                    .bool(*highlight)
                    .bool(*tick)
                    .text(help);
            }
            Widget::Table { columns, rows } => {
                out.count(columns.len());
                for column in columns {
                    out.text(&column.head)
                        .u8(column.weight)
                        .bool(column.right)
                        .u8(column.kind.code())
                        .u8(column.colour.code());
                }
                out.count(rows.len());
                for row in rows {
                    out.bool(row.highlight)
                        .u32(row.token)
                        .count(row.cells.len());
                    for cell in &row.cells {
                        out.text(cell);
                    }
                }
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
            Widget::Backdrop(style) => {
                out.u8(style.code());
            }
            Widget::Layout(layout) => {
                out.u8(layout.code());
            }
            Widget::Entry {
                token,
                label,
                text,
                max,
            } => {
                out.u32(*token).text(label).text(text).u8(*max);
            }
            Widget::Ask {
                token,
                label,
                question,
            } => {
                out.u32(*token).text(label).text(question);
            }
            Widget::Picture { source, rows } => {
                source.write(out);
                out.u8(*rows);
            }
            Widget::Carousel {
                token,
                items,
                selected,
                rows,
            } => {
                out.u32(*token).count(items.len());
                for item in items {
                    out.text(&item.caption);
                    item.source.write(out);
                }
                out.u32(*selected).u8(*rows);
            }
        }
    }

    /// Reads the widget a record of `record_tag` holds.
    #[doc(hidden)]
    pub fn read(record_tag: u16, f: &mut Fields<'_>) -> Option<Widget> {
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
                let label = String::from(f.text()?);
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
                decimals: f.u8()?,
            },
            tag::OUT_WIDGET_FACT => Widget::Fact {
                label: String::from(f.text()?),
                value: String::from(f.text()?),
            },
            tag::OUT_WIDGET_HEADING => Widget::Heading(String::from(f.text()?)),
            tag::OUT_WIDGET_GAUGE => Widget::Gauge {
                label: String::from(f.text()?),
                value: f.i32()?,
                max: f.i32()?,
            },
            tag::OUT_WIDGET_STATE => Widget::State {
                token: f.u32()?,
                enabled: f.bool()?,
                highlight: f.bool()?,
                tick: f.bool()?,
                help: String::from(f.text()?),
            },
            tag::OUT_WIDGET_TABLE => {
                let mut columns = Vec::new();
                for _ in 0..f.u16()? {
                    columns.push(Column {
                        head: String::from(f.text()?),
                        weight: f.u8()?,
                        right: f.bool()?,
                        kind: ColumnKind::from_code(f.u8()?)?,
                        colour: ColumnColour::from_code(f.u8()?)?,
                    });
                }
                let mut rows = Vec::new();
                for _ in 0..f.u16()? {
                    let highlight = f.bool()?;
                    let token = f.u32()?;
                    let mut cells = Vec::new();
                    for _ in 0..f.u16()? {
                        cells.push(String::from(f.text()?));
                    }
                    rows.push(TableRow {
                        cells,
                        highlight,
                        token,
                    });
                }
                Widget::Table { columns, rows }
            }
            tag::OUT_WIDGET_SLIDER => Widget::Slider {
                token: f.u32()?,
                label: String::from(f.text()?),
                min: f.i32()?,
                max: f.i32()?,
                step: f.i32()?,
                value: f.i32()?,
            },
            tag::OUT_WIDGET_ASK => Widget::Ask {
                token: f.u32()?,
                label: String::from(f.text()?),
                question: String::from(f.text()?),
            },
            tag::OUT_WIDGET_PICTURE => Widget::Picture {
                source: PictureSource::read(f)?,
                rows: f.u8()?,
            },
            tag::OUT_WIDGET_CAROUSEL => {
                let token = f.u32()?;
                let n = usize::from(f.u16()?);
                let mut items = Vec::new();
                for _ in 0..n {
                    items.push(CarouselItem {
                        caption: String::from(f.text()?),
                        source: PictureSource::read(f)?,
                    });
                }
                Widget::Carousel {
                    token,
                    items,
                    selected: f.u32()?,
                    rows: f.u8()?,
                }
            }
            tag::OUT_WIDGET_DIVIDER => Widget::Divider,
            tag::OUT_WIDGET_BACKDROP => Widget::Backdrop(Backdrop::from_code(f.u8()?)?),
            tag::OUT_WIDGET_LAYOUT => Widget::Layout(PageLayout::from_code(f.u8()?)?),
            tag::OUT_WIDGET_ENTRY => Widget::Entry {
                token: f.u32()?,
                label: String::from(f.text()?),
                text: String::from(f.text()?),
                max: f.u8()?,
            },
            tag::OUT_WIDGET_BUTTON => Widget::Button {
                token: f.u32()?,
                label: String::from(f.text()?),
            },
            _ => return None,
        })
    }
}

/// The value a widget changed to, for `page.event`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PageValue {
    /// A button, nothing else.
    None,
    /// A list row or a choice's option, by index.
    Index(u32),
    Bool(bool),
    Int(i32),
    /// What a text entry was ended with.
    Text(String),
}

/// A change the player made on a page.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PageEventIn {
    pub page: u32,
    pub token: u32,
    pub value: PageValue,
}

impl PageValue {
    /// Adds the value to a record: its kind, a number and, for a text, the text.
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        match self {
            PageValue::None => out.u8(0).u32(0),
            PageValue::Index(i) => out.u8(1).u32(*i),
            PageValue::Bool(b) => out.u8(2).u32(u32::from(*b)),
            PageValue::Int(i) => out.u8(3).i32(*i),
            PageValue::Text(text) => out.u8(4).u32(0).text(text),
        };
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<PageValue> {
        let kind = f.u8()?;
        let raw = f.u32()?;
        Some(match (kind, raw) {
            (0, 0) => PageValue::None,
            (1, i) => PageValue::Index(i),
            (2, 0) => PageValue::Bool(false),
            (2, 1) => PageValue::Bool(true),
            (3, i) => PageValue::Int(i as i32),
            (4, 0) => PageValue::Text(String::from(f.text()?)),
            _ => return None,
        })
    }
}

impl PageEventIn {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.page).u32(self.token);
        self.value.write(out);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<PageEventIn> {
        let page = f.u32()?;
        let token = f.u32()?;
        let value = PageValue::read(f)?;
        Some(PageEventIn { page, token, value })
    }
}

/// What `page.build` is told: the number of the page to build (the one `OpenPage` named).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PageBuildIn {
    pub page: u32,
}

impl PageBuildIn {
    /// The input block of a `page.build` call (the game's side).
    #[doc(hidden)]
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
    #[doc(hidden)]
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
    #[test]
    fn figures_split_into_the_figures_and_their_unit() {
        use super::split_figures;
        assert_eq!(split_figures("1:02.31"), ("1:02.31", ""));
        assert_eq!(split_figures("143 km/h"), ("143", "km/h"));
        assert_eq!(split_figures("7  laps"), ("7", "laps"));
        assert_eq!(split_figures(""), ("", ""));
    }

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
            Widget::Backdrop(Backdrop::Frame),
            Widget::Layout(PageLayout::Columns),
            Widget::Carousel {
                token: 12,
                items: vec![
                    CarouselItem {
                        caption: "Own".into(),
                        source: PictureSource::Own("programs/a.png".into()),
                    },
                    CarouselItem {
                        caption: "Slide".into(),
                        source: PictureSource::Slide { car: 3, number: 2 },
                    },
                ],
                selected: 1,
                rows: 4,
            },
            Widget::Ask {
                token: 11,
                label: "Reset".into(),
                question: "Reset the laps?".into(),
            },
            Widget::Picture {
                source: PictureSource::Own("programs/car.png".into()),
                rows: 5,
            },
            Widget::Picture {
                source: PictureSource::Slide { car: 3, number: 2 },
                rows: 4,
            },
            Widget::Picture {
                source: PictureSource::Stage {
                    place: 41,
                    country: true,
                },
                rows: 6,
            },
            Widget::Entry {
                token: 9,
                label: "Name".into(),
                text: "Ana".into(),
                max: 12,
            },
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
                label: "Go".into(),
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
            let mut out = Out::new(Widget::RECORD_VERSION);
            widget.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(
                Widget::read(widget.tag(), &mut rec.fields),
                Some(widget.clone())
            );
            assert!(rec.ends(Widget::RECORD_VERSION));
        }
        assert_eq!(Widget::read(0x0201, &mut Fields::new(&[])), None);
    }

    #[test]
    fn truncated_widgets_are_refused() {
        for widget in sample_widgets() {
            let mut out = Out::new(Widget::RECORD_VERSION);
            widget.write(&mut out);
            let bytes = out.finish().unwrap();
            for cut in 2..bytes.len() {
                let mut rec = Rec::open(&bytes[..cut]).unwrap();
                assert_eq!(Widget::read(widget.tag(), &mut rec.fields), None);
            }
        }
    }

    #[test]
    fn a_page_event_round_trips_and_odd_values_are_refused() {
        for value in [
            PageValue::None,
            PageValue::Index(7),
            PageValue::Bool(true),
            PageValue::Bool(false),
            PageValue::Int(-4),
            PageValue::Text("Ana".into()),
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
        assert_eq!(
            PageEventIn::parse(&event.block().unwrap()),
            Some(event.clone())
        );
        // Each call's input is its own record, not the other's.
        assert_eq!(PageEventIn::parse(&build.block().unwrap()), None);
        assert_eq!(PageBuildIn::parse(&event.block().unwrap()), None);
        assert_eq!(PageBuildIn::parse(&[]), None);
    }
}
