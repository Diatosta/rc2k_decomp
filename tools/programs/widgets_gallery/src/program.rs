//! The gallery's entry in the rally modes menu and its page: every widget kind once.

use rc2k_program::action::Action;
use rc2k_program::block::BlockWriter;
use rc2k_program::event::Event;
use rc2k_program::guest::Failure;
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, Place, Visibility};
use rc2k_program::page::{
    Backdrop, Column, ColumnColour, ColumnKind, ListItem, Page, PageBuildIn, PageEventIn, PageValue, PictureSource,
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
const ENTRY_KEY: &str = "gallery";

const TOGGLE: u32 = 1;
const CHOICE: u32 = 2;
const NUMBER: u32 = 3;
const BUTTON: u32 = 4;
const NAME: u32 = 5;
const RESET: u32 = 6;
const PICTURES: u32 = 7;
const STAGES: u32 = 8;
const LIST: u32 = 10;
const TABLE: u32 = 100;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(true) };
    static CHOSEN: Cell<u32> = const { Cell::new(1) };
    static LAPS: Cell<i32> = const { Cell::new(3) };
    static DRIVER: RefCell<String> = const { RefCell::new(String::new()) };
    static PICKED: Cell<u32> = const { Cell::new(0) };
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
            Widget::Gauge {
                label: "text:damage".to_owned(),
                value: LAPS.get() * 10,
                max: 100,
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
            Widget::Button {
                token: PICTURES,
                label: "text:pictures".to_owned(),
            },
            Widget::Button {
                token: STAGES,
                label: "text:stages".to_owned(),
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
                enabled: false,
                highlight: false,
                tick: false,
                help: String::new(),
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

fn build(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let asked = PageBuildIn::parse(input)
        .ok_or_else(|| Failure("the page.build input does not read".into()))?;
    let mut block = BlockWriter::new();
    let shown = match asked.page {
        PICTURES_PAGE => pictures_page(),
        STAGES_PAGE => stages_page(),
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
