//! The pages of a program: screens of the program's own, shown in the game's menus.
//!
//! A **page** ([glossary](crate::docs::glossary#page)) is a title and a list of
//! [**widgets**](crate::docs::glossary#widget): texts, buttons, switches, numbers, lists, tables,
//! pictures. The program says what is on the page. It does not say where: no pixels, no
//! positions. The game lays the widgets out as rows in its own menu style, one under the other
//! from the top, and shows the mod's name in the page's frame, so that a page of a mod cannot
//! pass for a page of the game. A page of more than
//! [`PAGE_ROWS_PER_SCREEN`](crate::limits::PAGE_ROWS_PER_SCREEN) rows has several screens,
//! turned by a button of the page.
//!
//! # How a page lives
//!
//! 1. The program opens a page with the verb [`Action::OpenPage`], giving the page's number (a
//!    number of its own choice). It does that as the answer to a pick of its
//!    menu entry ([`Event::MenuPick`]), to a widget of another page ([`Event::PageEvent`]), or
//!    to the end of a race.
//! 2. The game asks the program for the page: [`Event::PageBuild`], with a [`PageBuildIn`]. The
//!    program answers with a [`Page`]. The game asks again each time it shows the page: after
//!    every change the player makes, after a race, and when the player comes back to it from
//!    another page. The program should build the page from what it remembers; the game keeps
//!    nothing of the page between two builds.
//! 3. The player works a widget. The game tells the program: [`Event::PageEvent`], with a
//!    [`PageEventIn`] (the page's number, the widget's token and what the widget is now, a
//!    [`PageValue`]). The program answers with an [`Action`]: most often
//!    [`Action::Nothing`], and the game then builds the page again, now with what the program
//!    changed.
//! 4. The player leaves with Esc, or the program answers [`Action::ClosePage`]. The game
//!    shows the page below, or leaves the program's pages when this was the first one. A program
//!    is not told when the player leaves with Esc.
//!
//! Up to [`MAX_OPEN_PAGES`](crate::limits::MAX_OPEN_PAGES) pages are open one over the other. A
//! program that opens a page already open goes back to it and closes those opened after it.
//!
//! # Tokens
//!
//! A widget the player can work carries a **token**
//! ([glossary](crate::docs::glossary#token)): a number the program chooses
//! and the game gives back unchanged in [`PageEventIn::token`]. A program tells its widgets
//! apart by their tokens. The tokens of the widgets of one page are all different: a page that
//! gives two widgets the same token is refused. The rows of a [`Widget::List`] and of a
//! [`Widget::Table`] have a token each too.
//!
//! # Texts
//!
//! A title, a label or any other text of a page may be written `text:<key>` instead of in
//! words: the game then shows the words that the mod's language files give for `<key>` in the
//! player's language. A key the files do not have refuses the page. The limit on a text's
//! length ([`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS)) counts the characters of what
//! the program wrote, the key included, and not the words the key becomes; the game cuts words
//! that do not fit their row.
//!
//! # What the game refuses
//!
//! The game checks every page a program returns. A page that breaks a rule written on this
//! module's items is refused: the program is stopped, and the player is told why (see
//! [When a handler fails](crate::event::Event#when-a-handler-fails)). The page is not shown. A
//! check that is not written here does not exist: the game never repairs a page, it refuses it.
//!
//! # A whole example
//!
//! This program adds the entry "Setup" to the rally modes menu. Picking it opens page 1, which
//! has a switch, a number and a button. The program remembers the two settings in its own
//! memory and writes them into the page each time the game asks for it.
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::action::Action;
//! use rc2k_program::guest::Failure;
//! use rc2k_program::handlers::Handlers;
//! use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
//! use rc2k_program::page::{Page, PageBuildIn, PageEventIn, PageValue, Widget};
//! use rc2k_program::registration::InitIn;
//! use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
//!
//! /// This program's number for its only page.
//! const SETUP_PAGE: u32 = 1;
//! /// This program's numbers for the widgets of that page.
//! const HEADLIGHTS_SWITCH: u32 = 1;
//! const GRIP_NUMBER: u32 = 2;
//! const BACK_BUTTON: u32 = 3;
//!
//! /// What the player has set. The game keeps none of it: the program does.
//! static HEADLIGHTS: AtomicBool = AtomicBool::new(false);
//! static GRIP_PERCENT: AtomicI32 = AtomicI32::new(100);
//!
//! fn init(_game: InitIn) -> Result<Handlers, Failure> {
//!     let mut handlers = Handlers::new();
//!     // "Call `rally_modes_entries` each time the rally modes menu opens."
//!     handlers.menu_entries(Place::RallyModes, rally_modes_entries);
//!     // "Call `entry_picked` when the player picks one of my entries."
//!     handlers.menu_pick(entry_picked);
//!     // "Call `build_page` each time one of my pages is shown."
//!     handlers.page_build(build_page);
//!     // "Call `widget_worked` when the player works a widget of one of my pages."
//!     handlers.page_event(widget_worked);
//!     Ok(handlers)
//! }
//!
//! /// The handler of `Event::MenuEntries`: the entry "Setup".
//! fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
//!     let mut answer = EntriesOut::new();
//!     answer.add.push(Entry::new("setup", "Setup"));
//!     Ok(answer)
//! }
//!
//! /// The handler of `Event::MenuPick`: the entry opens the page.
//! fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
//!     Ok(Action::OpenPage(SETUP_PAGE))
//! }
//!
//! /// The handler of `Event::PageBuild`: the page, from what the program remembers.
//! fn build_page(asked: PageBuildIn) -> Result<Page, Failure> {
//!     if asked.page != SETUP_PAGE {
//!         return Err(Failure(format!("this program has no page {}", asked.page)));
//!     }
//!     let widgets = vec![
//!         Widget::Toggle {
//!             token: HEADLIGHTS_SWITCH,
//!             label: "Headlights".into(),
//!             on: HEADLIGHTS.load(Ordering::Relaxed),
//!         },
//!         // From 50 to 150, in steps of 5, with no decimals: the player sees "100".
//!         Widget::Number {
//!             token: GRIP_NUMBER,
//!             label: "Grip in percent".into(),
//!             min: 50,
//!             max: 150,
//!             step: 5,
//!             value: GRIP_PERCENT.load(Ordering::Relaxed),
//!             decimals: 0,
//!         },
//!         Widget::Button {
//!             token: BACK_BUTTON,
//!             label: "Back".into(),
//!         },
//!     ];
//!     Ok(Page::new("Setup", widgets))
//! }
//!
//! /// The handler of `Event::PageEvent`: what each widget does.
//! fn widget_worked(worked: PageEventIn) -> Result<Action, Failure> {
//!     match (worked.token, worked.value) {
//!         // The switch: the value is the state it has now.
//!         (HEADLIGHTS_SWITCH, PageValue::Bool(on)) => HEADLIGHTS.store(on, Ordering::Relaxed),
//!         // The number: the value is the figure it has now.
//!         (GRIP_NUMBER, PageValue::Int(percent)) => GRIP_PERCENT.store(percent, Ordering::Relaxed),
//!         (BACK_BUTTON, _) => return Ok(Action::ClosePage),
//!         _ => {}
//!     }
//!     // The game builds the page again, with the new settings.
//!     Ok(Action::Nothing)
//! }
//!
//! rc2k_program::interface_program!(init);
//! # }
//! ```
//!
//! The picker of the game's own car choice screen is in [`crate::picker`].
//!
//! [`Event::MenuPick`]: crate::event::Event::MenuPick
//! [`Event::PageBuild`]: crate::event::Event::PageBuild
//! [`Event::PageEvent`]: crate::event::Event::PageEvent
//! [`Action`]: crate::action::Action
//! [`Action::OpenPage`]: crate::action::Action::OpenPage
//! [`Action::ClosePage`]: crate::action::Action::ClosePage
//! [`Action::Nothing`]: crate::action::Action::Nothing

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// A row of a [`Widget::List`]: a label on the left, a value on the right, and a token.
///
/// The player moves to the row and presses Enter; the program is then told
/// ([`PageValue::Index`]: the row's place in its list, from 0). Build one with [`ListItem::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ListItem {
    /// The words on the left of the row: 1 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS)
    /// characters, on one line. Never empty (an empty label refuses the page).
    pub label: String,
    /// The words on the right of the row: 0 to
    /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters. Empty: nothing on the right.
    pub value: String,
    /// Whether the player can pick the row. `false`: the row is drawn grey, the moves up and down
    /// pass it by, and nothing is told to the program for it.
    pub enabled: bool,
    /// What the game gives back in [`PageEventIn::token`] when the player picks the row.
    /// The tokens of one list's rows are all different (two rows with the same token
    /// refuse the page). The game does not compare them with the tokens of other widgets, but
    /// the program should keep them all different too: a [`Widget::State`] names a token and
    /// then acts on every row that has it.
    pub token: u32,
}

impl ListItem {
    /// A row with the words `label`, that the player can pick, with no value on its right.
    /// `token` is what the game gives back when the player picks the row. Set the fields to
    /// change the rest.
    pub fn new(label: impl Into<String>, token: u32) -> ListItem {
        ListItem {
            label: label.into(),
            value: String::new(),
            enabled: true,
            token,
        }
    }
}

/// A widget of a [`Page`]: one thing the page shows, or one thing the player can work.
///
/// The game shows the widgets in the order of the page, from the top of the screen down. Most
/// widgets take one row of the screen. A widget that takes no row ([`Widget::State`],
/// [`Widget::Divider`], [`Widget::Backdrop`], [`Widget::Layout`]) changes how the others are
/// shown.
///
/// What the player can do with each widget, and what [`Event::PageEvent`](crate::event::Event::PageEvent)
/// then carries ([`PageEventIn::value`]), is written on each variant. In short:
///
/// | Widget | The player | The program is told |
/// | --- | --- | --- |
/// | [`Widget::Button`] | Enter | [`PageValue::None`] |
/// | a row of [`Widget::List`] or [`Widget::Table`] | Enter | [`PageValue::Index`] |
/// | [`Widget::Toggle`] | Enter, left, right | [`PageValue::Bool`] |
/// | [`Widget::Choice`], [`Widget::Carousel`] | Enter, left, right | [`PageValue::Index`] |
/// | [`Widget::Number`], [`Widget::Slider`] | left, right (Enter on a number) | [`PageValue::Int`] |
/// | [`Widget::Entry`] | Enter, typing, Enter | [`PageValue::Text`] |
/// | [`Widget::Ask`] | Enter, then the answer | [`PageValue::Bool`] |
///
/// A page has at most [`MAX_PAGE_WIDGETS`](crate::limits::MAX_PAGE_WIDGETS) widgets. All its
/// texts together are at most [`MAX_PAGE_TEXT_CHARS`](crate::limits::MAX_PAGE_TEXT_CHARS) characters.
/// The rows of all its lists and tables together are at most
/// [`MAX_LIST_ITEMS`](crate::limits::MAX_LIST_ITEMS). A page over any of these is refused
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
///
/// Unless a variant says otherwise, every text of a widget is one line of
/// 1 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters: no new line, no control
/// character. A text that is too long for its place on the screen is cut.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Widget {
    /// A paragraph of plain text, not worked by the player.
    ///
    /// 1 to [`MAX_PAGE_TEXT_CHARS`](crate::limits::MAX_PAGE_TEXT_CHARS) characters. A new line
    /// (`\n`) is allowed. The game breaks the text into lines to fit the screen, one row each.
    Text(String),
    /// Rows of a list: each row has a label, a value and a token, and the player picks one.
    ///
    /// The list may be empty (it then shows nothing). All the rows of all the lists and tables
    /// of the page together are at most [`MAX_LIST_ITEMS`](crate::limits::MAX_LIST_ITEMS).
    /// Enter on a row the player can pick tells the program [`PageValue::Index`]: the row's
    /// place in this list, from 0, with the row's token.
    List(Vec<ListItem>),
    /// One of a few options: the player steps from one to the next.
    ///
    /// With a `label`, the row shows the label on the left and the chosen option on the right
    /// (for example `Gearbox` and `Manual`). With an empty `label`, the row shows the chosen
    /// option on the left and its place on the right (`Manual` and `2/3`).
    ///
    /// Enter steps to the next option, from the last round to the first. Left and right step
    /// back and on, round the ends. The program is told [`PageValue::Index`]: the place of the
    /// option now chosen, from 0.
    Choice {
        /// What the game gives back in [`PageEventIn::token`]. Different from every other
        /// widget's token on the page.
        token: u32,
        /// The setting's name, shown on the left. May be empty (see above).
        label: String,
        /// The options, 1 to [`MAX_CHOICE_OPTIONS`](crate::limits::MAX_CHOICE_OPTIONS) of them,
        /// each 1 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters.
        options: Vec<String>,
        /// The place of the option shown, from 0. It must be less than the number of options.
        selected: u32,
    },
    /// A switch: on or off.
    ///
    /// The row shows the label on the left and the game's own word for on or off on the right
    /// (or a tick or a cross, see [`Widget::State`]). Enter, left and right turn the switch.
    /// The program is told [`PageValue::Bool`]: the state it has now (the opposite of what the
    /// page showed).
    Toggle {
        /// What the game gives back in [`PageEventIn::token`]. Different from every other
        /// widget's token on the page.
        token: u32,
        /// The switch's name, shown on the left: 1 to
        /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters.
        label: String,
        /// The state the page shows.
        on: bool,
    },
    /// A whole number in a range, shown with `decimals` decimals.
    ///
    /// `min`, `max`, `step` and `value` are whole counts of the least unit shown, so that no
    /// float crosses to the game: a length of 12.50 metres with 2 decimals is `1250`, and a step
    /// of a tenth of a metre is `10`.
    ///
    /// The row shows the label on the left and the value on the right. Left and right move the
    /// value down and up by `step`; it stops at `min` and at `max` (at an end, a key that
    /// would pass it tells the program nothing). Enter moves it up by `step`, and from `max`
    /// round to `min`. The program is told [`PageValue::Int`]: the value now, in the same unit
    /// as `value`.
    Number {
        /// What the game gives back in [`PageEventIn::token`]. Different from every other
        /// widget's token on the page.
        token: u32,
        /// The number's name, shown on the left: 1 to
        /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters.
        label: String,
        /// The least value, in the least unit shown. At most `max`.
        min: i32,
        /// The greatest value, in the least unit shown. At least `min`.
        max: i32,
        /// How much a key moves the value, in the least unit shown. More than 0.
        step: i32,
        /// The value the page shows. From `min` to `max`.
        value: i32,
        /// How many decimals the game shows: 0 to [`MAX_NUMBER_DECIMALS`].
        decimals: u8,
    },
    /// A button: the player presses Enter and the program is told ([`PageValue::None`]).
    Button {
        /// What the game gives back in [`PageEventIn::token`]. Different from every other
        /// widget's token on the page.
        token: u32,
        /// The words on the button: 1 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS)
        /// characters.
        label: String,
    },
    /// A line in two columns, a label and a value, that the player cannot change. It has no
    /// token and is never told.
    Fact {
        /// The words on the left: 1 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS)
        /// characters.
        label: String,
        /// The words on the right: 0 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS)
        /// characters. May be empty.
        value: String,
    },
    /// A line in the game's heading style, over the rows that follow. 1 to
    /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters.
    ///
    /// When a page has several screens, the heading that begins a screen's rows is also the
    /// name of that screen on the page's selector.
    Heading(String),
    /// A bar that is filled to `value` of `max`, with the label on its left. The player cannot
    /// change it, and it has no token.
    Gauge {
        /// The words on the left: 1 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS)
        /// characters.
        label: String,
        /// How full the bar is, in the same unit as `max`. From 0 to `max`.
        value: i32,
        /// The value at which the bar is full. More than 0.
        max: i32,
    },
    /// Rows of cells under column heads.
    ///
    /// A table has 1 to [`MAX_TABLE_COLUMNS`] columns, and every row has one cell for each
    /// column. The head is a row of its own, drawn in the heading style, that is never picked.
    /// A row with a token (not 0) can be picked: Enter tells the program [`PageValue::Index`]:
    /// the row's place in `rows`, from 0, with the row's token. A row with token 0 is only shown.
    /// A row marked `highlight` is drawn in the game's own-row colour.
    ///
    /// The rows of a table count with the rows of the lists against
    /// [`MAX_LIST_ITEMS`](crate::limits::MAX_LIST_ITEMS). The table is kept whole on one screen
    /// when it fits on one: if a screen's end would cut it, it starts the next screen.
    Table {
        /// The columns, left to right.
        columns: Vec<Column>,
        /// The rows, top to bottom. Each has as many cells as `columns`. May be empty (only the
        /// head is shown).
        rows: Vec<TableRow>,
    },
    /// How the widget, the list item or the table row with `token` is shown. It is not a row
    /// itself, and the player cannot work it.
    ///
    /// The token must be one that a button, a list row, a table row or another widget of the page
    /// has (not 0), and a token has at most one `State`. A `State` for a token that no row has
    /// refuses the page. For a [`Widget::Carousel`] it acts on its first row.
    State {
        /// The token of the row to change: not 0.
        token: u32,
        /// `false`: the row is drawn grey, the moves up and down pass it by, and the player's
        /// keys on it tell the program nothing. `true`: nothing changes (a list row that was
        /// given `enabled: false` stays switched off).
        enabled: bool,
        /// `true`: the row is drawn in the colour of the player's own row. It has no effect on a
        /// table's row: set [`TableRow::highlight`] there.
        highlight: bool,
        /// `true`: a [`Widget::Toggle`] shows the game's tick (on) or cross (off) instead of
        /// words. No effect on another widget.
        tick: bool,
        /// A line shown under the rows while the row is the one the player is on: 0 to
        /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters. Empty: none.
        help: String,
        /// The tooltip the editor's panel shows while the pointer rests on the row's control (a
        /// button, switch, number, slider, entry, choice, question or list row): 0 to
        /// [`MAX_TIP_CHARS`](crate::limits::MAX_TIP_CHARS) characters, one paragraph. Empty: none.
        /// The game's own screens have no pointer and ignore it.
        tip: String,
    },
    /// A whole number in a range shown as a bar with a marker, as the game's setup bars are, and
    /// the number beside it.
    ///
    /// Left and right move the value down and up by `step`; it stops at `min` and at `max` (at an
    /// end, a key that would pass it tells the program nothing). Enter does nothing. The
    /// program is told [`PageValue::Int`]: the value now. The number is shown as it is, with no
    /// decimals.
    Slider {
        /// What the game gives back in [`PageEventIn::token`]. Different from every other
        /// widget's token on the page.
        token: u32,
        /// The slider's name, shown on the left: 1 to
        /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters.
        label: String,
        /// The value at the left end of the bar. Less than `max`.
        min: i32,
        /// The value at the right end of the bar. More than `min`.
        max: i32,
        /// How much a key moves the value. More than 0.
        step: i32,
        /// The value the page shows. From `min` to `max`.
        value: i32,
    },
    /// A text the player types, as the game's name fields take one.
    ///
    /// The row shows the label on the left and the text on the right. Enter starts the typing,
    /// with the text as it is: the player adds characters, Backspace takes one off, Delete clears
    /// all. Enter ends the typing and tells the program [`PageValue::Text`]: the whole text, even
    /// when it did not change. Esc gives the typing up and tells the program nothing. The
    /// player can type the characters of the game's own character set (Windows-1252), up to `max`
    /// of them.
    Entry {
        /// What the game gives back in [`PageEventIn::token`]. Different from every other
        /// widget's token on the page.
        token: u32,
        /// The entry's name, shown on the left: 1 to
        /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters.
        label: String,
        /// The text the page shows and the typing starts from: 0 to `max` characters. May be
        /// empty.
        text: String,
        /// The most characters the player can type: 1 to [`MAX_ENTRY_CHARS`].
        max: u8,
    },
    /// A row that asks a yes or no question when the player picks it.
    ///
    /// The row shows the label on the left. Enter opens a box over the page with the question
    /// and the buttons yes and no, as the game asks its own questions; the answer starts on no.
    /// The arrow keys turn the answer, Enter takes the answer shown, the game's keys for yes and
    /// for no answer at once, and Esc answers no. The program is told [`PageValue::Bool`]: `true`
    /// for yes, `false` for no. Nothing is told while the question is open.
    Ask {
        /// What the game gives back in [`PageEventIn::token`]. Different from every other
        /// widget's token on the page.
        token: u32,
        /// The row's words, shown on the left: 1 to
        /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters.
        label: String,
        /// The question in the box: 1 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS)
        /// characters.
        question: String,
    },
    /// A picture laid over `rows` rows of the page, at the left, as large as the rows allow in
    /// the picture's own proportions. The player cannot work it.
    ///
    /// A page has at most [`MAX_PICTURES`] pictures and carousels together, and only on a page
    /// whose layout is [`PageLayout::List`] (a page with another layout and a picture is
    /// refused). The game reads the picture each time the page is opened. A picture it cannot
    /// read stops the program, with the reason ([`PictureSource`] says what is read).
    Picture {
        /// Where the picture comes from. [`PictureSource::Car`] is for a [`Widget::Carousel`]
        /// only: a page with it here is refused.
        source: PictureSource,
        /// How many rows of the page the picture covers, [`MIN_PICTURE_ROWS`] to
        /// [`MAX_PICTURE_ROWS`]. That many rows are taken, blank.
        rows: u8,
    },
    /// Ends the page's header. The widgets before it are shown on every screen of a page that is
    /// too long for one screen, and the rest are shared among the screens. It shows nothing
    /// itself and takes no row.
    ///
    /// A page has at most one. When the header is so tall that it leaves a screen fewer than
    /// [`MIN_PAGE_BODY_ROWS`](crate::limits::MIN_PAGE_BODY_ROWS) rows for the rest, the game
    /// shows no header: every widget is shared among the screens.
    Divider,
    /// One of the game's see-through backdrops behind the page's text. A page has at most one;
    /// it shows nothing else and takes no row.
    Backdrop(Backdrop),
    /// How the page's rows are laid on the screen. A page has at most one; it shows nothing
    /// itself and takes no row. A page without one has [`PageLayout::List`].
    Layout(PageLayout),
    /// A choice among pictures: the picture of the chosen item is laid over `rows` rows of the
    /// page, as a [`Widget::Picture`] is, and its caption is on the caption button at the foot
    /// of the screen while the player is on the carousel.
    ///
    /// Enter, left and right turn to the item after or before, round the ends, and the
    /// program is told [`PageValue::Index`]: the place of the item now chosen, from 0. A
    /// [`PictureSource::Car`] item shows the car's 3D model, turning on the ring of the game's
    /// car choice, instead of a picture.
    ///
    /// A carousel counts as one of the page's [`MAX_PICTURES`] pictures, and has the same layout
    /// rule as a [`Widget::Picture`]. The game reads every item's picture when the page opens.
    Carousel {
        /// What the game gives back in [`PageEventIn::token`]. Different from every other
        /// widget's token on the page.
        token: u32,
        /// The items, 1 to [`MAX_CAROUSEL_ITEMS`] of them.
        items: Vec<CarouselItem>,
        /// The place of the item shown, from 0. It must be less than the number of items.
        selected: u32,
        /// How many rows of the page the picture covers, [`MIN_PICTURE_ROWS`] to
        /// [`MAX_PICTURE_ROWS`].
        rows: u8,
    },
}

/// An item of a [`Widget::Carousel`]: the words on the caption button and the picture shown.
/// Build one with [`CarouselItem::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarouselItem {
    /// The words on the caption button while this item is shown: 1 to
    /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters.
    pub caption: String,
    /// The picture the item shows.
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

/// How a page's rows are laid out on the screen ([`Widget::Layout`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PageLayout {
    /// One list down the screen, as the mods' own list screen has it. The default. The only
    /// layout a page with a [`Widget::Picture`] or a [`Widget::Carousel`] may have.
    #[default]
    List,
    /// As the game's results and standings pages set their rows: closer rows lower on the
    /// screen, a table's columns from the left margin to the right. The see-through panel of the
    /// game's results is behind it, unless the page names a [`Backdrop`].
    Results,
    /// As the game's two-column pages: the screen's rows in two columns side by side, the
    /// first half down the left column and the rest down the right, under a rule each. The
    /// two-column frame is behind them, unless the page names a [`Backdrop`].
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

/// The see-through backdrops of the game's own pages that a page may have
/// ([`Widget::Backdrop`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Backdrop {
    /// The whole page in see-through blue but for the middle of the bottom bar, as the service
    /// area's and the results' pages have it.
    Panel,
    /// The frame of the two-column pages: a top bar, two side bars, a bottom bar and a rule
    /// down the middle.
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

/// Where the picture of a [`Widget::Picture`] or of a [`CarouselItem`] comes from.
///
/// The game reads and decodes the picture when the page is opened. A picture it cannot read
/// (the file is not there, is not a PNG, or is wider or taller than
/// [`MAX_MENU_PICTURE_SIDE`](crate::limits::MAX_MENU_PICTURE_SIDE) pixels, or larger than
/// [`MAX_MENU_PICTURE_FILE_BYTES`](crate::limits::MAX_MENU_PICTURE_FILE_BYTES) bytes) stops the program with the reason ([When a handler fails](crate::event::Event#when-a-handler-fails)).
/// A picture is shown in its own proportions: scaled down or up to the rows it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PictureSource {
    /// A PNG file of the mod's own `programs/` folder, by its path from the mod's folder
    /// (`programs/car.png`). The path begins `programs/` and ends `.png` (in any case of
    /// letters); another path refuses the page. The picture's own transparency is kept.
    Own(String),
    /// A picture of the game's own car slideshow.
    Slide {
        /// The car's place in the slideshow: 0 to [`MAX_SLIDE_CAR`]. These are the game's own
        /// 24 cars, in the order of the slideshow, not the car numbers of [`PictureSource::Car`].
        car: u8,
        /// Which of the car's pictures: 1 to [`MAX_SLIDE_NUMBER`]. A number the car has no
        /// picture for stops the program when the page opens.
        number: u8,
    },
    /// The picture the game's stage page lays for a stage: its route on the map.
    Stage {
        /// The stage's place as the stage records give it: a stage of the game by its course
        /// number, a stage of a mod from
        /// [`FIRST_MOD_STAGE_PLACE`](crate::limits::FIRST_MOD_STAGE_PLACE) (one of the next
        /// [`MOD_STAGE_PLACES`](crate::limits::MOD_STAGE_PLACES)). A place that is neither refuses
        /// the page; a mod's stage that is not in force stops the program when the page opens.
        place: u32,
        /// `true`: the game's map of the country is under the route, which is the whole
        /// picture the stage page shows. `false`: only the route is drawn.
        country: bool,
    },
    /// A car of the game's, by its number: 0 to 255, though only the cars in force exist (the
    /// game's cars 0 to 33, then the cars the mods in force add). For a [`Widget::Carousel`]
    /// item only: the item is the car's 3D model, turning on the ring as the car choice's cars
    /// do. A car that is not in force stops the program.
    Car(u8),
}

impl PictureSource {
    /// Adds the source to a record: its kind, then what names the picture.
    pub(crate) fn write(&self, out: &mut Out) {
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

    pub(crate) fn read(f: &mut Fields<'_>) -> Option<PictureSource> {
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

/// The fewest rows a picture or a carousel covers: 2. A page with a picture over fewer rows is
/// refused ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MIN_PICTURE_ROWS: u8 = 2;
/// The most rows a picture or a carousel covers: 8. A page with a picture over more rows is
/// refused ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_PICTURE_ROWS: u8 = 8;
/// The most pictures a page holds: 2. A carousel counts as one. A page with more is refused
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_PICTURES: usize = 2;
/// The most items a [`Widget::Carousel`] has: 12. A carousel with more is refused
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_CAROUSEL_ITEMS: usize = 12;

/// The three letters the file names of each car's slideshow pictures begin with, by car.
const SLIDE_CARS: [&str; 24] = [
    "mgn", "vxa", "stc", "hyc", "sbi", "pgo", "mxp", "mtl", "vwg", "nsa", "ptw", "cts", "hnc",
    "nsm", "pgt", "frt", "sdo", "sti", "sdf", "ptc", "fmx", "fpm", "osc", "rcl",
];

/// The game's file of slideshow picture `number` of car `car`, as a program's files are keyed
/// (`files/g/slides/ctssl01.png`). `None` for a `car` past [`MAX_SLIDE_CAR`] or a `number` not
/// from 1 to [`MAX_SLIDE_NUMBER`].
pub fn slide_file(car: u8, number: u8) -> Option<String> {
    let letters = SLIDE_CARS.get(usize::from(car))?;
    (1..=MAX_SLIDE_NUMBER)
        .contains(&number)
        .then(|| format!("files/g/slides/{letters}sl{number:02}.png"))
}

/// The last car of the game's slideshow: 23. A [`PictureSource::Slide`] with a car past it
/// refuses the page ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SLIDE_CAR: u8 = SLIDE_CARS.len() as u8 - 1;
/// The greatest picture number of a car in the slideshow: 99. A [`PictureSource::Slide`] with a
/// number past it, or 0, refuses the page.
pub const MAX_SLIDE_NUMBER: u8 = 99;

/// What the cells of a table column hold ([`Column::kind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ColumnKind {
    /// Words: 0 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters, on one line.
    Text,
    /// A nationality's flag. The cell is the flag's number in decimal digits, 0 to [`MAX_FLAG`]
    /// (`"7"`), and the game draws the flag as its own tables draw it. Another cell refuses the
    /// page. The head of the column is words as in any column.
    Flag,
    /// A car's picture. The cell is the car's number in decimal digits, 0 to [`MAX_CAR_NUMBER`]
    /// (`"4"`): the game's cars 0 to 33, then the cars the mods in force add. The game draws the
    /// small picture a mod's car gave for results rows, or else a picture of the car's model.
    /// A cell that is no number refuses the page; a number of a car that is not in force stops
    /// the program when the page is shown. The head of the column is words as in any column.
    Car,
    /// Figures of a time or a speed. The cell is the figures, 1 to [`MAX_FIGURES`] characters
    /// out of [`FIGURE_CHARS`], then, after a space, a unit (`"1:02.31"`, `"143 km/h"`). Another
    /// cell refuses the page. The cells end at the right edge of the column, whatever
    /// [`Column::right`] says, in the font of the table's other cells, so that the figures of
    /// every row line up.
    Figures,
}

impl ColumnKind {
    #[doc(hidden)]
    pub fn code(self) -> u8 {
        match self {
            ColumnKind::Text => 0,
            ColumnKind::Flag => 1,
            ColumnKind::Car => 2,
            ColumnKind::Figures => 3,
        }
    }

    #[doc(hidden)]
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

/// The colour the texts of a table column are drawn in ([`Column::colour`]). A highlighted row
/// is drawn in the own-row colour whatever its columns say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ColumnColour {
    /// The tables' usual text. The default.
    #[default]
    Plain,
    /// The colour of the player's own row.
    Own,
    /// The grey of a row that cannot be used.
    Grey,
}

impl ColumnColour {
    #[doc(hidden)]
    pub fn code(self) -> u8 {
        match self {
            ColumnColour::Plain => 0,
            ColumnColour::Own => 1,
            ColumnColour::Grey => 2,
        }
    }

    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<ColumnColour> {
        Some(match code {
            0 => ColumnColour::Plain,
            1 => ColumnColour::Own,
            2 => ColumnColour::Grey,
            _ => return None,
        })
    }
}

/// The last flag number a [`ColumnKind::Flag`] cell may name: 39. A cell past it refuses the
/// page ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_FLAG: u32 = 39;
/// The last car number a [`ColumnKind::Car`] cell or a [`PictureSource::Car`] may name: 255.
/// The game's cars are 0 to 33 and the mods in force add more; a page that names a car that is
/// not in force stops the program when it is shown. A cell past 255 refuses the page.
pub const MAX_CAR_NUMBER: u32 = 255;

/// A column of a [`Widget::Table`]: its head, what its cells hold, its share of the width and
/// how its cells sit. Build one with [`Column::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Column {
    /// What the cells of the column hold.
    pub kind: ColumnKind,
    /// The words in the head of the column: 0 to
    /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters. May be empty.
    pub head: String,
    /// The column's share of the table's width: 1 to [`MAX_COLUMN_WEIGHT`]. A column of weight 2
    /// is twice as wide as one of weight 1.
    pub weight: u8,
    /// `true`: the cells end at the right edge of the column. `false`: they begin at the left
    /// edge. A [`ColumnKind::Figures`] column always ends at the right.
    pub right: bool,
    /// The colour of the column's texts.
    pub colour: ColumnColour,
}

impl Column {
    /// A column of `kind` with the head `head`: one share of the width, its cells beginning at
    /// the left, in the plain colour. Set the fields to change it.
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

/// A row of a [`Widget::Table`]. Build one with [`TableRow::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TableRow {
    /// The cells, one for each column of the table, left to right. Each is checked by its
    /// column's [`ColumnKind`]. A row with more or fewer cells than the table has columns
    /// refuses the page.
    pub cells: Vec<String>,
    /// `true`: the row is drawn in the game's own-row colour.
    pub highlight: bool,
    /// What the game gives back in [`PageEventIn::token`] when the player picks the row: any number but
    /// 0; 0 for a row that cannot be picked. The tokens of one table's rows are all
    /// different (0 apart): two rows with the same token refuse the page.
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

/// The most columns a [`Widget::Table`] has: 6. A table with none, or with more, refuses the
/// page ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_TABLE_COLUMNS: usize = 6;
/// The greatest [`Column::weight`]: 8. A column of weight 0 or of more refuses the page.
pub const MAX_COLUMN_WEIGHT: u8 = 8;
/// The most characters of the figures of a [`ColumnKind::Figures`] cell, before its unit: 12.
/// A cell with more, or with none, refuses the page.
pub const MAX_FIGURES: usize = 12;
/// The characters the figures of a [`ColumnKind::Figures`] cell are made of: the digits, then
/// `:` `.` `,` `-`. A cell with another character before its space refuses the page.
pub const FIGURE_CHARS: &str = "0123456789:.,-";

/// A [`ColumnKind::Figures`] cell cut into its figures and its unit: `"143 km/h"` is
/// `("143", "km/h")`. The unit is what follows the first space (spaces after that one are
/// dropped); a cell with no space has the empty unit.
pub fn split_figures(cell: &str) -> (&str, &str) {
    match cell.split_once(' ') {
        Some((figures, unit)) => (figures, unit.trim_start()),
        None => (cell, ""),
    }
}

/// The most characters a [`Widget::Entry`] holds: 24, as the game's own names do. An entry with
/// a `max` of 0 or more refuses the page ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_ENTRY_CHARS: u8 = 24;

/// The most decimals a [`Widget::Number`] shows: 6. A number with more refuses the page
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_NUMBER_DECIMALS: u8 = 6;

/// A page: a title and its widgets. The answer of the handler of
/// [`Event::PageBuild`](crate::event::Event::PageBuild). Build one with [`Page::new`].
///
/// The rules the game checks are on [`Widget`] and on the module's other items; the limits are
/// in [`limits`](crate::limits).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Page {
    /// The page's title, shown at the top of the screen: 1 to
    /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters, on one line.
    pub title: String,
    /// The widgets, from the top of the screen down: at most
    /// [`MAX_PAGE_WIDGETS`](crate::limits::MAX_PAGE_WIDGETS) of them. May be empty.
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
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        self.write(&mut block)?;
        Ok(block.finish())
    }

    #[doc(hidden)]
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
    #[doc(hidden)]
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

    #[doc(hidden)]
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
                tip,
            } => {
                out.u32(*token)
                    .bool(*enabled)
                    .bool(*highlight)
                    .bool(*tick)
                    .text(help)
                    .text(tip);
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
                tip: String::from(f.text()?),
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

/// What a widget is now, as [`Event::PageEvent`](crate::event::Event::PageEvent) tells it
/// ([`PageEventIn::value`]). Which variant a widget gives is in the table on [`Widget`].
///
/// The game keeps nothing of the value: a program that wants a switch to stay turned
/// remembers it, and writes it into the page the next time the game builds it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PageValue {
    /// A button was pressed: there is no value.
    None,
    /// A row of a list or a table was picked, or another option of a choice or another item of
    /// a carousel was chosen: the place of the row, option or item, from 0.
    Index(u32),
    /// A switch was turned (the state it has now), or a question was answered (`true`: yes).
    Bool(bool),
    /// A number or a slider was moved: the value now, in the unit the widget was written in.
    Int(i32),
    /// A text entry was ended with Enter: the whole text, 0 to the entry's `max` characters.
    Text(String),
}

/// What the player did on a page, as [`Event::PageEvent`](crate::event::Event::PageEvent) tells
/// the handler. One is made for each change; the game keeps nothing of it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PageEventIn {
    /// The number of the page shown, as the program gave it to
    /// [`Action::OpenPage`](crate::action::Action::OpenPage). The one handler answers the widgets
    /// of all the program's pages: this says which page the widget is on.
    pub page: u32,
    /// The token of the widget, of the list's row or of the table's row that the player worked,
    /// as the program wrote it in its [`Page`].
    pub token: u32,
    /// What the widget is now: see [`PageValue`].
    pub value: PageValue,
}

impl PageEventIn {
    /// The input of a change to the widget `token` of the page `page`: its new `value`. For a
    /// program's own tests, which call its handlers with inputs of their making: the game makes the
    /// ones a handler is given.
    pub fn new(page: u32, token: u32, value: PageValue) -> PageEventIn {
        PageEventIn { page, token, value }
    }
}

impl PageValue {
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

/// What the handler of [`Event::PageBuild`](crate::event::Event::PageBuild) is told: which page
/// to build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PageBuildIn {
    /// The number of the page to build: the one the program gave to
    /// [`Action::OpenPage`](crate::action::Action::OpenPage). A program with one handler for all
    /// its pages chooses by this. A number the program has no page for should be answered with
    /// a [`Failure`](crate::guest::Failure): the program is then stopped.
    pub page: u32,
}

impl PageBuildIn {
    /// The input of the build of the page `page`. For a program's own tests, which call its
    /// handlers with inputs of their making: the game makes the ones a handler is given.
    pub fn new(page: u32) -> PageBuildIn {
        PageBuildIn { page }
    }
}

impl PageBuildIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        let mut out = Out::new(1);
        out.u32(self.page);
        block.record(tag::IN_PAGE_BUILD, &out.finish()?)?;
        Ok(block.finish())
    }

    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<PageBuildIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_PAGE_BUILD).ok()?)?;
        Some(PageBuildIn {
            page: rec.fields.u32()?,
        })
    }
}

impl PageEventIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        let mut out = Out::new(1);
        self.write(&mut out);
        block.record(tag::IN_PAGE_EVENT, &out.finish()?)?;
        Ok(block.finish())
    }

    #[doc(hidden)]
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
