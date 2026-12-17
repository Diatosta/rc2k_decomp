//! The gallery's entry in the rally modes menu and its page: every widget kind once.

use rc2k_program::action::Action;
use rc2k_program::guest::Failure;
use rc2k_program::handlers::Handlers;
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
use rc2k_program::page::{
    CarouselItem, Column, ColumnKind, ListItem, Page, PageBuildIn, PageEventIn, PageLayout,
    PageValue, PictureSource, TableRow, Widget,
};
use rc2k_program::registration::InitIn;
use std::cell::{Cell, RefCell};

const RESULTS_PAGE: u32 = 4;
const COLUMNS_PAGE: u32 = 5;
const PICTURES_PAGE: u32 = 6;
const ENTRY_KEY: &str = "gallery";

const TOGGLE: u32 = 1;
const CHOICE: u32 = 2;
const NUMBER: u32 = 3;
const BUTTON: u32 = 4;
const NAME: u32 = 5;
const RESET: u32 = 6;
const SLIDER: u32 = 50;
const RESULTS: u32 = 9;
const COLUMNS: u32 = 10;
const PICTURES_BUTTON: u32 = 11;
const CAROUSEL: u32 = 12;
const LIST: u32 = 20;
const TABLE: u32 = 100;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(true) };
    static CHOSEN: Cell<u32> = const { Cell::new(1) };
    static LAPS: Cell<i32> = const { Cell::new(3) };
    static DRIVER: RefCell<String> = const { RefCell::new(String::new()) };
    static SHOWN: Cell<u32> = const { Cell::new(0) };
    static DAMAGE: Cell<i32> = const { Cell::new(40) };
    static PRESSES: Cell<u32> = const { Cell::new(0) };
}

/// Called once, when the game starts the program.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // The rally modes menu asks `rally_modes_entries` for this mod's entry...
    handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    // ...and the player's pick of it goes to `entry_picked`, which opens the gallery's page.
    handlers.menu_pick(entry_picked);
    // `build_page` gives a page's widgets each time the game shows it...
    handlers.page_build(build_page);
    // ...and `page_changed` is told when the player changes one.
    handlers.page_event(page_changed);
    Ok(handlers)
}

/// The rally modes menu's entries: one, last in its place, shown and pickable.
fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    entries.add.push(Entry::new(ENTRY_KEY, "text:entry"));
    Ok(entries)
}

/// The player picked the gallery's entry: its first page opens.
fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenPage(1))
}

fn column(head: &str, weight: u8, right: bool, kind: ColumnKind) -> Column {
    let mut column = Column::new(kind, head);
    column.weight = weight;
    column.right = right;
    column
}

fn row(cells: [&str; 5], highlight: bool, token: u32) -> TableRow {
    let mut row = TableRow::new(cells.map(str::to_owned).to_vec());
    row.highlight = highlight;
    row.token = token;
    row
}

fn page() -> Page {
    let options: Vec<String> = ["Dry", "Wet", "Snow"].map(str::to_owned).to_vec();
    let item = |n: u32, label: &str, value: &str, enabled: bool| {
        let mut item = ListItem::new(label, LIST + n);
        item.value = value.to_owned();
        item.enabled = enabled;
        item
    };
    Page::new(
        "text:title".to_owned(),
        vec![
            Widget::Heading("text:h_widgets".to_owned()),
            Widget::Toggle {
                token: TOGGLE,
                label: "text:toggle".to_owned(),
                on: ON.get(),
            },
            Widget::Choice {
                token: CHOICE,
                label: "text:choice".to_owned(),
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
                    column("text:c_car", 3, false, ColumnKind::Text),
                    column("text:c_time", 2, true, ColumnKind::Text),
                ],
                rows: vec![
                    row(
                        ["1", "Makinen", "2", "Mitsubishi", "1:02.31"],
                        false,
                        TABLE + 1,
                    ),
                    row(
                        ["0", "Player", "5", "Ford Focus", "1:03.58"],
                        true,
                        TABLE + 2,
                    ),
                    row(["3", "Sainz", "7", "Toyota", "1:04.07"], false, TABLE + 3),
                ],
            },
            Widget::List(vec![
                item(1, "text:list_row", "text:list_on", true),
                item(2, "text:list_row", "text:list_off", false),
            ]),
            Widget::Button {
                token: BUTTON,
                label: "text:button".to_owned(),
            },
            Widget::Fact {
                label: "text:presses".to_owned(),
                value: PRESSES.get().to_string(),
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
                token: PICTURES_BUTTON,
                label: "text:pictures".to_owned(),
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
    )
}

/// The fourth page: a table laid out as the game's results pages set theirs.
fn results_page() -> Page {
    Page::new(
        "text:results".to_owned(),
        vec![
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
                .map(|(n, (name, car, time, speed))| {
                    let mut row = TableRow::new(vec![
                        (n + 1).to_string(),
                        (n as u32 % 5).to_string(),
                        (*name).to_owned(),
                        car.to_string(),
                        (*time).to_owned(),
                        (*speed).to_owned(),
                    ]);
                    // The player's own row.
                    row.highlight = n == 1;
                    row
                })
                .collect(),
            },
        ],
    )
}

/// The fifth page: the rows in two columns, as the game's two-column pages have them.
fn columns_page() -> Page {
    let fact = |label: &str, value: &str| Widget::Fact {
        label: label.to_owned(),
        value: value.to_owned(),
    };
    Page::new(
        "text:columns".to_owned(),
        vec![
            Widget::Layout(PageLayout::Columns),
            fact("text:k_stage", "Wales 3"),
            Widget::Choice {
                token: CHOICE,
                label: "text:k_choice".to_owned(),
                options: ["Dry", "Wet", "Snow"].map(str::to_owned).to_vec(),
                selected: CHOSEN.get(),
            },
            fact("text:k_surface", "Gravel"),
            fact("text:k_laps", &LAPS.get().to_string()),
            fact("text:k_presses", &PRESSES.get().to_string()),
            Widget::Toggle {
                token: TOGGLE,
                label: "text:k_switch".to_owned(),
                on: ON.get(),
            },
            Widget::Number {
                token: NUMBER,
                label: "text:k_number".to_owned(),
                min: 1,
                max: 9,
                step: 1,
                value: LAPS.get(),
                decimals: 0,
            },
            Widget::Slider {
                token: SLIDER,
                label: "text:k_slider".to_owned(),
                min: 0,
                max: 100,
                step: 10,
                value: DAMAGE.get(),
            },
            Widget::Gauge {
                label: "text:k_gauge".to_owned(),
                value: 100 - DAMAGE.get(),
                max: 100,
            },
            Widget::Button {
                token: BUTTON,
                label: "text:k_button".to_owned(),
            },
        ],
    )
}

/// The pictures page: a carousel of the kinds of picture a page can show, the one in front named on
/// the caption button.
fn carousel_page() -> Page {
    let item = |caption: &str, source| CarouselItem::new(caption.to_owned(), source);
    Page::new(
        "text:pictures".to_owned(),
        vec![Widget::Carousel {
            token: CAROUSEL,
            items: vec![
                item(
                    "text:p_own",
                    PictureSource::Own("programs/gallery.png".to_owned()),
                ),
                item("text:p_slide", PictureSource::Slide { car: 11, number: 1 }),
                item("text:p_car", PictureSource::Car(7)),
                item(
                    "text:p_stage_country",
                    PictureSource::Stage {
                        place: 41,
                        country: true,
                    },
                ),
                item(
                    "text:p_stage",
                    PictureSource::Stage {
                        place: 41,
                        country: false,
                    },
                ),
            ],
            selected: SHOWN.get(),
            rows: 8,
        }],
    )
}

/// The page the game is about to show: the widgets of the gallery's page, or of one of its
/// side pages.
fn build_page(asked: PageBuildIn) -> Result<Page, Failure> {
    let shown = match asked.page {
        RESULTS_PAGE => results_page(),
        COLUMNS_PAGE => columns_page(),
        PICTURES_PAGE => carousel_page(),
        _ => page(),
    };
    Ok(shown)
}

/// The player changed a widget (or pressed a button): the gallery remembers it, and the buttons
/// to the side pages open them.
fn page_changed(change: PageEventIn) -> Result<Action, Failure> {
    match (change.token, change.value) {
        (TOGGLE, PageValue::Bool(on)) => ON.set(on),
        (CHOICE, PageValue::Index(n)) => CHOSEN.set(n),
        (NUMBER, PageValue::Int(n)) => LAPS.set(n),
        (SLIDER, PageValue::Int(n)) => DAMAGE.set(n),
        (BUTTON, PageValue::None) => PRESSES.set(PRESSES.get() + 1),
        (RESET, PageValue::Bool(true)) => LAPS.set(3),
        (NAME, PageValue::Text(text)) => DRIVER.with_borrow_mut(|name| *name = text),
        (RESULTS, PageValue::None) => {
            return Ok(Action::OpenPage(RESULTS_PAGE));
        }
        (COLUMNS, PageValue::None) => {
            return Ok(Action::OpenPage(COLUMNS_PAGE));
        }
        (PICTURES_BUTTON, PageValue::None) => {
            return Ok(Action::OpenPage(PICTURES_PAGE));
        }
        (CAROUSEL, PageValue::Index(n)) => SHOWN.set(n),
        _ => {}
    }
    Ok(Action::Nothing)
}

rc2k_program::interface_program!(init);
