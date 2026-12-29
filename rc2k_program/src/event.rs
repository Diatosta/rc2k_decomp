//! The events: the moments at which the game calls a program.
//!
//! A program never runs on its own. It tells the game, once, which events it wants to be called
//! for (its [`Handlers`](crate::handlers::Handlers), see [`handlers`](crate::handlers)), and the
//! game then calls it each time one of them happens: a menu is opened, the player picks an entry, a
//! frame of the race is drawn, a race ends. [`Event`] is the list of these moments and says, for
//! each one, when it happens, what the program is given and what it must answer.
//!
//! The words used here (handler, block, verb, place, page, token, ...) are explained once in the
//! [glossary](crate::docs::glossary).

use crate::kind::Kind;

/// Whether what a handler answers is part of play.
///
/// The class of an event decides how the game runs its handler:
///
/// - A **presentation** handler shows and offers things: menu entries, pages, drawings, a verb
///   after the player's pick. It runs in the program's one instance, which stays alive between
///   calls, so it may keep what it wants in its memory. Nothing it answers changes how a race
///   goes, and a replay plays the same without it.
/// - A **play** handler makes something that is raced. The game starts a new instance of the
///   program for each call, and the handler must give the same answer for the same input: a
///   replay of the race depends on it.
///
/// [`Event::class`] gives the class of an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Class {
    /// Menus, pages, the HUD, the debug window, and what the program is told of a race. Every
    /// event of an interface program ([`Kind::Interface`]).
    Presentation,
    /// Building a course ([`Event::CourseBuild`]): the answer is raced, and every replay of the
    /// race needs the same answer again.
    Play,
}

/// Which verbs the answer of an event may hold.
///
/// A verb is something a program asks the game to do: show a message, open a page, start a race
/// ([`Action`] is the list). An event that is answered with a verb allows only some of them,
/// by what the player did to cause the event. [`Event::rights`] gives the rights of an event,
/// and [`Verb::allowed`] says whether a verb may be used with them.
///
/// | Rights | Verbs allowed |
/// | --- | --- |
/// | [`ActionRights::None`] | none: the answer is not a verb |
/// | [`ActionRights::Notices`] | [`Action::Nothing`], [`Action::ShowMessage`], [`Action::OpenPage`] |
/// | [`ActionRights::Pick`] | every verb but the page-only ones |
/// | [`ActionRights::Page`] | every verb |
///
/// The page-only verbs ([`Verb::page_only`]) change what the player owns: the game's options,
/// the keys, the saved games and replays. They are [`Action::SetGameOption`],
/// [`Action::CaptureKey`], [`Action::LoadSlot`], [`Action::SaveSlot`] and
/// [`Action::PlayReplay`].
///
/// An answer with a verb its event does not allow is refused, and the program is stopped (see
/// [When a handler fails](Event#when-a-handler-fails)).
///
/// [`Action`]: crate::action::Action
/// [`Action::Nothing`]: crate::action::Action::Nothing
/// [`Action::ShowMessage`]: crate::action::Action::ShowMessage
/// [`Action::OpenPage`]: crate::action::Action::OpenPage
/// [`Action::SetGameOption`]: crate::action::Action::SetGameOption
/// [`Action::CaptureKey`]: crate::action::Action::CaptureKey
/// [`Action::LoadSlot`]: crate::action::Action::LoadSlot
/// [`Action::SaveSlot`]: crate::action::Action::SaveSlot
/// [`Action::PlayReplay`]: crate::action::Action::PlayReplay
/// [`Verb::allowed`]: crate::action::Verb::allowed
/// [`Verb::page_only`]: crate::action::Verb::page_only
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ActionRights {
    /// No verb: the event is answered with something else (entries, a page, a drawing), or with
    /// nothing.
    None,
    /// Only what tells the player something: a message, or a page of the program's. The rights
    /// of the events that follow a race, which the player did not ask the program for.
    Notices,
    /// Every verb but the page-only ones. The rights of the events that follow a choice of the
    /// player's outside a page: a menu entry picked, a car chosen, a race that could not start,
    /// a game screen closed.
    Pick,
    /// Every verb. The rights of [`Event::PageEvent`]: the player worked a widget of one of the
    /// program's own pages.
    Page,
}

/// What a handler of an event must answer: which record its output block holds.
///
/// [`Event::reply`] gives the reply of an event. Each kind of reply has a type in this crate,
/// named at each variant: the handler returns that type, and the crate writes the block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Reply {
    /// The entries to add to a menu: an [`EntriesOut`](crate::menu::EntriesOut), written with
    /// [`EntriesOut::block`](crate::menu::EntriesOut::block).
    Entries,
    /// One verb: an [`Action`](crate::action::Action), written with
    /// [`Action::block`](crate::action::Action::block).
    Action {
        /// Whether the answer must hold a verb. `true`: an answer with no verb in it is refused; a
        /// handler with nothing to do returns [`Action::Nothing`](crate::action::Action::Nothing).
        /// `false`: an answer with no verb in it is taken as `Action::Nothing`.
        required: bool,
    },
    /// A page: a [`Page`](crate::page::Page), written with
    /// [`Page::block`](crate::page::Page::block).
    Page,
    /// A list of drawing commands ([`DrawCmd`](crate::draw::DrawCmd)), written with
    /// [`write_draw_list`](crate::draw::write_draw_list).
    Draw,
    /// A section of the debug window: a [`DebugSection`](crate::debug::DebugSection), written
    /// with [`DebugSection::block`](crate::debug::DebugSection::block).
    Debug,
    /// A whole course: a [`Course`](crate::builder::Course), with the parts of
    /// [`built`](crate::built).
    Course,
    /// Nothing: the handler returns `Ok(())`. The game refuses an answer that holds a record.
    Nothing,
}

/// The kinds of parameter a registration can carry, without their values.
///
/// A registration names an event, a handler and a parameter ([`Param`]). A program does not
/// write registrations: [`Handlers`](crate::handlers::Handlers) makes them. Which kind of
/// parameter an event wants is [`Event::param`], and [`Event::takes`] says whether a kind fits an
/// event. The game refuses, when it starts the program, a registration whose parameter does not
/// fit its event.
///
/// [`Param`]: crate::registration::Param
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ParamKind {
    /// No parameter ([`Param::None`](crate::registration::Param::None)).
    None,
    /// The menu the handler gives entries for
    /// ([`Param::Place`](crate::registration::Param::Place)). For [`Event::MenuEntries`].
    Place,
    /// The HUD piece the handler draws ([`Param::Piece`](crate::registration::Param::Piece)).
    /// For [`Event::HudFrame`].
    Piece,
    /// Every race, not only the races the program itself started
    /// ([`Param::AllRaces`](crate::registration::Param::AllRaces)). For the race events
    /// ([`Event::is_race_event`]).
    AllRaces,
}

/// A moment at which the game calls a program.
///
/// # How a program gets an event
///
/// When the game starts an interface program it calls the program's `init` function once. `init`
/// makes a [`Handlers`] and gives it, for each event the program wants, one function of the
/// program's own (the **handler**) and, for some events, a parameter: a place, a HUD piece, which
/// races. It returns the [`Handlers`]. From then on, each time the event happens, the game calls
/// the function with the event's record and takes the function's answer.
///
/// The input and the answer are both a **block**: a run of bytes. A program does not read or
/// write the bytes itself, and it does not number its handlers: the crate numbers them, finds the
/// function for each call, reads the input into the event's record and writes the answer. A
/// handler is a plain function from the event's record to the event's answer.
///
/// A whole program that gives one function for one event:
///
/// ```
/// # #[cfg(feature = "guest")] {
/// use rc2k_program::guest::{self, Failure, Level};
/// use rc2k_program::handlers::{Handlers, Races};
/// use rc2k_program::registration::InitIn;
/// use rc2k_program::results::StartedIn;
///
/// /// Called once, when the game starts the program.
/// fn init(_game: InitIn) -> Result<Handlers, Failure> {
///     let mut handlers = Handlers::new();
///     // "Call `race_started` each time a race starts, whoever started it."
///     handlers.race_started(Races::All, race_started);
///     Ok(handlers)
/// }
///
/// /// The handler of `Event::RaceStarted`: it is given what the game says of the race.
/// fn race_started(started: StartedIn) -> Result<(), Failure> {
///     guest::log(
///         Level::Info,
///         &format!("a race started, token {}", started.token),
///     );
///     // This event takes no answer.
///     Ok(())
/// }
///
/// // Connects `init` to the game.
/// rc2k_program::interface_program!(init);
/// # }
/// ```
///
/// # What each event's documentation says
///
/// - **When**: what the player does that makes the game raise the event.
/// - **Who gets it**: the method of [`Handlers`] that gives the event a function.
/// - **What the handler receives**: the type of the input and what the game puts in it.
/// - **What it must return**: the type of the answer and what the game checks in it.
/// - **What it may do**: the verbs allowed in the answer ([`ActionRights`]).
/// - **Limits and failures**: how long the handler may run, and what a mistake costs.
/// - **Example**: the call that gives the function, and the function, in one program.
///
/// # What every handler may do
///
/// While it runs, a handler of an interface program may call the game's functions in
/// [`guest`](crate::guest): ask the game what it has
/// ([`guest::query`](crate::guest::query), at most
/// [`MAX_QUERIES_PER_CALL`](crate::limits::MAX_QUERIES_PER_CALL) times in one call), read and
/// write the mod's own store ([`guest::store_get`](crate::guest::store_get),
/// [`guest::store_put`](crate::guest::store_put)), read its mod's settings
/// ([`guest::settings`](crate::guest::settings); a HUD piece has them in its input), read the
/// files of its own mod's `programs` folder, and write to the game's log
/// ([`guest::log`](crate::guest::log)).
///
/// # When a handler fails
///
/// A handler fails when it returns `Err`, panics, runs longer than its event allows, needs more
/// memory than [`INTERFACE_MEMORY_BYTES`](crate::limits::INTERFACE_MEMORY_BYTES), or returns an
/// answer the game refuses. For every event but [`Event::HudFrame`], one failure stops the
/// program:
///
/// - No handler of the program is called any more. Its menu entries, its pages and its HUD
///   pieces are gone.
/// - The player reads a notice: "The mod *name*'s program stopped: its *event* *reason*. It
///   stays off until the mods are read again." *event* is the event's name ([`Event::name`]),
///   such as `menu.pick`. The same line is in the game's log.
/// - What the failed call wrote to the mod's store is dropped.
/// - The program is started again when the mods are read again: at the next start of the game,
///   or when the player chooses "look in the mods folder again" on the Mods page.
///
/// A HUD piece's failures count against that piece alone: it is forgiven a few, then switched
/// off while the rest of the program goes on; see [`Event::HudFrame`]. So is a handler of an editor
/// mode ([`EDITOR_FAILURES_TO_STOP`](crate::limits::EDITOR_FAILURES_TO_STOP)).
///
/// A program is stopped in the same way when the game needs a handler the program does not
/// have (it never gave one, or took it away): the player picks one of its menu entries and it
/// has none for [`Event::MenuPick`]; one of its pages is shown and it has none for
/// [`Event::PageBuild`], or a widget of the page is used and it has none for
/// [`Event::PageEvent`]; it opened a car choice and has none for [`Event::CarPicked`]; it
/// showed a game screen and has none for [`Event::ScreenClosed`]. The other handlers are the program's choice: without one, the game does what it does for a mod
/// with no program.
///
/// # The codes
///
/// Each event has a number ([`Event::code`]) and a name ([`Event::name`]). The number of an
/// event never changes, and the number of an event that was taken out of the list is never given
/// to another: this is why the numbers have gaps.
///
/// The list grows with the game. A `match` over it in a program needs a `_ =>` arm.
///
/// [`Handlers`]: crate::handlers::Handlers
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Event {
    /// The game is filling one of its menus and asks the program which entries to add to it.
    ///
    /// # When
    ///
    /// Each time the player opens the menu behind a [`Place`]. Not once a frame, and never
    /// during a race.
    ///
    /// - [`Place::RallyModes`]: each time the rally modes menu opens (the menu that lists the
    ///   single rally, the simulation, the arcade and the time trial).
    /// - [`Place::ModsPages`]: when the player chooses this mod in the Mods list, when the mod
    ///   is switched on or off there, and again after each pick of one of the program's entries
    ///   there.
    ///
    /// # Who gets it
    ///
    /// The program that gave [`Handlers::menu_entries`] a function for the place. One function for
    /// each place; a program that wants both places calls the method twice, with two functions. A
    /// program that gave none adds nothing to the place.
    ///
    /// # What the handler receives
    ///
    /// An [`EntriesIn`]:
    ///
    /// - `place`: the place being filled, the one the function was given for.
    /// - `base`: the game's own rows of the place, each with its key and its label in the
    ///   player's language. For [`Place::RallyModes`] the keys are `rally.simple`,
    ///   `rally.simulation`, `rally.simulation_next`, `rally.arcade` and `rally.time_trial`, in
    ///   that order. For [`Place::ModsPages`] the list is empty.
    /// - `drive_documents`: the documents of the drives whose course this mod builds; see
    ///   [`DriveDocument`].
    ///
    /// # What it must return
    ///
    /// An [`EntriesOut`]. Its `add` holds at most
    /// [`MAX_ENTRIES_PER_CALL`] entries. For each [`Entry`]:
    ///
    /// - `key`: the program's own name for the entry, 1 to [`MAX_KEY_BYTES`] bytes of
    ///   lower-case letters, digits and `_ . : / -`, used once in the answer.
    ///   [`Event::MenuPick`] is told this key when the player picks the entry.
    /// - `label`: what the player reads, one line of 1 to [`MAX_LABEL_CHARS`] characters. Write
    ///   `text:<key>` to have the words of the mod's language files in the player's language.
    /// - `order`: [`Order::Last`], or before or after a row by its key. The key may be one of
    ///   `base`, one of the program's own entries earlier in the same answer, or `modid:key`
    ///   for an entry of a mod that comes before this one in the mods' order.
    /// - `enabled`: `false` lists the entry, but the player cannot pick it.
    /// - `visibility`: [`Visibility::Hidden`] leaves the entry out. [`Visibility::Locked`] lists
    ///   it with a reason of at most [`MAX_REASON_CHARS`] characters beside its label, and the
    ///   player cannot pick it. The reason may be `text:<key>`, as the label may.
    /// - `object`: the object that turns for the entry on the menu's ring
    ///   ([`MenuObject`](crate::menu::MenuObject)): one of the game's menu objects, a car or a
    ///   picture of the mod's. `None` is the object the game gives every program's entry. Only
    ///   for the rally modes menu; [`MenuObject`](crate::menu::MenuObject) says what is refused.
    ///
    /// The rally modes menu has room for 250 added entries from all the mods together.
    ///
    /// To add nothing, return an [`EntriesOut`] with no entry (`EntriesOut::new()`).
    ///
    /// # What it may do
    ///
    /// Only list entries ([`ActionRights::None`]): the answer holds no verb. What an entry does
    /// is the answer to [`Event::MenuPick`].
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes.
    ///
    /// The program is stopped ([When a handler fails](Event#when-a-handler-fails)) when the
    /// handler fails, and also when its entries cannot be placed: an `order` key the place does
    /// not have, a key used twice, or more entries than the rally modes menu has room for.
    ///
    /// # Example
    ///
    /// One entry in the rally modes menu, after the game's time trial:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::Handlers;
    /// use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, Place};
    /// use rc2k_program::registration::InitIn;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `rally_modes_entries` each time the rally modes menu opens."
    ///     handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::MenuEntries` for `Place::RallyModes`.
    /// fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    ///     // The entry "Career", listed after the game's time trial.
    ///     let mut career = Entry::new("career", "Career");
    ///     career.order = Order::After("rally.time_trial".into());
    ///
    ///     let mut answer = EntriesOut::new();
    ///     answer.add.push(career);
    ///     Ok(answer)
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::menu_entries`]: crate::handlers::Handlers::menu_entries
    /// [`Place`]: crate::menu::Place
    /// [`Place::RallyModes`]: crate::menu::Place::RallyModes
    /// [`Place::ModsPages`]: crate::menu::Place::ModsPages
    /// [`EntriesIn`]: crate::menu::EntriesIn
    /// [`DriveDocument`]: crate::menu::DriveDocument
    /// [`EntriesOut`]: crate::menu::EntriesOut
    /// [`Entry`]: crate::menu::Entry
    /// [`Order::Last`]: crate::menu::Order::Last
    /// [`Visibility::Hidden`]: crate::menu::Visibility::Hidden
    /// [`Visibility::Locked`]: crate::menu::Visibility::Locked
    /// [`MAX_ENTRIES_PER_CALL`]: crate::limits::MAX_ENTRIES_PER_CALL
    /// [`MAX_KEY_BYTES`]: crate::limits::MAX_KEY_BYTES
    /// [`MAX_LABEL_CHARS`]: crate::limits::MAX_LABEL_CHARS
    /// [`MAX_REASON_CHARS`]: crate::limits::MAX_REASON_CHARS
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    MenuEntries = 1,
    /// The player picked one of the entries the program added to a menu, and the game asks the
    /// program what the entry does.
    ///
    /// # When
    ///
    /// Each time the player presses Enter on an entry of the program's that is shown, enabled
    /// and not locked, in the rally modes menu or on the mod's page of the Mods list. Never for
    /// one of the game's own rows, and never for an entry the player cannot pick.
    ///
    /// # Who gets it
    ///
    /// The program that added the entry, when it gave [`Handlers::menu_pick`] a function. One
    /// function answers the picks of every place. A program that adds an entry needs it: when the
    /// player picks an entry of a program with none, the program is stopped
    /// ([When a handler fails](Event#when-a-handler-fails)).
    ///
    /// # What the handler receives
    ///
    /// A [`PickIn`]:
    ///
    /// - `pick.place`: the menu the entry is in.
    /// - `pick.key`: the entry's key, as the program wrote it in its [`Entry`].
    /// - `pick.page`: 0 for the rally modes menu. On the Mods page, which screen of the mod's
    ///   list of entries was showing, counted from 0.
    ///
    /// # What it must return
    ///
    /// One [`Action`]. The verb is required: to do nothing, return `Ok(Action::Nothing)`
    /// ([`Action::Nothing`]).
    ///
    /// After the verb is done the game asks [`Event::MenuEntries`] again on the Mods page, so
    /// the list shows what the pick changed.
    ///
    /// # What it may do
    ///
    /// Every verb but the page-only ones ([`ActionRights::Pick`]). The usual answers are
    /// [`Action::OpenPage`] (the game then asks [`Event::PageBuild`] for the page) and
    /// [`Action::StartRace`]. Two verbs have a rule of their own here:
    ///
    /// - [`Action::OpenModSettings`] only for a pick on the Mods page, by a mod that has
    ///   settings.
    /// - [`Action::OpenEditor`] only with a mode this program added
    ///   ([`Handlers::editor_mode`]).
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes.
    ///
    /// The program is stopped ([When a handler fails](Event#when-a-handler-fails)) when the
    /// handler fails, and when the verb is one the event does not allow or breaks one of the two
    /// rules above.
    ///
    /// A [`Action::StartRace`] that is well formed but that the game cannot start (a rally that
    /// is not there, say) does not stop the program: the game raises [`Event::RaceRefused`].
    ///
    /// # Example
    ///
    /// The entry of the [`Event::MenuEntries`] example opens the program's page 1:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::Action;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::Handlers;
    /// use rc2k_program::menu::PickIn;
    /// use rc2k_program::registration::InitIn;
    ///
    /// /// This program's number for its first page.
    /// const CAREER_PAGE: u32 = 1;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `entry_picked` when the player picks one of my entries."
    ///     handlers.menu_pick(entry_picked);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::MenuPick`.
    /// fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    ///     // `pick.key` is the key the program gave the entry in its `Entry`.
    ///     if picked.pick.key == "career" {
    ///         Ok(Action::OpenPage(CAREER_PAGE))
    ///     } else {
    ///         Ok(Action::Nothing)
    ///     }
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::menu_pick`]: crate::handlers::Handlers::menu_pick
    /// [`Handlers::editor_mode`]: crate::handlers::Handlers::editor_mode
    /// [`PickIn`]: crate::menu::PickIn
    /// [`Entry`]: crate::menu::Entry
    /// [`Action`]: crate::action::Action
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`Action::StartRace`]: crate::action::Action::StartRace
    /// [`Action::OpenModSettings`]: crate::action::Action::OpenModSettings
    /// [`Action::OpenEditor`]: crate::action::Action::OpenEditor
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    MenuPick = 2,
    /// The game is about to show one of the program's pages and asks the program what is on it.
    ///
    /// A page is a screen of the program's own, made of widgets: texts, buttons, lists,
    /// switches ([`Widget`]). The program names its pages by numbers of its own choice.
    ///
    /// # When
    ///
    /// Each time the game shows a page, not once a frame:
    ///
    /// - when a verb [`Action::OpenPage`] opens the page;
    /// - again after each [`Event::PageEvent`] of the page, so the page shows what the event
    ///   changed;
    /// - when a page opened over it is closed, and when the player comes back to it from a race
    ///   the page started.
    ///
    /// The handler is called many times for one visit of the player: it only describes the
    /// page, and changes nothing itself.
    ///
    /// # Who gets it
    ///
    /// The program whose page it is, when it gave [`Handlers::page_build`] a function. One
    /// function builds all the program's pages. A program that opens a page and gave no function for
    /// this event is stopped.
    ///
    /// # What the handler receives
    ///
    /// A [`PageBuildIn`]:
    ///
    /// - `page`: the number the program gave [`Action::OpenPage`]. The game gives the numbers
    ///   no meaning.
    ///
    /// # What it must return
    ///
    /// A [`Page`]: a title and at most [`MAX_PAGE_WIDGETS`] widgets, from the top of the screen
    /// down. A page is required.
    ///
    /// - Each widget the player can work has a `token`, a number of the program's own choice
    ///   that [`Event::PageEvent`] is told. No two widgets of a page have the same token.
    /// - The title and the labels may be `text:<key>`, for the words of the mod's language
    ///   files in the player's language.
    /// - All the texts of the page together are at most [`MAX_PAGE_TEXT_CHARS`] characters, and all
    ///   its lists together hold at most [`MAX_LIST_ITEMS`] items.
    ///
    /// # What it may do
    ///
    /// Only describe the page ([`ActionRights::None`]): the answer holds no verb. What a widget
    /// does is the answer to [`Event::PageEvent`].
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes. At most [`MAX_OPEN_PAGES`] pages are open one over
    /// the other.
    ///
    /// The program is stopped ([When a handler fails](Event#when-a-handler-fails)) when the
    /// handler fails or the page is refused: a limit passed, a token used twice, a text key the
    /// mod's language files do not have, a picture that cannot be read. The page is then not
    /// shown, and the player is back where the page was opened from.
    ///
    /// # Example
    ///
    /// Page 1 has a line of text and a button:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::Handlers;
    /// use rc2k_program::page::{Page, PageBuildIn, Widget};
    /// use rc2k_program::registration::InitIn;
    ///
    /// /// This program's number for its first page.
    /// const CAREER_PAGE: u32 = 1;
    /// /// This program's number for the button "Next race" on that page.
    /// const NEXT_RACE_BUTTON: u32 = 10;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `build_page` each time one of my pages is shown."
    ///     handlers.page_build(build_page);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::PageBuild`.
    /// fn build_page(asked: PageBuildIn) -> Result<Page, Failure> {
    ///     if asked.page != CAREER_PAGE {
    ///         return Err(Failure(format!("this program has no page {}", asked.page)));
    ///     }
    ///
    ///     let widgets = vec![
    ///         Widget::Text("Three rallies are left this season.".into()),
    ///         Widget::Button {
    ///             token: NEXT_RACE_BUTTON,
    ///             label: "Next race".into(),
    ///         },
    ///     ];
    ///     Ok(Page::new("Career", widgets))
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Widget`]: crate::page::Widget
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`Handlers::page_build`]: crate::handlers::Handlers::page_build
    /// [`PageBuildIn`]: crate::page::PageBuildIn
    /// [`Page`]: crate::page::Page
    /// [`MAX_PAGE_WIDGETS`]: crate::limits::MAX_PAGE_WIDGETS
    /// [`MAX_PAGE_TEXT_CHARS`]: crate::limits::MAX_PAGE_TEXT_CHARS
    /// [`MAX_LIST_ITEMS`]: crate::limits::MAX_LIST_ITEMS
    /// [`MAX_OPEN_PAGES`]: crate::limits::MAX_OPEN_PAGES
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    PageBuild = 3,
    /// The player worked a widget of one of the program's pages, and the game asks the program
    /// what happens.
    ///
    /// # When
    ///
    /// Once for each thing the player does to a widget of the page shown: Enter on a button, on
    /// a row of a list or of a table; a switch turned; another option of a choice; a number or
    /// a slider moved; a text typed and ended with Enter; a question answered. A widget that is
    /// not enabled sends nothing.
    ///
    /// # Who gets it
    ///
    /// The program whose page it is, when it gave [`Handlers::page_event`] a function. One function
    /// answers the widgets of all the program's pages. A program that opens a page and gave no
    /// function for this event is stopped when the player works a widget.
    ///
    /// # What the handler receives
    ///
    /// A [`PageEventIn`]:
    ///
    /// - `page`: the number of the page shown.
    /// - `token`: the token of the widget, of the list's item or of the table's row, as the
    ///   program wrote it in its [`Page`].
    /// - `value`: what the widget is now, a [`PageValue`]:
    ///
    /// | Widget | `value` |
    /// | --- | --- |
    /// | [`Widget::Button`] | [`PageValue::None`] |
    /// | a row of [`Widget::List`] or [`Widget::Table`] | [`PageValue::Index`]: the row's place in its list, from 0 |
    /// | [`Widget::Toggle`] | [`PageValue::Bool`]: the new state |
    /// | [`Widget::Choice`], [`Widget::Carousel`] | [`PageValue::Index`]: the option or item now chosen, from 0 |
    /// | [`Widget::Number`], [`Widget::Slider`] | [`PageValue::Int`]: the new value |
    /// | [`Widget::Entry`] | [`PageValue::Text`]: the text typed |
    /// | [`Widget::Ask`] | [`PageValue::Bool`]: yes or no (Esc is no) |
    ///
    /// The game keeps nothing of the value: a program that wants the switch to stay turned
    /// remembers it, and writes it in the page the next [`Event::PageBuild`] gives.
    ///
    /// # What it must return
    ///
    /// One [`Action`]. The verb is required. To stay on the page, return `Ok(Action::Nothing)`
    /// ([`Action::Nothing`]); the game then asks [`Event::PageBuild`] for the page again.
    ///
    /// # What it may do
    ///
    /// Every verb ([`ActionRights::Page`]), the page-only ones too. The usual answers:
    ///
    /// - [`Action::Nothing`]: stay on the page.
    /// - [`Action::OpenPage`]: show another page over this one.
    /// - [`Action::ClosePage`]: go back to the page below, or leave the program's pages when
    ///   this is the first one.
    /// - [`Action::StartRace`]: start a race; the player comes back to this page after it.
    ///
    /// [`Action::OpenModSettings`] is not for a page: it is for a pick on the Mods page.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes.
    ///
    /// The program is stopped ([When a handler fails](Event#when-a-handler-fails)) when the
    /// handler fails, and when the verb asks for what the game does not have (an option, a
    /// setting or an editor mode that is not there). The player is then back where the pages were
    /// opened from.
    ///
    /// # Example
    ///
    /// The button of the [`Event::PageBuild`] example closes the page:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::Action;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::Handlers;
    /// use rc2k_program::page::PageEventIn;
    /// use rc2k_program::registration::InitIn;
    ///
    /// /// This program's number for the button "Back" on its page.
    /// const BACK_BUTTON: u32 = 11;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `widget_worked` when the player works a widget of one of my pages."
    ///     handlers.page_event(widget_worked);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::PageEvent`.
    /// fn widget_worked(worked: PageEventIn) -> Result<Action, Failure> {
    ///     // `token` is the token the program gave the widget in its `Page`.
    ///     if worked.token == BACK_BUTTON {
    ///         Ok(Action::ClosePage)
    ///     } else {
    ///         Ok(Action::Nothing)
    ///     }
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::page_event`]: crate::handlers::Handlers::page_event
    /// [`PageEventIn`]: crate::page::PageEventIn
    /// [`Page`]: crate::page::Page
    /// [`PageValue`]: crate::page::PageValue
    /// [`PageValue::None`]: crate::page::PageValue::None
    /// [`PageValue::Index`]: crate::page::PageValue::Index
    /// [`PageValue::Bool`]: crate::page::PageValue::Bool
    /// [`PageValue::Int`]: crate::page::PageValue::Int
    /// [`PageValue::Text`]: crate::page::PageValue::Text
    /// [`Widget::Button`]: crate::page::Widget::Button
    /// [`Widget::List`]: crate::page::Widget::List
    /// [`Widget::Table`]: crate::page::Widget::Table
    /// [`Widget::Toggle`]: crate::page::Widget::Toggle
    /// [`Widget::Choice`]: crate::page::Widget::Choice
    /// [`Widget::Carousel`]: crate::page::Widget::Carousel
    /// [`Widget::Number`]: crate::page::Widget::Number
    /// [`Widget::Slider`]: crate::page::Widget::Slider
    /// [`Widget::Entry`]: crate::page::Widget::Entry
    /// [`Widget::Ask`]: crate::page::Widget::Ask
    /// [`Action`]: crate::action::Action
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`Action::ClosePage`]: crate::action::Action::ClosePage
    /// [`Action::StartRace`]: crate::action::Action::StartRace
    /// [`Action::OpenModSettings`]: crate::action::Action::OpenModSettings
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    PageEvent = 4,
    /// The game is drawing a frame of a race and asks the program to draw one of its HUD pieces.
    ///
    /// A HUD piece is something a mod draws over the race: a gauge, a clock, a map. The mod's
    /// manifest (`mod.toml`) lists its pieces in `[[hud_pieces]]`, each with an `id`, and the
    /// player switches each piece on or off.
    ///
    /// # When
    ///
    /// While a race or a replay is drawn, for each piece that is switched on. A piece whose
    /// manifest says `per_player = true` is asked for once for each player's view of a split
    /// screen; any other piece once, over the whole screen.
    ///
    /// The handler is not called for every frame the game draws. The answer says how long the
    /// drawing stays good ([`Valid`], in [`DrawCmd::Meta`]), and the game draws the same list
    /// again until then:
    ///
    /// - no [`DrawCmd::Meta`], or [`Valid::Every`]: asked again for the next frame;
    /// - [`Valid::Frames`]: asked again after that many frames;
    /// - [`Valid::UntilChange`]: asked again when one of the named inputs changes. Only
    ///   inputs the piece asked for ([`Handlers::hud_frame`]) may be named: a list that waits
    ///   for another is refused, since that input never changes for the piece;
    /// - [`Valid::Static`]: not asked again until the view changes (its size, the player's HUD
    ///   options).
    ///
    /// When the HUD of a mod takes long on average, the game asks it less often and tells the
    /// player.
    ///
    /// # Who gets it
    ///
    /// The program that gave [`Handlers::hud_frame`] a function for the piece's `id`, with the
    /// list of the inputs the piece draws from ([`HudInput`]). One function
    /// for each piece. The program and the manifest must agree: a program that gives a function for a
    /// piece its manifest does not list, or leaves a piece of the manifest without a function, is
    /// stopped when it starts. A piece's id is 1 to
    /// [`MAX_PIECE_ID_BYTES`](crate::limits::MAX_PIECE_ID_BYTES) lower-case letters, digits and `_ . : / -`,
    /// in the manifest and in the program alike.
    ///
    /// # What the handler receives
    ///
    /// A [`HudFrameIn`]:
    ///
    /// - `view`: the rectangle the piece is drawn in. Its `height` is always 600 units and its
    ///   `width` follows the shape of the view: 800 units at 4:3, about 1067 at 16:9. Every
    ///   coordinate of a drawing is in these units, not in pixels. `view.player` is the
    ///   player whose view it is (0 to 3), `view.frame` counts the frames drawn, and
    ///   `view.delta_ms` is the time since the piece was last asked for, in milliseconds.
    /// - `viewed`: the slot of the car the view follows.
    /// - `cars`: the cars of the race, at most [`MAX_HUD_CARS`], each a [`CarState`] with its
    ///   `slot`, who drives it (`driver`: a player of this computer, a player of a network
    ///   race, or the computer) and the colour the game's own HUD marks it in (`marker_color`).
    ///   The game fills in only the inputs the piece asked for; the fields of the
    ///   others are 0, empty or `None`. The [`hud`](crate::hud) module has the table of the
    ///   inputs: which fields each fills in, and when they change.
    /// - `course`: the timed places of the course and where the cars are along it, filled in
    ///   only with [`HudInput::Course`].
    /// - `map`: the route and the cars on the map, only with [`HudInput::Map`].
    /// - `screen`, `bar`: where the whole screen and the game's progress bar are, in the view's
    ///   units.
    /// - `settings`: the settings of the piece's own mod, with the values the player chose
    ///   ([`Settings`](crate::query::Settings), read by a setting's id).
    ///
    /// # What it must return
    ///
    /// A list of drawing commands: a `Vec<`[`DrawCmd`]`>`: shapes, texts and pictures
    /// ([`draw`](crate::draw) says how a list is drawn, [`picture`](crate::picture) what
    /// pictures there are). The game draws the commands in order over its own HUD, the texts
    /// in the game's own fonts last. An empty list draws nothing.
    ///
    /// A piece whose manifest entry says `replaces` is drawn in place of one of the game's own
    /// pieces ([`GamePiece`](crate::hud::GamePiece) lists them, with their places and sizes).
    ///
    /// The list is at most [`MAX_DRAW_COMMANDS`] commands and [`MAX_HUD_OUTPUT_BYTES`] bytes,
    /// and costs at most [`MAX_VERTICES_PER_VIEW`] vertices (a rectangle or a line is 4, a
    /// polygon one for each point, a text 4 for each character, a picture 4). A text is at most
    /// [`MAX_DRAW_TEXT_CHARS`] characters.
    ///
    /// # What it may do
    ///
    /// Only draw ([`ActionRights::None`]): the answer holds no verb.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`HUD_FUEL_PER_CALL`] instructions and [`HUD_MILLIS_PER_CALL`]
    /// milliseconds: far less than the other events, because it runs while the race is drawn.
    /// Measure texts ([`guest::text_widths`]) and do other slow work once, and keep the result.
    ///
    /// For the frame that has more to do (painting a picture for a new car, see
    /// [`picture`](crate::picture)), each piece has a reserve of [`HUD_FUEL_RESERVE`]
    /// instructions: a call may run past [`HUD_FUEL_PER_CALL`] by what the reserve holds, and
    /// each shorter call puts back what it left, so the reserve fills again while the piece's
    /// calls stay under the allowance.
    ///
    /// A call that runs too long, a handler that returns `Err`, or a list the game refuses
    /// costs the frame: the piece is not drawn in it. A call that ran too long also loses the
    /// program its memory: the game makes it again for the next call (each piece's reserve then
    /// holds at least [`HUD_FUEL_RESERVE_AFTER_RESTART`], for its once-only work), and tells the
    /// player once.
    ///
    /// The piece is switched off, until the mods are read again, when it fails
    /// [`HUD_FAILURES_TO_STOP`] of its last [`HUD_FAILURE_WINDOW_CALLS`] calls, when its reserve runs dry
    /// [`HUD_RESERVE_RUNS_DRY_TO_STOP`] times before it has filled again, or at once when its
    /// handler panics or traps. The program and its other pieces, pages, menus and editor modes go
    /// on; the player reads a notice that names the mod and the piece, and the game's own piece it
    /// replaced comes back. A piece whose calls are steadily over [`HUD_FUEL_PER_CALL`] is told of
    /// in the game's log before its reserve runs dry (a line with the mod's id, the piece's, "is
    /// steadily over a call's allowance", what its calls cost and how long the reserve lasts),
    /// once a minute at the most.
    ///
    /// # Example
    ///
    /// The mod's manifest lists the piece:
    ///
    /// ```toml
    /// [[programs]]
    /// file = "programs/speed_hud.wasm"
    /// api = 1
    /// kind = "interface"
    ///
    /// [[hud_pieces]]
    /// id = "speed"
    /// name = "Speed in figures"
    /// per_player = true
    /// ```
    ///
    /// The program gives a function for the piece, asks for the cars' speed and draws the
    /// speed at the top left:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::draw::{DrawCmd, Font, Point, TextAlign, Valid};
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::Handlers;
    /// use rc2k_program::hud::{HudFrameIn, HudInput, HudInputs};
    /// use rc2k_program::registration::InitIn;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `draw_speed` to draw the piece `speed` of my manifest, and tell it the
    ///     // speed of each car."
    ///     handlers.hud_frame("speed", &[HudInput::Speed], draw_speed);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::HudFrame` for the piece `speed`.
    /// fn draw_speed(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    ///     // The drawing stays good until a speed changes: the game does not call again before.
    ///     let mut commands = vec![DrawCmd::Meta {
    ///         valid: Valid::UntilChange(HudInputs::of(&[HudInput::Speed])),
    ///         rate_divisor: 1,
    ///     }];
    ///
    ///     // The car this view follows.
    ///     for car in &frame.cars {
    ///         if car.slot == frame.viewed {
    ///             commands.push(DrawCmd::Text {
    ///                 font: Font::Game(1),
    ///                 text: format!("{:.0}", car.speed),
    ///                 // 20 units from the left and from the top of the view.
    ///                 at: Point { x: 20.0, y: 20.0 },
    ///                 // The height of the line, in units.
    ///                 size: 24.0,
    ///                 align: TextAlign::Left,
    ///                 // Red, green, blue, alpha: white.
    ///                 color: [255, 255, 255, 255],
    ///             });
    ///         }
    ///     }
    ///     Ok(commands)
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Valid`]: crate::draw::Valid
    /// [`Valid::Every`]: crate::draw::Valid::Every
    /// [`Valid::Frames`]: crate::draw::Valid::Frames
    /// [`Valid::UntilChange`]: crate::draw::Valid::UntilChange
    /// [`Valid::Static`]: crate::draw::Valid::Static
    /// [`DrawCmd`]: crate::draw::DrawCmd
    /// [`DrawCmd::Meta`]: crate::draw::DrawCmd::Meta
    /// [`Handlers::hud_frame`]: crate::handlers::Handlers::hud_frame
    /// [`HudFrameIn`]: crate::hud::HudFrameIn
    /// [`CarState`]: crate::hud::CarState
    /// [`guest::text_widths`]: crate::guest::text_widths
    /// [`MAX_NAME_BYTES`]: crate::limits::MAX_NAME_BYTES
    /// [`MAX_HUD_CARS`]: crate::limits::MAX_HUD_CARS
    /// [`MAX_DRAW_COMMANDS`]: crate::limits::MAX_DRAW_COMMANDS
    /// [`MAX_HUD_OUTPUT_BYTES`]: crate::limits::MAX_HUD_OUTPUT_BYTES
    /// [`MAX_VERTICES_PER_VIEW`]: crate::limits::MAX_VERTICES_PER_VIEW
    /// [`MAX_DRAW_TEXT_CHARS`]: crate::limits::MAX_DRAW_TEXT_CHARS
    /// [`HUD_FUEL_PER_CALL`]: crate::limits::HUD_FUEL_PER_CALL
    /// [`HUD_MILLIS_PER_CALL`]: crate::limits::HUD_MILLIS_PER_CALL
    /// [`HUD_FUEL_RESERVE`]: crate::limits::HUD_FUEL_RESERVE
    /// [`HUD_FUEL_RESERVE_AFTER_RESTART`]: crate::limits::HUD_FUEL_RESERVE_AFTER_RESTART
    /// [`HUD_FAILURES_TO_STOP`]: crate::limits::HUD_FAILURES_TO_STOP
    /// [`HUD_FAILURE_WINDOW_CALLS`]: crate::limits::HUD_FAILURE_WINDOW_CALLS
    /// [`HUD_RESERVE_RUNS_DRY_TO_STOP`]: crate::limits::HUD_RESERVE_RUNS_DRY_TO_STOP
    /// [`HudInput`]: crate::hud::HudInput
    /// [`HudInput::Course`]: crate::hud::HudInput::Course
    /// [`HudInput::Map`]: crate::hud::HudInput::Map
    HudFrame = 5,
    /// The game's debug window is showing a race on a course a program built, and asks the
    /// program for its mod's section of the window.
    ///
    /// The debug window is a tool for the people who make the game and its mods. Only some
    /// builds of the game have it; the others never raise this event.
    ///
    /// # When
    ///
    /// When the Teleport tab of the debug window is shown during a race on a course that a
    /// program built, for the mod whose program built it and for a mod that mod needs. The game
    /// keeps the answer for the race and does not ask for each frame.
    ///
    /// # Who gets it
    ///
    /// The mod's interface program, when it gave [`Handlers::debug_section`] a function. With none
    /// the mod has no section.
    ///
    /// # What the handler receives
    ///
    /// A [`CourseIn`]: the course's timed places. Each [`CoursePlace`] is a start line, a split or a
    /// finish line of a stage, with the number of its checkpoint.
    ///
    /// # What it must return
    ///
    /// A [`DebugSection`]:
    ///
    /// - `title`: at most [`MAX_DEBUG_TITLE_CHARS`] characters. Empty: the mod's name is shown.
    /// - `buttons`: at most [`MAX_DEBUG_BUTTONS`]. A button puts the first player's car on its
    ///   checkpoint when it is pressed. A race in which a car was put somewhere does not count,
    ///   and its replay is not saved.
    /// - `marks`: at most [`MAX_DEBUG_MARKS`]. A mark is a dot of its colour on the tab's plan
    ///   of the course, at its checkpoint.
    ///
    /// A label is 1 to [`MAX_DEBUG_LABEL_CHARS`] characters. A button or a mark at a checkpoint the
    /// course does not have is left out.
    ///
    /// # What it may do
    ///
    /// Only describe the section ([`ActionRights::None`]): the answer holds no verb.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes. The program is stopped
    /// ([When a handler fails](Event#when-a-handler-fails)) when the handler fails or the
    /// section is refused.
    ///
    /// # Example
    ///
    /// A button and a green mark at each start line of the course:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::course::{CourseIn, ROLE_START};
    /// use rc2k_program::debug::{DebugButton, DebugMark, DebugSection};
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::Handlers;
    /// use rc2k_program::registration::InitIn;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `debug_section` when the debug window shows my mod's section."
    ///     handlers.debug_section(debug_section);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::DebugSection`.
    /// fn debug_section(course: CourseIn) -> Result<DebugSection, Failure> {
    ///     let mut section = DebugSection::new("Stage starts");
    ///     for place in &course.places {
    ///         if place.role == ROLE_START {
    ///             let label = format!("Start of stage {}", place.stage);
    ///             // The button puts the car on the start line...
    ///             section
    ///                 .buttons
    ///                 .push(DebugButton::new(label.clone(), place.checkpoint));
    ///             // ...and the green dot shows where the line is on the plan.
    ///             section
    ///                 .marks
    ///                 .push(DebugMark::new(label, place.checkpoint, [60, 220, 90, 255]));
    ///         }
    ///     }
    ///     Ok(section)
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::debug_section`]: crate::handlers::Handlers::debug_section
    /// [`CourseIn`]: crate::course::CourseIn
    /// [`CoursePlace`]: crate::course::CoursePlace
    /// [`DebugSection`]: crate::debug::DebugSection
    /// [`MAX_DEBUG_TITLE_CHARS`]: crate::limits::MAX_DEBUG_TITLE_CHARS
    /// [`MAX_DEBUG_BUTTONS`]: crate::limits::MAX_DEBUG_BUTTONS
    /// [`MAX_DEBUG_MARKS`]: crate::limits::MAX_DEBUG_MARKS
    /// [`MAX_DEBUG_LABEL_CHARS`]: crate::limits::MAX_DEBUG_LABEL_CHARS
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    DebugSection = 6,
    /// A race is about to start, and the game tells the program.
    ///
    /// # When
    ///
    /// Each time a race is about to run, after it is loaded: a single race, a time trial, an
    /// arcade level, and each stage of a championship or of a whole rally (once for each stage).
    /// Not for a replay.
    ///
    /// # Who gets it
    ///
    /// The program that gave [`Handlers::race_started`] a function:
    ///
    /// - with [`Races::Own`]: only for the races this program started with
    ///   [`Action::StartRace`];
    /// - with [`Races::All`]: for every race, the ones the player starts from the game's own
    ///   menus and the ones other mods start too.
    ///
    /// One function, for one of the two.
    ///
    /// # What the handler receives
    ///
    /// A [`StartedIn`]:
    ///
    /// - `token`: the token the program gave the race in its [`StartSpec`]. 0 for a race this
    ///   program did not start.
    /// - `stage`, `stages`: for a stage of a whole rally a program started, which stage it is,
    ///   counted from 1, and how many the rally has. Both 0 for any other race.
    ///
    /// # What it must return
    ///
    /// Nothing: `Ok(())`.
    ///
    /// # What it may do
    ///
    /// No verb ([`ActionRights::None`]). The handler may note what it wants in the program's
    /// memory or in the mod's store. A page the program asked to show after an earlier race
    /// ([`Event::RaceFinished`]) and that was not shown yet is forgotten when a race starts.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds. The program is stopped
    /// ([When a handler fails](Event#when-a-handler-fails)) when the handler fails or answers
    /// with a record.
    ///
    /// # Example
    ///
    /// The example at the top of [`Event`] gives this event a function and answers it.
    ///
    /// [`Handlers::race_started`]: crate::handlers::Handlers::race_started
    /// [`Races::Own`]: crate::handlers::Races::Own
    /// [`Races::All`]: crate::handlers::Races::All
    /// [`Action::StartRace`]: crate::action::Action::StartRace
    /// [`StartedIn`]: crate::results::StartedIn
    /// [`StartSpec`]: crate::action::StartSpec
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    RaceStarted = 18,
    /// A race ended, and the game tells the program how each player's car did.
    ///
    /// This is the event of every race: a race that is a whole event on its own, and each
    /// stage of a championship or of a whole rally. For a race that is a whole event the game
    /// raises [`Event::RaceFinished`] too, right after this one and with the same input.
    ///
    /// # When
    ///
    /// When the race is over, before the game shows its results screens: the car crossed the
    /// finish line, or the player retired or left the race. Not for a replay.
    ///
    /// # Who gets it
    ///
    /// The program that gave [`Handlers::stage_finished`] a function. As for
    /// [`Event::RaceStarted`]: with [`Races::Own`] only for the races this program started, with
    /// [`Races::All`] for every race.
    ///
    /// # What the handler receives
    ///
    /// A [`ResultsIn`]. Its `results` is a [`RaceResults`]:
    ///
    /// - `outcome`: how the race ended for the first player ([`Outcome`]): finished, retired,
    ///   left by the player, or broken down.
    /// - `token`: the token the program gave the race in its [`StartSpec`]. 0 for a race this
    ///   program did not start.
    /// - `stage`, `stages`: for a stage of a whole rally a program started, which stage it was,
    ///   counted from 1, and how many the rally has. Both 0 for any other race.
    /// - `cars`: one [`CarResult`] for each player, the first player first. One car, but in a
    ///   split-screen race.
    ///
    /// For each [`CarResult`]:
    ///
    /// - `position`: the car's place among the cars that finished, from 1. 0 when it did not
    ///   finish.
    /// - `total_ms`: its time, in milliseconds. 0 when it did not finish.
    /// - `splits`: its split times, in milliseconds.
    /// - `retirement`: 0 when it finished, else [`RETIRED_STOPPED`] or [`RETIRED_BROKEN`].
    /// - `damage`: its [`DAMAGE_GAUGES`] damage gauges at the end, as [`hud::gauge`] names
    ///   them. A program gives them back in [`StartState::damage`] to start a later race with
    ///   the same damage.
    /// - `tyre_wear`: the wear of each tyre, 0 to 100.
    /// - `counts`: `false` when the computer drove the car for the player, or a debug tool of the
    ///   game moved, froze or held it. The other fields still say what the car did.
    ///
    /// # What it must return
    ///
    /// One [`Action`]. With nothing to tell the player, return `Ok(Action::Nothing)`
    /// ([`Action::Nothing`]).
    ///
    /// # What it may do
    ///
    /// Tell the player something ([`ActionRights::Notices`]):
    ///
    /// - [`Action::ShowMessage`]: the player reads the message at once, with the mod's name
    ///   before it, and goes on to the results screens.
    /// - [`Action::OpenPage`]: the page is shown later, when the player is back on the
    ///   program's pages (the page the race was started from, say). The game keeps one such
    ///   page: a later answer replaces it, and the start of another race forgets it.
    ///
    /// Any other verb is refused.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes. The program is stopped
    /// ([When a handler fails](Event#when-a-handler-fails)) when the handler fails or answers
    /// with a verb the event does not allow.
    ///
    /// # Example
    ///
    /// The program keeps the damage of the car after each stage it started, in the mod's
    /// store:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::Action;
    /// use rc2k_program::guest::{self, Failure};
    /// use rc2k_program::handlers::{Handlers, Races};
    /// use rc2k_program::registration::InitIn;
    /// use rc2k_program::results::{Outcome, ResultsIn};
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `stage_finished` when a race I started is over."
    ///     handlers.stage_finished(Races::Own, stage_finished);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::StageFinished`.
    /// fn stage_finished(input: ResultsIn) -> Result<Action, Failure> {
    ///     let results = input.results;
    ///
    ///     // The first car is the first player's.
    ///     let car = results.cars.first().ok_or("the results have no car")?;
    ///     if results.outcome == Outcome::Finished {
    ///         // One byte for each gauge: a gauge is 0 to 100.
    ///         let mut damage = Vec::new();
    ///         for gauge in &car.damage {
    ///             damage.push((*gauge).min(100) as u8);
    ///         }
    ///         guest::store_put("damage", &damage)?;
    ///     }
    ///
    ///     // Nothing to tell the player.
    ///     Ok(Action::Nothing)
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::stage_finished`]: crate::handlers::Handlers::stage_finished
    /// [`Races::Own`]: crate::handlers::Races::Own
    /// [`Races::All`]: crate::handlers::Races::All
    /// [`ResultsIn`]: crate::results::ResultsIn
    /// [`RaceResults`]: crate::results::RaceResults
    /// [`CarResult`]: crate::results::CarResult
    /// [`Outcome`]: crate::results::Outcome
    /// [`RETIRED_STOPPED`]: crate::results::RETIRED_STOPPED
    /// [`RETIRED_BROKEN`]: crate::results::RETIRED_BROKEN
    /// [`DAMAGE_GAUGES`]: crate::limits::DAMAGE_GAUGES
    /// [`hud::gauge`]: crate::hud::gauge
    /// [`StartSpec`]: crate::action::StartSpec
    /// [`StartState::damage`]: crate::action::StartState::damage
    /// [`Action`]: crate::action::Action
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::ShowMessage`]: crate::action::Action::ShowMessage
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    StageFinished = 19,
    /// A race that is a whole event on its own ended, and the game tells the program how each
    /// player's car did.
    ///
    /// # When
    ///
    /// Right after [`Event::StageFinished`], with the same input, when the race was a single
    /// race, a time trial or an arcade level. Not for a stage of a championship or of a whole
    /// rally: those raise [`Event::StageFinished`] alone, and [`Event::RallyFinished`] at the
    /// end. Not for a replay.
    ///
    /// # Who gets it
    ///
    /// The program that gave [`Handlers::race_finished`] a function. As for
    /// [`Event::RaceStarted`]: with [`Races::Own`] only for the races this program started with
    /// [`Action::StartRace`], with [`Races::All`] for every race.
    ///
    /// # What the handler receives
    ///
    /// A [`ResultsIn`], filled in as for
    /// [`Event::StageFinished`]. Its `stage` and `stages` are 0.
    ///
    /// # What it must return
    ///
    /// One [`Action`]. With nothing to tell the player, return `Ok(Action::Nothing)`
    /// ([`Action::Nothing`]).
    ///
    /// # What it may do
    ///
    /// Tell the player something ([`ActionRights::Notices`]), as for [`Event::StageFinished`]:
    /// [`Action::ShowMessage`] is read at once, and the page of [`Action::OpenPage`] is shown
    /// when the player is back on the program's pages. Any other verb is refused.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes. The program is stopped
    /// ([When a handler fails](Event#when-a-handler-fails)) when the handler fails or answers
    /// with a verb the event does not allow.
    ///
    /// # Example
    ///
    /// After a race the program started, the player is shown the program's results page:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::{Action, MessageKind};
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::{Handlers, Races};
    /// use rc2k_program::registration::InitIn;
    /// use rc2k_program::results::{Outcome, ResultsIn};
    ///
    /// /// This program's number for its page of results.
    /// const RESULTS_PAGE: u32 = 2;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `race_finished` when a race I started is over."
    ///     handlers.race_finished(Races::Own, race_finished);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::RaceFinished`.
    /// fn race_finished(input: ResultsIn) -> Result<Action, Failure> {
    ///     if input.results.outcome == Outcome::Finished {
    ///         // Shown when the player is back on this program's pages.
    ///         Ok(Action::OpenPage(RESULTS_PAGE))
    ///     } else {
    ///         // Read at once, before the game's own results screens.
    ///         Ok(Action::ShowMessage {
    ///             text: "The race does not count: you did not finish it.".into(),
    ///             kind: MessageKind::Info,
    ///         })
    ///     }
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::race_finished`]: crate::handlers::Handlers::race_finished
    /// [`Races::Own`]: crate::handlers::Races::Own
    /// [`Races::All`]: crate::handlers::Races::All
    /// [`ResultsIn`]: crate::results::ResultsIn
    /// [`Action`]: crate::action::Action
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::ShowMessage`]: crate::action::Action::ShowMessage
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`Action::StartRace`]: crate::action::Action::StartRace
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    RaceFinished = 20,
    /// A whole rally or a championship ended, and the game tells the program how the player
    /// did over all its stages.
    ///
    /// # When
    ///
    /// - A whole rally a program started ([`Action::StartRace`] with a course of several
    ///   stages): when the rally is over, after its last results screens. Also when the player
    ///   retires or leaves before the last stage.
    /// - The game's own championship: when the championship is over, as the game begins the
    ///   championship's finish, after the standings of its last rally.
    ///
    /// # Who gets it
    ///
    /// The program that gave [`Handlers::rally_finished`] a function: with [`Races::Own`], for the
    /// rallies the program started; with [`Races::All`], for every whole rally a program started
    /// and for the game's own championship.
    ///
    /// # What the handler receives
    ///
    /// A [`RallyFinishedIn`], which is one of two things.
    ///
    /// [`RallyFinishedIn::Rally`], for a whole rally a program started, holds a
    /// [`RallyResults`]:
    ///
    /// - `token`: the token the program gave the rally in its [`StartSpec`].
    /// - `outcome`: [`Outcome::Finished`] when the player finished every stage. Else how the
    ///   last stage driven ended, or [`Outcome::Quit`] when the player left between stages.
    /// - `stages_finished`: how many stages the player finished. `stages`: how many the rally
    ///   has.
    /// - `position`, `total_ms`: when every stage was finished, the player's place among the
    ///   rally's field, from 1, and the time of the whole rally in milliseconds. Else both
    ///   are 0.
    /// - `retirement`, `damage`, `tyre_wear`: as the last stage driven left them, as in a
    ///   [`CarResult`].
    /// - `counts`: whether every stage the player drove counts, as in a [`CarResult`]. When it is
    ///   `false`, `position` and `total_ms` mean nothing.
    ///
    /// [`RallyFinishedIn::Championship`], for the game's own championship, holds a
    /// [`ChampionshipResults`]:
    ///
    /// - `players`: the row of each player in the championship's final standings
    ///   ([`StandingRow`]): its place in its class and its points.
    ///
    /// # What it must return
    ///
    /// One [`Action`]. With nothing to tell the player, return `Ok(Action::Nothing)`
    /// ([`Action::Nothing`]).
    ///
    /// # What it may do
    ///
    /// Tell the player something ([`ActionRights::Notices`]), as for [`Event::StageFinished`]:
    /// [`Action::ShowMessage`] is read at once, and the page of [`Action::OpenPage`] is shown
    /// when the player is back on the program's pages. Any other verb is refused.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes. The program is stopped
    /// ([When a handler fails](Event#when-a-handler-fails)) when the handler fails or answers
    /// with a verb the event does not allow.
    ///
    /// # Example
    ///
    /// The program pays a prize for a rally it started, by the player's place:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::{Action, MessageKind};
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::{Handlers, Races};
    /// use rc2k_program::registration::InitIn;
    /// use rc2k_program::results::{Outcome, RallyFinishedIn};
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `rally_finished` when a rally I started is over."
    ///     handlers.rally_finished(Races::Own, rally_finished);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::RallyFinished`.
    /// fn rally_finished(finished: RallyFinishedIn) -> Result<Action, Failure> {
    ///     // With `Races::Own` the program is told only of its own rallies. The game's
    ///     // championship, which has other results, is told with `Races::All`.
    ///     let RallyFinishedIn::Rally(rally) = finished else {
    ///         return Ok(Action::Nothing);
    ///     };
    ///
    ///     // A rally the player did not finish pays nothing.
    ///     if rally.outcome != Outcome::Finished {
    ///         return Ok(Action::Nothing);
    ///     }
    ///
    ///     // The player's place among the rally's field: 1 is the winner.
    ///     let prize = match rally.position {
    ///         1 => 5000,
    ///         2 => 3000,
    ///         3 => 1500,
    ///         _ => 0,
    ///     };
    ///     Ok(Action::ShowMessage {
    ///         text: format!("You finished in place {} and won {prize}.", rally.position),
    ///         kind: MessageKind::Info,
    ///     })
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::rally_finished`]: crate::handlers::Handlers::rally_finished
    /// [`Races::Own`]: crate::handlers::Races::Own
    /// [`Races::All`]: crate::handlers::Races::All
    /// [`RallyFinishedIn`]: crate::results::RallyFinishedIn
    /// [`RallyFinishedIn::Rally`]: crate::results::RallyFinishedIn::Rally
    /// [`RallyFinishedIn::Championship`]: crate::results::RallyFinishedIn::Championship
    /// [`RallyResults`]: crate::results::RallyResults
    /// [`ChampionshipResults`]: crate::results::ChampionshipResults
    /// [`StandingRow`]: crate::query::StandingRow
    /// [`CarResult`]: crate::results::CarResult
    /// [`Outcome::Finished`]: crate::results::Outcome::Finished
    /// [`Outcome::Quit`]: crate::results::Outcome::Quit
    /// [`StartSpec`]: crate::action::StartSpec
    /// [`Action`]: crate::action::Action
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::ShowMessage`]: crate::action::Action::ShowMessage
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`Action::StartRace`]: crate::action::Action::StartRace
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    RallyFinished = 21,
    /// The player's car is due a service between two stages of a whole rally the program
    /// started, and the game asks the program whether it has a service page of its own.
    ///
    /// Between the stages of a rally the game has a service area, where the player spends a
    /// limited time on repairs and set-up changes. A program that started the rally can show
    /// a page of its own in place of the game's service area, and do the repairs with verbs.
    ///
    /// # When
    ///
    /// Between two stages of a whole rally a program started ([`Action::StartRace`] with a
    /// course of several stages), when the game would show its service area. Never for the
    /// game's own championship or for another race.
    ///
    /// # Who gets it
    ///
    /// The program that started the rally, when it gave [`Handlers::rally_service`] a function
    /// (for [`Races::Own`] or [`Races::All`]): its answer decides the service. With none the
    /// game shows its own service area.
    ///
    /// The other programs that gave a function for [`Races::All`] are told too, after it. Their
    /// answer is a notice at most, as after any race event: a message is shown, and a page is
    /// shown when the player is next on that program's pages.
    ///
    /// # What the handler receives
    ///
    /// A [`ServiceIn`]:
    ///
    /// - `token`: the token the program gave the rally in its [`StartSpec`].
    /// - `stage`: the number of the stage just run, from 1 (so also how many stages the player
    ///   has finished). `stages`: how many the rally has.
    /// - `seconds_available`: the time the service allows, in seconds.
    /// - `parts`: the [`SERVICE_PARTS`] parts of the car, each with its `damage` (0 whole to
    ///   100 gone) and the `seconds` its repair takes.
    /// - `setups`: the car's [`SETUPS`] set-up values as they are: gear ratio, tyres, ride
    ///   height, stiffness, brake balance, steering sensitivity.
    /// - `flat_seconds`: the seconds a change of each of the first four set-up values takes.
    ///
    /// # What it must return
    ///
    /// One [`Action`].
    ///
    /// - [`Action::OpenPage`]: the game shows that page of the program's in place of its
    ///   service area ([`Event::PageBuild`] is asked for it). While the page and the pages
    ///   opened from it are shown, the answers to [`Event::PageEvent`] may use
    ///   [`Action::RepairParts`] and [`Action::SetSetup`]. The service ends when the program's
    ///   last page is closed ([`Action::ClosePage`], or Esc), and the rally goes on to its next
    ///   stage. The time the work took over `seconds_available` is added to the next stage's
    ///   time as a penalty.
    /// - [`Action::Nothing`]: no service at all. The game's own service area is not shown
    ///   either.
    /// - [`Action::ShowMessage`]: no service; the player reads the message, with the mod's
    ///   name before it.
    ///
    /// # What it may do
    ///
    /// The event allows the verbs of [`ActionRights::Notices`]. Any verb outside those rights
    /// is refused.
    ///
    /// [`Action::RepairParts`] and [`Action::SetSetup`] are for the page's own events, during
    /// the service only: used anywhere else, or for more work than the service allows, they
    /// stop the program.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes. The program is stopped
    /// ([When a handler fails](Event#when-a-handler-fails)) when the handler fails or answers
    /// with a verb the event does not allow; the rally then goes on with no service.
    ///
    /// # Example
    ///
    /// The program opens its own service page:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::Action;
    /// use rc2k_program::guest::{self, Failure, Level};
    /// use rc2k_program::handlers::{Handlers, Races};
    /// use rc2k_program::registration::InitIn;
    /// use rc2k_program::results::ServiceIn;
    ///
    /// /// This program's number for its service page.
    /// const SERVICE_PAGE: u32 = 3;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `rally_service` when a rally I started comes to a service."
    ///     handlers.rally_service(Races::Own, rally_service);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::RallyService`.
    /// fn rally_service(service: ServiceIn) -> Result<Action, Failure> {
    ///     // A program keeps what its page will show: the time allowed and each part's damage
    ///     // and repair time. Here they only go to the log.
    ///     guest::log(
    ///         Level::Info,
    ///         &format!("service: {} seconds allowed", service.seconds_available),
    ///     );
    ///
    ///     // The service page replaces the game's service area.
    ///     Ok(Action::OpenPage(SERVICE_PAGE))
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::rally_service`]: crate::handlers::Handlers::rally_service
    /// [`Races::Own`]: crate::handlers::Races::Own
    /// [`Races::All`]: crate::handlers::Races::All
    /// [`ServiceIn`]: crate::results::ServiceIn
    /// [`SERVICE_PARTS`]: crate::limits::SERVICE_PARTS
    /// [`SETUPS`]: crate::service::SETUPS
    /// [`StartSpec`]: crate::action::StartSpec
    /// [`Action`]: crate::action::Action
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::ShowMessage`]: crate::action::Action::ShowMessage
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`Action::ClosePage`]: crate::action::Action::ClosePage
    /// [`Action::StartRace`]: crate::action::Action::StartRace
    /// [`Action::RepairParts`]: crate::action::Action::RepairParts
    /// [`Action::SetSetup`]: crate::action::Action::SetSetup
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    RallyService = 23,
    /// The car choice screen the program opened was left, and the game tells the program which
    /// car the player chose.
    ///
    /// # When
    ///
    /// Once for each [`Action::PickCar`] the program answered with: when the player chooses one
    /// of the offered cars on the game's car choice screen, or leaves the screen with Esc. A
    /// car the program offered as not choosable cannot be chosen: the player is told its reason
    /// and stays on the screen.
    ///
    /// # Who gets it
    ///
    /// The program that opened the screen, when it gave [`Handlers::car_picked`] a function. A
    /// program that answers with [`Action::PickCar`] and gave no function for this event is
    /// stopped.
    ///
    /// # What the handler receives
    ///
    /// A [`CarPickedIn`]:
    ///
    /// - `token`: the token the program wrote in its [`CarPicker`], so it knows which of its
    ///   questions is answered.
    /// - `car`: the id of the car chosen, as the program wrote it in its [`CarOffer`]. `None`
    ///   when the player left the screen without choosing.
    ///
    /// # What it must return
    ///
    /// One [`Action`]. The verb is required: to do nothing, return `Ok(Action::Nothing)`
    /// ([`Action::Nothing`]).
    ///
    /// # What it may do
    ///
    /// Every verb but the page-only ones ([`ActionRights::Pick`]), as for [`Event::MenuPick`]:
    /// open a page, start a race, show a message, open another car choice.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes. The program is stopped
    /// handler fails, and when
    /// the verb is one the event does not allow.
    ///
    /// A [`CarPicker`] the game cannot show (a car the game does not have, a `start` car that
    /// is not among the offers) stops the program too, and this event is not raised for it.
    ///
    /// # Example
    ///
    /// A button of a page opens the car choice, and this event takes the answer:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::{Action, MessageKind};
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::Handlers;
    /// use rc2k_program::page::PageEventIn;
    /// use rc2k_program::picker::{CarOffer, CarPickedIn, CarPicker};
    /// use rc2k_program::registration::InitIn;
    ///
    /// /// This program's number for the button "Choose a car" on its page.
    /// const CHOOSE_CAR_BUTTON: u32 = 12;
    /// /// This program's number for this car choice, told back in `car.picked`.
    /// const GARAGE_CHOICE: u64 = 1;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `widget_worked` when the player works a widget of one of my pages."
    ///     handlers.page_event(widget_worked);
    ///     // "Call `car_picked` when a car choice I opened is left."
    ///     handlers.car_picked(car_picked);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::PageEvent`: the button opens the car choice.
    /// fn widget_worked(worked: PageEventIn) -> Result<Action, Failure> {
    ///     if worked.token != CHOOSE_CAR_BUTTON {
    ///         return Ok(Action::Nothing);
    ///     }
    ///
    ///     // Two cars of the game, by their ids.
    ///     let offers = vec![CarOffer::new("game:4"), CarOffer::new("game:7")];
    ///     let mut picker = CarPicker::new(GARAGE_CHOICE, offers);
    ///     picker.title = "Choose your car".into();
    ///     Ok(Action::PickCar(Box::new(picker)))
    /// }
    ///
    /// /// The handler of `Event::CarPicked`.
    /// fn car_picked(picked: CarPickedIn) -> Result<Action, Failure> {
    ///     match picked.car {
    ///         // The id is one of the two the program offered.
    ///         Some(car) => Ok(Action::ShowMessage {
    ///             text: format!("You chose the car {car}."),
    ///             kind: MessageKind::Info,
    ///         }),
    ///         // The player left the screen with Esc.
    ///         None => Ok(Action::Nothing),
    ///     }
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::car_picked`]: crate::handlers::Handlers::car_picked
    /// [`CarPickedIn`]: crate::picker::CarPickedIn
    /// [`CarPicker`]: crate::picker::CarPicker
    /// [`CarOffer`]: crate::picker::CarOffer
    /// [`Action`]: crate::action::Action
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::PickCar`]: crate::action::Action::PickCar
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    CarPicked = 24,
    /// The program asked for a race the game cannot start, and the game tells the program why.
    ///
    /// # When
    ///
    /// Right after an answer [`Action::StartRace`] whose [`StartSpec`] is well formed but
    /// cannot be raced as things are: a rally or a car the game does not have, a mode the
    /// rally cannot be raced in, more players than the mode has, an arcade level that is not
    /// open. Once for each such answer.
    ///
    /// A [`StartSpec`] that is malformed is a refused answer instead, and stops the program:
    /// no player or more than [`MAX_PLAYERS`], an id that is not written as an id, an arcade
    /// level with a mode that is not the arcade, more than [`MAX_OPPONENTS`] opponents.
    ///
    /// # Who gets it
    ///
    /// The program that asked for the race, when it gave [`Handlers::race_refused`] a function.
    /// With none the player reads the reason as a message, with the mod's name before it, and the
    /// program goes on.
    ///
    /// # What the handler receives
    ///
    /// A [`RaceRefusedIn`]:
    ///
    /// - `token`: the token the program gave the race in its [`StartSpec`].
    /// - `reason`: why the race cannot start, as a sentence in English for the player or the
    ///   log, such as "the rally \"mymod:tour\" is not there". The sentences are not a fixed
    ///   list: show them, do not compare them.
    ///
    /// # What it must return
    ///
    /// One [`Action`]. The verb is required. With `Ok(Action::Nothing)` ([`Action::Nothing`]) the
    /// player is told nothing.
    ///
    /// # What it may do
    ///
    /// Every verb but the page-only ones ([`ActionRights::Pick`]), with one more rule: the
    /// answer must not be another [`Action::StartRace`]. The usual answer is
    /// [`Action::ShowMessage`] or [`Action::OpenPage`].
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes. The program is stopped
    /// handler fails, when the
    /// verb is one the event does not allow, and when the answer is another
    /// [`Action::StartRace`].
    ///
    /// # Example
    ///
    /// The program tells the player why its race did not start:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::{Action, MessageKind};
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::Handlers;
    /// use rc2k_program::registration::InitIn;
    /// use rc2k_program::results::RaceRefusedIn;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `race_refused` when a race I asked for cannot be started."
    ///     handlers.race_refused(race_refused);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::RaceRefused`.
    /// fn race_refused(refused: RaceRefusedIn) -> Result<Action, Failure> {
    ///     Ok(Action::ShowMessage {
    ///         text: format!("The next rally cannot start: {}.", refused.reason),
    ///         kind: MessageKind::Warning,
    ///     })
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::race_refused`]: crate::handlers::Handlers::race_refused
    /// [`MAX_PLAYERS`]: crate::limits::MAX_PLAYERS
    /// [`MAX_OPPONENTS`]: crate::limits::MAX_OPPONENTS
    /// [`RaceRefusedIn`]: crate::results::RaceRefusedIn
    /// [`StartSpec`]: crate::action::StartSpec
    /// [`Action`]: crate::action::Action
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::ShowMessage`]: crate::action::Action::ShowMessage
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`Action::StartRace`]: crate::action::Action::StartRace
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    RaceRefused = 25,
    /// A series the program started ([`CourseRef::Series`]) reached a point where the game's
    /// championship saves, and the game gives the program the state to go on from there.
    ///
    /// # When
    ///
    /// Where the game's own championship saves the player's game: at the review menu after a
    /// stage that a service follows, at the end of each rally (after its championship tables),
    /// and when the player picks the review menu's save item. The player is not asked for a
    /// name or a slot: the state goes to the program.
    ///
    /// # Who gets it
    ///
    /// The program that started the series, when it gave [`Handlers::series_progress`] a
    /// function. Only the program that started it: a registration with [`Races::All`] hears of
    /// its own series alone, as the state is of no use to another program.
    ///
    /// # What the handler receives
    ///
    /// A [`SeriesProgressIn`]:
    ///
    /// - `token`: the token the program gave the series in its [`StartSpec`].
    /// - `rally`, `rallies`, `stages_done`: where the series goes on from: the rally (from 1) and
    ///   how many of its stages are behind the player.
    /// - `asked`: whether the player picked the review menu's save item (else the game saved on
    ///   its own).
    /// - `players`: each player's name (to keep a state for each group of players) and car, and
    ///   how the player stands in the series' tables so far (`overall_place`, `class_place`,
    ///   `overall_points`, `class_points`), to show beside a saved state.
    /// - `state`: the game's own record of the series so far. Keep it as it is, and give it back
    ///   in [`Series::resume`] with the same series to go on from this point.
    ///
    /// # What it must return
    ///
    /// One [`Action`]: [`Action::Nothing`], or a notice for the player. With no function for the
    /// event the series runs all the same, and cannot be resumed.
    ///
    /// # What it may do
    ///
    /// Tell the player something ([`ActionRights::Notices`]): [`Action::ShowMessage`] is shown at
    /// once, the page of [`Action::OpenPage`] when the player is back on the program's pages.
    /// Keep the state in the program's store ([`guest::store_put`]), which the game writes to the
    /// player's saved data.
    ///
    /// # Limits and failures
    ///
    /// As for [`Event::RallyFinished`]: [`INTERFACE_FUEL_PER_CALL`] instructions,
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, an answer of at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes; a handler that fails is stopped
    /// ([When a handler fails](Event#when-a-handler-fails)), and the series goes on without it.
    ///
    /// # Example
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::Action;
    /// use rc2k_program::guest::{self, Failure};
    /// use rc2k_program::handlers::{Handlers, Races};
    /// use rc2k_program::registration::InitIn;
    /// use rc2k_program::results::SeriesProgressIn;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Give me the state of my series wherever the game would save it."
    ///     handlers.series_progress(Races::Own, series_progress);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::SeriesProgress`: one saved state for each group of players.
    /// fn series_progress(progress: SeriesProgressIn) -> Result<Action, Failure> {
    ///     let names: Vec<&str> = progress.players.iter().map(|p| p.name.as_str()).collect();
    ///     let key = format!("series/{}", names.join("+"));
    ///     guest::store_put(&key, &progress.state)?;
    ///     Ok(Action::Nothing)
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`CourseRef::Series`]: crate::action::CourseRef::Series
    /// [`Series::resume`]: crate::action::Series::resume
    /// [`Handlers::series_progress`]: crate::handlers::Handlers::series_progress
    /// [`Races::All`]: crate::handlers::Races::All
    /// [`SeriesProgressIn`]: crate::results::SeriesProgressIn
    /// [`StartSpec`]: crate::action::StartSpec
    /// [`Action`]: crate::action::Action
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::ShowMessage`]: crate::action::Action::ShowMessage
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`guest::store_put`]: crate::guest
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    SeriesProgress = 26,
    /// A game screen the program showed was closed, and the game tells the program how.
    ///
    /// # When
    ///
    /// Once for each [`Action::ShowScreen`] the program answered with: when the player answers
    /// the screen or leaves it with Esc. A screen the game could not show (it stopped the
    /// program, or told the player why not now) is not closed and raises nothing.
    ///
    /// # Who gets it
    ///
    /// The program that showed the screen, when it gave [`Handlers::screen_closed`] a function.
    /// A program that answers with [`Action::ShowScreen`] and gave no function for this event
    /// is stopped when the screen closes.
    ///
    /// # What the handler receives
    ///
    /// A [`ScreenClosedIn`]:
    ///
    /// - `token`: the token the program wrote in its [`ScreenSpec`], so it knows which of its
    ///   screens is closed.
    /// - `answer`: what the player did, a [`ScreenAnswer`]. Each screen of [`GameScreen`] says
    ///   which answers it gives: a question gives [`ScreenAnswer::Yes`] or
    ///   [`ScreenAnswer::No`], a picture [`ScreenAnswer::Continue`], and every screen
    ///   [`ScreenAnswer::Back`] when the player leaves it with Esc.
    ///
    /// # What it must return
    ///
    /// One [`Action`]. The verb is required: to do nothing, return `Ok(Action::Nothing)`
    /// ([`Action::Nothing`]). The player is then back where the screen was opened from (the
    /// menu, or the program's page, which is built again).
    ///
    /// # What it may do
    ///
    /// Every verb but the page-only ones ([`ActionRights::Pick`]), as for [`Event::MenuPick`]:
    /// show a message, open a page, start a race, show another screen. Screens shown one after
    /// another are the program's own flow: each one's answer decides the next.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes. The program is stopped when the handler fails, and
    /// when the verb is one the event does not allow.
    ///
    /// # Example
    ///
    /// A button of a page shows a picture on the game's picture screen, and this event takes
    /// the player back to the page or on to another page:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::Action;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::handlers::Handlers;
    /// use rc2k_program::page::{PageEventIn, PictureSource};
    /// use rc2k_program::registration::InitIn;
    /// use rc2k_program::screen::{GameScreen, PictureScreen, ScreenAnswer, ScreenClosedIn, ScreenSpec};
    ///
    /// /// This program's number for the button "Show the poster" on its page.
    /// const POSTER_BUTTON: u32 = 12;
    /// /// This program's number for the poster's screen, told back in `screen.closed`.
    /// const POSTER: u64 = 1;
    /// /// The program's page that comes after the poster.
    /// const ENTRY_LIST_PAGE: u32 = 2;
    ///
    /// fn init(_game: InitIn) -> Result<Handlers, Failure> {
    ///     let mut handlers = Handlers::new();
    ///     // "Call `widget_worked` when the player works a widget of one of my pages."
    ///     handlers.page_event(widget_worked);
    ///     // "Call `screen_closed` when a game screen I showed is closed."
    ///     handlers.screen_closed(screen_closed);
    ///     Ok(handlers)
    /// }
    ///
    /// /// The handler of `Event::PageEvent`: the button shows the poster, a PNG of the mod's
    /// /// own `programs/` folder.
    /// fn widget_worked(worked: PageEventIn) -> Result<Action, Failure> {
    ///     if worked.token != POSTER_BUTTON {
    ///         return Ok(Action::Nothing);
    ///     }
    ///     let mut poster = PictureScreen::new(PictureSource::Own("programs/poster.png".into()));
    ///     poster.title = "Welcome".into();
    ///     let spec = ScreenSpec::new(POSTER, GameScreen::Picture(poster));
    ///     Ok(Action::ShowScreen(Box::new(spec)))
    /// }
    ///
    /// /// The handler of `Event::ScreenClosed`.
    /// fn screen_closed(closed: ScreenClosedIn) -> Result<Action, Failure> {
    ///     match (closed.token, closed.answer) {
    ///         // Enter on the poster: on to the entry list.
    ///         (POSTER, ScreenAnswer::Continue) => Ok(Action::OpenPage(ENTRY_LIST_PAGE)),
    ///         // Esc: back to the page the button is on.
    ///         _ => Ok(Action::Nothing),
    ///     }
    /// }
    ///
    /// rc2k_program::interface_program!(init);
    /// # }
    /// ```
    ///
    /// [`Handlers::screen_closed`]: crate::handlers::Handlers::screen_closed
    /// [`ScreenClosedIn`]: crate::screen::ScreenClosedIn
    /// [`ScreenSpec`]: crate::screen::ScreenSpec
    /// [`ScreenAnswer`]: crate::screen::ScreenAnswer
    /// [`ScreenAnswer::Yes`]: crate::screen::ScreenAnswer::Yes
    /// [`ScreenAnswer::No`]: crate::screen::ScreenAnswer::No
    /// [`ScreenAnswer::Continue`]: crate::screen::ScreenAnswer::Continue
    /// [`ScreenAnswer::Back`]: crate::screen::ScreenAnswer::Back
    /// [`GameScreen`]: crate::screen::GameScreen
    /// [`Action`]: crate::action::Action
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::ShowScreen`]: crate::action::Action::ShowScreen
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    ScreenClosed = 27,
    /// The game needs a course that a program builds, and asks the course builder for it.
    ///
    /// This is the one event of the other kind of program, the course builder
    /// ([`Kind::CourseBuilder`]), and the one event that is part of play ([`Class::Play`]).
    ///
    /// # When
    ///
    /// When a race is loaded on a course a mod's program builds, and when the stage editor
    /// opens such a course. The game keeps a built course on disk and uses it again while
    /// the program, its input and the files it read are the same, so the builder is not called
    /// for every race.
    ///
    /// # Who gets it
    ///
    /// A course builder: a program whose entry in the mod's manifest has
    /// `kind = "course_builder"`. It is not given to [`Handlers`](crate::handlers::Handlers) like
    /// the other events. The program is made with [`course_builder!`](crate::course_builder) of one
    /// function, which the game calls for this event. An interface program cannot take this event:
    /// [`Handlers`](crate::handlers::Handlers) has no method for it, and the game refuses a
    /// registration of it.
    ///
    /// # What the handler receives
    ///
    /// A [`BuildIn`]: the stages the course is made of (`stages`), the arguments the rally gives
    /// (`args`), and what the stage editor adds (`editor`).
    ///
    /// # What it must return
    ///
    /// A [`Course`]: the whole course (its course file, its banks, its sections, its timed
    /// lines and, in `parts`, what a course of several stages may need besides: textures,
    /// pictures, the map).
    ///
    /// # What it may do
    ///
    /// Read the game's files ([`guest::read_file`]), move the loading bar
    /// ([`guest::progress`]) and write to the log ([`guest::log`]). It has no queries and no
    /// store: [`guest::query`] and [`guest::store_get`] answer
    /// [`Error::NotAllowed`](crate::error::Error::NotAllowed).
    ///
    /// The game starts a new instance of the program for each call, so nothing is kept in its
    /// memory from one build to the next. The handler must give the same course for the same
    /// input and the same files: a replay of a race on the course builds it again, and every
    /// machine of a network race builds it. Float arithmetic is the same on every machine (a
    /// result that is not a number is one fixed value, whatever the processor); the course
    /// itself must hold no number that is not a number.
    ///
    /// # Limits and failures
    ///
    /// A build has far more room than a call of an interface program: it runs on a thread of
    /// its own behind a loading bar, for minutes if it must, and the player can cancel it
    /// ([`guest::progress`] then answers [`Error::Cancelled`](crate::error::Error::Cancelled),
    /// and the handler should return). Its limits are
    /// [`BUILDER_FUEL`](crate::limits::BUILDER_FUEL) instructions,
    /// [`BUILDER_SECONDS`](crate::limits::BUILDER_SECONDS) seconds and
    /// [`BUILDER_MEMORY_BYTES`](crate::limits::BUILDER_MEMORY_BYTES) of memory; what it reads is
    /// held to [`MAX_FILE_BYTES`](crate::limits::MAX_FILE_BYTES) and the read limits beside it,
    /// and the course to [`MAX_BUILDER_OUTPUT_BYTES`](crate::limits::MAX_BUILDER_OUTPUT_BYTES) and
    /// the course limits after it.
    ///
    /// When the handler fails or the game refuses the course, the race is not started and the
    /// player reads: "The course of *rally* could not be built: *reason*". The program is not
    /// stopped: the next build calls it again.
    ///
    /// # Example
    ///
    /// The shape of a course builder. [`builder`](crate::builder) has a whole one, with the rally's
    /// file that names it; this one reads one of a stage's files and returns it as the course.
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::builder::{BuildIn, Course};
    /// use rc2k_program::guest::{self, Failure};
    ///
    /// /// The handler of `Event::CourseBuild`.
    /// fn build_course(job: BuildIn) -> Result<Course, Failure> {
    ///     let stage = job.stages.first().ok_or("the rally has no stage")?;
    ///     // Half of the work is done when the file is read: the loading bar says so.
    ///     guest::progress(0, 2)?;
    ///     let course_file = guest::read_file(&stage.course_file())?;
    ///     guest::progress(1, 2)?;
    ///     Ok(Course::new(course_file))
    /// }
    ///
    /// // Connects `build_course` to the game.
    /// rc2k_program::course_builder!(build_course);
    /// # }
    /// ```
    ///
    /// [`BuildIn`]: crate::builder::BuildIn
    /// [`Course`]: crate::builder::Course
    /// [`guest::read_file`]: crate::guest::read_file
    /// [`guest::progress`]: crate::guest::progress
    /// [`guest::log`]: crate::guest::log
    /// [`guest::query`]: crate::guest::query
    /// [`guest::store_get`]: crate::guest::store_get
    CourseBuild = 64,
}

impl Event {
    /// Every event of this version of the crate, in the order of their codes.
    pub const ALL: [Event; 16] = [
        Event::MenuEntries,
        Event::MenuPick,
        Event::PageBuild,
        Event::PageEvent,
        Event::HudFrame,
        Event::DebugSection,
        Event::RaceStarted,
        Event::StageFinished,
        Event::RaceFinished,
        Event::RallyFinished,
        Event::RallyService,
        Event::CarPicked,
        Event::RaceRefused,
        Event::SeriesProgress,
        Event::ScreenClosed,
        Event::CourseBuild,
    ];

    /// The event's number: what a registration is written with. It never changes.
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// The event a number stands for. `None`: a number that is no event of this version of the
    /// crate.
    pub fn from_code(code: u32) -> Option<Event> {
        Self::ALL.into_iter().find(|e| e.code() == code)
    }

    /// The event's name, as the game's log and its notices to the player say it: `menu.entries`
    /// for [`Event::MenuEntries`], and so on.
    pub const fn name(self) -> &'static str {
        match self {
            Event::MenuEntries => "menu.entries",
            Event::MenuPick => "menu.pick",
            Event::PageBuild => "page.build",
            Event::PageEvent => "page.event",
            Event::HudFrame => "hud.frame",
            Event::DebugSection => "debug.section",
            Event::RaceStarted => "race.started",
            Event::StageFinished => "stage.finished",
            Event::RaceFinished => "race.finished",
            Event::RallyFinished => "rally.finished",
            Event::RallyService => "rally.service",
            Event::CarPicked => "car.picked",
            Event::RaceRefused => "race.refused",
            Event::SeriesProgress => "series.progress",
            Event::ScreenClosed => "screen.closed",
            Event::CourseBuild => "course.build",
        }
    }

    /// Whether the event is part of play: [`Class::Play`] for [`Event::CourseBuild`],
    /// [`Class::Presentation`] for every other event.
    pub const fn class(self) -> Class {
        match self {
            Event::CourseBuild => Class::Play,
            _ => Class::Presentation,
        }
    }

    /// The kind of program that handles the event: [`Kind::CourseBuilder`] for
    /// [`Event::CourseBuild`], [`Kind::Interface`] for every other event.
    pub const fn kind(self) -> Kind {
        match self {
            Event::CourseBuild => Kind::CourseBuilder,
            _ => Kind::Interface,
        }
    }

    /// Which verbs the event's answer may hold. The table of the verbs for each of the rights
    /// is at [`ActionRights`].
    pub const fn rights(self) -> ActionRights {
        match self {
            Event::PageEvent => ActionRights::Page,
            Event::MenuPick | Event::CarPicked | Event::RaceRefused | Event::ScreenClosed => {
                ActionRights::Pick
            }
            Event::StageFinished
            | Event::RaceFinished
            | Event::RallyFinished
            | Event::RallyService
            | Event::SeriesProgress => ActionRights::Notices,
            _ => ActionRights::None,
        }
    }

    /// What a handler of the event must answer.
    pub const fn reply(self) -> Reply {
        match self {
            Event::MenuEntries => Reply::Entries,
            Event::MenuPick
            | Event::PageEvent
            | Event::CarPicked
            | Event::RaceRefused
            | Event::ScreenClosed => Reply::Action { required: true },
            Event::PageBuild => Reply::Page,
            Event::HudFrame => Reply::Draw,
            Event::DebugSection => Reply::Debug,
            Event::CourseBuild => Reply::Course,
            Event::RaceStarted => Reply::Nothing,
            _ => Reply::Action { required: false },
        }
    }

    /// The kind of parameter a registration of the event carries: a place for
    /// [`Event::MenuEntries`], a HUD piece for [`Event::HudFrame`], none for the others. A race
    /// event ([`Event::is_race_event`]) may carry
    /// [`Param::AllRaces`](crate::registration::Param::AllRaces) in place of none; see
    /// [`Event::takes`].
    pub const fn param(self) -> ParamKind {
        match self {
            Event::MenuEntries => ParamKind::Place,
            Event::HudFrame => ParamKind::Piece,
            _ => ParamKind::None,
        }
    }

    /// Whether a registration of the event may carry a parameter of `kind`: the event's own kind
    /// ([`Event::param`]), or [`ParamKind::AllRaces`] for a race event. When the game starts a
    /// program it refuses one that registers an event with any other, and the program is
    /// stopped.
    pub const fn takes(self, kind: ParamKind) -> bool {
        match kind {
            ParamKind::AllRaces => self.is_race_event(),
            ParamKind::None => matches!(self.param(), ParamKind::None),
            ParamKind::Place => matches!(self.param(), ParamKind::Place),
            ParamKind::Piece => matches!(self.param(), ParamKind::Piece),
        }
    }

    /// Whether the event is one of the six that tell a program of a race:
    /// [`Event::RaceStarted`], [`Event::StageFinished`], [`Event::RaceFinished`],
    /// [`Event::RallyFinished`], [`Event::RallyService`] and [`Event::SeriesProgress`].
    /// Registered with [`Param::None`](crate::registration::Param::None) they are raised only for
    /// the races the program itself started; registered with
    /// [`Param::AllRaces`](crate::registration::Param::AllRaces), for every race (but
    /// [`Event::SeriesProgress`], which is always only for the program that started the series,
    /// and [`Event::RallyService`], whose page is always the starting program's: the others
    /// may only answer it with a notice).
    pub const fn is_race_event(self) -> bool {
        matches!(
            self,
            Event::RaceStarted
                | Event::StageFinished
                | Event::RaceFinished
                | Event::RallyFinished
                | Event::RallyService
                | Event::SeriesProgress
        )
    }

    /// Whether a program of `kind` handles the event. When the game starts a program it refuses
    /// one that registers an event of another kind, and the program is stopped.
    #[doc(hidden)]
    pub const fn belongs_to(self, kind: Kind) -> bool {
        self.kind() as u32 == kind as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_names_are_unique_and_round_trip() {
        for (n, e) in Event::ALL.into_iter().enumerate() {
            assert_eq!(Event::from_code(e.code()), Some(e));
            for other in &Event::ALL[..n] {
                assert_ne!(other.code(), e.code());
                assert_ne!(other.name(), e.name());
            }
        }
        assert_eq!(Event::from_code(0), None);
        assert_eq!(Event::from_code(7), None);
        for retired in [16, 17, 22] {
            assert_eq!(Event::from_code(retired), None);
        }
    }

    #[test]
    fn only_the_course_build_is_play_and_it_alone_is_the_builders() {
        for e in Event::ALL {
            assert_eq!(e.class() == Class::Play, e == Event::CourseBuild);
            assert_eq!(e.kind() == Kind::CourseBuilder, e == Event::CourseBuild);
            assert!(e.belongs_to(e.kind()));
        }
    }

    #[test]
    fn an_event_takes_its_own_parameter_and_a_race_event_all_races_too() {
        const KINDS: [ParamKind; 4] = [
            ParamKind::None,
            ParamKind::Place,
            ParamKind::Piece,
            ParamKind::AllRaces,
        ];
        for e in Event::ALL {
            for kind in KINDS {
                let fits = kind == e.param() || (kind == ParamKind::AllRaces && e.is_race_event());
                assert_eq!(e.takes(kind), fits, "{} {kind:?}", e.name());
            }
            if e.is_race_event() {
                assert_eq!(e.param(), ParamKind::None, "{}", e.name());
            }
        }
        assert!(!Event::MenuEntries.takes(ParamKind::None));
        assert!(!Event::HudFrame.takes(ParamKind::Place));
        assert!(Event::RallyService.takes(ParamKind::AllRaces));
    }

    #[test]
    fn a_play_event_has_no_verbs_and_a_pick_is_required_to_say_one() {
        for e in Event::ALL {
            if e.class() == Class::Play {
                assert_eq!(e.rights(), ActionRights::None);
            }
            let required = matches!(e.reply(), Reply::Action { required: true });
            assert_eq!(
                required,
                matches!(e.rights(), ActionRights::Pick | ActionRights::Page)
            );
            if matches!(e.reply(), Reply::Action { .. }) {
                assert_ne!(e.rights(), ActionRights::None, "{}", e.name());
            }
        }
    }
}
