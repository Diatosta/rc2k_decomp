//! Every limit the game holds a program to, as a constant.
//!
//! The game counts and checks each of them; a program reads them here to stay inside. Each
//! constant says its unit and what happens when it is passed, which is not the same for all:
//!
//! - **An answer** over a limit (too many entries, a label too long, a race a program may not
//!   start) is refused, and the program is stopped: see
//!   [When a handler fails](crate::event::Event#when-a-handler-fails). So is a list of handlers.
//! - **A HUD drawing** over a limit is refused, and the frame is skipped: a HUD piece is forgiven
//!   a few such frames, then that piece alone is switched off ([`HUD_FAILURES_TO_STOP`],
//!   [`Event::HudFrame`](crate::event::Event::HudFrame)).
//! - **A game function** asked past a limit answers an error and does nothing
//!   ([`Error::TooBig`](crate::error::Error::TooBig),
//!   [`Error::QuotaUsed`](crate::error::Error::QuotaUsed),
//!   [`Error::BadArgument`](crate::error::Error::BadArgument)): the handler may go on.
//! - **A course builder** over a limit fails its build, and the race is not started
//!   ([`Event::CourseBuild`](crate::event::Event::CourseBuild)).
//! - **An editor call** over a limit fails; a handler of an editor mode that fails too often is
//!   switched off ([`EDITOR_FAILURES_TO_STOP`]).
//! - The limits of **what the game tells** a program (the cars of a HUD call, the splits of a
//!   car) are the most it gives; a program has nothing to keep to.
//!
//! **The time limits** of a call (the `_MILLIS` and `_SECONDS` constants) are processor time: what
//! the thread that runs the call (the game's own, or a course build's) ran for it, not the clock.
//! A machine busy with other programs makes a call take longer by the clock, never past its limit;
//! only a call that itself runs too long is stopped. Where the system gives no thread's processor
//! time (the browser build) the clock is the measure instead, and the program log says so.
//!
//! **The unit is in the name.** A text the player reads is counted in characters (`_CHARS`), so
//! a text with accents has the room of one without; an id, a key, a file or an answer's whole
//! size is counted in bytes (`_BYTES`); a `_CALLS` constant counts calls of a handler.
//!
//! The numbers may grow in a later version of the game, and never shrink.

/// The most bytes of an id: a car's, a rally's, a stage's (`game:3`, `modid:name`), as a query, a
/// race's description or a car choice names it. An answer over it is refused, and the program is
/// stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)). A query that names a
/// longer id is answered [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MAX_ID_BYTES: usize = 80;
/// The most bytes of a menu entry's key ([`Entry::key`](crate::menu::Entry::key); the entry's id is
/// `modid:key`). An answer over it is refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_KEY_BYTES: usize = 48;
/// The most characters of a label: a menu entry's, a page's title, a widget's label. An answer over
/// it is refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_LABEL_CHARS: usize = 64;
/// The most characters of the reason a locked menu entry gives
/// ([`Visibility::Locked`](crate::menu::Visibility::Locked)). An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_REASON_CHARS: usize = 128;
/// The most characters of a message's text
/// ([`Action::ShowMessage`](crate::action::Action::ShowMessage)). An answer over it is refused, and
/// the program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_MESSAGE_CHARS: usize = 512;
/// The most bytes of a name a verb gives: a setting's of the mod
/// ([`Action::SetOwnSetting`](crate::action::Action::SetOwnSetting)), a game option's, a key
/// action's. An answer over it is refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_NAME_BYTES: usize = 48;
/// The most settings a mod's manifest declares (its `[[settings]]`): the most records of
/// [`Settings`](crate::query::Settings).
pub const MAX_MOD_SETTINGS: usize = 5;
/// The room [`guest::settings`](crate::guest::settings) gives its answer: enough for
/// [`MAX_MOD_SETTINGS`] settings with names of [`MAX_NAME_BYTES`].
pub const MAX_SETTINGS_ANSWER_BYTES: usize = 1024;
/// The most characters of a tooltip: the text a control shows when the player rests the pointer on
/// it ([`Widget::State::tip`](crate::page::Widget::State), and the `tip` of a tool, a command or an
/// overlay of an editor mode). One paragraph, no new line; a tip that is empty is none. An answer
/// over it is refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)). A tip does not count against
/// [`MAX_PAGE_TEXT_CHARS`].
pub const MAX_TIP_CHARS: usize = 240;
/// The most bytes of a HUD piece's id (1 or more of lower-case letters, digits and
/// `_ . : / -`), as the manifest's `[[hud_pieces]]` and the program's registration give it. A
/// manifest with a longer one is refused; a registration with one stops the program at its
/// start.
pub const MAX_PIECE_ID_BYTES: usize = 32;

/// The most characters of the name a saved game or a replay is given
/// ([`Action::SaveSlot`](crate::action::Action::SaveSlot)): the game's slot names are 32 bytes with
/// their end. An answer over it is refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SLOT_NAME_CHARS: usize = 31;
/// The most handlers a program registers ([`Handlers`](crate::handlers::Handlers)). A list of more
/// is refused, and the program is stopped (at its start, for the list `init` returns).
pub const MAX_REGISTRATIONS: usize = 256;

/// The most entries one answer of [`Event::MenuEntries`](crate::event::Event::MenuEntries) adds: a
/// place holds no more of one program's entries, as it is asked once when its menu opens. An answer
/// over it is refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_ENTRIES_PER_CALL: usize = 64;
/// The most entries the mods together have on the load screen's Mods pages
/// ([`Place::SavedGames`](crate::menu::Place::SavedGames)): ten pages of ten, numbered 00 to 99.
/// A program whose entries would make more is refused, and stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SAVED_GAME_ENTRIES: usize = 100;
/// The most documents of drives a [`EntriesIn`](crate::menu::EntriesIn) holds (a rally of drives
/// has two for each of its six drives). The game tells no more than this.
pub const MAX_DRIVE_DOCUMENTS: usize = 512;

/// The most widgets a [`Page`](crate::page::Page) has. An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_PAGE_WIDGETS: usize = 64;
/// The most items of all a page's lists and the rows of its tables, together. An answer over it is
/// refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_LIST_ITEMS: usize = 512;
/// The most characters of text a page holds: its title, texts, labels and values together. An answer
/// over it is refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_PAGE_TEXT_CHARS: usize = 4096;
/// The most options a choice widget has. An answer over it is refused, and the program is stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_CHOICE_OPTIONS: usize = 64;
/// The most pages of a program open at once, one over the other: each
/// [`Action::OpenPage`](crate::action::Action::OpenPage) puts one on,
/// [`Action::ClosePage`](crate::action::Action::ClosePage) takes the top one off, and opening a
/// page that is already open goes back to it. A page opened past it stops the program ([When a
/// handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_OPEN_PAGES: usize = 16;

/// The most ids, and the most numbers, one query's arguments hold
/// ([`QueryArgs`](crate::query::QueryArgs)). More are answered
/// [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MAX_QUERY_ARGS: usize = 8;
/// The most bytes of one query's arguments, as they are written. More are answered
/// [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MAX_QUERY_ARG_BYTES: usize = 1024;
/// The most queries one call of a handler makes ([`guest::query`](crate::guest::query)). The next
/// is answered [`Error::QuotaUsed`](crate::error::Error::QuotaUsed); the count starts again at the
/// next call.
pub const MAX_QUERIES_PER_CALL: u32 = 8;
/// The most bytes the answers of one call's queries are together (256 KiB). The query whose answer
/// would pass it is answered [`Error::QuotaUsed`](crate::error::Error::QuotaUsed).
pub const MAX_QUERY_BYTES_PER_CALL: usize = 256 << 10;
/// The most queries the program's `init` makes: more than a handler's, so that it can learn the
/// game once. The next is answered [`Error::QuotaUsed`](crate::error::Error::QuotaUsed).
pub const MAX_QUERIES_PER_INIT: u32 = 64;
/// The most bytes the answers of `init`'s queries are together (4 MiB). The query whose answer
/// would pass it is answered [`Error::QuotaUsed`](crate::error::Error::QuotaUsed).
pub const MAX_QUERY_BYTES_PER_INIT: usize = 4 << 20;

/// The most bytes of a course's report text ([`Course::report`](crate::builder::Course::report)),
/// 64 KiB. A longer one refuses the course.
pub const MAX_COURSE_REPORT_BYTES: usize = 64 << 10;

/// The most bytes of an interface handler's answer, as the crate writes it (256 KiB), for every
/// event but the HUD's ([`MAX_HUD_OUTPUT_BYTES`]); and of a list of handlers
/// ([`guest::change_handlers`](crate::guest::change_handlers)). An answer over it is refused, and
/// the program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_INTERFACE_OUTPUT_BYTES: usize = 256 << 10;

/// The memory an interface program's instance may grow to (64 MiB). The memory does not grow past
/// it (`memory.grow` answers -1): a Rust program then stops with an allocation failure, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const INTERFACE_MEMORY_BYTES: u64 = 64 << 20;
/// The most instructions the program's `init` runs (it is called once, when the program starts).
/// Past it the call is stopped, and so is the program.
pub const INIT_FUEL: u64 = 200_000_000;
/// The most milliseconds of processor time the program's `init` runs. Past it the call is stopped, and so is the
/// program.
pub const INIT_MILLIS: u32 = 5000;
/// The most instructions one call of an interface handler runs, for every event but the HUD's
/// ([`HUD_FUEL_PER_CALL`]) and the editor's. The call comes at a moment of the player's (a menu, a
/// page, a race's end), so it may take a little longer than a frame. Past it the call is stopped,
/// and the program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const INTERFACE_FUEL_PER_CALL: u64 = 20_000_000;
/// The most milliseconds of processor time one call of an interface handler runs, for the same events as
/// [`INTERFACE_FUEL_PER_CALL`]. Past it the call is stopped, and the program is stopped ([When a
/// handler fails](crate::event::Event#when-a-handler-fails)).
pub const INTERFACE_MILLIS_PER_CALL: u32 = 500;

/// The most keys the mod's own store holds. [`guest::store_put`](crate::guest::store_put) of a new
/// key past it is answered [`Error::TooBig`](crate::error::Error::TooBig).
pub const MAX_STORE_KEYS: usize = 256;
/// The most bytes of a key of the store (1 or more of lower-case letters, digits and `_ . -`). A
/// longer key is answered [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MAX_STORE_KEY_BYTES: usize = 64;
/// The most bytes of one value of the store (16 KiB). [`guest::store_put`](crate::guest::store_put)
/// of a longer value is answered [`Error::TooBig`](crate::error::Error::TooBig).
pub const MAX_STORE_VALUE_BYTES: usize = 16 << 10;
/// The most bytes of all the store's keys and values together (64 KiB). The
/// [`guest::store_put`](crate::guest::store_put) that would pass it is answered
/// [`Error::TooBig`](crate::error::Error::TooBig).
pub const MAX_STORE_TOTAL_BYTES: usize = 64 << 10;
/// The most writes (puts and deletes) one call makes to the store. The next is answered
/// [`Error::QuotaUsed`](crate::error::Error::QuotaUsed); the count starts again at the next call.
pub const MAX_STORE_WRITES_PER_CALL: u32 = 64;

/// The most bytes of a HUD handler's answer, as the crate writes it (16 KiB). A drawing over it is
/// refused: the frame is skipped and counted as a failed one
/// ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const MAX_HUD_OUTPUT_BYTES: usize = 16 << 10;
/// The most commands of a draw list. A drawing over it is refused: the frame is skipped and counted
/// as a failed one ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const MAX_DRAW_COMMANDS: usize = 256;
/// The most vertices the draw lists of a view cost together: a rectangle is 4, a text 4 for each
/// character, an arc as [`ARC_STEPS_PER_TURN`] says. A drawing over it is refused: the frame is
/// skipped and counted as a failed one ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const MAX_VERTICES_PER_VIEW: u32 = 512;
/// The fewest points of a polygon ([`DrawCmd::Poly`](crate::draw::DrawCmd::Poly)). A drawing over
/// it is refused: the frame is skipped and counted as a failed one
/// ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const MIN_POLY_POINTS: usize = 3;
/// The most points of a polygon ([`DrawCmd::Poly`](crate::draw::DrawCmd::Poly)). A drawing over it
/// is refused: the frame is skipped and counted as a failed one
/// ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const MAX_POLY_POINTS: usize = 16;
/// How deep clips nest in a draw list. A drawing over it is refused: the frame is skipped and
/// counted as a failed one ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const MAX_CLIP_DEPTH: usize = 4;
/// The most characters of a drawn text ([`DrawCmd::Text`](crate::draw::DrawCmd::Text)): a drawing
/// over it is refused, and the frame skipped and counted as a failed one. Also the most characters
/// of a text [`guest::text_pixels`](crate::guest::text_pixels) draws and of each text
/// [`guest::text_widths`](crate::guest::text_widths) measures: a longer one is answered
/// [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MAX_DRAW_TEXT_CHARS: usize = 64;
/// The smallest height of a line of drawn text, in HUD units. A drawing over it is refused: the
/// frame is skipped and counted as a failed one
/// ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const MIN_TEXT_SIZE: f32 = 6.0;
/// The largest height of a line of drawn text, in HUD units. A drawing over it is refused: the
/// frame is skipped and counted as a failed one
/// ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const MAX_TEXT_SIZE: f32 = 200.0;
/// How far a coordinate or a size of a draw list may be from 0, either way, in HUD units. A drawing
/// over it is refused: the frame is skipped and counted as a failed one
/// ([`Event::HudFrame`](crate::event::Event::HudFrame)).
///
/// It is as far as the widest screen the game is run on reaches: a piece that stretches to the
/// screen's edges ([`HudScreen`](crate::hud::HudScreen)) names them in these units, and a screen
/// of 16384 x 240 pixels (the widest the game's size setting allows) is 40960 units wide.
pub const MAX_COORDINATE: f32 = 65536.0;
/// The steps a whole turn of an arc is cut into. An arc costs 2 vertices for each of its steps and
/// 2 more; its steps follow from its angle, this many to a turn and at least one
/// ([`DrawCmd::Arc`](crate::draw::DrawCmd::Arc)).
pub const ARC_STEPS_PER_TURN: u32 = 48;
/// The most frames a [`Valid::Frames`](crate::draw::Valid::Frames) may name. A drawing over it is
/// refused: the frame is skipped and counted as a failed one
/// ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const MAX_VALID_FRAMES: u32 = 3600;
/// The slowest rate a HUD piece may ask to be drawn at: once every this many frames. A drawing over
/// it is refused: the frame is skipped and counted as a failed one
/// ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const MAX_RATE_DIVISOR: u8 = 8;
/// The instructions one HUD call may run, on top of what the piece's reserve holds
/// ([`HUD_FUEL_RESERVE`]). A call that needs more than both is stopped and counted as a failed
/// frame ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const HUD_FUEL_PER_CALL: u64 = 400_000;
/// The most milliseconds of processor time a HUD call runs. The instructions are what a frame can
/// afford; the time is far past what they take, so a slow machine is not stopped for being slow,
/// and a busy one is not either (the time the system gives other work is not counted), but a call
/// that runs on in the game's own work is. Past it the call is stopped and counted as a failed frame.
pub const HUD_MILLIS_PER_CALL: u32 = 100;
/// The instructions a HUD piece's calls may run beyond [`HUD_FUEL_PER_CALL`], kept as a reserve.
///
/// Each HUD call of a piece may run [`HUD_FUEL_PER_CALL`] instructions and, on top, what the
/// piece's reserve holds. The reserve is full when the program starts; a call that runs longer
/// than [`HUD_FUEL_PER_CALL`] takes the rest from it, and a call that runs shorter puts back what
/// it left (never above this). So a piece may do a larger job once in a while (painting a dial for
/// the car when the car changes) while its calls average no more than [`HUD_FUEL_PER_CALL`]. A
/// call that needs more than the allowance and the reserve together runs the reserve dry: it is
/// stopped, counted as a failed frame, and the program is made again
/// ([`HUD_FUEL_RESERVE_AFTER_RESTART`], [`HUD_RESERVE_RUNS_DRY_TO_STOP`]).
///
/// Each piece has a reserve of its own: one piece's long calls never cost another piece its
/// frames.
pub const HUD_FUEL_RESERVE: u64 = 8_000_000;
/// What a piece's reserve holds at least when its program is made again after a call was stopped
/// (a quarter of [`HUD_FUEL_RESERVE`], five calls' allowance).
///
/// A program made again has lost what it held in memory, so its first calls do its once-only work
/// again (measuring texts, painting its pictures): this is room for that. It is small, so a piece
/// whose calls run over [`HUD_FUEL_PER_CALL`] all the time runs it dry soon, and that is the
/// second time ([`HUD_RESERVE_RUNS_DRY_TO_STOP`]).
pub const HUD_FUEL_RESERVE_AFTER_RESTART: u64 = 2_000_000;
/// A HUD piece whose reserve runs dry this many times before it has filled up again is switched
/// off until the mods are read again: its calls cost more than [`HUD_FUEL_PER_CALL`] on average,
/// or one of them needs more than the allowance and the reserve together, every time. A reserve
/// that is full again forgets the times it ran dry.
pub const HUD_RESERVE_RUNS_DRY_TO_STOP: u32 = 2;
/// A HUD piece that fails this many of its last [`HUD_FAILURE_WINDOW_CALLS`] calls is switched off until
/// the mods are read again; its program and its other pieces go on. A call fails when it runs
/// past its allowance of instructions or time, its handler returns `Err`, or its drawing is
/// refused ([`Event::HudFrame`](crate::event::Event::HudFrame)).
pub const HUD_FAILURES_TO_STOP: u32 = 3;
/// The calls of a HUD piece [`HUD_FAILURES_TO_STOP`] counts failures in: the last this many.
pub const HUD_FAILURE_WINDOW_CALLS: u32 = 120;
/// The fonts of the game a drawn text may name ([`Font::Game`](crate::draw::Font::Game)): the
/// numbers 0 to this less one.
pub const GAME_FONTS: u8 = 2;

/// The most pixels along a side of a picture a HUD drawing uses: a PNG of the mod, or a picture
/// the program made.
pub const MAX_PICTURE_SIDE: u32 = 1024;
/// The most bytes of a PNG file a HUD drawing names.
pub const MAX_PICTURE_FILE_BYTES: u64 = 4 << 20;
/// The most different PNG files the HUD drawings of one mod name while its program runs.
pub const MAX_PICTURE_FILES: usize = 16;
/// The most pictures a program holds at once of those it made
/// ([`guest::make_picture`](crate::guest::make_picture)). A dropped picture no longer counts.
pub const MAX_PICTURES_HELD: usize = 32;
/// The most bytes of pixels (four a pixel) of the pictures a program holds at once of those it
/// made. A dropped picture no longer counts.
pub const MAX_PICTURE_BYTES_HELD: usize = 16 << 20;
/// The most bytes of new pixels of a mod's made pictures the game brings to the screen's
/// memory in one frame; a picture past it waits for the next frame (the first of a frame always
/// goes, however large).
pub const MAX_PICTURE_UPLOAD_BYTES_PER_FRAME: usize = 1 << 20;
/// The most bytes of a font file a drawing names ([`Font::File`](crate::draw::Font::File)).
pub const MAX_FONT_FILE_BYTES: u64 = 2 << 20;
/// The most different font files the drawings and the text pictures of one mod name while its
/// program runs.
pub const MAX_FONT_FILES: usize = 4;
/// The tallest line [`guest::text_pixels`](crate::guest::text_pixels) makes, in pixels. A taller
/// one is answered [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MAX_TEXT_PIXELS_HEIGHT: u32 = 256;
/// The shortest line [`guest::text_pixels`](crate::guest::text_pixels) makes, in pixels. A shorter
/// one is answered [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MIN_TEXT_PIXELS_HEIGHT: u32 = 4;
/// The most points of the route a HUD call is told of ([`RaceMap::route`](crate::hud::RaceMap::route)).
pub const MAX_MAP_ROUTE_POINTS: usize = 512;
/// The most pace notes a HUD call is told of for a car. The game tells no more than this.
pub const MAX_PACE_NOTES: usize = 4;
/// The most characters of the game's message a HUD call is told of for a car. The game tells no
/// more than this.
pub const MAX_HUD_MESSAGE_CHARS: usize = 128;

/// The most cars a HUD call, or a race's results, tell of. The game tells no more than this.
pub const MAX_HUD_CARS: usize = 8;
/// The damage gauges of a car: a list of a car's damage has this many, one for each gauge.
pub const DAMAGE_GAUGES: usize = 51;
/// The parts of a car the service repairs one by one: engine, body, exhaust, electrics, turbo,
/// lights, cooling, steering, clutch, suspension, differential, brakes, gearbox, tyres. A list by
/// part has this many.
pub const SERVICE_PARTS: usize = 14;
/// The wheels of a car: a list by wheel has this many.
pub const WHEELS: usize = 4;
/// The most split times of a car the game tells (a stage of the game has at most 16). The game
/// tells no more than this.
pub const MAX_SPLITS: usize = 64;

/// The most timed places of a course a call is told of, and the most places of one car's record.
/// The game tells no more than this.
pub const MAX_COURSE_PLACES: usize = 256;
/// The most buttons of a mod's section of the debug window. An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_DEBUG_BUTTONS: usize = 128;
/// The most marks of a mod's section of the debug window. An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_DEBUG_MARKS: usize = 128;
/// The most characters of the title of a mod's section of the debug window. An answer over it is
/// refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_DEBUG_TITLE_CHARS: usize = 32;
/// The most characters of a button's or a mark's label in a mod's section of the debug window. An answer
/// over it is refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_DEBUG_LABEL_CHARS: usize = 40;

/// The most players of a race a program starts. An answer over it is refused, and the program is
/// stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_PLAYERS: usize = 4;
/// The most opponents a race a program starts may add. An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_OPPONENTS: usize = 7;
/// The most stages of a race's stage list ([`CourseRef::Stages`](crate::action::CourseRef::Stages)):
/// what one rally of the game holds, which is what the game makes of the list. An answer over it is refused, and the program is stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_STAGE_LIST: usize = 6;
/// The most rallies of a series ([`Series::rallies`](crate::action::Series::rallies)): the
/// game's championship tables have a column of points for each of six rallies. An answer over
/// it is refused, and the program is stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SERIES_RALLIES: usize = 6;
/// The most legs of one rally of a series ([`SeriesRally::legs`](crate::action::SeriesRally::legs)):
/// at most [`MAX_STAGE_LIST`] stages, and a service before each of them. An answer over it is
/// refused, and the program is stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SERIES_LEGS: usize = 2 * MAX_STAGE_LIST;
/// The highest of the game's finish scenes a rally of a series may name
/// ([`SeriesRally::finish_scene`](crate::action::SeriesRally::finish_scene)): the game has one for
/// each of its six rallies, 0 to 5. An answer over it is refused, and the program is stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_FINISH_SCENE: u8 = 5;
/// The most minutes a service of a series allows ([`Leg::Service`](crate::action::Leg::Service)):
/// the game's service area shows the time as minutes and seconds under 100 minutes. An answer
/// over it is refused, and the program is stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SERVICE_MINUTES: u32 = 99;
/// The most places of a series' points table ([`Series::points`](crate::action::Series::points)).
/// An answer over it is refused, and the program is stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SERIES_POINTS: usize = 32;
/// The most points one place of a series scores ([`Series::points`](crate::action::Series::points)):
/// the game's tables show at most three digits for a rally. An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_PLACE_POINTS: u32 = 99;
/// The most bytes of the kept state of a series
/// ([`SeriesProgressIn::state`](crate::results::SeriesProgressIn::state),
/// [`Series::resume`](crate::action::Series::resume)): one value of the program's store, so that
/// a program keeps it under one key.
pub const MAX_SERIES_STATE_BYTES: usize = MAX_STORE_VALUE_BYTES;
/// The most characters of a series rally's name ([`SeriesRally::name`](crate::action::SeriesRally::name)):
/// a `text:` key of the mod's language files, or the words themselves. An answer over it is
/// refused, and the program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SERIES_NAME_CHARS: usize = 64;
/// The most stages a course a program builds for a race is built from
/// ([`CourseRef::Source`](crate::action::CourseRef::Source)). An answer over it is refused, and the program is stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SOURCE_STAGES: usize = 64;
/// The most named numbers a course a program builds for a race is given
/// ([`CourseRef::Source`](crate::action::CourseRef::Source)). An answer over it is refused, and the program is stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SOURCE_ARGS: usize = 16;
/// The most bytes of the name of such a number. An answer over it is refused, and the program is stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SOURCE_ARG_NAME_BYTES: usize = 64;
/// A modifier of a car's figure, in thousandths: 1000 is the car as it is, 500 half, 2000 twice.
pub const MODIFIER_NEUTRAL: u16 = 1000;
/// The smallest modifier: 0, none of the car's figure.
pub const MODIFIER_MIN: u16 = u16::MIN;
/// The largest modifier: 65535, about 65 times the car's figure. The game's physics stays sound
/// (finite, no panic, replays identical) over the whole span from [`MODIFIER_MIN`]; how wild a race
/// gets is the program's to choose.
pub const MODIFIER_MAX: u16 = u16::MAX;
/// The smallest [`Modifiers::durability`](crate::action::Modifiers::durability): 1, a car that
/// wears and breaks a thousand times as fast as it does. A durability of 0 would be a car that
/// stands nothing at all: a race that asks for it is refused
/// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
pub const DURABILITY_MIN: u16 = 1;
/// The most an opponent's skill may be: a skill is 0 to this. An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_SKILL: u8 = 100;
/// The most cars of a car choice screen a program opens
/// ([`Action::PickCar`](crate::action::Action::PickCar)). An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_PICKER_CARS: usize = 64;
/// The most characters of a car's note on a car choice screen. An answer over it is refused, and
/// the program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_PICKER_NOTE_CHARS: usize = 18;
/// The most characters of the reason a car of a car choice screen cannot be taken. An answer over
/// it is refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_PICKER_REASON_CHARS: usize = 48;
/// The most characters of a car choice screen's title. An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_PICKER_TITLE_CHARS: usize = 40;
/// The most bytes of a race's records key: the name its times are kept under in the game's records.
/// An answer over it is refused, and the program is stopped ([When a handler
/// fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_RECORDS_KEY_BYTES: usize = 64;

// ---- The editor extensions (`editor`): what a mod's editor mode registers, returns and keeps. ----

/// The most characters of an editor mode's help text. A mode over it is refused, and the program is
/// stopped at its start.
pub const MAX_EDITOR_HELP_CHARS: usize = 1024;
/// The most characters of a tool's hint. A mode over it is refused, and the program is stopped at
/// its start.
pub const MAX_EDITOR_HINT_CHARS: usize = 128;
/// The most editor modes a program registers. A mode over it is refused, and the program is stopped
/// at its start.
pub const MAX_EDITOR_MODES: usize = 4;
/// The most documents an editor mode has. A mode over it is refused, and the program is stopped at
/// its start.
pub const MAX_EDITOR_DOCUMENTS: usize = 4;
/// The most kinds of entry an editor mode has. A mode over it is refused, and the program is
/// stopped at its start.
pub const MAX_EDITOR_KINDS: usize = 64;
/// The most tools an editor mode has. A mode over it is refused, and the program is stopped at its
/// start.
pub const MAX_EDITOR_TOOLS: usize = 16;
/// The most commands an editor mode has. A mode over it is refused, and the program is stopped at
/// its start.
pub const MAX_EDITOR_COMMANDS: usize = 32;
/// The most panel sections an editor mode has. A mode over it is refused, and the program is
/// stopped at its start.
pub const MAX_EDITOR_PANELS: usize = 8;
/// The most overlays an editor mode has. A mode over it is refused, and the program is stopped at
/// its start.
pub const MAX_EDITOR_OVERLAYS: usize = 8;
/// The most fields of a kind of entry. A mode over it is refused, and the program is stopped at its
/// start.
pub const MAX_EDITOR_FIELDS: usize = 32;
/// The most options of a field that is a choice. A mode over it is refused, and the program is
/// stopped at its start.
pub const MAX_EDITOR_ENUM_OPTIONS: usize = 64;
/// The most characters a text field of an entry may be given room for: a field's own most is 1 to
/// this. A mode over it is refused, and the program is stopped at its start.
pub const MAX_EDITOR_TEXT_FIELD_CHARS: u16 = 256;
/// The most decimals a length field shows. A mode over it is refused, and the program is stopped at
/// its start.
pub const MAX_EDITOR_DECIMALS: u8 = 3;
/// The most items of a popup menu an editor call opens. An editor call over it fails
/// ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_EDITOR_POPUP_ITEMS: usize = 16;
/// The most places an editor mode's places call answers (the joins of a course of the most stages
/// are far fewer). An editor call over it fails ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_EDITOR_PLACES: usize = 256;
/// The most characters of a place's note ("3 entries"). An editor call over it fails
/// ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_EDITOR_PLACE_NOTE_CHARS: usize = 40;
/// The most bytes a document's file may be given as its size limit (1 MiB): a document's own limit
/// is 1 to this. A mode over it is refused, and the program is stopped at its start.
pub const MAX_EDITOR_DOCUMENT_BYTES: u32 = 1 << 20;
/// The most bytes of a document's file name template. A mode over it is refused, and the program is
/// stopped at its start.
pub const MAX_EDITOR_TEMPLATE_BYTES: usize = 96;
/// The most bytes of a target's key (the `{target}` of a file name template; 1 or more of `a-z 0-9
/// _ -`). A mode or a race that names a longer one is refused.
pub const MAX_EDITOR_TARGET_BYTES: usize = 48;

/// The most entries a document holds. An edit that would pass it is refused, and the editor call
/// that asked for it fails ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_DOCUMENT_ENTRIES: usize = 8192;
/// The most bytes of one entry's payload. An editor call over it fails
/// ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_ENTRY_PAYLOAD_BYTES: usize = 4096;
/// The most bytes of all a document's entries' payloads together (4 MiB). An edit that would pass
/// it is refused, and the editor call that asked for it fails.
pub const MAX_DOCUMENT_BYTES: usize = 4 << 20;
/// The most steps of a document's history (its undo). Past it, the oldest step is forgotten.
pub const MAX_DOCUMENT_HISTORY: usize = 200;
/// The most bytes the steps of a document's history keep together (8 MiB). Past it, the oldest
/// steps are forgotten.
pub const MAX_DOCUMENT_HISTORY_BYTES: usize = 8 << 20;

/// The most ops one editor call returns (a group counts the ops in it). A command over a whole
/// selection may make an entry for each place it works at (a merge of corners is one place's), so
/// a call may add thousands. An editor call over it fails ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_EDITOR_OPS: usize = 2048;
/// The most bytes of one group of ops (1 MiB). An editor call over it fails
/// ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_EDITOR_GROUP_BYTES: usize = 1 << 20;
/// The most characters of a status line an editor call sets: room for a refusal with its reason and
/// what to do about it. An editor call over it fails ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_EDITOR_STATUS_CHARS: usize = 256;
/// The most faces, places or entries one select op names, and the most a selection query answers.
/// An editor call over it fails ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_EDITOR_SELECTION: usize = 8192;
/// How far a place's coordinate may be from 0, either way, in the course's 16.16 numbers: all they
/// reach, 32 768 metres (only `i32::MIN`, which has no opposite, lies past it). The sum or the
/// difference of two places may be past an `i32`: add and subtract places in `i64`. An editor call
/// over it fails ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_EDITOR_COORDINATE: i32 = i32::MAX;

/// The most bytes of the answer of one editor call (1 MiB: the entries of a command over a whole
/// selection). An editor call over it fails ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_EDITOR_OUTPUT_BYTES: usize = 1 << 20;
/// The most instructions an editor call that answers the player runs (a tool, a command, a menu,
/// the panel). Past it the call is stopped and fails ([`EDITOR_FAILURES_TO_STOP`]).
pub const EDITOR_FUEL_UI: u64 = 100_000_000;
/// The most milliseconds of processor time an editor call that answers the player runs. Past it the call is stopped
/// and fails.
pub const EDITOR_MILLIS_UI: u32 = 1000;
/// The most instructions an editor overlay's drawing runs. Past it the call is stopped and fails.
pub const EDITOR_FUEL_OVERLAY: u64 = 40_000_000;
/// The most milliseconds of processor time an editor overlay's drawing runs. Past it the call is stopped and fails.
pub const EDITOR_MILLIS_OVERLAY: u32 = 20;
/// The most instructions an editor call that reads or writes a document's file runs, or translates
/// the editor's own edits: an edit of the largest selection ([`MAX_EDITOR_SELECTION`] faces) is
/// translated into entries of all its faces and corners at once. Past it the call is stopped and
/// fails.
pub const EDITOR_FUEL_CODEC: u64 = 2_000_000_000;
/// The most milliseconds of processor time an editor call that reads or writes a document's file,
/// or translates the editor's own edits, runs. Past it the call is stopped and fails.
pub const EDITOR_MILLIS_CODEC: u32 = 5000;
/// The most queries one editor call makes ([`guest::editor_query`](crate::guest::editor_query));
/// the count starts again with every call. The next is answered
/// [`Error::QuotaUsed`](crate::error::Error::QuotaUsed). A command over many faces asks about all
/// of them in a few questions, with the queries that take a list.
pub const MAX_EDITOR_QUERIES_PER_CALL: u32 = 64;
/// The most bytes the answers of one editor call's queries are together (8 MiB). The query whose
/// answer would pass it is answered [`Error::QuotaUsed`](crate::error::Error::QuotaUsed). It is
/// what bounds a command over many faces: a face's record is 46 bytes of an answer and a point's
/// 24, so the largest selection ([`MAX_EDITOR_SELECTION`] faces, about 0.4 MiB), their points
/// (four a face, about 0.8 MiB) and several times as many faces round them with their points fit
/// in one call.
pub const MAX_EDITOR_QUERY_BYTES_PER_CALL: usize = 8 << 20;
/// The most numbers one query of faces or points by their numbers names: the corners of the
/// largest selection's faces. A longer list is answered
/// [`Error::BadArgument`](crate::error::Error::BadArgument): ask it in parts.
pub const MAX_EDITOR_QUERY_NUMBERS: usize = 4 * MAX_EDITOR_SELECTION;
/// The most places one query of the faces near places names. A longer list is answered
/// [`Error::BadArgument`](crate::error::Error::BadArgument): ask it in parts.
pub const MAX_EDITOR_QUERY_PLACES: usize = MAX_EDITOR_QUERY_NUMBERS / 2;
/// The most numbers the arguments of one editor query hold (the places' two each and the radius).
/// More are answered [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MAX_EDITOR_QUERY_ARGS: usize = MAX_EDITOR_QUERY_NUMBERS + 1;
/// The most bytes of one editor query's arguments, as they are written. More are answered
/// [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MAX_EDITOR_QUERY_ARG_BYTES: usize = 8 * MAX_EDITOR_QUERY_ARGS + 1024;
/// A handler of an editor mode that fails this many of its last [`EDITOR_FAILURE_WINDOW_CALLS`] calls is
/// switched off for the session. A call fails when it returns `Err`, runs past its allowance, asks
/// a query that is refused or gives an answer the game refuses. A handler that traps, or whose
/// program runs out of memory, is switched off at its first such call, and the program is made
/// again for its next call; the mode's other handlers go on.
pub const EDITOR_FAILURES_TO_STOP: u32 = 3;
/// The calls of a handler of an editor mode [`EDITOR_FAILURES_TO_STOP`] counts failures in: the
/// last this many.
pub const EDITOR_FAILURE_WINDOW_CALLS: u32 = 20;

/// The most faces one query of a run of numbers, of a circle or of an origin answers (the queries
/// that take a list are held to the call's bytes instead). A query that would answer more is
/// answered [`Error::TooBig`](crate::error::Error::TooBig): ask for fewer, or a smaller circle.
pub const MAX_EDITOR_QUERY_FACES: usize = 2048;
/// The most points one query of a run of numbers answers (the queries that take a list are held to
/// the call's bytes instead). A query that would answer more is answered
/// [`Error::TooBig`](crate::error::Error::TooBig).
pub const MAX_EDITOR_QUERY_POINTS: usize = 4096;
/// The most checkpoints one [`EditorQuery::Route`](crate::editor::query::EditorQuery::Route)
/// answers: a longer route is asked in parts. A query that would answer more is answered
/// [`Error::TooBig`](crate::error::Error::TooBig).
pub const MAX_EDITOR_QUERY_CHECKPOINTS: usize = 4096;
/// The most hits the editor's pick query answers.
pub const MAX_EDITOR_PICK_HITS: usize = 16;
/// The most gap stretches the editor's gaps query answers. A query that would answer more is
/// answered [`Error::TooBig`](crate::error::Error::TooBig): ask for a smaller circle.
pub const MAX_EDITOR_QUERY_GAPS: usize = 4096;
/// The widest circle the editor's gaps query looks in, in millimetres (200 metres).
pub const MAX_EDITOR_GAP_RADIUS_MM: i64 = 200_000;
/// The widest circle an [`EditorQuery::FacesNear`](crate::editor::query::EditorQuery::FacesNear)
/// looks in: its radius in millimetres. A larger radius is answered
/// [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MAX_EDITOR_NEAR_RADIUS_MM: i64 = 400_000;
/// The least each distance an [`EditorQuery::Gaps`](crate::editor::query::EditorQuery::Gaps)
/// gives may be, in millimetres. A smaller one is answered
/// [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MIN_EDITOR_GAP_RULE_MM: i64 = 20;
/// The most each distance an [`EditorQuery::Gaps`](crate::editor::query::EditorQuery::Gaps) gives
/// may be, in millimetres. A larger one is answered
/// [`Error::BadArgument`](crate::error::Error::BadArgument).
pub const MAX_EDITOR_GAP_RULE_MM: i64 = 8000;
/// The most entries one query of a document answers: a document is read in chunks of at most this
/// many.
pub const MAX_EDITOR_QUERY_ENTRIES: usize = 512;
/// The most sources (the labels of where faces come from) a course names: the builder's own, a
/// course of the most stages a rally gives (64), and the faces an editor entry adds.
pub const MAX_EDITOR_SOURCES: usize = 66;

// ---- The editor's world overlays (`editor::overlay3`). ----

/// The most commands one editor overlay's drawing has (an origin counts). An editor call over it
/// fails ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_OVERLAY_COMMANDS: usize = 2048;
/// The most vertices one editor overlay's drawing has: a line 2, a polygon its corners, a marker or
/// a label 1. An editor call over it fails ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_OVERLAY_VERTICES: usize = 16_000;
/// The most corners of a polygon of an editor overlay. An editor call over it fails
/// ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_OVERLAY_POLY_POINTS: usize = 16;
/// The most characters of a label of an editor overlay. An editor call over it fails
/// ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_OVERLAY_LABEL_CHARS: usize = 64;
/// The widest line of an editor overlay, in screen pixels. An editor call over it fails
/// ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_OVERLAY_LINE_PX: u8 = 8;
/// The largest marker of an editor overlay, in screen pixels. An editor call over it fails
/// ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_OVERLAY_MARKER_PX: u8 = 32;
/// How far a drawn place or an origin of an editor overlay may be from 0, either way, in metres
/// (the course's own range: its 16.16 numbers run to 32 768 metres). An editor call over it fails
/// ([`EDITOR_FAILURES_TO_STOP`]).
pub const MAX_OVERLAY_METRES: f64 = 32_768.0;

// ---- Every program: the module the game loads, and what each call may read and write. ----

/// The most bytes of a program's module (its `.wasm` file). A mod with a larger program is
/// refused, and the Mods page says why.
pub const MAX_MODULE_BYTES: usize = 64 << 20;
/// The most functions a module may define. A module with more is not started.
pub const MAX_FUNCTIONS: u32 = 10_000;
/// The most memories a module may have. A module with more is not started.
pub const MAX_MEMORIES: usize = 1;
/// The most tables a module may have. A module with more is not started.
pub const MAX_TABLES: usize = 4;
/// The most elements of a module's tables. A module whose tables start with more is not started,
/// and a table does not grow past it (`table.grow` answers -1).
pub const MAX_TABLE_ELEMENTS: u32 = 10_000;
/// The most bytes of memory a module may declare as its maximum (1 GiB). A module that declares
/// more is not started. What it may really use is less: [`BUILDER_MEMORY_BYTES`]
/// for a course builder, [`INTERFACE_MEMORY_BYTES`] for an interface program.
pub const MAX_DECLARED_MEMORY: u64 = 1 << 30;
/// How deep a program's calls may nest. A call deeper than this (a recursion that does not end)
/// traps, and the program's call fails.
pub const MAX_CALL_DEPTH: usize = 4096;
/// The most bytes the program's value stack may take. A call that needs more traps, and the
/// program's call fails.
pub const MAX_VALUE_STACK_BYTES: usize = 8 << 20;

/// The most bytes of a game path a program names (to read a file, ask its size, read a
/// picture). A longer path is answered [`Error::BadPath`](crate::error::Error::BadPath).
pub const MAX_PATH_BYTES: usize = 260;
/// The most bytes of a game file a program may read: a larger file is answered
/// [`Error::TooBig`](crate::error::Error::TooBig), whatever part of it is asked for.
pub const MAX_FILE_BYTES: u64 = 256 << 20;
/// The most bytes one read copies ([`guest::read_at`](crate::guest::read_at)): a read into
/// more room than this is answered [`Error::TooBig`](crate::error::Error::TooBig).
pub const MAX_READ_BYTES: u64 = 64 << 20;
/// The most bytes all the reads of one call copy together. The read that would pass it is
/// answered [`Error::TooBig`](crate::error::Error::TooBig).
pub const MAX_TOTAL_READ_BYTES: u64 = 512 << 20;
/// The most reads and size questions one call makes together
/// ([`guest::read_at`](crate::guest::read_at), [`guest::file_size`](crate::guest::file_size); a
/// [`guest::read_file`](crate::guest::read_file) is one of each). The next is answered
/// [`Error::QuotaUsed`](crate::error::Error::QuotaUsed).
pub const MAX_READ_CALLS: u32 = 4096;
/// The most lines one call writes to the game's log ([`guest::log`](crate::guest::log)), and
/// the most an interface program writes in its whole session. The lines past it are dropped.
pub const MAX_LOG_LINES: u32 = 1000;
/// The most bytes of a line of the log, and of the reason a failed call gives: a longer one is
/// cut (at a whole character).
pub const MAX_LOG_LINE_BYTES: usize = 512;

// ---- A course builder (`Kind::CourseBuilder`): its call and the course it makes. ----

/// The memory a course builder's instance may grow to (768 MiB). The memory does not grow past
/// it (`memory.grow` answers -1): a Rust program then stops with an allocation failure, and the
/// build fails ([`Event::CourseBuild`](crate::event::Event::CourseBuild) says what the player
/// sees).
pub const BUILDER_MEMORY_BYTES: u64 = 768 << 20;
/// The most instructions a course builder's call runs. Past it the build is stopped and fails.
/// The clock ([`BUILDER_SECONDS`]) is met long before it on any machine;
/// the count keeps a build the same everywhere.
pub const BUILDER_FUEL: u64 = 2_000_000_000_000;
/// The most seconds of processor time a course builder's call may run. Past it the build is stopped and fails.
/// The player may cancel it before then.
pub const BUILDER_SECONDS: u64 = 300;
/// The most bytes of the course file of a course ([`Course::course_file`](crate::builder::Course::course_file)).
/// A larger one refuses the course.
pub const MAX_COURSE_BYTES: usize = 64 << 20;
/// The most bytes of the whole answer of a course builder: the course file, the report and the
/// rest of the course's parts. A larger answer refuses the course.
pub const MAX_BUILDER_OUTPUT_BYTES: usize = MAX_COURSE_BYTES + MAX_COURSE_REPORT_BYTES + (16 << 20);
/// The most banks of a course ([`Course::banks`](crate::builder::Course::banks)); a course has at
/// least one. More, or none, refuses the course.
pub const MAX_COURSE_BANKS: usize = 64;
/// The most sections of a course ([`Course::sections`](crate::builder::Course::sections)): what a
/// race takes. More refuses the course. (4096 in version 0.1.0 of this crate, which the race never
/// took: a course of more than 64 was refused when the race was set up.)
pub const MAX_COURSE_SECTIONS: usize = 64;
/// The most timed lines of a course ([`Course::lines`](crate::builder::Course::lines)): the start,
/// the splits and the finish. More refuses the course.
pub const MAX_COURSE_LINES: usize = 256;

// ---- Pages and menus: the numbers the game holds a page, a picker and a menu's pictures to. ----

/// The rows a screen of a page shows. A page of more rows has several screens, turned by a
/// button of the page.
pub const PAGE_ROWS_PER_SCREEN: usize = 10;
/// The fewest rows of a page's body a screen shows beside the page's header (the widgets before
/// a [`Widget::Divider`](crate::page::Widget::Divider)). A header longer than
/// `PAGE_ROWS_PER_SCREEN - MIN_PAGE_BODY_ROWS` rows is not kept on every screen: it scrolls with
/// the body.
pub const MIN_PAGE_BODY_ROWS: usize = 3;
/// The most bytes of a PNG file a page or a menu entry shows (8 MiB). A larger file stops the
/// program when the page or the menu is opened.
pub const MAX_MENU_PICTURE_FILE_BYTES: u64 = 8 << 20;
/// The most bytes of a speech a series or a picture screen plays (a WAVE file, 8 MiB: about
/// three minutes at the game's own 22050 samples a second).
pub const MAX_SPEECH_FILE_BYTES: u64 = 8 << 20;
/// The most pixels along a side of a picture a page or a menu entry shows. A larger picture
/// stops the program when the page or the menu is opened.
pub const MAX_MENU_PICTURE_SIDE: u32 = 2048;
/// The place of the first stage of the mods, as the game numbers stages: the game's own stages
/// are numbered by their course numbers (below this), the mods' stages from this up, in the
/// order of the mods in force.
pub const FIRST_MOD_STAGE_PLACE: u32 = 1000;
/// The most stage places a picture of a page may name past [`FIRST_MOD_STAGE_PLACE`]: a mod's
/// stage is `FIRST_MOD_STAGE_PLACE` to `FIRST_MOD_STAGE_PLACE + MOD_STAGE_PLACES - 1`.
pub const MOD_STAGE_PLACES: u32 = 10_000;
/// The most characters of a `text:<key>` a car choice screen's title, note or reason may be (the
/// key's own length; the words it becomes are cut to fit their place).
pub const MAX_PICKER_TEXT_KEY_CHARS: usize = 64;

// ---- The game's own screens a program shows (`screen`). ----

/// The most characters of the title of a game screen a program shows
/// ([`Question::title`](crate::screen::Question::title),
/// [`PictureScreen::title`](crate::screen::PictureScreen::title)). An answer over it is refused,
/// and the program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
/// A title too wide for the title bar is cut.
pub const MAX_SCREEN_TITLE_CHARS: usize = 32;
/// The most characters of the question of the game's question screen
/// ([`Question::text`](crate::screen::Question::text)). An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)). A
/// question too wide for the screen is cut.
pub const MAX_QUESTION_CHARS: usize = 64;
/// The most characters of a `text:<key>` a game screen's text may be (the key's own length; the
/// words it becomes are cut to fit their place).
pub const MAX_SCREEN_TEXT_KEY_CHARS: usize = 64;
/// The most items of a program's ring of objects
/// ([`RingScreen::items`](crate::screen::RingScreen::items)). An answer over it is refused, and the
/// program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_RING_ITEMS: usize = 64;
/// The most rallies of a program's stage choice
/// ([`StageChoice::rallies`](crate::screen::StageChoice::rallies)). An answer over it is refused,
/// and the program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_STAGE_CHOICE_RALLIES: usize = 64;
/// The most stages a program's stage page turns through
/// ([`StagePage::stages`](crate::screen::StagePage::stages)). An answer over it is refused, and
/// the program is stopped ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MAX_STAGE_PAGE_STAGES: usize = 64;
/// The most characters of the line over a stage's heading on a program's stage page or
/// itinerary ([`StagePage::heading`](crate::screen::StagePage::heading),
/// [`Itinerary::heading`](crate::screen::Itinerary::heading)), and of each of the two lines over
/// a program's results table ([`ResultsTable::heading`](crate::screen::ResultsTable::heading),
/// [`ResultsTable::subheading`](crate::screen::ResultsTable::subheading)). An answer over it is
/// refused, and the program is stopped. A line too wide for its place is cut.
pub const MAX_STAGE_HEADING_CHARS: usize = 48;
/// The most characters of the weather's words on a program's stage page
/// ([`StagePage::weather`](crate::screen::StagePage::weather)). An answer over it is refused, and
/// the program is stopped.
pub const MAX_STAGE_WEATHER_CHARS: usize = 64;
/// The most characters of the description on a program's stage page
/// ([`StagePage::note`](crate::screen::StagePage::note)), line breaks included. An answer over it
/// is refused, and the program is stopped. The page wraps it into its box, and what does not fit
/// in the box's lines is cut.
pub const MAX_STAGE_NOTE_CHARS: usize = 320;
/// The most rows of a program's itinerary
/// ([`Itinerary::rows`](crate::screen::Itinerary::rows)): as many as the screen has room for. An
/// answer over it is refused, and the program is stopped.
pub const MAX_ITINERARY_ROWS: usize = 13;
/// The most characters of the name of a row of a program's itinerary
/// ([`ItineraryRow`](crate::screen::ItineraryRow)). An answer over it is refused, and the program
/// is stopped. A name too wide for its column is cut.
pub const MAX_ITINERARY_NAME_CHARS: usize = 32;
/// The most metres of a stage's length on a program's itinerary
/// ([`ItineraryRow::Stage`](crate::screen::ItineraryRow::Stage)): 1000 km.
pub const MAX_ITINERARY_METRES: u32 = 1_000_000;
/// The minutes of a day: a time of day on a game screen a program shows
/// ([`StagePage::start`](crate::screen::StagePage::start), the rows of an
/// [`Itinerary`](crate::screen::Itinerary)) is 0 (midnight) to `MINUTES_IN_A_DAY - 1` (23:59).
pub const MINUTES_IN_A_DAY: u32 = 24 * 60;
/// The most rows of a program's results table
/// ([`ResultsTable::rows`](crate::screen::ResultsTable::rows)). The screen shows ten at a time
/// and pages through the rest. An answer over it is refused, and the program is stopped.
pub const MAX_RESULTS_ROWS: usize = 256;
/// The most characters of a driver's name in a program's results table
/// ([`ResultRow::name`](crate::screen::ResultRow::name)), as a name of the game's. An answer over
/// it is refused, and the program is stopped. A name too wide for its column is cut.
pub const MAX_RESULT_NAME_CHARS: usize = 31;
/// The longest time a row of a program's results table may give
/// ([`ResultTime::Time`](crate::screen::ResultTime::Time)), in milliseconds: just under ten
/// hours, the most the game's results show as a time.
pub const MAX_RESULT_TIME_MS: u32 = 36_000_000 - 10;
/// The highest top speed a program's result page may give
/// ([`PlayerResult::top_speed_tenths_mph`](crate::screen::PlayerResult::top_speed_tenths_mph)), in tenths of a mile an
/// hour: 500 miles an hour. An answer over it is refused, and the program is stopped.
pub const MAX_TOP_SPEED: u32 = 5_000;
/// The most characters of each line of the game's banner
/// ([`Banner::text`](crate::screen::Banner::text),
/// [`Banner::second_line`](crate::screen::Banner::second_line)). An answer over it is refused, and the program
/// is stopped. Words too wide for the screen are cut.
pub const MAX_BANNER_CHARS: usize = 64;
/// The most points a row of a program's players' results or results table may give
/// ([`PlayersRow::points`](crate::screen::PlayersRow::points),
/// [`ResultRow::points`](crate::screen::ResultRow::points)). An answer over it is refused, and
/// the program is stopped.
pub const MAX_RESULT_POINTS: u32 = 99_999;
/// The most characters of the head a program gives a column of the game's results
/// ([`PlayersTable::points_heading`](crate::screen::PlayersTable::points_heading),
/// [`ResultsTable::points_heading`](crate::screen::ResultsTable::points_heading)). An answer
/// over it is refused, and the program is stopped. A head too wide for its column is cut.
pub const MAX_COLUMN_HEADING_CHARS: usize = 16;
/// The most times of a program's best times
/// ([`BestTimesTable::rows`](crate::screen::BestTimesTable::rows)): the ten of the game's page.
/// An answer over it is refused, and the program is stopped.
pub const MAX_BEST_TIMES: usize = 10;
/// The most scores of a program's best scores
/// ([`BestScoresTable::rows`](crate::screen::BestScoresTable::rows)): the ten of the game's page.
/// An answer over it is refused, and the program is stopped.
pub const MAX_BEST_SCORE_ROWS: usize = 10;
/// The highest score of a program's best scores
/// ([`BestScoreRow::score`](crate::screen::BestScoreRow::score)): seven figures, as many as the
/// score's column holds. An answer over it is refused, and the program is stopped.
pub const MAX_BEST_SCORE: u32 = 9_999_999;
/// The most characters of the label of an item a program gives the game's review menu
/// ([`Review::next`](crate::screen::Review::next), [`Review::leave`](crate::screen::Review::leave)):
/// a little longer than the game's own longest ("save replay highlights" and its translations). An
/// answer over it is refused, and the program is stopped; the words of a `text:` key are cut to
/// it.
pub const MAX_REVIEW_ITEM_CHARS: usize = 32;

const _: () = {
    assert!(MAX_HUD_CARS <= 8);
    assert!(MAX_OPPONENTS < MAX_HUD_CARS);
    assert!(MAX_PLAYERS <= MAX_HUD_CARS);
    assert!(MAX_ENTRY_PAYLOAD_BYTES * MAX_DOCUMENT_ENTRIES >= MAX_DOCUMENT_BYTES);
    assert!(MAX_EDITOR_GROUP_BYTES <= MAX_DOCUMENT_HISTORY_BYTES);
    assert!(MAX_EDITOR_OPS <= MAX_DOCUMENT_ENTRIES);
    assert!(HUD_FUEL_PER_CALL < INTERFACE_FUEL_PER_CALL);
    assert!(INTERFACE_FUEL_PER_CALL < INIT_FUEL);
    assert!(MAX_STORE_VALUE_BYTES <= MAX_STORE_TOTAL_BYTES);
    assert!(BUILDER_MEMORY_BYTES <= MAX_DECLARED_MEMORY);
    assert!(INTERFACE_MEMORY_BYTES <= MAX_DECLARED_MEMORY);
    assert!(MAX_READ_BYTES <= MAX_TOTAL_READ_BYTES);
    assert!(MAX_COURSE_BYTES < MAX_BUILDER_OUTPUT_BYTES);
    assert!(MIN_PAGE_BODY_ROWS < PAGE_ROWS_PER_SCREEN);
};
