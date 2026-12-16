//! The events: the moments at which the game calls a program.
//!
//! A program never runs on its own. It tells the game, once, which events it wants to be called
//! for (its registrations, see [`registration`](crate::registration)), and the game then calls
//! it each time one of them happens: a menu is opened, the player picks an entry, a frame of the
//! race is drawn, a race ends. [`Event`] is the list of these moments and says, for each one,
//! when it happens, what the program is given and what it must answer.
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
    /// player's outside a page: a menu entry picked, a car chosen, a race that could not start.
    Pick,
    /// Every verb. The rights of [`Event::PageEvent`]: the player worked a widget of one of the
    /// program's own pages.
    Page,
}

/// What a handler of an event must answer: which record its output block holds.
///
/// [`Event::reply`] gives the reply of an event. Each kind of reply has a type in this crate
/// that writes the block, named at each variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Reply {
    /// The entries to add to a menu: an [`EntriesOut`](crate::menu::EntriesOut), written with
    /// [`EntriesOut::block`](crate::menu::EntriesOut::block).
    Entries,
    /// One verb: an [`Action`](crate::action::Action), written with
    /// [`Action::block`](crate::action::Action::block).
    Action {
        /// Whether the answer must hold a verb. `true`: an answer with no verb in it (no bytes
        /// at all, say) is refused; a handler with nothing to do answers
        /// [`Action::Nothing`](crate::action::Action::Nothing). `false`: an answer with no verb
        /// in it (`Ok(Vec::new())`) is taken as `Action::Nothing`.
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
    /// A whole course: the records of [`tags::course_builder`](crate::tags::course_builder) and
    /// [`built`](crate::built).
    Course,
    /// Nothing: the handler returns `Ok(Vec::new())`. An answer that holds a record is refused.
    Nothing,
}

/// The kinds of parameter a registration can carry, without their values.
///
/// A registration names an event, a handler and a parameter ([`Param`]). Which kind of parameter
/// an event wants is [`Event::param`], and [`Event::takes`] says whether a kind fits an event.
/// The game refuses, when it starts the program, a registration whose parameter does not fit its
/// event.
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
/// answers with the program's registrations: for each event it wants, a number of its own choice
/// (the **handler**) and, for some events, a parameter. From then on, each time the event
/// happens, the game calls the program's `call` function with that number and with the event's
/// input, and `call` returns the event's answer.
///
/// The input and the answer are both a **block**: a run of bytes. A program does not read or
/// write the bytes itself. Each event's input has a type in this crate with a `parse` function,
/// and each answer has a type with a `block` function.
///
/// A whole program that registers one event and answers it:
///
/// ```
/// # #[cfg(feature = "guest")] {
/// use rc2k_program::event::Event;
/// use rc2k_program::guest::Failure;
/// use rc2k_program::registration::{InitIn, InitOut, Param};
/// use rc2k_program::results::StartedIn;
///
/// /// This program's number for its one handler. The game passes it back in each call.
/// const RACE_STARTED: u32 = 1;
///
/// /// Called once, when the game starts the program.
/// fn init(_game: InitIn) -> Result<InitOut, Failure> {
///     // "Call handler 1 each time a race starts, whoever started it."
///     Ok(InitOut::new().on(Event::RaceStarted, RACE_STARTED, Param::AllRaces))
/// }
///
/// /// Called for each event the program registered.
/// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
///     match handler {
///         RACE_STARTED => race_started(input),
///         other => Err(Failure(format!("handler {other} was not registered"))),
///     }
/// }
///
/// /// The handler of `Event::RaceStarted`.
/// fn race_started(input: &[u8]) -> Result<Vec<u8>, Failure> {
///     // The input of this event is a `StartedIn`.
///     let started = StartedIn::parse(input).ok_or("the input is not a race.started input")?;
///     rc2k_program::guest::log(
///         rc2k_program::guest::Level::Info,
///         &format!("a race started, token {}", started.token),
///     );
///     // This event takes no answer.
///     Ok(Vec::new())
/// }
///
/// rc2k_program::interface_program!(init, call);
/// # }
/// ```
///
/// # What each event's documentation says
///
/// - **When**: what the player does that makes the game raise the event.
/// - **Who gets it**: the registration a program needs.
/// - **What the handler receives**: the type of the input and what the game puts in it.
/// - **What it must return**: the type of the answer and what the game checks in it.
/// - **What it may do**: the verbs allowed in the answer ([`ActionRights`]).
/// - **Limits and failures**: how long the handler may run, and what a mistake costs.
/// - **Example**: the registration and the handler, in one program.
///
/// # What every handler may do
///
/// While it runs, a handler of an interface program may call the game's functions in
/// [`guest`](crate::guest): ask the game what it has
/// ([`guest::query`](crate::guest::query), at most
/// [`MAX_QUERIES_PER_CALL`](crate::limits::MAX_QUERIES_PER_CALL) times in one call), read and
/// write the mod's own store ([`guest::store_get`](crate::guest::store_get),
/// [`guest::store_put`](crate::guest::store_put)), read the files of its own mod's `programs`
/// folder, and write to the game's log ([`guest::log`](crate::guest::log)).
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
/// A HUD frame is forgiven twice; see [`Event::HudFrame`].
///
/// # The codes
///
/// Each event has a number ([`Event::code`]) and a name ([`Event::name`]). The number of an
/// event never changes, and the number of an event that was taken out of the list is never given
/// to another: this is why the numbers have gaps.
///
/// The list grows with the game. A `match` over it in a program needs a `_ =>` arm.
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
    /// The program that registered the event with [`Param::Place`] of the place. One
    /// registration for each place; a program that wants both places registers the event twice,
    /// with two handlers. A program that registered none adds nothing to the place.
    ///
    /// # What the handler receives
    ///
    /// An [`EntriesIn`], read with [`EntriesIn::parse`]:
    ///
    /// - `place`: the place being filled, the one the handler was registered for.
    /// - `base`: the game's own rows of the place, each with its key and its label in the
    ///   player's language. For [`Place::RallyModes`] the keys are `rally.simple`,
    ///   `rally.simulation`, `rally.simulation_next`, `rally.arcade` and `rally.time_trial`, in
    ///   that order. For [`Place::ModsPages`] the list is empty.
    /// - `state`: not filled in at this call (page 0, no entry, one player, no cars).
    /// - `drive_documents`: the documents of the drives whose course this mod builds; see
    ///   [`DriveDocument`].
    ///
    /// # What it must return
    ///
    /// An [`EntriesOut`], written with [`EntriesOut::block`]. Its `add` holds at most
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
    ///   player cannot pick it. The reason is shown as written: `text:<key>` is not looked up
    ///   for it.
    ///
    /// The rally modes menu has room for three added entries from all the mods together.
    ///
    /// To add nothing, return an [`EntriesOut`] with no entry, or `Ok(Vec::new())`.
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
    /// not have, a key used twice, or a fourth entry in the rally modes menu.
    ///
    /// # Example
    ///
    /// One entry in the rally modes menu, after the game's time trial:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, Place};
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    ///
    /// /// This program's number for the handler that lists its entry.
    /// const RALLY_MODES_ENTRIES: u32 = 1;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 1 each time the rally modes menu opens."
    ///     Ok(InitOut::new().on(
    ///         Event::MenuEntries,
    ///         RALLY_MODES_ENTRIES,
    ///         Param::Place(Place::RallyModes),
    ///     ))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         RALLY_MODES_ENTRIES => rally_modes_entries(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::MenuEntries` for `Place::RallyModes`.
    /// fn rally_modes_entries(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let _menu = EntriesIn::parse(input).ok_or("the input is not a menu.entries input")?;
    ///
    ///     // The entry "Career", listed after the game's time trial.
    ///     let mut career = Entry::new("career", "Career");
    ///     career.order = Order::After("rally.time_trial".into());
    ///
    ///     let mut answer = EntriesOut::new();
    ///     answer.add.push(career);
    ///     Ok(answer.block()?)
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Place`]: crate::menu::Place
    /// [`Place::RallyModes`]: crate::menu::Place::RallyModes
    /// [`Place::ModsPages`]: crate::menu::Place::ModsPages
    /// [`Param::Place`]: crate::registration::Param::Place
    /// [`EntriesIn`]: crate::menu::EntriesIn
    /// [`EntriesIn::parse`]: crate::menu::EntriesIn::parse
    /// [`DriveDocument`]: crate::menu::DriveDocument
    /// [`EntriesOut`]: crate::menu::EntriesOut
    /// [`EntriesOut::block`]: crate::menu::EntriesOut::block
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
    /// The program that added the entry, when it registered the event with [`Param::None`]. One
    /// registration answers the picks of every place. With no registration the pick does
    /// nothing.
    ///
    /// # What the handler receives
    ///
    /// A [`PickIn`], read with [`PickIn::parse`]:
    ///
    /// - `pick.place`: the menu the entry is in.
    /// - `pick.key`: the entry's key, as the program wrote it in its [`Entry`].
    /// - `pick.player`: 0 at this call.
    /// - `pick.page`: 0 for the rally modes menu. On the Mods page, which screen of the mod's
    ///   list of entries was showing, counted from 0.
    /// - `state`: only `state.entry` is filled in, with the entry's whole id, `modid:key`.
    ///
    /// # What it must return
    ///
    /// One [`Action`], written with [`Action::block`]. The verb is required: an answer with no
    /// verb (`Ok(Vec::new())`) is refused. To do nothing, answer [`Action::Nothing`].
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
    /// - [`Action::OpenEditor`] only with a mode this program registered.
    ///
    /// # Limits and failures
    ///
    /// The call may run [`INTERFACE_FUEL_PER_CALL`] instructions and
    /// [`INTERFACE_MILLIS_PER_CALL`] milliseconds, and its answer is at most
    /// [`MAX_INTERFACE_OUTPUT_BYTES`] bytes.
    ///
    /// The program is stopped ([When a handler fails](Event#when-a-handler-fails)) when the
    /// handler fails, when the answer has no verb, and when the verb is one the event does not
    /// allow or breaks one of the two rules above.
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
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::menu::PickIn;
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    ///
    /// /// This program's number for the handler that answers a pick.
    /// const ENTRY_PICKED: u32 = 2;
    /// /// This program's number for its first page.
    /// const CAREER_PAGE: u32 = 1;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 2 when the player picks one of my entries."
    ///     Ok(InitOut::new().on(Event::MenuPick, ENTRY_PICKED, Param::None))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         ENTRY_PICKED => entry_picked(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::MenuPick`.
    /// fn entry_picked(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let picked = PickIn::parse(input).ok_or("the input is not a menu.pick input")?;
    ///
    ///     // `pick.key` is the key the program gave the entry in its `Entry`.
    ///     let answer = if picked.pick.key == "career" {
    ///         Action::OpenPage(CAREER_PAGE)
    ///     } else {
    ///         Action::Nothing
    ///     };
    ///     Ok(answer.block()?)
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Param::None`]: crate::registration::Param::None
    /// [`PickIn`]: crate::menu::PickIn
    /// [`PickIn::parse`]: crate::menu::PickIn::parse
    /// [`Entry`]: crate::menu::Entry
    /// [`Action`]: crate::action::Action
    /// [`Action::block`]: crate::action::Action::block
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
    /// The program whose page it is, when it registered the event with [`Param::None`]. One
    /// registration builds all the program's pages. A program that opens a page and registered
    /// no handler for this event is stopped.
    ///
    /// # What the handler receives
    ///
    /// A [`PageBuildIn`], read with [`PageBuildIn::parse`]:
    ///
    /// - `page`: the number the program gave [`Action::OpenPage`]. The game gives the numbers
    ///   no meaning.
    ///
    /// # What it must return
    ///
    /// A [`Page`], written with [`Page::block`]: a title and at most [`MAX_PAGE_WIDGETS`]
    /// widgets, from the top of the screen down. A page is required: `Ok(Vec::new())` is
    /// refused.
    ///
    /// - Each widget the player can work has a `token`, a number of the program's own choice
    ///   that [`Event::PageEvent`] is told. No two widgets of a page have the same token.
    /// - The title and the labels may be `text:<key>`, for the words of the mod's language
    ///   files in the player's language.
    /// - All the texts of the page together are at most [`MAX_PAGE_TEXT_BYTES`] bytes, and all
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
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::page::{Page, PageBuildIn, Widget};
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    ///
    /// /// This program's number for the handler that builds its pages.
    /// const BUILD_PAGE: u32 = 3;
    /// /// This program's number for its first page.
    /// const CAREER_PAGE: u32 = 1;
    /// /// This program's number for the button "Next race" on that page.
    /// const NEXT_RACE_BUTTON: u32 = 10;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 3 each time one of my pages is shown."
    ///     Ok(InitOut::new().on(Event::PageBuild, BUILD_PAGE, Param::None))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         BUILD_PAGE => build_page(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::PageBuild`.
    /// fn build_page(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let asked = PageBuildIn::parse(input).ok_or("the input is not a page.build input")?;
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
    ///     let page = Page::new("Career", widgets);
    ///     Ok(page.block()?)
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Widget`]: crate::page::Widget
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`Param::None`]: crate::registration::Param::None
    /// [`PageBuildIn`]: crate::page::PageBuildIn
    /// [`PageBuildIn::parse`]: crate::page::PageBuildIn::parse
    /// [`Page`]: crate::page::Page
    /// [`Page::block`]: crate::page::Page::block
    /// [`MAX_PAGE_WIDGETS`]: crate::limits::MAX_PAGE_WIDGETS
    /// [`MAX_PAGE_TEXT_BYTES`]: crate::limits::MAX_PAGE_TEXT_BYTES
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
    /// The program whose page it is, when it registered the event with [`Param::None`]. One
    /// registration answers the widgets of all the program's pages. A program that opens a page
    /// and registered no handler for this event is stopped when the player works a widget.
    ///
    /// # What the handler receives
    ///
    /// A [`PageEventIn`], read with [`PageEventIn::parse`]:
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
    /// One [`Action`], written with [`Action::block`]. The verb is required: an answer with no
    /// verb (`Ok(Vec::new())`) is refused. To stay on the page, answer [`Action::Nothing`]; the
    /// game then asks [`Event::PageBuild`] for the page again.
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
    /// handler fails, when the answer has no verb, and when the verb asks for what the game
    /// does not have (an option, a setting or an editor mode that is not there). The player is
    /// then back where the pages were opened from.
    ///
    /// # Example
    ///
    /// The button of the [`Event::PageBuild`] example closes the page:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::Action;
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::page::PageEventIn;
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    ///
    /// /// This program's number for the handler that answers its pages' widgets.
    /// const WIDGET_WORKED: u32 = 4;
    /// /// This program's number for the button "Back" on its page.
    /// const BACK_BUTTON: u32 = 11;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 4 when the player works a widget of one of my pages."
    ///     Ok(InitOut::new().on(Event::PageEvent, WIDGET_WORKED, Param::None))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         WIDGET_WORKED => widget_worked(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::PageEvent`.
    /// fn widget_worked(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let worked = PageEventIn::parse(input).ok_or("the input is not a page.event input")?;
    ///
    ///     // `token` is the token the program gave the widget in its `Page`.
    ///     let answer = if worked.token == BACK_BUTTON {
    ///         Action::ClosePage
    ///     } else {
    ///         Action::Nothing
    ///     };
    ///     Ok(answer.block()?)
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Param::None`]: crate::registration::Param::None
    /// [`PageEventIn`]: crate::page::PageEventIn
    /// [`PageEventIn::parse`]: crate::page::PageEventIn::parse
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
    /// [`Action::block`]: crate::action::Action::block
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
    /// - [`Valid::UntilChange`]: asked again when one of the named parts of the input changes;
    /// - [`Valid::Static`]: not asked again until the view changes (its size, the player's HUD
    ///   options).
    ///
    /// When the HUD of a mod takes long on average, the game asks it less often and tells the
    /// player.
    ///
    /// # Who gets it
    ///
    /// The program that registered the event with [`Param::Piece`] of the piece's `id`. One
    /// registration for each piece. The registrations and the manifest must agree: a program
    /// that registers a piece its manifest does not list, or leaves a piece of the manifest
    /// without a handler, is stopped when it starts. A piece's id is 1 to [`MAX_NAME_BYTES`]
    /// letters, digits, `_` and `-`.
    ///
    /// # What the handler receives
    ///
    /// A [`HudFrameIn`], read with [`HudFrameIn::parse`]:
    ///
    /// - `view`: the rectangle the piece is drawn in. Its `height` is always 600 units and its
    ///   `width` follows the shape of the view: 800 units at 4:3, about 1067 at 16:9. Every
    ///   coordinate of a drawing is in these units, not in pixels. `view.player` is the
    ///   player whose view it is (0 to 3), `view.frame` counts the frames drawn, and
    ///   `view.delta_ms` is the time since the piece was last asked for, in milliseconds.
    /// - `viewed`: the slot of the car the view follows.
    /// - `cars`: the cars of the race, at most [`MAX_HUD_CARS`], each a [`CarState`] with its
    ///   `slot`. The game fills in only the parts the manifest's `hud_inputs` asks for
    ///   (`damage`, `speed`, `times`, `position`); the fields of the other parts are 0 or
    ///   empty.
    /// - `course`: the timed places of the course and where the cars are along it, filled in
    ///   only when `hud_inputs` has `course`.
    /// - `screen`, `bar`: where the whole screen and the game's progress bar are, in the view's
    ///   units.
    ///
    /// # What it must return
    ///
    /// A list of drawing commands ([`DrawCmd`]), written into a block with [`write_draw_list`].
    /// The game draws the commands in order, the texts last, over the game's own HUD. An empty
    /// list (or `Ok(Vec::new())`) draws nothing.
    ///
    /// The list is at most [`MAX_DRAW_COMMANDS`] commands and [`MAX_HUD_OUTPUT_BYTES`] bytes,
    /// and costs at most [`MAX_VERTICES_PER_VIEW`] vertices (a rectangle or a line is 4, a
    /// polygon one for each point, a text 4 for each character). A text is at most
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
    /// A call that runs too long, or whose list the game refuses, costs the frame: the piece is
    /// not drawn in it. The third such frame among the program's last 120 HUD calls stops the
    /// program ([When a handler fails](Event#when-a-handler-fails)). A call that ran too long
    /// also loses the program its memory: the game starts it again for the next call, and tells
    /// the player once.
    ///
    /// A handler that returns `Err` or panics stops the program at once.
    ///
    /// # Example
    ///
    /// The mod's manifest lists the piece and asks for the cars' speed:
    ///
    /// ```toml
    /// [[programs]]
    /// file = "programs/speed_hud.wasm"
    /// api = 1
    /// kind = "interface"
    /// hud_inputs = ["speed"]
    ///
    /// [[hud_pieces]]
    /// id = "speed"
    /// name = "Speed in figures"
    /// per_player = true
    /// ```
    ///
    /// The program registers a handler for the piece and draws the speed at the top left:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::block::BlockWriter;
    /// use rc2k_program::draw::{DrawCmd, Point, TextAlign, Valid, write_draw_list};
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::hud::{HudFrameIn, INPUT_SPEED};
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    ///
    /// /// This program's number for the handler that draws the piece.
    /// const DRAW_SPEED: u32 = 1;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 1 to draw the piece `speed` of my manifest."
    ///     Ok(InitOut::new().on(Event::HudFrame, DRAW_SPEED, Param::Piece("speed".into())))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         DRAW_SPEED => draw_speed(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::HudFrame` for the piece `speed`.
    /// fn draw_speed(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let frame = HudFrameIn::parse(input).ok_or("the input is not a hud.frame input")?;
    ///
    ///     // The drawing stays good until a speed changes: the game does not call again before.
    ///     let mut commands = vec![DrawCmd::Meta {
    ///         valid: Valid::UntilChange(INPUT_SPEED),
    ///         rate_divisor: 1,
    ///     }];
    ///
    ///     // The car this view follows.
    ///     for car in &frame.cars {
    ///         if car.slot == frame.viewed {
    ///             commands.push(DrawCmd::Text {
    ///                 font: 1,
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
    ///
    ///     let mut block = BlockWriter::new();
    ///     write_draw_list(&commands, &mut block)?;
    ///     Ok(block.finish())
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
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
    /// [`write_draw_list`]: crate::draw::write_draw_list
    /// [`Param::Piece`]: crate::registration::Param::Piece
    /// [`HudFrameIn`]: crate::hud::HudFrameIn
    /// [`HudFrameIn::parse`]: crate::hud::HudFrameIn::parse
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
    /// The mod's interface program, when it registered the event with [`Param::None`]. With no
    /// registration the mod has no section.
    ///
    /// # What the handler receives
    ///
    /// A block with the course's timed places. Read it with [`Block::parse`] and then
    /// [`CourseIn::read`] (with 0 for its most cars: this input has no car). Each
    /// [`CoursePlace`] is a start line, a split or a finish line of a stage, with the number of
    /// its checkpoint.
    ///
    /// # What it must return
    ///
    /// A [`DebugSection`], written with [`DebugSection::block`]:
    ///
    /// - `title`: at most [`MAX_DEBUG_TITLE_BYTES`] bytes. Empty: the mod's name is shown.
    /// - `buttons`: at most [`MAX_DEBUG_BUTTONS`]. A button puts the first player's car on its
    ///   checkpoint when it is pressed. A race in which a car was put somewhere does not count,
    ///   and its replay is not saved.
    /// - `marks`: at most [`MAX_DEBUG_MARKS`]. A mark is a dot of its colour on the tab's plan
    ///   of the course, at its checkpoint.
    ///
    /// A label is 1 to [`MAX_DEBUG_LABEL_BYTES`] bytes. A button or a mark at a checkpoint the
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
    /// use rc2k_program::block::Block;
    /// use rc2k_program::course::{CourseIn, ROLE_START};
    /// use rc2k_program::debug::{DebugButton, DebugMark, DebugSection};
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    ///
    /// /// This program's number for the handler that gives the section.
    /// const DEBUG_SECTION: u32 = 1;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 1 when the debug window shows my mod's section."
    ///     Ok(InitOut::new().on(Event::DebugSection, DEBUG_SECTION, Param::None))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         DEBUG_SECTION => debug_section(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::DebugSection`.
    /// fn debug_section(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let block = Block::parse(input)?;
    ///     let course = CourseIn::read(&block, 0).ok_or("the input has no course")?;
    ///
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
    ///     Ok(section.block()?)
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Param::None`]: crate::registration::Param::None
    /// [`Block::parse`]: crate::block::Block::parse
    /// [`CourseIn::read`]: crate::course::CourseIn::read
    /// [`CoursePlace`]: crate::course::CoursePlace
    /// [`DebugSection`]: crate::debug::DebugSection
    /// [`DebugSection::block`]: crate::debug::DebugSection::block
    /// [`MAX_DEBUG_TITLE_BYTES`]: crate::limits::MAX_DEBUG_TITLE_BYTES
    /// [`MAX_DEBUG_BUTTONS`]: crate::limits::MAX_DEBUG_BUTTONS
    /// [`MAX_DEBUG_MARKS`]: crate::limits::MAX_DEBUG_MARKS
    /// [`MAX_DEBUG_LABEL_BYTES`]: crate::limits::MAX_DEBUG_LABEL_BYTES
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
    /// The program that registered the event:
    ///
    /// - with [`Param::None`]: only for the races this program started with
    ///   [`Action::StartRace`];
    /// - with [`Param::AllRaces`]: for every race, the ones the player starts from the game's
    ///   own menus and the ones other mods start too.
    ///
    /// One registration, with one of the two parameters.
    ///
    /// # What the handler receives
    ///
    /// A [`StartedIn`], read with [`StartedIn::parse`]:
    ///
    /// - `token`: the token the program gave the race in its [`StartSpec`]. 0 for a race this
    ///   program did not start.
    /// - `stage`, `stages`: for a stage of a whole rally a program started, which stage it is,
    ///   counted from 1, and how many the rally has. Both 0 for any other race.
    ///
    /// # What it must return
    ///
    /// Nothing: `Ok(Vec::new())`. An answer that holds a record is refused.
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
    /// The example at the top of [`Event`] registers this event and answers it.
    ///
    /// [`Param::None`]: crate::registration::Param::None
    /// [`Param::AllRaces`]: crate::registration::Param::AllRaces
    /// [`Action::StartRace`]: crate::action::Action::StartRace
    /// [`StartedIn`]: crate::results::StartedIn
    /// [`StartedIn::parse`]: crate::results::StartedIn::parse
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
    /// As for [`Event::RaceStarted`]: with [`Param::None`] only for the races this program
    /// started, with [`Param::AllRaces`] for every race.
    ///
    /// # What the handler receives
    ///
    /// A [`ResultsIn`], read with [`ResultsIn::parse`]. Its `results` is a [`RaceResults`]:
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
    ///
    /// # What it must return
    ///
    /// One [`Action`], written with [`Action::block`], or nothing: `Ok(Vec::new())` is taken as
    /// [`Action::Nothing`].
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
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::{self, Failure};
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    /// use rc2k_program::results::{Outcome, ResultsIn};
    ///
    /// /// This program's number for the handler that is told of a finished stage.
    /// const STAGE_FINISHED: u32 = 5;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 5 when a race I started is over."
    ///     Ok(InitOut::new().on(Event::StageFinished, STAGE_FINISHED, Param::None))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         STAGE_FINISHED => stage_finished(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::StageFinished`.
    /// fn stage_finished(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let input = ResultsIn::parse(input).ok_or("the input is not a stage.finished input")?;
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
    ///     Ok(Vec::new())
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Param::None`]: crate::registration::Param::None
    /// [`Param::AllRaces`]: crate::registration::Param::AllRaces
    /// [`ResultsIn`]: crate::results::ResultsIn
    /// [`ResultsIn::parse`]: crate::results::ResultsIn::parse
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
    /// [`Action::block`]: crate::action::Action::block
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
    /// As for [`Event::RaceStarted`]: with [`Param::None`] only for the races this program
    /// started with [`Action::StartRace`], with [`Param::AllRaces`] for every race.
    ///
    /// # What the handler receives
    ///
    /// A [`ResultsIn`], read with [`ResultsIn::parse`], filled in as for
    /// [`Event::StageFinished`]. Its `stage` and `stages` are 0.
    ///
    /// # What it must return
    ///
    /// One [`Action`], written with [`Action::block`], or nothing: `Ok(Vec::new())` is taken as
    /// [`Action::Nothing`].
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
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    /// use rc2k_program::results::{Outcome, ResultsIn};
    ///
    /// /// This program's number for the handler that is told of a finished race.
    /// const RACE_FINISHED: u32 = 6;
    /// /// This program's number for its page of results.
    /// const RESULTS_PAGE: u32 = 2;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 6 when a race I started is over."
    ///     Ok(InitOut::new().on(Event::RaceFinished, RACE_FINISHED, Param::None))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         RACE_FINISHED => race_finished(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::RaceFinished`.
    /// fn race_finished(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let input = ResultsIn::parse(input).ok_or("the input is not a race.finished input")?;
    ///
    ///     let answer = if input.results.outcome == Outcome::Finished {
    ///         // Shown when the player is back on this program's pages.
    ///         Action::OpenPage(RESULTS_PAGE)
    ///     } else {
    ///         // Read at once, before the game's own results screens.
    ///         Action::ShowMessage {
    ///             text: "The race does not count: you did not finish it.".into(),
    ///             kind: MessageKind::Info,
    ///         }
    ///     };
    ///     Ok(answer.block()?)
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Param::None`]: crate::registration::Param::None
    /// [`Param::AllRaces`]: crate::registration::Param::AllRaces
    /// [`ResultsIn`]: crate::results::ResultsIn
    /// [`ResultsIn::parse`]: crate::results::ResultsIn::parse
    /// [`Action`]: crate::action::Action
    /// [`Action::block`]: crate::action::Action::block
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
    /// - The game's own championship: when the whole championship is finished.
    ///
    /// # Who gets it
    ///
    /// With [`Param::None`], the program that started the rally. With [`Param::AllRaces`], that
    /// rally and the game's own championship too.
    ///
    /// # What the handler receives
    ///
    /// A [`ResultsIn`], read with [`ResultsIn::parse`]. What its `results` holds depends on
    /// which of the two ended.
    ///
    /// For a whole rally a program started:
    ///
    /// - `token`: the token the program gave the rally in its [`StartSpec`].
    /// - `stage`: how many stages the player finished. `stages`: how many the rally has.
    /// - `outcome`: [`Outcome::Finished`] when the player finished every stage. Else how the
    ///   last stage driven ended, or [`Outcome::Quit`] when the player left between stages.
    /// - `cars`: one [`CarResult`], the player's. When every stage was finished, its `total_ms`
    ///   is the time of the whole rally in milliseconds and its `position` the player's place
    ///   among the rally's field, from 1; else both are 0. Its `damage` and `tyre_wear` are
    ///   those the last stage driven ended with. Its `splits` are empty.
    ///
    /// For the game's own championship:
    ///
    /// - `token`, `stage` and `stages` are 0, and `outcome` is [`Outcome::Finished`].
    /// - `cars`: one [`CarResult`] for each player, with the player's total time in `total_ms`.
    ///   Its `position` is 0, and its `damage` gauges are all 0.
    ///
    /// # What it must return
    ///
    /// One [`Action`], written with [`Action::block`], or nothing: `Ok(Vec::new())` is taken as
    /// [`Action::Nothing`].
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
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    /// use rc2k_program::results::{Outcome, ResultsIn};
    ///
    /// /// This program's number for the handler that is told of a finished rally.
    /// const RALLY_FINISHED: u32 = 7;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 7 when a rally I started is over."
    ///     Ok(InitOut::new().on(Event::RallyFinished, RALLY_FINISHED, Param::None))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         RALLY_FINISHED => rally_finished(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::RallyFinished`.
    /// fn rally_finished(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let input = ResultsIn::parse(input).ok_or("the input is not a rally.finished input")?;
    ///     let results = input.results;
    ///
    ///     // A rally the player did not finish pays nothing.
    ///     if results.outcome != Outcome::Finished {
    ///         return Ok(Vec::new());
    ///     }
    ///
    ///     // The player's place among the rally's field: 1 is the winner.
    ///     let car = results.cars.first().ok_or("the results have no car")?;
    ///     let prize = match car.position {
    ///         1 => 5000,
    ///         2 => 3000,
    ///         3 => 1500,
    ///         _ => 0,
    ///     };
    ///     let answer = Action::ShowMessage {
    ///         text: format!("You finished in place {} and won {prize}.", car.position),
    ///         kind: MessageKind::Info,
    ///     };
    ///     Ok(answer.block()?)
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Param::None`]: crate::registration::Param::None
    /// [`Param::AllRaces`]: crate::registration::Param::AllRaces
    /// [`ResultsIn`]: crate::results::ResultsIn
    /// [`ResultsIn::parse`]: crate::results::ResultsIn::parse
    /// [`CarResult`]: crate::results::CarResult
    /// [`Outcome::Finished`]: crate::results::Outcome::Finished
    /// [`Outcome::Quit`]: crate::results::Outcome::Quit
    /// [`StartSpec`]: crate::action::StartSpec
    /// [`Action`]: crate::action::Action
    /// [`Action::block`]: crate::action::Action::block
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
    /// Only the program that started the rally, when it registered the event (with
    /// [`Param::None`], or with [`Param::AllRaces`], which changes nothing for this event). With
    /// no registration the game shows its own service area.
    ///
    /// # What the handler receives
    ///
    /// A [`ServiceIn`], read with [`ServiceIn::parse`]:
    ///
    /// - `token`: the token the program gave the rally in its [`StartSpec`].
    /// - `stage`: how many stages of the rally the player has finished. `stages`: how many the
    ///   rally has.
    /// - `seconds_available`: the time the service allows, in seconds.
    /// - `parts`: the [`SERVICE_PARTS`] parts of the car, each with its `damage` (0 whole to
    ///   100 gone) and the `seconds` its repair takes.
    /// - `setups`: the car's [`SETUPS`] set-up values as they are: gear ratio, tyres, ride
    ///   height, stiffness, brake balance, steering sensitivity.
    /// - `flat_seconds`: the seconds a change of each of the first four set-up values takes.
    ///
    /// # What it must return
    ///
    /// One [`Action`], written with [`Action::block`], or nothing.
    ///
    /// - [`Action::OpenPage`]: the game shows that page of the program's in place of its
    ///   service area ([`Event::PageBuild`] is asked for it). While the page and the pages
    ///   opened from it are shown, the answers to [`Event::PageEvent`] may use
    ///   [`Action::RepairParts`] and [`Action::SetSetup`]. The service ends when the program's
    ///   last page is closed ([`Action::ClosePage`], or Esc), and the rally goes on to its next
    ///   stage. The time the work took over `seconds_available` is added to the next stage's
    ///   time as a penalty.
    /// - [`Action::Nothing`], `Ok(Vec::new())` or [`Action::ShowMessage`]: no service at all.
    ///   The game's own service area is not shown either, and no message is shown.
    ///
    /// # What it may do
    ///
    /// The event allows the verbs of [`ActionRights::Notices`], and only [`Action::OpenPage`]
    /// does something. Any verb outside those rights is refused.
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
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    /// use rc2k_program::results::ServiceIn;
    ///
    /// /// This program's number for the handler that is asked for the service.
    /// const RALLY_SERVICE: u32 = 8;
    /// /// This program's number for its service page.
    /// const SERVICE_PAGE: u32 = 3;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 8 when a rally I started comes to a service."
    ///     Ok(InitOut::new().on(Event::RallyService, RALLY_SERVICE, Param::None))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         RALLY_SERVICE => rally_service(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::RallyService`.
    /// fn rally_service(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let service = ServiceIn::parse(input).ok_or("the input is not a rally.service input")?;
    ///
    ///     // A program keeps what its page will show: the time allowed and each part's damage
    ///     // and repair time. Here they only go to the log.
    ///     rc2k_program::guest::log(
    ///         rc2k_program::guest::Level::Info,
    ///         &format!("service: {} seconds allowed", service.seconds_available),
    ///     );
    ///
    ///     // The service page replaces the game's service area.
    ///     Ok(Action::OpenPage(SERVICE_PAGE).block()?)
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Param::None`]: crate::registration::Param::None
    /// [`Param::AllRaces`]: crate::registration::Param::AllRaces
    /// [`ServiceIn`]: crate::results::ServiceIn
    /// [`ServiceIn::parse`]: crate::results::ServiceIn::parse
    /// [`SERVICE_PARTS`]: crate::limits::SERVICE_PARTS
    /// [`SETUPS`]: crate::service::SETUPS
    /// [`StartSpec`]: crate::action::StartSpec
    /// [`Action`]: crate::action::Action
    /// [`Action::block`]: crate::action::Action::block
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
    /// The program that opened the screen, when it registered the event with [`Param::None`].
    /// A program that answers with [`Action::PickCar`] and registered no handler for this event
    /// is stopped.
    ///
    /// # What the handler receives
    ///
    /// A [`CarPickedIn`], read with [`CarPickedIn::parse`]:
    ///
    /// - `token`: the token the program wrote in its [`CarPicker`], so it knows which of its
    ///   questions is answered.
    /// - `car`: the id of the car chosen, as the program wrote it in its [`CarOffer`]. `None`
    ///   when the player left the screen without choosing.
    ///
    /// # What it must return
    ///
    /// One [`Action`], written with [`Action::block`]. The verb is required: an answer with no
    /// verb (`Ok(Vec::new())`) is refused. To do nothing, answer [`Action::Nothing`].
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
    /// ([When a handler fails](Event#when-a-handler-fails)) when the handler fails, when the
    /// answer has no verb, and when the verb is one the event does not allow.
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
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::page::PageEventIn;
    /// use rc2k_program::picker::{CarOffer, CarPickedIn, CarPicker};
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    ///
    /// /// This program's number for the handler that answers its pages' widgets.
    /// const WIDGET_WORKED: u32 = 4;
    /// /// This program's number for the handler that is told the car chosen.
    /// const CAR_PICKED: u32 = 9;
    /// /// This program's number for the button "Choose a car" on its page.
    /// const CHOOSE_CAR_BUTTON: u32 = 12;
    /// /// This program's number for this car choice, told back in `car.picked`.
    /// const GARAGE_CHOICE: u64 = 1;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     Ok(InitOut::new()
    ///         // "Call handler 4 when the player works a widget of one of my pages."
    ///         .on(Event::PageEvent, WIDGET_WORKED, Param::None)
    ///         // "Call handler 9 when a car choice I opened is left."
    ///         .on(Event::CarPicked, CAR_PICKED, Param::None))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         WIDGET_WORKED => widget_worked(input),
    ///         CAR_PICKED => car_picked(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::PageEvent`: the button opens the car choice.
    /// fn widget_worked(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let worked = PageEventIn::parse(input).ok_or("the input is not a page.event input")?;
    ///     if worked.token != CHOOSE_CAR_BUTTON {
    ///         return Ok(Action::Nothing.block()?);
    ///     }
    ///
    ///     // Two cars of the game, by their ids.
    ///     let offers = vec![CarOffer::new("game:4"), CarOffer::new("game:7")];
    ///     let mut picker = CarPicker::new(GARAGE_CHOICE, offers);
    ///     picker.title = "Choose your car".into();
    ///     Ok(Action::PickCar(Box::new(picker)).block()?)
    /// }
    ///
    /// /// The handler of `Event::CarPicked`.
    /// fn car_picked(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let picked = CarPickedIn::parse(input).ok_or("the input is not a car.picked input")?;
    ///
    ///     let answer = match picked.car {
    ///         // The id is one of the two the program offered.
    ///         Some(car) => Action::ShowMessage {
    ///             text: format!("You chose the car {car}."),
    ///             kind: MessageKind::Info,
    ///         },
    ///         // The player left the screen with Esc.
    ///         None => Action::Nothing,
    ///     };
    ///     Ok(answer.block()?)
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Param::None`]: crate::registration::Param::None
    /// [`CarPickedIn`]: crate::picker::CarPickedIn
    /// [`CarPickedIn::parse`]: crate::picker::CarPickedIn::parse
    /// [`CarPicker`]: crate::picker::CarPicker
    /// [`CarOffer`]: crate::picker::CarOffer
    /// [`Action`]: crate::action::Action
    /// [`Action::block`]: crate::action::Action::block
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
    /// The program that asked for the race, when it registered the event with [`Param::None`].
    /// With no registration the player reads the reason as a message, with the mod's name
    /// before it, and the program goes on.
    ///
    /// # What the handler receives
    ///
    /// A [`RaceRefusedIn`], read with [`RaceRefusedIn::parse`]:
    ///
    /// - `token`: the token the program gave the race in its [`StartSpec`].
    /// - `reason`: why the race cannot start, as a sentence in English for the player or the
    ///   log, such as "the rally \"mymod:tour\" is not there". The sentences are not a fixed
    ///   list: show them, do not compare them.
    ///
    /// # What it must return
    ///
    /// One [`Action`], written with [`Action::block`]. The verb is required: an answer with no
    /// verb (`Ok(Vec::new())`) is refused. With [`Action::Nothing`] the player is told nothing.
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
    /// ([When a handler fails](Event#when-a-handler-fails)) when the handler fails, when the
    /// answer has no verb, when the verb is one the event does not allow, and when the answer
    /// is another [`Action::StartRace`].
    ///
    /// # Example
    ///
    /// The program tells the player why its race did not start:
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::{Action, MessageKind};
    /// use rc2k_program::event::Event;
    /// use rc2k_program::guest::Failure;
    /// use rc2k_program::registration::{InitIn, InitOut, Param};
    /// use rc2k_program::results::RaceRefusedIn;
    ///
    /// /// This program's number for the handler that is told of a race that cannot start.
    /// const RACE_REFUSED: u32 = 10;
    ///
    /// fn init(_game: InitIn) -> Result<InitOut, Failure> {
    ///     // "Call handler 10 when a race I asked for cannot be started."
    ///     Ok(InitOut::new().on(Event::RaceRefused, RACE_REFUSED, Param::None))
    /// }
    ///
    /// fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match handler {
    ///         RACE_REFUSED => race_refused(input),
    ///         other => Err(Failure(format!("handler {other} was not registered"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::RaceRefused`.
    /// fn race_refused(input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     let refused = RaceRefusedIn::parse(input).ok_or("the input is not a race.refused input")?;
    ///
    ///     let answer = Action::ShowMessage {
    ///         text: format!("The next rally cannot start: {}.", refused.reason),
    ///         kind: MessageKind::Warning,
    ///     };
    ///     Ok(answer.block()?)
    /// }
    ///
    /// rc2k_program::interface_program!(init, call);
    /// # }
    /// ```
    ///
    /// [`Param::None`]: crate::registration::Param::None
    /// [`MAX_PLAYERS`]: crate::limits::MAX_PLAYERS
    /// [`MAX_OPPONENTS`]: crate::limits::MAX_OPPONENTS
    /// [`RaceRefusedIn`]: crate::results::RaceRefusedIn
    /// [`RaceRefusedIn::parse`]: crate::results::RaceRefusedIn::parse
    /// [`StartSpec`]: crate::action::StartSpec
    /// [`Action`]: crate::action::Action
    /// [`Action::block`]: crate::action::Action::block
    /// [`Action::Nothing`]: crate::action::Action::Nothing
    /// [`Action::ShowMessage`]: crate::action::Action::ShowMessage
    /// [`Action::OpenPage`]: crate::action::Action::OpenPage
    /// [`Action::StartRace`]: crate::action::Action::StartRace
    /// [`INTERFACE_FUEL_PER_CALL`]: crate::limits::INTERFACE_FUEL_PER_CALL
    /// [`INTERFACE_MILLIS_PER_CALL`]: crate::limits::INTERFACE_MILLIS_PER_CALL
    /// [`MAX_INTERFACE_OUTPUT_BYTES`]: crate::limits::MAX_INTERFACE_OUTPUT_BYTES
    RaceRefused = 25,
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
    /// `kind = "course_builder"`. It is not registered like the other events. The program is
    /// made with [`program!`](crate::program), its `init` answers [`Kind::CourseBuilder`], and
    /// its `call` is given that kind in place of a handler's number. An interface program
    /// cannot register this event: the game refuses a registration of it.
    ///
    /// # What the handler receives
    ///
    /// A block with the records of [`tags::course_builder`] whose names begin with `IN_`: the
    /// stages the course is made of, the mod's settings, and what the stage editor adds.
    /// [`EditorBuildIn::parse`] reads the editor's records.
    ///
    /// # What it must return
    ///
    /// A block with the whole course: the records of [`tags::course_builder`] whose names
    /// begin with `OUT_` (the course's faces, its banks, its sections, its places), and those
    /// [`Parts`] writes (textures, pictures, the map, the timed places).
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
    /// input and the same files: a replay of a race on the course builds it again.
    ///
    /// # Limits and failures
    ///
    /// A build has far more room than a call of an interface program: it runs on a thread of
    /// its own behind a loading bar, for minutes if it must, and the player can cancel it
    /// ([`guest::progress`] then answers [`Error::Cancelled`](crate::error::Error::Cancelled),
    /// and the handler should return).
    ///
    /// When the handler fails or the game refuses the course, the race is not started and the
    /// player reads: "The course of *rally* could not be built: *reason*". The program is not
    /// stopped: the next build calls it again.
    ///
    /// # Example
    ///
    /// The shape of a course builder. It reads one of a stage's files and answers with a
    /// report only; a real builder writes the course's records too.
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::block::BlockWriter;
    /// use rc2k_program::guest::{self, Failure};
    /// use rc2k_program::kind::Kind;
    /// use rc2k_program::tags::course_builder::OUT_REPORT;
    ///
    /// /// Called when the game starts the program: the jobs it does.
    /// fn init() -> Result<Vec<Kind>, Failure> {
    ///     // "I build courses."
    ///     Ok(vec![Kind::CourseBuilder])
    /// }
    ///
    /// /// Called for each job: for a course builder, `Event::CourseBuild`.
    /// fn call(kind: Kind, input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     match kind {
    ///         Kind::CourseBuilder => build_course(input),
    ///         other => Err(Failure(format!("this program does no job of the kind {other:?}"))),
    ///     }
    /// }
    ///
    /// /// The handler of `Event::CourseBuild`.
    /// fn build_course(_input: &[u8]) -> Result<Vec<u8>, Failure> {
    ///     // Half of the work is done when the file is read: the loading bar says so.
    ///     guest::progress(0, 2)?;
    ///     let stage = guest::read_file("files/levels/level41/localdat")?;
    ///     guest::progress(1, 2)?;
    ///
    ///     let mut block = BlockWriter::new();
    ///     let report = format!("read {} bytes of the stage", stage.len());
    ///     block.record(OUT_REPORT, report.as_bytes())?;
    ///     Ok(block.finish())
    /// }
    ///
    /// rc2k_program::program!(init, call);
    /// # }
    /// ```
    ///
    /// [`tags::course_builder`]: crate::tags::course_builder
    /// [`EditorBuildIn::parse`]: crate::editor::build_in::EditorBuildIn::parse
    /// [`Parts`]: crate::built::Parts
    /// [`guest::read_file`]: crate::guest::read_file
    /// [`guest::progress`]: crate::guest::progress
    /// [`guest::log`]: crate::guest::log
    /// [`guest::query`]: crate::guest::query
    /// [`guest::store_get`]: crate::guest::store_get
    CourseBuild = 64,
}

impl Event {
    /// Every event of this version of the crate, in the order of their codes.
    pub const ALL: [Event; 14] = [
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
            Event::MenuPick | Event::CarPicked | Event::RaceRefused => ActionRights::Pick,
            Event::StageFinished
            | Event::RaceFinished
            | Event::RallyFinished
            | Event::RallyService => ActionRights::Notices,
            _ => ActionRights::None,
        }
    }

    /// What a handler of the event must answer.
    pub const fn reply(self) -> Reply {
        match self {
            Event::MenuEntries => Reply::Entries,
            Event::MenuPick | Event::PageEvent | Event::CarPicked | Event::RaceRefused => {
                Reply::Action { required: true }
            }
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

    /// Whether the event is one of the five that tell a program of a race:
    /// [`Event::RaceStarted`], [`Event::StageFinished`], [`Event::RaceFinished`],
    /// [`Event::RallyFinished`] and [`Event::RallyService`]. Registered with
    /// [`Param::None`](crate::registration::Param::None) they are raised only for the races the
    /// program itself started; registered with
    /// [`Param::AllRaces`](crate::registration::Param::AllRaces), for every race (but
    /// [`Event::RallyService`], which is always only for the program that started the rally).
    pub const fn is_race_event(self) -> bool {
        matches!(
            self,
            Event::RaceStarted
                | Event::StageFinished
                | Event::RaceFinished
                | Event::RallyFinished
                | Event::RallyService
        )
    }

    /// Whether a program of `kind` handles the event. When the game starts a program it refuses
    /// one that registers an event of another kind, and the program is stopped.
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
