//! The words this crate uses, each explained once.
//!
//! # Program
//!
//! A WebAssembly module that a mod brings, in its `programs` folder, and that the game runs in a
//! sandbox. The mod's manifest (`mod.toml`) names it in a `[[programs]]` table. A program is
//! written against this crate and built for the target `wasm32-unknown-unknown`. It never runs
//! on its own: the game calls it, and each call has a limit of instructions and of time.
//!
//! # Kind
//!
//! The job a program does ([`Kind`]). There are two:
//!
//! - an **interface program** ([`Kind::Interface`]) adds to what the player sees: menu entries,
//!   pages, HUD pieces, modes of the stage editor. It is made with
//!   [`interface_program!`](crate::interface_program).
//! - a **course builder** ([`Kind::CourseBuilder`]) builds the course a race is driven on, from
//!   stages' files. It is made with [`course_builder!`](crate::course_builder).
//!
//! # Course builder
//!
//! A program that builds the course a race is driven on, from stages' files
//! ([`Kind::CourseBuilder`]). A rally of a mod names it in its file, with the stages and
//! arguments. It is one function, given a [`BuildIn`] and returning a [`Course`] ([`builder`](crate::builder)).
//!
//! # Event
//!
//! A moment at which the game calls a program: a menu opens, the player picks an entry, a frame
//! is drawn, a race ends. [`Event`] is the list.
//!
//! # Handler
//!
//! A function of the program that the game calls for an event. The program gives it to
//! [`Handlers`], with the method of the event (`handlers.menu_pick(entry_picked)`); the function
//! is given the event's record and returns the event's answer. The program chooses no handler
//! numbers: the crate numbers the handlers and finds the function for each call.
//!
//! # Registration
//!
//! One line of what the game is told when it starts a program: "for this event, call handler
//! number N" ([`Registration`]). A program does not write them: [`Handlers`] makes them, and
//! the game is told them all ([`InitOut`]).
//!
//! # Parameter
//!
//! What a registration says besides the event and the handler, for the events that need it
//! ([`Param`]): which menu, which HUD piece, or "every race". In a program it is the argument
//! of the method of [`Handlers`]: a [`Place`], a piece's id, [`Races`].
//!
//! # Block
//!
//! The bytes that pass between the game and a program: the input of a call and its answer are
//! each one block. A block is a list of records. A program does not write the bytes itself:
//! the types of this crate read a block (`parse`) and write one (`block`).
//!
//! # Record
//!
//! One item of a block: a tag and the bytes that belong to it. In this crate a record is also
//! the Rust type that such an item is read into, like [`Entry`] or [`CarRecord`].
//!
//! # Tag
//!
//! The number that says what a record of a block is ([`block`](crate::block) has the format).
//! A program that uses this crate's types never sees one.
//!
//! # Verb
//!
//! Something a program asks the game to do: show a message, open a page, start a race.
//! [`Action`] is the list of verbs with what each needs; [`Verb`] is the list of their names.
//! A program can only answer an event with a verb, never do it by itself, and each event allows
//! some verbs only ([`ActionRights`]).
//!
//! # Place
//!
//! A menu of the game that programs may add entries to ([`Place`]): the rally modes menu, or
//! the mod's own page of the Mods list.
//!
//! # Entry
//!
//! A row a program adds to a place ([`Entry`]). It has a key, which is the program's own name
//! for it, and a label, which the player reads.
//!
//! # Key
//!
//! A short name a program gives to something of its own, so the game can name it back: the key
//! of an entry, the key of a value in the store. Lower-case letters, digits and `_ . : / -`.
//!
//! # Id
//!
//! The name of something the game has: `game:4` is the game's car number 4, `mymod:racer` a car
//! of the mod `mymod`. A program gets ids from queries and gives them back in verbs.
//!
//! # Page
//!
//! A screen of the program's own, shown in the game's menus ([`Page`]). The program names its
//! pages by numbers of its own choice, opens one with the verb
//! [`Action::OpenPage`], and describes it each time the game asks ([`Event::PageBuild`]).
//!
//! # Widget
//!
//! One thing on a page ([`Widget`]): a text, a button, a list, a switch, a number, a picture.
//!
//! # Token
//!
//! A number a program attaches to something so that the game can say later which one is meant.
//! The game gives it no meaning and passes it back unchanged. A widget's token comes back in
//! [`Event::PageEvent`]; a race's token ([`StartSpec::token`]) comes back in the events of that
//! race; a car choice's token comes back in [`Event::CarPicked`]; a game screen's token comes
//! back in [`Event::ScreenClosed`].
//!
//! # Game screen
//!
//! One of the game's own screens (its yes or no question, its welcome picture, its choice of
//! players, its rings of objects, its stage choice, its stage page, its itinerary, its results
//! table, a driver's result page, its banner, its players' results, its best times and scores, its review menu, ...) that a program shows with its own words,
//! picture or offer in place of the game's data, by the verb [`Action::ShowScreen`]. Unlike a
//! page, it looks and works as the game's screen does; like a page, it says which mod it is
//! from. See [`screen`](crate::screen).
//!
//! # Piece
//!
//! A HUD piece: something a mod draws over the race, like a gauge or a clock. The mod's
//! manifest lists its pieces in `[[hud_pieces]]`, the player switches each on or off, and the
//! program draws each when the game asks ([`Event::HudFrame`]).
//!
//! # View
//!
//! The part of the screen one player's race is drawn in: the whole screen, or a part of it in
//! a split-screen race. A HUD piece is drawn in a view, in units and not in pixels: a view is
//! always 600 units high ([`HudView`]).
//!
//! # Draw list
//!
//! The answer of a HUD piece: a list of drawing commands ([`DrawCmd`]), such as a rectangle, a
//! line or a text, which the game draws in order.
//!
//! # Notice
//!
//! A short message the game shows the player. A program asks for one with the verb
//! [`Action::ShowMessage`]; the game writes one itself when it stops a program.
//!
//! # Query
//!
//! A question a program asks the game while it handles an event: which cars are there, which
//! rallies, what the player's settings are ([`guest::query`](crate::guest::query)). The answer
//! is a copy, a list of records; a query changes nothing.
//!
//! # Topic
//!
//! What a query asks about ([`Topic`]): the cars, the rallies, the stages, the mods. Each topic
//! answers with one type of record.
//!
//! # Store
//!
//! A small set of keys and values that the game keeps for a mod, on disk, between runs of the
//! game: the one place where an interface program can remember something for good
//! ([`guest::store_put`](crate::guest::store_put),
//! [`guest::store_get`](crate::guest::store_get)). It holds at most
//! [`MAX_STORE_KEYS`](crate::limits::MAX_STORE_KEYS) keys and
//! [`MAX_STORE_TOTAL_BYTES`](crate::limits::MAX_STORE_TOTAL_BYTES) bytes. What a call writes is
//! kept only when the call ends well.
//!
//! # Setting
//!
//! An option a mod offers the player on its page of the Mods list: a switch, a slider or a
//! choice, declared in the mod's manifest (`[[settings]]`). An interface program reads its own
//! mod's settings with the values the player chose ([`Settings`](crate::query::Settings)): a
//! HUD piece in its input, any other handler with
//! [`guest::settings`](crate::guest::settings). A program never reads another mod's.
//!
//! # Session
//!
//! The life of one running copy of an interface program, from the call of its `init` to the
//! moment the game drops it. During a session the program's memory stays: a `static` keeps its
//! value from one call to the next. A session ends, and the memory is lost, when the game is
//! closed, when the mods are read again and the program's file has changed, when the program is
//! stopped, and when a HUD call ran too long. The next call then starts a new session with
//! `init`. Only the store outlives a session.
//!
//! A course builder has no session: the game starts a new copy of it for each build.
//!
//! # Stopped
//!
//! What happens to an interface program that fails: the game calls it no more, tells the player
//! why, and starts it again only when the mods are read again. See
//! [When a handler fails](crate::event::Event#when-a-handler-fails).
//!
//! # Fuel
//!
//! The count of instructions a call may run. It is the same on every machine, unlike the time
//! a call takes. The limits are in [`limits`](crate::limits).
//!
//! [`Handlers`]: crate::handlers::Handlers
//! [`Races`]: crate::handlers::Races
//! [`BuildIn`]: crate::builder::BuildIn
//! [`Course`]: crate::builder::Course
//! [`Kind`]: crate::kind::Kind
//! [`Kind::Interface`]: crate::kind::Kind::Interface
//! [`Kind::CourseBuilder`]: crate::kind::Kind::CourseBuilder
//! [`Event`]: crate::event::Event
//! [`Event::PageBuild`]: crate::event::Event::PageBuild
//! [`Event::PageEvent`]: crate::event::Event::PageEvent
//! [`Event::HudFrame`]: crate::event::Event::HudFrame
//! [`Event::CarPicked`]: crate::event::Event::CarPicked
//! [`Event::ScreenClosed`]: crate::event::Event::ScreenClosed
//! [`Action::ShowScreen`]: crate::action::Action::ShowScreen
//! [`ActionRights`]: crate::event::ActionRights
//! [`Registration`]: crate::registration::Registration
//! [`InitOut`]: crate::registration::InitOut
//! [`Param`]: crate::registration::Param
//! [`Entry`]: crate::menu::Entry
//! [`Place`]: crate::menu::Place
//! [`CarRecord`]: crate::query::CarRecord
//! [`Topic`]: crate::query::Topic
//! [`Action`]: crate::action::Action
//! [`Action::OpenPage`]: crate::action::Action::OpenPage
//! [`Action::ShowMessage`]: crate::action::Action::ShowMessage
//! [`Verb`]: crate::action::Verb
//! [`StartSpec::token`]: crate::action::StartSpec::token
//! [`Page`]: crate::page::Page
//! [`Widget`]: crate::page::Widget
//! [`HudView`]: crate::hud::HudView
//! [`DrawCmd`]: crate::draw::DrawCmd
