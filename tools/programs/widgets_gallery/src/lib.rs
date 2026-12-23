//! The program of the mod `widgets_gallery`: an entry "Widgets" in the rally modes menu that
//! opens a page with every widget a program's page can show, three more pages for the results
//! layout, the two-column layout and a carousel of pictures, and a fifth page whose buttons show
//! the game's own screens (its question, its welcome picture, its choice of players, the rally
//! modes menu's ring, the stage choice, the stage page, the itinerary, the results table (also
//! with a points column), a driver's result page, the banner, the players' results with and
//! without points, the best times, the best scores and the review menu after the gallery's own
//! race) with the mod's words, picture and offer, and the game's own best times of a stage, read
//! with a query, on its best times page.
//!
//! How the game and this program work together:
//!
//! 1. The game calls [`init`] once. `init` answers with the program's handlers.
//! 2. When the rally modes menu opens, the game calls [`rally_modes_entries`] for the entry.
//! 3. When the player picks the entry, the game calls [`entry_picked`], which opens page 1.
//! 4. Each time a page is to be shown, the game calls [`build_page`] with the page's number.
//! 5. When the player changes a widget or presses a button, the game calls [`page_changed`]
//!    with the widget's token, then [`build_page`] again, so the page shows the new state.
//! 6. When a game screen the program showed is closed, the game calls [`screen_closed`] with
//!    the player's answer, then [`build_page`] again for the page the screen was shown from.
//!
//! A text that begins with `text:` is a key of the mod's language file,
//! `mods/widgets_gallery/lang/en.toml`: the game shows the words the key has there, in the
//! player's language. The mod has English only, so every player sees the English words.
#![deny(unsafe_code)]

use rc2k_program::action::{Action, CourseRef, MessageKind, Mode, PlayerSpec, StageRef, StartSpec};
use rc2k_program::guest::{self, Failure};
use rc2k_program::handlers::Handlers;
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, MenuObject, PickIn, Place};
use rc2k_program::page::{
    CarouselItem, Column, ColumnKind, ListItem, Page, PageBuildIn, PageEventIn, PageLayout,
    PageValue, PictureSource, TableRow, Widget,
};
use rc2k_program::query::{QueryArgs, RecordRow, StageRecord};
use rc2k_program::registration::InitIn;
use rc2k_program::screen::{
    Banner, BestScoreRow, BestScoresTable, BestTimeRow, BestTimesTable, GameScreen, Itinerary,
    ItineraryRow, PictureScreen, PlayerResult, PlayersRow, PlayersScreen, PlayersTable, Question,
    ResultRow, ResultTime, ResultsTable, Review, RingItem, RingScreen, ScreenAnswer,
    ScreenClosedIn, ScreenSpec, StageChoice, StagePage,
};
use std::cell::{Cell, RefCell};

/// The pages' numbers: the program chooses them. `Action::OpenPage` names one, and `build_page`
/// is asked for it by the same number.
const WIDGETS_PAGE: u32 = 1;
const RESULTS_PAGE: u32 = 2;
const COLUMNS_PAGE: u32 = 3;
const PICTURES_PAGE: u32 = 4;
const SCREENS_PAGE: u32 = 5;

/// The widgets' tokens: the program chooses them too. `page_changed` is told the token of the
/// widget the player changed.
const TOGGLE: u32 = 1;
const CHOICE: u32 = 2;
const NUMBER: u32 = 3;
const BUTTON: u32 = 4;
const NAME: u32 = 5;
const RESET: u32 = 6;
const SLIDER: u32 = 7;
const OPEN_RESULTS: u32 = 8;
const OPEN_COLUMNS: u32 = 9;
const OPEN_PICTURES: u32 = 10;
const CAROUSEL: u32 = 11;
const OPEN_SCREENS: u32 = 12;
const ASK_QUESTION: u32 = 13;
const SHOW_PICTURE: u32 = 14;
const CHOOSE_PLAYERS: u32 = 15;
const SHOW_RING: u32 = 16;
const CHOOSE_STAGE: u32 = 17;
const SHOW_STAGE_PAGE: u32 = 18;
const TURN_STAGE_PAGES: u32 = 19;
const SHOW_ITINERARY: u32 = 20;
const SHOW_RESULTS: u32 = 23;
const SHOW_PLAYER_RESULT: u32 = 24;
const SHOW_BANNER: u32 = 25;
const SHOW_PLAYERS_RESULTS: u32 = 26;
const SHOW_PLAYERS_POINTS: u32 = 27;
const SHOW_BEST_TIMES: u32 = 28;
const SHOW_STANDINGS: u32 = 29;
const SHOW_BEST_SCORES: u32 = 30;
const DRIVE_STAGE: u32 = 31;
const SHOW_REVIEW: u32 = 32;
const SHOW_LAST_REVIEW: u32 = 33;
const SHOW_STAGE_TIMES: u32 = 34;
const LIST_ROW_ON: u32 = 21;
const LIST_ROW_OFF: u32 = 22;
const TABLE_ROW_1: u32 = 101;
const TABLE_ROW_2: u32 = 102;
const TABLE_ROW_3: u32 = 103;

/// The game screens' tokens: the program chooses them too, and `screen_closed` is told the token
/// of the screen that closed.
const QUESTION_SCREEN: u64 = 1;
const PICTURE_SCREEN: u64 = 2;
const PLAYERS_SCREEN: u64 = 3;
const RING_SCREEN: u64 = 4;
const STAGE_SCREEN: u64 = 5;
const STAGE_PAGE_SCREEN: u64 = 6;
const STAGE_PAGES_SCREEN: u64 = 7;
const ITINERARY_SCREEN: u64 = 8;
const RESULTS_SCREEN: u64 = 9;
const PLAYER_RESULT_SCREEN: u64 = 10;
const BANNER_SCREEN: u64 = 11;
const PLAYERS_RESULTS_SCREEN: u64 = 12;
const BEST_TIMES_SCREEN: u64 = 13;
const STANDINGS_SCREEN: u64 = 14;
const BEST_SCORES_SCREEN: u64 = 15;
const REVIEW_SCREEN: u64 = 16;
const STAGE_TIMES_SCREEN: u64 = 17;

/// The stage whose best times the page shows: the game's stage 41, driven forwards.
const TIMES_STAGE: u32 = 41;
/// The most bytes the program takes as an answer to a query: ten rows of times, or the stages.
const QUERY_ROOM: usize = 64 * 1024;

// What the widgets show. The program runs for as long as the mod is on, so its statics keep
// their values from one call to the next (they start again when the game starts).
thread_local! {
    /// The switch.
    static ON: Cell<bool> = const { Cell::new(true) };
    /// The option of the choice, counted from 0.
    static CHOSEN: Cell<u32> = const { Cell::new(1) };
    /// The number.
    static LAPS: Cell<i32> = const { Cell::new(3) };
    /// The slider.
    static DAMAGE: Cell<i32> = const { Cell::new(40) };
    /// The text the player typed.
    static DRIVER: RefCell<String> = const { RefCell::new(String::new()) };
    /// How many times the button was pressed.
    static PRESSES: Cell<u32> = const { Cell::new(0) };
    /// The carousel's picture in front, counted from 0.
    static SHOWN: Cell<u32> = const { Cell::new(0) };
    /// How the last game screen was closed: the key of the words for it in the language file,
    /// or the number, the item or the stage the player took.
    static LAST_ANSWER: RefCell<String> = RefCell::new("text:answer_none".to_owned());
}

/// Called once, when the game starts the program. The answer is the list of what the program
/// handles.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the rally modes menu opens, call `rally_modes_entries`: I add an entry to it."
    handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    // "When the player picks my entry, call `entry_picked`."
    handlers.menu_pick(entry_picked);
    // "When one of my pages is to be shown, call `build_page` for its widgets."
    handlers.page_build(build_page);
    // "When the player changes a widget of one of my pages, call `page_changed`."
    handlers.page_event(page_changed);
    // "When a game screen I showed is closed, call `screen_closed`."
    handlers.screen_closed(screen_closed);
    Ok(handlers)
}

/// The handler of `Event::MenuEntries` for the rally modes menu: one entry, after the game's
/// own, with the key `gallery` and the words of `text:entry`.
fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    // The label is a text key: the game shows `entry` of the mod's language file,
    // mods/widgets_gallery/lang/en.toml (`entry = "Widgets"`), in the player's language.
    entries.add.push(Entry::new("gallery", "text:entry"));
    Ok(entries)
}

/// The handler of `Event::MenuPick`: the player picked the entry (the program has only one).
/// The game opens the widgets page.
fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenPage(WIDGETS_PAGE))
}

/// The handler of `Event::PageBuild`: the game is about to show the page `asked.page`. The
/// answer is the page's title and its widgets, from the top of the screen down.
fn build_page(asked: PageBuildIn) -> Result<Page, Failure> {
    match asked.page {
        WIDGETS_PAGE => Ok(widgets_page()),
        RESULTS_PAGE => Ok(results_page()),
        COLUMNS_PAGE => Ok(columns_page()),
        PICTURES_PAGE => Ok(pictures_page()),
        SCREENS_PAGE => Ok(screens_page()),
        other => Err(Failure(format!("the gallery has no page {other}"))),
    }
}

/// The handler of `Event::PageEvent`: the player changed the widget `change.token` to
/// `change.value`, or pressed it. The program keeps the new value; the answer says what the game
/// does next. After `Action::Nothing` the game asks for the same page again.
fn page_changed(change: PageEventIn) -> Result<Action, Failure> {
    match (change.token, change.value) {
        // A switch tells its new state, a choice the place of its option, a number and a
        // slider their value, a text entry the text.
        (TOGGLE, PageValue::Bool(on)) => ON.set(on),
        (CHOICE, PageValue::Index(option)) => CHOSEN.set(option),
        (NUMBER, PageValue::Int(laps)) => LAPS.set(laps),
        (SLIDER, PageValue::Int(damage)) => DAMAGE.set(damage),
        (NAME, PageValue::Text(text)) => DRIVER.set(text),
        // A button tells nothing but that it was pressed.
        (BUTTON, PageValue::None) => PRESSES.set(PRESSES.get() + 1),
        // A question tells the answer: `true` is yes.
        (RESET, PageValue::Bool(true)) => LAPS.set(3),
        // A carousel tells the place of the picture now in front.
        (CAROUSEL, PageValue::Index(picture)) => SHOWN.set(picture),
        // The three buttons that open the other pages.
        (OPEN_RESULTS, PageValue::None) => return Ok(Action::OpenPage(RESULTS_PAGE)),
        (OPEN_COLUMNS, PageValue::None) => return Ok(Action::OpenPage(COLUMNS_PAGE)),
        (OPEN_PICTURES, PageValue::None) => return Ok(Action::OpenPage(PICTURES_PAGE)),
        (OPEN_SCREENS, PageValue::None) => return Ok(Action::OpenPage(SCREENS_PAGE)),
        // The buttons of page 5 show a game screen each.
        (ASK_QUESTION, PageValue::None) => return Ok(question_screen()),
        (SHOW_PICTURE, PageValue::None) => return Ok(picture_screen()),
        (CHOOSE_PLAYERS, PageValue::None) => return Ok(players_screen()),
        (SHOW_RING, PageValue::None) => return Ok(ring_screen()),
        (CHOOSE_STAGE, PageValue::None) => return Ok(stage_screen()),
        (SHOW_STAGE_PAGE, PageValue::None) => return Ok(stage_page_screen()),
        (TURN_STAGE_PAGES, PageValue::None) => return Ok(stage_pages_screen()),
        (SHOW_ITINERARY, PageValue::None) => return Ok(itinerary_screen()),
        (SHOW_RESULTS, PageValue::None) => return Ok(results_screen()),
        (SHOW_PLAYER_RESULT, PageValue::None) => return Ok(player_result_screen()),
        (SHOW_BANNER, PageValue::None) => return Ok(banner_screen()),
        (SHOW_PLAYERS_RESULTS, PageValue::None) => return Ok(players_results_screen(false)),
        (SHOW_PLAYERS_POINTS, PageValue::None) => return Ok(players_results_screen(true)),
        (SHOW_BEST_TIMES, PageValue::None) => return Ok(best_times_screen()),
        (SHOW_STANDINGS, PageValue::None) => return Ok(standings_screen()),
        (SHOW_BEST_SCORES, PageValue::None) => return Ok(best_scores_screen()),
        (DRIVE_STAGE, PageValue::None) => return Ok(gallery_race()),
        (SHOW_REVIEW, PageValue::None) => return Ok(review_screen(true)),
        (SHOW_LAST_REVIEW, PageValue::None) => return Ok(review_screen(false)),
        (SHOW_STAGE_TIMES, PageValue::None) => return Ok(stage_times_screen()),
        // Anything else (a list or table row picked, a question answered no) changes nothing.
        _ => {}
    }
    Ok(Action::Nothing)
}

/// Page 1: the widgets, one of each.
///
/// Every `text:` here is a key of mods/widgets_gallery/lang/en.toml: the title `text:title` is
/// `title = "Widgets"`, the switch's label `text:toggle` is `toggle = "A switch (Enter toggles)"`,
/// the table's heads `text:c_name`, `text:c_car` and `text:c_time` are "Driver", "Car" and
/// "Time", and so on for each label, value and line of help. The choice's options and the
/// table's cells are plain words, shown as they are.
fn widgets_page() -> Page {
    // The table's columns: what the cells hold, the head, and the share of the width.
    let mut flag_column = Column::new(ColumnKind::Flag, "");
    flag_column.weight = 1;
    let mut name_column = Column::new(ColumnKind::Text, "text:c_name");
    name_column.weight = 4;
    let mut car_picture_column = Column::new(ColumnKind::Car, "");
    car_picture_column.weight = 2;
    let mut car_column = Column::new(ColumnKind::Text, "text:c_car");
    car_column.weight = 3;
    let mut time_column = Column::new(ColumnKind::Text, "text:c_time");
    time_column.weight = 2;
    // The times end at the column's right edge.
    time_column.right = true;

    // The table's rows, a cell for each column: a flag's number, a name, a car's number (the
    // game draws its picture), the car's name, a time. A row with a token can be picked.
    let mut first_row = TableRow::new(vec![
        "1".into(),
        "Makinen".into(),
        "2".into(),
        "Mitsubishi".into(),
        "1:02.31".into(),
    ]);
    first_row.token = TABLE_ROW_1;
    let mut player_row = TableRow::new(vec![
        "0".into(),
        "Player".into(),
        "5".into(),
        "Ford Focus".into(),
        "1:03.58".into(),
    ]);
    player_row.token = TABLE_ROW_2;
    // Drawn in the colour the game gives the player's own row.
    player_row.highlight = true;
    let mut third_row = TableRow::new(vec![
        "3".into(),
        "Sainz".into(),
        "7".into(),
        "Toyota".into(),
        "1:04.07".into(),
    ]);
    third_row.token = TABLE_ROW_3;

    // The list's rows: a label, a value beside it, and whether the player can pick the row.
    let mut list_row_on = ListItem::new("text:list_row", LIST_ROW_ON);
    list_row_on.value = "text:list_on".into();
    let mut list_row_off = ListItem::new("text:list_row", LIST_ROW_OFF);
    list_row_off.value = "text:list_off".into();
    list_row_off.enabled = false;

    Page::new(
        "text:title",
        vec![
            Widget::Heading("text:h_widgets".into()),
            // A switch: Enter turns it on and off.
            Widget::Toggle {
                token: TOGGLE,
                label: "text:toggle".into(),
                on: ON.get(),
            },
            // One of a few options: Enter goes to the next.
            Widget::Choice {
                token: CHOICE,
                label: "text:choice".into(),
                options: vec!["Dry".into(), "Wet".into(), "Snow".into()],
                selected: CHOSEN.get(),
            },
            // A whole number from 1 to 9: left and right change it by 1.
            Widget::Number {
                token: NUMBER,
                label: "text:laps".into(),
                min: 1,
                max: 9,
                step: 1,
                value: LAPS.get(),
                decimals: 0,
            },
            // A text of at most 12 characters the player types.
            Widget::Entry {
                token: NAME,
                label: "text:driver".into(),
                text: DRIVER.with_borrow(|name| name.clone()),
                max: 12,
            },
            // A row that asks a yes or no question when it is picked.
            Widget::Ask {
                token: RESET,
                label: "text:reset".into(),
                question: "text:reset_question".into(),
            },
            // A number from 0 to 100 shown as a bar: left and right change it by 10.
            Widget::Slider {
                token: SLIDER,
                label: "text:damage".into(),
                min: 0,
                max: 100,
                step: 10,
                value: DAMAGE.get(),
            },
            Widget::Heading("text:h_table".into()),
            Widget::Table {
                columns: vec![
                    flag_column,
                    name_column,
                    car_picture_column,
                    car_column,
                    time_column,
                ],
                rows: vec![first_row, player_row, third_row],
            },
            Widget::List(vec![list_row_on, list_row_off]),
            Widget::Button {
                token: BUTTON,
                label: "text:button".into(),
            },
            // A label and a value the player cannot change.
            Widget::Fact {
                label: "text:presses".into(),
                value: PRESSES.get().to_string(),
            },
            Widget::Button {
                token: OPEN_RESULTS,
                label: "text:results".into(),
            },
            Widget::Button {
                token: OPEN_COLUMNS,
                label: "text:columns".into(),
            },
            Widget::Button {
                token: OPEN_PICTURES,
                label: "text:pictures".into(),
            },
            Widget::Button {
                token: OPEN_SCREENS,
                label: "text:screens".into(),
            },
            // A `State` is not a row: it changes how the row with its token is shown. The
            // switch is drawn as the game's tick or cross, with a line of help under the rows
            // while it is the row chosen.
            Widget::State {
                token: TOGGLE,
                enabled: true,
                highlight: false,
                tick: true,
                help: "text:help_toggle".into(),
                tip: "Turns the example switch on or off.".into(),
            },
            // The first row of the list in the colour of the player's own row.
            Widget::State {
                token: LIST_ROW_ON,
                enabled: true,
                highlight: true,
                tick: false,
                help: String::new(),
                tip: String::new(),
            },
            // A line of help for the button.
            Widget::State {
                token: BUTTON,
                enabled: true,
                highlight: false,
                tick: false,
                help: "text:help_button".into(),
                tip: "Shown in the editor's panel while the pointer rests on the button; the game's own screens use the line of help instead.".into(),
            },
        ],
    )
}

/// Page 2: a table laid out as the game's results pages lay theirs.
///
/// The title and the heads are keys of mods/widgets_gallery/lang/en.toml: `text:results` is
/// `results = "Results page"`, `text:c_pos` "Pos", `text:c_name` "Driver", `text:c_time` "Time"
/// and `text:c_speed` "Speed". The drivers' names and figures are plain words, shown as they are.
fn results_page() -> Page {
    let mut place_column = Column::new(ColumnKind::Text, "text:c_pos");
    place_column.weight = 2;
    let mut flag_column = Column::new(ColumnKind::Flag, "");
    flag_column.weight = 1;
    let mut name_column = Column::new(ColumnKind::Text, "text:c_name");
    name_column.weight = 4;
    let mut car_column = Column::new(ColumnKind::Car, "");
    car_column.weight = 2;
    // Figures (a time, a speed with its unit) end at the column's right edge.
    let mut time_column = Column::new(ColumnKind::Figures, "text:c_time");
    time_column.weight = 3;
    time_column.right = true;
    let mut speed_column = Column::new(ColumnKind::Figures, "text:c_speed");
    speed_column.weight = 3;
    speed_column.right = true;

    // A driver's name, car, time and speed for each row.
    let drivers = [
        ("Makinen", 2, "1:02.31", "143 km/h"),
        ("Player", 5, "1:03.58", "138 km/h"),
        ("Sainz", 7, "1:04.07", "137 km/h"),
        ("Auriol", 3, "1:04.52", "136 km/h"),
        ("Kankkunen", 9, "1:05.10", "132 km/h"),
        ("Burns", 1, "1:05.99", "131 km/h"),
        ("Delecour", 4, "1:06.40", "129 km/h"),
        ("Gronholm", 6, "1:07.02", "127 km/h"),
        ("Rovanpera", 8, "10:07.77", "98 km/h"),
    ];
    let mut rows = Vec::new();
    for (index, (name, car, time, speed)) in drivers.into_iter().enumerate() {
        let place = index + 1;
        let flag = index % 5;
        let mut row = TableRow::new(vec![
            place.to_string(),
            flag.to_string(),
            name.to_owned(),
            car.to_string(),
            time.to_owned(),
            speed.to_owned(),
        ]);
        // The player's own row, in the game's colour for it.
        row.highlight = name == "Player";
        rows.push(row);
    }

    Page::new(
        "text:results",
        vec![
            // Not a row: it says how the page's rows are laid on the screen.
            Widget::Layout(PageLayout::Results),
            Widget::Table {
                columns: vec![
                    place_column,
                    flag_column,
                    name_column,
                    car_column,
                    time_column,
                    speed_column,
                ],
                rows,
            },
        ],
    )
}

/// Page 3: the rows in two columns, as the game's two-column pages have them. The first half of
/// the rows goes down the left column, the rest down the right.
///
/// The title and the labels are keys of mods/widgets_gallery/lang/en.toml: `text:columns` is
/// `columns = "Two columns"`, and the `text:k_...` labels are the short words "Stage",
/// "Choice", "Surface" and so on. The options "Dry", "Wet", "Snow" and the facts' values are
/// plain words, shown as they are.
fn columns_page() -> Page {
    Page::new(
        "text:columns",
        vec![
            Widget::Layout(PageLayout::Columns),
            Widget::Fact {
                label: "text:k_stage".into(),
                value: "Wales 3".into(),
            },
            // The same choice, switch, number and slider as on page 1: they have the same
            // tokens and show the same statics, so a change here is seen there.
            Widget::Choice {
                token: CHOICE,
                label: "text:k_choice".into(),
                options: vec!["Dry".into(), "Wet".into(), "Snow".into()],
                selected: CHOSEN.get(),
            },
            Widget::Fact {
                label: "text:k_surface".into(),
                value: "Gravel".into(),
            },
            Widget::Fact {
                label: "text:k_laps".into(),
                value: LAPS.get().to_string(),
            },
            Widget::Fact {
                label: "text:k_presses".into(),
                value: PRESSES.get().to_string(),
            },
            Widget::Toggle {
                token: TOGGLE,
                label: "text:k_switch".into(),
                on: ON.get(),
            },
            Widget::Number {
                token: NUMBER,
                label: "text:k_number".into(),
                min: 1,
                max: 9,
                step: 1,
                value: LAPS.get(),
                decimals: 0,
            },
            Widget::Slider {
                token: SLIDER,
                label: "text:k_slider".into(),
                min: 0,
                max: 100,
                step: 10,
                value: DAMAGE.get(),
            },
            // A bar the player cannot change: what the slider leaves of 100.
            Widget::Gauge {
                label: "text:k_gauge".into(),
                value: 100 - DAMAGE.get(),
                max: 100,
            },
            Widget::Button {
                token: BUTTON,
                label: "text:k_button".into(),
            },
        ],
    )
}

/// Page 4: a carousel with one picture of each kind a page can show. Left and right go from one
/// to the next; the caption of the one in front is on the button at the foot of the screen.
///
/// The title and the captions are keys of mods/widgets_gallery/lang/en.toml: `text:pictures` is
/// `pictures = "Pictures"`, and the `text:p_...` captions are the lines `p_own`, `p_slide`,
/// `p_car`, `p_stage_country` and `p_stage`.
fn pictures_page() -> Page {
    Page::new(
        "text:pictures",
        vec![Widget::Carousel {
            token: CAROUSEL,
            items: vec![
                // A PNG file of the mod's own `programs/` folder: the path is inside the mod's
                // folder, so this is the file mods/widgets_gallery/programs/gallery.png.
                CarouselItem::new(
                    "text:p_own",
                    PictureSource::Own("programs/gallery.png".into()),
                ),
                // Picture 1 of the game's slideshow of car 11.
                CarouselItem::new("text:p_slide", PictureSource::Slide { car: 11, number: 1 }),
                // The 3D model of the game's car 7, turning.
                CarouselItem::new("text:p_car", PictureSource::Car(7)),
                // The route of the game's stage 41 over the map of its country...
                CarouselItem::new(
                    "text:p_stage_country",
                    PictureSource::Stage {
                        place: 41,
                        country: true,
                    },
                ),
                // ...and the route alone.
                CarouselItem::new(
                    "text:p_stage",
                    PictureSource::Stage {
                        place: 41,
                        country: false,
                    },
                ),
            ],
            selected: SHOWN.get(),
            // The picture is laid over 8 rows of the page.
            rows: 8,
        }],
    )
}

/// Page 5: buttons that show the game's own screens with the mod's words, picture and offer, and
/// the answer the last one was closed with.
///
/// A page is the program's own: the game lays out its widgets. A game screen is the game's: it
/// looks and works as it does in the game, with what the program gives it in place of the
/// game's words, picture or choices, and a line "mod: Widgets gallery" in its top right corner.
fn screens_page() -> Page {
    let button = |token: u32, label: &str| Widget::Button {
        token,
        label: label.into(),
    };
    Page::new(
        "text:screens",
        vec![
            button(ASK_QUESTION, "text:ask_question"),
            button(SHOW_PICTURE, "text:show_picture"),
            button(CHOOSE_PLAYERS, "text:choose_players"),
            button(SHOW_RING, "text:show_ring"),
            button(CHOOSE_STAGE, "text:choose_stage"),
            button(SHOW_STAGE_PAGE, "text:show_stage_page"),
            button(TURN_STAGE_PAGES, "text:turn_stage_pages"),
            button(SHOW_ITINERARY, "text:show_itinerary"),
            button(SHOW_RESULTS, "text:show_results"),
            button(SHOW_PLAYER_RESULT, "text:show_player_result"),
            button(SHOW_BANNER, "text:show_banner"),
            button(SHOW_PLAYERS_RESULTS, "text:show_players_results"),
            button(SHOW_PLAYERS_POINTS, "text:show_players_points"),
            button(SHOW_BEST_TIMES, "text:show_best_times"),
            button(SHOW_STANDINGS, "text:show_standings"),
            button(SHOW_BEST_SCORES, "text:show_best_scores"),
            button(DRIVE_STAGE, "text:drive_stage"),
            button(SHOW_REVIEW, "text:show_review"),
            button(SHOW_LAST_REVIEW, "text:show_last_review"),
            button(SHOW_STAGE_TIMES, "text:show_stage_times"),
            Widget::Fact {
                label: "text:last_answer".into(),
                value: LAST_ANSWER.with_borrow(Clone::clone),
            },
        ],
    )
}

/// The game's yes or no question screen, with the mod's title and question. The answer comes to
/// `screen_closed` with the token `QUESTION_SCREEN`.
fn question_screen() -> Action {
    // `q_text` is "Is this the game's own question screen?", `q_title` "A question".
    let mut question = Question::new("text:q_text");
    question.title = "text:q_title".into();
    let spec = ScreenSpec::new(QUESTION_SCREEN, GameScreen::Question(question));
    Action::ShowScreen(Box::new(spec))
}

/// The game's welcome picture screen, with the mod's own picture over the whole screen: the file
/// mods/widgets_gallery/programs/welcome.png, 800 by 600 pixels, the size of the screen.
fn picture_screen() -> Action {
    let mut picture = PictureScreen::new(PictureSource::Own("programs/welcome.png".into()));
    // `p_title` is "A picture".
    picture.title = "text:p_title".into();
    let spec = ScreenSpec::new(PICTURE_SCREEN, GameScreen::Picture(picture));
    Action::ShowScreen(Box::new(spec))
}

/// The game's choice of players, offering two to four players taking turns (the game's own
/// screen offers one too, and the split screens). The number comes to `screen_closed` with the
/// token `PLAYERS_SCREEN`.
fn players_screen() -> Action {
    let mut players = PlayersScreen::new(2, 4);
    // `pl_title` is "Drivers".
    players.title = "text:pl_title".into();
    Action::ShowScreen(Box::new(ScreenSpec::new(
        PLAYERS_SCREEN,
        GameScreen::Players(players),
    )))
}

/// The labels of the ring's items, in the ring's order: keys of the language file.
const RING_LABELS: [&str; 5] = [
    "text:r_level",
    "text:r_car",
    "text:r_picture",
    "text:r_plain",
    "text:r_watch",
];

/// The rally modes menu's ring with five items of the mod's in place of the game's objects: one
/// of the game's menu objects (the arcade's level 1), a car of the game's, the mod's own picture
/// (mods/widgets_gallery/programs/gallery.png), the object the game shows for a mod's entry, and a
/// locked stopwatch. The item taken comes to `screen_closed` with the token `RING_SCREEN`.
fn ring_screen() -> Action {
    let objects = [
        Some(MenuObject::Game(0)),
        Some(MenuObject::Car(5)),
        Some(MenuObject::Picture("programs/gallery.png".into())),
        None,
        Some(MenuObject::Game(18)),
    ];
    let items = RING_LABELS
        .iter()
        .zip(objects)
        .map(|(label, object)| {
            let mut item = RingItem::new(*label);
            item.object = object;
            item
        })
        .collect::<Vec<_>>();
    let mut ring = RingScreen::new(items);
    // The stopwatch cannot be taken: the player reads why after its label.
    ring.items[4].locked = Some("text:r_locked".into());
    // `r_title` is "A ring".
    ring.title = "text:r_title".into();
    Action::ShowScreen(Box::new(ScreenSpec::new(
        RING_SCREEN,
        GameScreen::Ring(ring),
    )))
}

/// The game's stage choice with two of the game's rallies, by their ids: the first (`game:0`)
/// and the fourth (`game:3`); either way round. The stage taken comes to `screen_closed` with the
/// token `STAGE_SCREEN`, by its number and its way, as a race's description names a stage.
fn stage_screen() -> Action {
    let mut choice = StageChoice::new(vec!["game:0".into(), "game:3".into()]);
    // `s_title` is "A stage".
    choice.title = "text:s_title".into();
    Action::ShowScreen(Box::new(ScreenSpec::new(
        STAGE_SCREEN,
        GameScreen::ChooseStage(choice),
    )))
}

/// The game's stage page for one stage, the game's stage 62 (the second stage of its second
/// rally), with the mod's own words over it, start time, weather and description; its best time
/// and top speed are left out. Its map, length, surface and temperature are the stage's own.
/// `Continue` or `Back` comes to `screen_closed` with the token `STAGE_PAGE_SCREEN`.
fn stage_page_screen() -> Action {
    // `sp_heading` is "The gallery's own rally": a program's page always gives its heading.
    let mut page = StagePage::new(vec![StageRef::new(62, false)], "text:sp_heading");
    // `sp_title` is "A stage page".
    page.title = "text:sp_title".into();
    // 7:45 in the morning, in minutes after midnight.
    page.start = Some(7 * 60 + 45);
    page.weather = "text:sp_weather".into();
    // The page wraps the description into its box. Words given here may have line breaks
    // (`\n`); a language file's words are one line.
    page.note = "text:sp_note".into();
    page.records = false;
    Action::ShowScreen(Box::new(ScreenSpec::new(
        STAGE_PAGE_SCREEN,
        GameScreen::StageDetails(page),
    )))
}

/// The game's stage page turning through three stages (the game's stages 41, 42 and 43, the first
/// three of its first rally, the first driven backwards): with more than one stage, the stage's
/// heading is a button whose arrows turn the page. The line over it is the mod's; everything
/// else shown is the stages' own. `Continue` or `Back` comes to
/// `screen_closed` with the token `STAGE_PAGES_SCREEN`.
fn stage_pages_screen() -> Action {
    // `sps_heading` is "Three stages of the gallery".
    let mut page = StagePage::new(
        vec![
            StageRef::new(41, true),
            StageRef::new(42, false),
            StageRef::new(43, false),
        ],
        "text:sps_heading",
    );
    // `sps_title` is "Stage pages".
    page.title = "text:sps_title".into();
    Action::ShowScreen(Box::new(ScreenSpec::new(
        STAGE_PAGES_SCREEN,
        GameScreen::StageDetails(page),
    )))
}

/// The game's itinerary with the mod's own rally: two service areas (the first named by the mod,
/// the second by the game's own name for a second service area) and three stages, the second
/// marked as the next. Times are times of day in minutes after midnight, lengths in metres.
/// `Continue` or `Back` comes to `screen_closed` with the token `ITINERARY_SCREEN`.
fn itinerary_screen() -> Action {
    let at = |hours: u32, minutes: u32| hours * 60 + minutes;
    let mut itinerary = Itinerary::new(vec![
        ItineraryRow::Service {
            name: "text:it_camp".into(),
            start: at(8, 30),
        },
        ItineraryRow::Stage {
            name: "Quarry run".into(),
            metres: 8_400,
            start: at(9, 0),
        },
        ItineraryRow::Stage {
            name: "Forest loop".into(),
            metres: 12_750,
            start: at(9, 40),
        },
        ItineraryRow::Service {
            name: String::new(),
            start: at(10, 30),
        },
        ItineraryRow::Stage {
            name: "Hill climb".into(),
            metres: 5_200,
            start: at(11, 5),
        },
    ]);
    // `it_title` is "An itinerary", `sp_heading` "The gallery's own rally".
    itinerary.title = "text:it_title".into();
    itinerary.heading = "text:sp_heading".into();
    // "Forest loop", by its place in the rows (from 0).
    itinerary.marked = Some(2);
    Action::ShowScreen(Box::new(ScreenSpec::new(
        ITINERARY_SCREEN,
        GameScreen::Itinerary(itinerary),
    )))
}

/// The drivers of the gallery's own rally, fastest first: name, nationality (the game's number
/// of it, the number of its flag: 0 Great Britain, ...), car (by its id) and time in milliseconds.
const RESULTS_DRIVERS: [(&str, u8, &str, u32); 12] = [
    ("Ada Lindqvist", 12, "game:0", 3_812_440),
    ("Tom Harker", 0, "game:3", 3_829_180),
    ("Ines Marques", 7, "game:5", 3_851_020),
    ("Pekka Rinne", 9, "game:1", 3_866_730),
    ("Mairi Ross", 0, "game:7", 3_874_090),
    ("Luc Perrin", 6, "game:2", 3_903_550),
    ("Karl Brandt", 4, "game:4", 3_918_300),
    ("Sian Pugh", 0, "game:6", 3_940_870),
    ("Owen Daly", 11, "game:8", 3_957_610),
    ("Rosa Vidal", 13, "game:9", 3_982_200),
    ("Jan Novak", 21, "game:3", 4_011_480),
    ("Erik Holm", 12, "game:0", 4_046_920),
];

/// The game's results table with the mod's own rally: twelve drivers with times, the player's
/// row (the eleventh, marked) and two drivers without a time, one retired and one who did not
/// finish. Fifteen rows: the page opens on the second ten, which holds the marked row; the page
/// selector under the table turns to the first. `Continue` or `Back` comes to `screen_closed`
/// with the token `RESULTS_SCREEN`.
fn results_screen() -> Action {
    let mut rows: Vec<ResultRow> = RESULTS_DRIVERS
        .iter()
        .map(|&(name, nation, car, ms)| ResultRow::new(name, nation, car, ResultTime::Time(ms)))
        .collect();
    // The player, marked in the game's colours, between the tenth and the eleventh driver.
    let mut player = ResultRow::new("text:rs_player", 0, "game:2", ResultTime::Time(3_995_010));
    player.marked = true;
    rows.insert(10, player);
    rows.push(ResultRow::new(
        "Nils Berg",
        12,
        "game:1",
        ResultTime::Retired,
    ));
    rows.push(ResultRow::new(
        "Ann Kerr",
        0,
        "game:5",
        ResultTime::NotFinished,
    ));
    // `rs_title` is "Results", `sp_heading` "The gallery's own rally", `rs_line` "After three
    // stages": a program's results table always gives its title and heading.
    let mut table = ResultsTable::new("text:rs_title", "text:sp_heading", rows);
    table.subheading = "text:rs_line".into();
    Action::ShowScreen(Box::new(ScreenSpec::new(
        RESULTS_SCREEN,
        GameScreen::Results(table),
    )))
}

/// The game's results table as the mod's own standings: the gallery's drivers ranked by the
/// mod's points, each with the rally's time, and a points column under the mod's own head in
/// the place of the gaps. The program ranks the rows and gives every figure: the game works
/// out none, and the rows need not be in the order of their times. `Continue` or `Back` comes to
/// `screen_closed` with the token `STANDINGS_SCREEN`.
fn standings_screen() -> Action {
    // The mod's points after three stages: the drivers' places in it are not those of their
    // times.
    const POINTS: [u32; 12] = [31, 34, 22, 25, 18, 20, 12, 15, 8, 10, 4, 6];
    let mut rows: Vec<(u32, ResultRow)> = RESULTS_DRIVERS
        .iter()
        .zip(POINTS)
        .map(|(&(name, nation, car, ms), points)| {
            let mut row = ResultRow::new(name, nation, car, ResultTime::Time(ms));
            row.points = points;
            (points, row)
        })
        .collect();
    let mut player = ResultRow::new("text:rs_player", 0, "game:2", ResultTime::Time(3_995_010));
    player.marked = true;
    player.points = 23;
    rows.push((player.points, player));
    // The most points first.
    rows.sort_by_key(|&(points, _)| std::cmp::Reverse(points));
    // `st_title` is "Standings", `sp_heading` "The gallery's own rally", `rs_line` "After three
    // stages", `pp_points` "Score".
    let mut table = ResultsTable::new(
        "text:st_title",
        "text:sp_heading",
        rows.into_iter().map(|(_, row)| row).collect(),
    );
    table.subheading = "text:rs_line".into();
    table.points_heading = Some("text:pp_points".into());
    Action::ShowScreen(Box::new(ScreenSpec::new(
        STANDINGS_SCREEN,
        GameScreen::Results(table),
    )))
}

/// The game's result page of one driver with the mod's own rally: the player's time and top
/// speed after the gallery's stage. `Continue` or `Back` comes to `screen_closed` with the token
/// `PLAYER_RESULT_SCREEN`.
fn player_result_screen() -> Action {
    // `pr_title` is "Your result", `sp_heading` "The gallery's own rally", `pr_line` "Stage 1/1:
    // the gallery's stage", `rs_player` "You": a program's result page always gives its title and
    // heading.
    let mut result = PlayerResult::new(
        "text:pr_title",
        "text:sp_heading",
        "text:rs_player",
        0,
        "game:2",
    );
    result.subheading = "text:pr_line".into();
    // 3:12.45, and 98.7 miles an hour (shown in the player's units).
    result.time_ms = Some(192_450);
    result.top_speed_tenths_mph = Some(987);
    Action::ShowScreen(Box::new(ScreenSpec::new(
        PLAYER_RESULT_SCREEN,
        GameScreen::PlayerResult(result),
    )))
}

/// The game's banner, the arcade's "level lost" screen, with the mod's own words. `Continue` or
/// `Back` comes to `screen_closed` with the token `BANNER_SCREEN`.
fn banner_screen() -> Action {
    // `bn_text` is "The gallery's banner", `bn_line` "and its second line": the banner's words
    // are required, its second line and its title are not.
    let mut banner = Banner::new("text:bn_text");
    banner.second_line = "text:bn_line".into();
    Action::ShowScreen(Box::new(ScreenSpec::new(
        BANNER_SCREEN,
        GameScreen::Banner(banner),
    )))
}

/// The game's results of the players of one stage with the mod's own rally: three drivers, the
/// third without a time. With `points` the page has a points column headed with the mod's own
/// word (the single rally's page of three or four players); without, it is the time trial's page.
/// `Continue` or `Back` comes to `screen_closed` with the token `PLAYERS_RESULTS_SCREEN`.
fn players_results_screen(points: bool) -> Action {
    // Name, nationality, car, time in milliseconds, top speed in tenths of a mile an hour and
    // points: the program gives every figure, the game works out none.
    let row = |name: &str, nation: u8, car: &str, time: Option<u32>, speed: Option<u32>, score| {
        let mut row = PlayersRow::new(name, nation, car);
        row.time_ms = time;
        row.top_speed_tenths_mph = speed;
        row.points = score;
        row
    };
    let rows = vec![
        row(
            "Ada Lindqvist",
            12,
            "game:0",
            Some(192_450),
            Some(1_012),
            10,
        ),
        row("text:rs_player", 0, "game:2", Some(195_080), Some(987), 8),
        row("Nils Berg", 12, "game:1", None, None, 0),
    ];
    // `pp_title` is "Players", `sp_heading` "The gallery's own rally", `pr_line` "Stage 1/1: the
    // gallery's stage", `pp_points` "Score".
    let mut table = PlayersTable::new("text:pp_title", "text:sp_heading", rows);
    table.subheading = "text:pr_line".into();
    if points {
        table.points_heading = Some("text:pp_points".into());
    }
    Action::ShowScreen(Box::new(ScreenSpec::new(
        PLAYERS_RESULTS_SCREEN,
        GameScreen::PlayersResults(table),
    )))
}

/// The game's best times page with the mod's own list: three times, the player's own marked (in
/// the game's highlight). `Continue` or `Back` comes to `screen_closed` with the token
/// `BEST_TIMES_SCREEN`.
fn best_times_screen() -> Action {
    // Name, nationality, car and time in milliseconds, fastest first: the program keeps its own
    // list, the game keeps none of it.
    let mut own = BestTimeRow::new("text:rs_player", 0, "game:2", 189_310);
    own.marked = true;
    let rows = vec![
        own,
        BestTimeRow::new("Ada Lindqvist", 12, "game:0", 192_450),
        BestTimeRow::new("Nils Berg", 12, "game:1", 201_020),
    ];
    // `bt_title` is "Best times", `sp_heading` "The gallery's own rally", `pr_line` "Stage 1/1:
    // the gallery's stage".
    let mut table = BestTimesTable::new("text:bt_title", "text:sp_heading", rows);
    table.subheading = "text:pr_line".into();
    Action::ShowScreen(Box::new(ScreenSpec::new(
        BEST_TIMES_SCREEN,
        GameScreen::BestTimes(table),
    )))
}

/// The game's best scores page with the mod's own list: four scores, the player's new one marked
/// (in the game's highlight). `Continue` or `Back` comes to `screen_closed` with the token
/// `BEST_SCORES_SCREEN`.
fn best_scores_screen() -> Action {
    // Name, nationality, car and score, the highest first: the program keeps its own list and
    // works out its scores, the game keeps none of it.
    let mut own = BestScoreRow::new("text:rs_player", 0, "game:2", 112);
    own.marked = true;
    let rows = vec![
        BestScoreRow::new("Ada Lindqvist", 12, "game:0", 120),
        own,
        BestScoreRow::new("Tom Harker", 0, "game:3", 98),
        BestScoreRow::new("Nils Berg", 12, "game:1", 64),
    ];
    // `bs_title` is "Best scores", `sp_heading` "The gallery's own rally", `bs_line` "All
    // classes".
    let mut table = BestScoresTable::new("text:bs_title", "text:sp_heading", rows);
    table.subheading = "text:bs_line".into();
    Action::ShowScreen(Box::new(ScreenSpec::new(
        BEST_SCORES_SCREEN,
        GameScreen::BestScores(table),
    )))
}

/// The gallery's own race, for its review: the game's stage 41 as a time trial, in the game's
/// car 4. The player comes back to page 5 after it.
fn gallery_race() -> Action {
    let course = CourseRef::Stage(StageRef::new(41, false));
    let race = StartSpec::new(Mode::TimeTrial, course, PlayerSpec::new("game:4"));
    Action::StartRace(Box::new(race))
}

/// The game's review menu with the mod's title and items: "drive it again" first when `next`
/// (else no such item), then the game's replay and options items, then "back to the gallery".
/// The replay items act on the gallery's own race ("Drive a stage") when it was the last race
/// driven. The item taken comes to `screen_closed` with the token `REVIEW_SCREEN`: `Continue`
/// for the next item, `Leave` for the last, `Back` for Escape.
fn review_screen(next: bool) -> Action {
    // `rv_title` is "The gallery's review", `rv_leave` "Back to the gallery", `rv_next` "Drive
    // it again".
    let mut review = Review::new("text:rv_title", "text:rv_leave");
    if next {
        review.next = Some("text:rv_next".into());
    }
    Action::ShowScreen(Box::new(ScreenSpec::new(
        REVIEW_SCREEN,
        GameScreen::Review(review),
    )))
}

/// The game's own best times of its stage 41 (the time trial's, driven forwards), read with a
/// query and shown on the best times page, as the information menu's best times show them. The
/// game's times are in hundredths of a second, the page's in milliseconds. A row whose car is not
/// in force (its id is empty) is left out: the page draws each row's car. When the game cannot
/// tell them, a message says why. `Continue` or `Back` comes to `screen_closed` with the token
/// `STAGE_TIMES_SCREEN`.
fn stage_times_screen() -> Action {
    let message = |text: String| Action::ShowMessage {
        text,
        kind: MessageKind::Info,
    };
    let stage = StageRef::new(TIMES_STAGE, false);
    // A stage's best times are rows of `Topic::Records`, asked for by the stage and the list.
    let times = match guest::query::<RecordRow>(&QueryArgs::stage_times(stage, true), QUERY_ROOM) {
        Ok(times) => times,
        Err(e) => return message(format!("The stage's best times cannot be read: {e}")),
    };
    // The stage's name, for the line over the list: the record of the stage whose number it is.
    let name = guest::query::<StageRecord>(&QueryArgs::none(), QUERY_ROOM)
        .ok()
        .and_then(|stages| stages.into_iter().find(|s| s.place == TIMES_STAGE))
        .map(|s| s.name)
        .unwrap_or_else(|| format!("Stage {TIMES_STAGE}"));
    let rows: Vec<BestTimeRow> = times
        .into_iter()
        .filter(|row| !row.car.is_empty())
        .filter_map(|row| {
            // A nationality is a flag's number, 0 to 39.
            let nation = u8::try_from(row.nation).ok()?;
            let mut time = BestTimeRow::new(row.name, nation, row.car, row.figure * 10);
            time.marked = row.own;
            Some(time)
        })
        .collect();
    if rows.is_empty() {
        return message("The stage has no best times to show.".to_owned());
    }
    // `stt_title` is "The game's best times", `stt_line` "Time trial".
    let mut table = BestTimesTable::new("text:stt_title", name, rows);
    table.subheading = "text:stt_line".into();
    Action::ShowScreen(Box::new(ScreenSpec::new(
        STAGE_TIMES_SCREEN,
        GameScreen::BestTimes(table),
    )))
}

/// The handler of `Event::ScreenClosed`: a game screen the program showed was closed. The
/// program keeps how, for the line "Last answer" of page 5. `Action::Nothing` takes the player
/// back to page 5, which the game builds again.
fn screen_closed(closed: ScreenClosedIn) -> Result<Action, Failure> {
    // The review's next item drives the gallery's stage again.
    if (closed.token, closed.answer) == (REVIEW_SCREEN, ScreenAnswer::Continue) {
        LAST_ANSWER.set("text:answer_continue".to_owned());
        return Ok(gallery_race());
    }
    let words = match (closed.token, closed.answer) {
        // The question gives a yes or a no; Escape on any screen gives `Back`.
        (QUESTION_SCREEN, ScreenAnswer::Yes) => "text:answer_yes".to_owned(),
        (QUESTION_SCREEN, ScreenAnswer::No) => "text:answer_no".to_owned(),
        // The picture, the stage pages, the itinerary and the result pages and the banner give
        // `Continue` when the player goes on with Enter.
        (
            PICTURE_SCREEN
            | STAGE_PAGE_SCREEN
            | STAGE_PAGES_SCREEN
            | ITINERARY_SCREEN
            | RESULTS_SCREEN
            | PLAYER_RESULT_SCREEN
            | BANNER_SCREEN
            | PLAYERS_RESULTS_SCREEN
            | BEST_TIMES_SCREEN
            | STANDINGS_SCREEN
            | BEST_SCORES_SCREEN
            | STAGE_TIMES_SCREEN,
            ScreenAnswer::Continue,
        ) => "text:answer_continue".to_owned(),
        // The choices give what the player took.
        (PLAYERS_SCREEN, ScreenAnswer::Count(players)) => format!("{players} players"),
        (RING_SCREEN, ScreenAnswer::Index(item)) => {
            format!("item {} of the ring", item + 1)
        }
        (STAGE_SCREEN, ScreenAnswer::Stage(stage)) => format!(
            "stage {}, {}",
            stage.place,
            if stage.backwards {
                "backwards"
            } else {
                "forwards"
            }
        ),
        // The review's way out.
        (REVIEW_SCREEN, ScreenAnswer::Leave) => "text:answer_leave".to_owned(),
        (_, ScreenAnswer::Back) => "text:answer_back".to_owned(),
        // A later version of the game may add answers: this program has no words for them.
        _ => "text:answer_other".to_owned(),
    };
    LAST_ANSWER.set(words);
    Ok(Action::Nothing)
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
