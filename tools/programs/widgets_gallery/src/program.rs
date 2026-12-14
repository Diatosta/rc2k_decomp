//! The gallery's entry in the rally modes menu and its page: every widget kind once.

use rc2k_program::action::Action;
use rc2k_program::block::BlockWriter;
use rc2k_program::event::Event;
use rc2k_program::guest::Failure;
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, Place, Visibility};
use rc2k_program::page::{
    Backdrop, CarouselItem, Column, ColumnColour, ColumnKind, ListItem, Page, PageBuildIn, PageEventIn, PageLayout, PageValue, PictureSource,
    TableRow, Widget,
};
use rc2k_program::registration::{InitOut, Param, Registration};
use std::cell::{Cell, RefCell};

const ENTRIES: u32 = 1;
const PICK: u32 = 2;
const BUILD: u32 = 3;
const EVENT: u32 = 4;
const PICTURES_PAGE: u32 = 2;
const STAGES_PAGE: u32 = 3;
const RESULTS_PAGE: u32 = 4;
const COLUMNS_PAGE: u32 = 5;
const CAROUSEL_PAGE: u32 = 6;
const ENTRY_KEY: &str = "gallery";

const TOGGLE: u32 = 1;
const CHOICE: u32 = 2;
const NUMBER: u32 = 3;
const BUTTON: u32 = 4;
const NAME: u32 = 5;
const RESET: u32 = 6;
const PICTURES: u32 = 7;
const STAGES: u32 = 8;
const SLIDER: u32 = 50;
const RESULTS: u32 = 9;
const COLUMNS: u32 = 10;
const CAROUSEL_PAGE_BUTTON: u32 = 11;
const CAROUSEL: u32 = 12;
const LIST: u32 = 20;
const TABLE: u32 = 100;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(true) };
    static CHOSEN: Cell<u32> = const { Cell::new(1) };
    static LAPS: Cell<i32> = const { Cell::new(3) };
    static DRIVER: RefCell<String> = const { RefCell::new(String::new()) };
    static PICKED: Cell<u32> = const { Cell::new(0) };
    static SHOWN: Cell<u32> = const { Cell::new(0) };
    static DAMAGE: Cell<i32> = const { Cell::new(40) };
    static PRESSES: Cell<u32> = const { Cell::new(0) };
}

fn blocked(what: &str, e: impl std::fmt::Debug) -> Failure {
    Failure(format!("{what}: {e:?}"))
}

pub fn init() -> Result<InitOut, Failure> {
    let registration = |event, handler, param| Registration {
        event,
        handler,
        param,
    };
    Ok(InitOut {
        registrations: vec![
            registration(Event::MenuEntries, ENTRIES, Param::Place(Place::RallyModes)),
            registration(Event::MenuPick, PICK, Param::None),
            registration(Event::PageBuild, BUILD, Param::None),
            registration(Event::PageEvent, EVENT, Param::None),
        ],
        ..Default::default()
    })
}

fn entries(input: &[u8]) -> Result<Vec<u8>, Failure> {
    EntriesIn::parse(input).ok_or_else(|| Failure("the entries' input does not read".into()))?;
    EntriesOut {
        add: vec![Entry {
            key: ENTRY_KEY.to_owned(),
            label: "text:entry".to_owned(),
            order: Order::Last,
            enabled: true,
            visibility: Visibility::Shown,
        }],
    }
    .block()
    .map_err(|e| blocked("the entries do not fit a block", e))
}

fn pick(_input: &[u8]) -> Result<Vec<u8>, Failure> {
    Action::OpenPage(1)
        .block()
        .map_err(|e| blocked("the action does not fit a block", e))
}

fn column(head: &str, weight: u8, right: bool, kind: ColumnKind) -> Column {
    coloured(head, weight, right, kind, ColumnColour::Plain)
}

fn coloured(head: &str, weight: u8, right: bool, kind: ColumnKind, colour: ColumnColour) -> Column {
    Column {
        kind,
        head: head.to_owned(),
        weight,
        right,
        colour,
    }
}

fn row(cells: [&str; 5], highlight: bool, token: u32) -> TableRow {
    TableRow {
        cells: cells.map(str::to_owned).to_vec(),
        highlight,
        token,
    }
}

fn page() -> Page {
    let options: Vec<String> = ["Dry", "Wet", "Snow"].map(str::to_owned).to_vec();
    let item = |n: u32, label: &str, value: &str, enabled: bool| ListItem {
        label: label.to_owned(),
        value: value.to_owned(),
        enabled,
        token: LIST + n,
    };
    Page {
        title: "text:title".to_owned(),
        widgets: vec![
            Widget::Heading("text:h_widgets".to_owned()),
            Widget::Toggle {
                token: TOGGLE,
                label: "text:toggle".to_owned(),
                on: ON.get(),
            },
            Widget::Choice {
                token: CHOICE,
                label: String::new(),
                options,
                selected: CHOSEN.get(),
            },
            Widget::Number {
                token: NUMBER,
                label: "text:laps".to_owned(),
                min: 1,
                max: 9,
                step: 1,
                value: LAPS.get(),
                decimals: 0,
            },
            Widget::Entry {
                token: NAME,
                label: "text:driver".to_owned(),
                text: DRIVER.with_borrow(|name| name.clone()),
                max: 12,
            },
            Widget::Ask {
                token: RESET,
                label: "text:reset".to_owned(),
                question: "text:reset_question".to_owned(),
            },
            Widget::Slider {
                token: SLIDER,
                label: "text:damage".to_owned(),
                min: 0,
                max: 100,
                step: 10,
                value: DAMAGE.get(),
            },
            Widget::Heading("text:h_table".to_owned()),
            Widget::Table {
                columns: vec![
                    column("", 1, false, ColumnKind::Flag),
                    column("text:c_name", 4, false, ColumnKind::Text),
                    column("", 2, false, ColumnKind::Car),
                    coloured("text:c_car", 3, false, ColumnKind::Text, ColumnColour::Grey),
                    column("text:c_time", 2, true, ColumnKind::Text),
                ],
                rows: vec![
                    row(["1", "Makinen", "2", "Mitsubishi", "1:02.31"], false, TABLE + 1),
                    row(["0", "Player", "5", "Ford Focus", "1:03.58"], true, TABLE + 2),
                    row(["3", "Sainz", "7", "Toyota", "1:04.07"], false, 0),
                ],
            },
            Widget::List(vec![
                item(1, "Pick me", "first", true),
                item(2, "Not available", "grey", false),
            ]),
            Widget::Fact {
                label: "text:picked".to_owned(),
                value: PICKED.get().to_string(),
            },
            Widget::Button {
                token: BUTTON,
                label: "text:button".to_owned(),
            },
            Widget::Fact {
                label: "text:presses".to_owned(),
                value: PRESSES.get().to_string(),
            },
            Widget::Button {
                token: PICTURES,
                label: "text:pictures".to_owned(),
            },
            Widget::Button {
                token: STAGES,
                label: "text:stages".to_owned(),
            },
            Widget::Button {
                token: RESULTS,
                label: "text:results".to_owned(),
            },
            Widget::Button {
                token: COLUMNS,
                label: "text:columns".to_owned(),
            },
            Widget::Button {
                token: CAROUSEL_PAGE_BUTTON,
                label: "text:carousel".to_owned(),
            },
            Widget::State {
                token: TOGGLE,
                enabled: true,
                highlight: false,
                tick: true,
                help: "text:help_toggle".to_owned(),
            },
            Widget::State {
                token: LIST + 1,
                enabled: true,
                highlight: true,
                tick: false,
                help: String::new(),
            },
            Widget::State {
                token: BUTTON,
                enabled: true,
                highlight: false,
                tick: false,
                help: "text:help_button".to_owned(),
            },
        ],
    }
}

/// The second page: a picture of the mod's own and one of the game's car slideshow.
fn pictures_page() -> Page {
    Page {
        title: "text:pictures".to_owned(),
        widgets: vec![
            Widget::Backdrop(Backdrop::Panel),
            Widget::Picture {
                source: PictureSource::Own("programs/gallery.png".to_owned()),
                rows: 4,
            },
            Widget::Picture {
                source: PictureSource::Slide { car: 11, number: 1 },
                rows: 5,
            },
            Widget::Fact {
                label: "text:picked".to_owned(),
                value: PICKED.get().to_string(),
            },
        ],
    }
}

/// The third page: the stage page's route map of a stage of the game, with and without the map of
/// the country under it.
fn stages_page() -> Page {
    Page {
        title: "text:stages".to_owned(),
        widgets: vec![
            Widget::Backdrop(Backdrop::Frame),
            Widget::Picture {
                source: PictureSource::Stage {
                    place: 41,
                    country: true,
                },
                rows: 5,
            },
            Widget::Picture {
                source: PictureSource::Stage {
                    place: 41,
                    country: false,
                },
                rows: 8,
            },
        ],
    }
}

/// The fourth page: a table laid out as the game's results pages set theirs.
fn results_page() -> Page {
    Page {
        title: "text:results".to_owned(),
        widgets: vec![
            Widget::Layout(PageLayout::Results),
            Widget::Table {
                columns: vec![
                    column("text:c_pos", 2, false, ColumnKind::Text),
                    column("", 1, false, ColumnKind::Flag),
                    column("text:c_name", 4, false, ColumnKind::Text),
                    column("", 2, false, ColumnKind::Car),
                    column("text:c_time", 3, true, ColumnKind::Figures),
                    column("text:c_speed", 3, true, ColumnKind::Figures),
                ],
                rows: [
                    ("Makinen", 2, "1:02.31", "143 km/h"),
                    ("Player", 5, "1:03.58", "138 km/h"),
                    ("Sainz", 7, "1:04.07", "137 km/h"),
                    ("Auriol", 3, "1:04.52", "136 km/h"),
                    ("Kankkunen", 9, "1:05.10", "132 km/h"),
                    ("Burns", 1, "1:05.99", "131 km/h"),
                    ("Delecour", 4, "1:06.40", "129 km/h"),
                    ("Gronholm", 6, "1:07.02", "127 km/h"),
                    ("Rovanpera", 8, "10:07.77", "98 km/h"),
                ]
                .iter()
                .enumerate()
                .map(|(n, (name, car, time, speed))| TableRow {
                    cells: vec![
                        (n + 1).to_string(),
                        (n as u32 % 5).to_string(),
                        (*name).to_owned(),
                        car.to_string(),
                        (*time).to_owned(),
                        (*speed).to_owned(),
                    ],
                    highlight: n == 1,
                    token: 0,
                })
                .collect(),
            },
        ],
    }
}

/// The fifth page: the rows in two columns, as the game's two-column pages have them.
fn columns_page() -> Page {
    let fact = |label: &str, value: &str| Widget::Fact {
        label: label.to_owned(),
        value: value.to_owned(),
    };
    Page {
        title: "text:columns".to_owned(),
        widgets: vec![
            Widget::Layout(PageLayout::Columns),
            fact("Stage", "Wales 3"),
            Widget::Choice {
                token: CHOICE,
                label: String::new(),
                options: ["Dry", "Wet", "Snow"].map(str::to_owned).to_vec(),
                selected: CHOSEN.get(),
            },
            fact("Surface", "Gravel"),
            fact("Laps", &LAPS.get().to_string()),
            fact("Presses", &PRESSES.get().to_string()),
            Widget::Toggle {
                token: TOGGLE,
                label: "text:toggle".to_owned(),
                on: ON.get(),
            },
            Widget::Number {
                token: NUMBER,
                label: "text:laps".to_owned(),
                min: 1,
                max: 9,
                step: 1,
                value: LAPS.get(),
                decimals: 0,
            },
            Widget::Slider {
                token: SLIDER,
                label: "text:damage".to_owned(),
                min: 0,
                max: 100,
                step: 10,
                value: DAMAGE.get(),
            },
            Widget::Gauge {
                label: "Condition".to_owned(),
                value: 100 - DAMAGE.get(),
                max: 100,
            },
            Widget::Button {
                token: BUTTON,
                label: "text:button".to_owned(),
            },
        ],
    }
}

/// The sixth page: a carousel of pictures and a car's model with its caption on the caption button.
fn carousel_page() -> Page {
    let item = |caption: &str, source| CarouselItem {
        caption: caption.to_owned(),
        source,
    };
    Page {
        title: "text:carousel".to_owned(),
        widgets: vec![
            Widget::Carousel {
                token: CAROUSEL,
                items: vec![
                    item("The gallery", PictureSource::Own("programs/gallery.png".to_owned())),
                    item("A car", PictureSource::Slide { car: 11, number: 1 }),
                    item("A car's model", PictureSource::Car(7)),
                    item(
                        "A stage",
                        PictureSource::Stage {
                            place: 41,
                            country: true,
                        },
                    ),
                ],
                selected: SHOWN.get(),
                rows: 8,
            },
        ],
    }
}

fn build(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let asked = PageBuildIn::parse(input)
        .ok_or_else(|| Failure("the page.build input does not read".into()))?;
    let mut block = BlockWriter::new();
    let shown = match asked.page {
        PICTURES_PAGE => pictures_page(),
        STAGES_PAGE => stages_page(),
        RESULTS_PAGE => results_page(),
        COLUMNS_PAGE => columns_page(),
        CAROUSEL_PAGE => carousel_page(),
        _ => page(),
    };
    shown
        .write(&mut block)
        .map_err(|e| blocked("the page does not fit a block", e))?;
    Ok(block.finish())
}

fn event(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let change = PageEventIn::parse(input)
        .ok_or_else(|| Failure("the page.event input does not read".into()))?;
    match (change.token, change.value) {
        (TOGGLE, PageValue::Bool(on)) => ON.set(on),
        (CHOICE, PageValue::Index(n)) => CHOSEN.set(n),
        (NUMBER, PageValue::Int(n)) => LAPS.set(n),
        (SLIDER, PageValue::Int(n)) => DAMAGE.set(n),
        (BUTTON, PageValue::None) => PRESSES.set(PRESSES.get() + 1),
        (RESET, PageValue::Bool(true)) => LAPS.set(3),
        (NAME, PageValue::Text(text)) => DRIVER.with_borrow_mut(|name| *name = text),
        (PICTURES, PageValue::None) => {
            return Action::OpenPage(PICTURES_PAGE)
                .block()
                .map_err(|e| blocked("the action does not fit a block", e));
        }
        (STAGES, PageValue::None) => {
            return Action::OpenPage(STAGES_PAGE)
                .block()
                .map_err(|e| blocked("the action does not fit a block", e));
        }
        (RESULTS, PageValue::None) => {
            return Action::OpenPage(RESULTS_PAGE)
                .block()
                .map_err(|e| blocked("the action does not fit a block", e));
        }
        (COLUMNS, PageValue::None) => {
            return Action::OpenPage(COLUMNS_PAGE)
                .block()
                .map_err(|e| blocked("the action does not fit a block", e));
        }
        (CAROUSEL_PAGE_BUTTON, PageValue::None) => {
            return Action::OpenPage(CAROUSEL_PAGE)
                .block()
                .map_err(|e| blocked("the action does not fit a block", e));
        }
        (CAROUSEL, PageValue::Index(n)) => SHOWN.set(n),
        (token, _) if token > LIST => PICKED.set(token),
        _ => {}
    }
    Action::Nothing
        .block()
        .map_err(|e| blocked("the action does not fit a block", e))
}

pub fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    match handler {
        ENTRIES => entries(input),
        PICK => pick(input),
        BUILD => build(input),
        EVENT => event(input),
        other => Err(Failure(format!("no handler {other}"))),
    }
}

rc2k_program::interface_program!(init, call);
