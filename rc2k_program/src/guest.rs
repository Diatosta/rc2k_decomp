//! The program's side: typed wrappers over the game's functions, and the macros that export what
//! the game calls ([`course_builder!`](crate::course_builder) for a course builder,
//! [`interface_program!`](crate::interface_program) for menus, pages and the HUD). The `guest`
//! feature, which is on unless a `Cargo.toml` switches the default features off.
//!
//! A course builder is one function, which is given the rally's stages and returns the course
//! ([`builder`](crate::builder) has a whole one):
//!
//! ```
//! use rc2k_program::builder::{BuildIn, Course};
//! use rc2k_program::guest::{self, Failure};
//!
//! fn build_course(job: BuildIn) -> Result<Course, Failure> {
//!     let first_stage = job.stages.first().ok_or("the rally has no stage")?;
//!     let course_file = guest::read_file(&first_stage.course_file())?;
//!     guest::progress(1, 2)?;
//!     Ok(Course::new(course_file))
//! }
//!
//! rc2k_program::course_builder!(build_course);
//! ```
//!
//! An interface program has an `init` function, which says which of its functions the game
//! calls for which event ([`handlers`](crate::handlers) has a whole one):
//!
//! ```
//! use rc2k_program::guest::{self, Failure, Level};
//! use rc2k_program::handlers::{Handlers, Races};
//! use rc2k_program::registration::InitIn;
//! use rc2k_program::results::StartedIn;
//!
//! fn init(_game: InitIn) -> Result<Handlers, Failure> {
//!     let mut handlers = Handlers::new();
//!     // "Call `race_started` when a race this program started has started."
//!     handlers.race_started(Races::Own, race_started);
//!     Ok(handlers)
//! }
//!
//! /// The handler of `Event::RaceStarted`.
//! fn race_started(race: StartedIn) -> Result<(), Failure> {
//!     guest::log(Level::Info, &format!("race {} has started", race.token));
//!     Ok(())
//! }
//!
//! rc2k_program::interface_program!(init);
//! ```
//!
//! The program's crate is a `cdylib` for the target `wasm32-unknown-unknown`, built with
//! `panic = "abort"`; it uses `deny(unsafe_code)` rather than `forbid`, for the macros' exports.
//!
//! # On the developer's machine
//!
//! The crate builds for the machine it is written on too, so a program's own `cargo test` and
//! these examples compile and run there. No game runs them: [`log`] writes to the standard error
//! stream and every other function of the game answers [`Error::NoGame`]. The macros export
//! nothing there; they only check the function's signature.
//!
//! A handler is a plain function, so a test calls it with an input of its own making: each
//! record a handler is given has a `new` constructor for that, whose docs say what it leaves
//! empty.
//!
//! ```
//! use rc2k_program::action::{Action, MessageKind};
//! use rc2k_program::guest::Failure;
//! use rc2k_program::menu::{Pick, PickIn, Place};
//!
//! /// The handler of `Event::MenuPick`: the entry "hello" shows a message.
//! fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
//!     if picked.pick.key == "hello" {
//!         Ok(Action::ShowMessage {
//!             text: "Hello from a mod.".into(),
//!             kind: MessageKind::Info,
//!         })
//!     } else {
//!         Err(Failure(format!("no entry {}", picked.pick.key)))
//!     }
//! }
//!
//! // The test: the player picks "hello" on the rally modes menu.
//! let picked = PickIn::new(Pick::new(Place::RallyModes, "hello"));
//! let answer = entry_picked(picked);
//! assert_eq!(
//!     answer,
//!     Ok(Action::ShowMessage {
//!         text: "Hello from a mod.".into(),
//!         kind: MessageKind::Info,
//!     })
//! );
//! ```

use crate::api::log_level;
use crate::block::BlockError;
use crate::builder::{BuildIn, Course};
use crate::draw::TextBox;
use crate::error::Error;
use crate::handlers::Handlers;
use crate::kind::Kind;
use crate::picture::{PictureId, Pixels};
use crate::registration::InitIn;
use std::string::String;
use std::vec::Vec;

/// The game's functions, as the module imports them.
#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code, reason = "the game's functions are imports of the module")]
mod raw {
    #[link(wasm_import_module = "rc2k")]
    unsafe extern "C" {
        #[link_name = "read"]
        pub fn read(
            path: *const u8,
            path_len: usize,
            offset: u64,
            dst: *mut u8,
            dst_len: usize,
        ) -> i32;
        #[link_name = "size"]
        pub fn size(path: *const u8, path_len: usize) -> i64;
        #[link_name = "log"]
        pub fn log(level: u32, text: *const u8, len: usize) -> i32;
        #[link_name = "progress"]
        pub fn progress(done: u32, total: u32) -> i32;
        #[link_name = "fail"]
        pub fn fail(text: *const u8, len: usize) -> i32;
        #[link_name = "store_get"]
        pub fn store_get(key: *const u8, key_len: usize, dst: *mut u8, dst_len: usize) -> i32;
        #[link_name = "store_put"]
        pub fn store_put(key: *const u8, key_len: usize, value: *const u8, value_len: usize)
        -> i32;
        #[link_name = "store_delete"]
        pub fn store_delete(key: *const u8, key_len: usize) -> i32;
        #[link_name = "query"]
        pub fn query(
            topic: u32,
            version: u32,
            args: *const u8,
            args_len: usize,
            dst: *mut u8,
            dst_len: usize,
        ) -> i32;
        #[link_name = "set_handlers"]
        pub fn set_handlers(block: *const u8, block_len: usize) -> i32;
        #[link_name = "picture_read"]
        pub fn picture_read(path: *const u8, path_len: usize, dst: *mut u8, dst_len: usize) -> i32;
        #[link_name = "text_pixels"]
        pub fn text_pixels(
            font: *const u8,
            font_len: usize,
            text: *const u8,
            text_len: usize,
            height: u32,
            dst: *mut u8,
            dst_len: usize,
        ) -> i32;
        #[link_name = "picture_put"]
        pub fn picture_put(id: i32, width: u32, height: u32, pixels: *const u8, len: usize) -> i32;
        #[link_name = "picture_drop"]
        pub fn picture_drop(id: i32) -> i32;
        #[link_name = "text_box"]
        pub fn text_box(
            font: *const u8,
            font_len: usize,
            text: *const u8,
            text_len: usize,
            dst: *mut u8,
            dst_len: usize,
        ) -> i32;
    }
}

/// The game's functions on the developer's machine, where no game runs: each answers that, and
/// `log` writes its line to the standard error stream.
#[cfg(not(target_arch = "wasm32"))]
#[allow(
    unsafe_code,
    reason = "the signatures of the game's imports, so the wrappers are the same code on both"
)]
mod raw {
    use crate::error::NO_GAME_CODE;

    pub unsafe fn read(_: *const u8, _: usize, _: u64, _: *mut u8, _: usize) -> i32 {
        NO_GAME_CODE
    }
    pub unsafe fn size(_: *const u8, _: usize) -> i64 {
        i64::from(NO_GAME_CODE)
    }
    pub unsafe fn log(level: u32, text: *const u8, len: usize) -> i32 {
        // SAFETY: `log` below is the one caller, with a live string's range.
        let text = unsafe { core::slice::from_raw_parts(text, len) };
        std::eprintln!("[rc2k log {level}] {}", String::from_utf8_lossy(text));
        0
    }
    pub unsafe fn progress(_: u32, _: u32) -> i32 {
        NO_GAME_CODE
    }
    pub unsafe fn store_get(_: *const u8, _: usize, _: *mut u8, _: usize) -> i32 {
        NO_GAME_CODE
    }
    pub unsafe fn store_put(_: *const u8, _: usize, _: *const u8, _: usize) -> i32 {
        NO_GAME_CODE
    }
    pub unsafe fn store_delete(_: *const u8, _: usize) -> i32 {
        NO_GAME_CODE
    }
    pub unsafe fn query(_: u32, _: u32, _: *const u8, _: usize, _: *mut u8, _: usize) -> i32 {
        NO_GAME_CODE
    }
    pub unsafe fn picture_read(_: *const u8, _: usize, _: *mut u8, _: usize) -> i32 {
        NO_GAME_CODE
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "the signature of the game's import"
    )]
    pub unsafe fn text_pixels(
        _: *const u8,
        _: usize,
        _: *const u8,
        _: usize,
        _: u32,
        _: *mut u8,
        _: usize,
    ) -> i32 {
        NO_GAME_CODE
    }
    pub unsafe fn picture_put(_: i32, _: u32, _: u32, _: *const u8, _: usize) -> i32 {
        NO_GAME_CODE
    }
    pub unsafe fn picture_drop(_: i32) -> i32 {
        NO_GAME_CODE
    }
    pub unsafe fn text_box(
        _: *const u8,
        _: usize,
        _: *const u8,
        _: usize,
        _: *mut u8,
        _: usize,
    ) -> i32 {
        NO_GAME_CODE
    }
}

thread_local! {
    /// The program's handlers: what `init` returned, as the handlers have changed it since.
    static HANDLERS: core::cell::RefCell<Handlers> = core::cell::RefCell::new(Handlers::new());
}

/// Changes the program's handlers while it runs: `change` is given the list as it is now, and
/// adds, takes away or replaces handlers in it. For a handler: `init` returns its list instead,
/// and a change made here during `init` is lost when that list takes its place.
///
/// When the handler that called this returns, the game is told the new list, checks it as it
/// checked the one `init` returned and calls only what is in it from then on; a list the game
/// refuses stops the program. [`handlers`](crate::handlers) has an example and says what
/// cannot change.
///
/// Do not call it from inside `change` itself.
pub fn change_handlers(change: impl FnOnce(&mut Handlers)) {
    HANDLERS.with(|handlers| change(&mut handlers.borrow_mut()));
}

/// How serious a log line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Level {
    /// Something went wrong.
    Error,
    /// Something is not as it should be, and the program goes on.
    Warn,
    /// What the program is doing.
    Info,
    /// A detail for the program's author.
    Debug,
}

/// Why a handler gives up: the text goes to the game's log and to the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure(pub String);

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Failure(e.to_string())
    }
}

impl From<BlockError> for Failure {
    fn from(e: BlockError) -> Self {
        Failure(e.to_string())
    }
}

impl From<crate::editor::entry::PayloadError> for Failure {
    fn from(e: crate::editor::entry::PayloadError) -> Self {
        Failure(std::format!("an entry's payload {e}"))
    }
}

impl From<&str> for Failure {
    fn from(text: &str) -> Self {
        Failure(text.into())
    }
}

impl From<String> for Failure {
    fn from(text: String) -> Self {
        Failure(text)
    }
}

/// Reads bytes of a game file into `into`, from the file's byte `offset`: as many as `into` has
/// room for, or fewer at the file's end. Gives how many it read (0 for an `offset` at or past
/// the end).
///
/// `path` is a game path, as the game names its files: `files/levels/level41/localdat`, with
/// `/` or `\` between the parts and letters in any case. The file read is the one the game
/// would open: a mod's file in force before the game's own. A path that begins `programs/`
/// is a file of the program's own mod, in its `programs/` folder.
///
/// What a program may read depends on its kind:
///
/// - a course builder: its `programs/` folder, and the files a build needs (the stages'
///   courses, preferences and maps, of the game's stages and the mods', the object models
///   and the texture info);
/// - an interface program: its `programs/` folder only.
///
/// Neither may read during `init`. A file that is there but cannot be read (a damaged archive,
/// a disk error) ends the handler's call at once: the call fails with the reason, whatever the
/// handler does next.
///
/// # Errors
///
/// - [`Error::BadPath`]: not a game path, or longer than
///   [`MAX_PATH_BYTES`](crate::limits::MAX_PATH_BYTES).
/// - [`Error::NotAllowed`]: a file this program may not read, or any file during `init`.
/// - [`Error::NotFound`]: no file answers to the path.
/// - [`Error::TooBig`]: a file of more than [`MAX_FILE_BYTES`](crate::limits::MAX_FILE_BYTES),
///   `into` of more than [`MAX_READ_BYTES`](crate::limits::MAX_READ_BYTES), or a read that
///   would take the call past [`MAX_TOTAL_READ_BYTES`](crate::limits::MAX_TOTAL_READ_BYTES).
/// - [`Error::QuotaUsed`]: the call has made [`MAX_READ_CALLS`](crate::limits::MAX_READ_CALLS)
///   reads and size questions.
/// - [`Error::NoGame`]: on the developer's machine, where no game runs.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with a slice's own range"
)]
pub fn read_at(path: &str, offset: u64, into: &mut [u8]) -> Result<usize, Error> {
    // SAFETY: both ranges are of live slices; the game checks them against the memory again.
    let answer = unsafe {
        raw::read(
            path.as_ptr(),
            path.len(),
            offset,
            into.as_mut_ptr(),
            into.len(),
        )
    };
    Error::count(answer)
}

/// A game file's size in bytes. The path, what may be asked and the errors are as for
/// [`read_at`] (but the read limits); it counts as one of the call's
/// [`MAX_READ_CALLS`](crate::limits::MAX_READ_CALLS).
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with a slice's own range"
)]
pub fn file_size(path: &str) -> Result<u64, Error> {
    // SAFETY: the range is a live string's.
    Error::size(unsafe { raw::size(path.as_ptr(), path.len()) })
}

/// A whole game file: its size ([`file_size`]) and then its bytes ([`read_at`]), two of the call's
/// [`MAX_READ_CALLS`](crate::limits::MAX_READ_CALLS). The path, what may be asked and the errors
/// are as for [`read_at`]; a file of more than [`MAX_READ_BYTES`](crate::limits::MAX_READ_BYTES)
/// is answered [`Error::TooBig`] (read a larger one in parts, with [`read_at`]).
///
/// # Example
///
/// A course builder reads a stage's preferences, the file of the game's stage 41:
///
/// ```
/// use rc2k_program::error::Error;
/// use rc2k_program::guest;
///
/// fn preferences_of_stage_41() -> Result<Vec<u8>, Error> {
///     guest::read_file("files/levels/level41/localdat")
/// }
///
/// // No game runs the documentation's examples.
/// assert_eq!(preferences_of_stage_41(), Err(Error::NoGame));
/// ```
pub fn read_file(path: &str) -> Result<Vec<u8>, Error> {
    let len = usize::try_from(file_size(path)?).map_err(|_| Error::TooBig)?;
    let mut bytes = std::vec![0u8; len];
    let got = read_at(path, 0, &mut bytes)?;
    bytes.truncate(got);
    Ok(bytes)
}

/// Asks the game one of its topics and gives the answer's bytes, at most `room` of them.
/// `version` is the newest version of the topic's records this crate reads.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with slices' own ranges"
)]
fn query_bytes(
    topic: u32,
    version: u16,
    args: &crate::query::QueryArgs,
    room: usize,
) -> Result<Vec<u8>, Error> {
    let mut out = crate::wire::Out::new(1);
    args.write(&mut out);
    let told = out.finish().map_err(|_| Error::BadArgument)?;
    // The room is not filled first: a room as large as a call's answers may be costs no more than
    // the answer the game writes into it.
    let mut answer: std::vec::Vec<u8> = std::vec::Vec::with_capacity(room);
    // SAFETY: the args range is a live slice's; the answer range is the vector's own allocation of
    // `room` bytes, which the game writes from its start. The game checks both against the memory
    // again.
    let got = unsafe {
        raw::query(
            topic,
            u32::from(version),
            told.as_ptr(),
            told.len(),
            answer.as_mut_ptr(),
            room,
        )
    };
    let got = Error::count(got)?;
    if got > room {
        return Err(Error::Unexpected);
    }
    // SAFETY: the game wrote `got` bytes from the allocation's start, and `got` is within its
    // capacity.
    unsafe { answer.set_len(got) };
    Ok(answer)
}

/// Asks the game for the records `T` of one of its topics: a read-only copy of what the game has
/// now (its cars, its rallies, the player's settings, ...), in the game's order.
///
/// The record type names the topic ([`Answer`](crate::query::Answer) has the table), and `args`
/// says which of the topic's items are wanted; what each topic takes is said at
/// [`Topic`](crate::query::Topic). `room` is the most bytes the answer may be: the program
/// chooses it, and the answers of one call together may be at most
/// [`MAX_QUERY_BYTES_PER_CALL`](crate::limits::MAX_QUERY_BYTES_PER_CALL).
///
/// # Errors
///
/// - [`Error::NotAllowed`]: the program is one that has no queries (a course builder).
/// - [`Error::BadArgument`]: arguments the topic does not take.
/// - [`Error::NotFound`]: an id the game has none of.
/// - [`Error::NotKept`]: the game does not keep the topic now (the championship's standings when
///   the game has none to read).
/// - [`Error::TooBig`]: the answer is more than `room` bytes.
/// - [`Error::QuotaUsed`]: the call has made its
///   [`MAX_QUERIES_PER_CALL`](crate::limits::MAX_QUERIES_PER_CALL) queries, or its answers are
///   more bytes than a call may take.
/// - [`Error::Unexpected`]: the answer does not read as records of `T`.
/// - [`Error::NoGame`]: on the developer's machine, where no game runs.
///
/// The game's log says why a query was refused.
///
/// # Example
///
/// The names of all the cars the game has now, the mods' cars with them:
///
/// ```
/// use rc2k_program::error::Error;
/// use rc2k_program::guest;
/// use rc2k_program::query::{CarRecord, QueryArgs};
///
/// /// The most bytes this program takes as the list of cars.
/// const CARS_ROOM: usize = 64 * 1024;
///
/// fn car_names() -> Result<Vec<String>, Error> {
///     // `CarRecord` is the record of `Topic::Cars`; no argument asks for every car.
///     let cars = guest::query::<CarRecord>(&QueryArgs::none(), CARS_ROOM)?;
///     let mut names = Vec::new();
///     for car in cars {
///         names.push(car.name);
///     }
///     Ok(names)
/// }
///
/// // No game runs the documentation's examples.
/// assert_eq!(car_names(), Err(Error::NoGame));
/// ```
pub fn query<T: crate::query::Answer>(
    args: &crate::query::QueryArgs,
    room: usize,
) -> Result<Vec<T>, Error> {
    let topic = T::TOPIC;
    let bytes = query_bytes(topic.code(), topic.latest_version(), args, room)?;
    crate::query::read_answer_of(&bytes).ok_or(Error::Unexpected)
}

/// The settings of the program's own mod, with the values the player chose (or their
/// defaults), to read by the settings' ids: a query of
/// [`Topic::Settings`](crate::query::Topic::Settings) for all of them. A HUD piece need not ask:
/// its input has them ([`HudFrameIn::settings`](crate::hud::HudFrameIn::settings)).
/// [`Settings`](crate::query::Settings) says how the values are read and when they change.
///
/// # Errors
///
/// As [`query`]'s: [`Error::NotAllowed`] in a course builder, which has no queries;
/// [`Error::QuotaUsed`] when the call has made all its queries; [`Error::NoGame`] on the
/// developer's machine, where no game runs.
///
/// # Example
///
/// ```
/// use rc2k_program::error::Error;
/// use rc2k_program::guest;
///
/// /// Whether the player wants the long version of the program's page: the mod's switch `long`.
/// fn long_page() -> Result<bool, Error> {
///     let settings = guest::settings()?;
///     Ok(settings.switch("long").unwrap_or(false))
/// }
///
/// // No game runs the documentation's examples.
/// assert_eq!(long_page(), Err(Error::NoGame));
/// ```
pub fn settings() -> Result<crate::query::Settings, Error> {
    let records = query::<crate::query::SettingRecord>(
        &crate::query::QueryArgs::none(),
        crate::limits::MAX_SETTINGS_ANSWER_BYTES,
    )?;
    Ok(crate::query::Settings::new(records))
}

/// How wide each of `texts` is when drawn in the game's own font `game_font` (0 to
/// [`GAME_FONTS`](crate::limits::GAME_FONTS) less one, as [`Font::Game`](crate::draw::Font::Game)
/// names it): one record for each text, in the same order. A record holds the width as a share
/// of the line's height; [`TextWidthRecord::units`](crate::query::TextWidthRecord::units) turns
/// it into a width for a text size.
///
/// It is one query ([`Topic::TextWidth`](crate::query::Topic::TextWidth)) for all the texts, so
/// ask for the texts of a drawing together: a call may make only
/// [`MAX_QUERIES_PER_CALL`](crate::limits::MAX_QUERIES_PER_CALL) queries, and a text may be
/// at most [`MAX_DRAW_TEXT_CHARS`](crate::limits::MAX_DRAW_TEXT_CHARS) characters.
///
/// # Errors
///
/// As [`query`]: [`Error::NotAllowed`] for a program that has no queries (a course builder),
/// [`Error::BadArgument`] for a font the game has not, too many texts or a text too long.
pub fn text_widths(
    game_font: u8,
    texts: &[&str],
) -> Result<Vec<crate::query::TextWidthRecord>, Error> {
    use crate::query::{QueryArgs, TextWidthRecord};
    let mut args = QueryArgs::ids(texts);
    args.ints.push(i64::from(game_font));
    // A record is a tag, a length, a version and four bytes: 16 is room enough for each.
    let room = 16 * texts.len().max(1) + 16;
    let widths = query::<TextWidthRecord>(&args, room)?;
    if widths.len() == texts.len() {
        Ok(widths)
    } else {
        Err(Error::Unexpected)
    }
}

/// The value of a key of the mod's own store, or `None` when the store has no such key.
///
/// # The store
///
/// Each mod with an interface program has a store: keys, each with a value of bytes, which the
/// game keeps on disk for the mod (in `var/mods/<mod id>/store.rc2m`) from one game to the next.
/// It is what a program has to remember things across sessions: a career's progress, the
/// player's choices on its pages. The program sees its own store only.
///
/// - A key is 1 to [`MAX_STORE_KEY_BYTES`](crate::limits::MAX_STORE_KEY_BYTES) of lower-case
///   letters, digits and `_ . -`. The store holds at most
///   [`MAX_STORE_KEYS`](crate::limits::MAX_STORE_KEYS) keys and
///   [`MAX_STORE_TOTAL_BYTES`](crate::limits::MAX_STORE_TOTAL_BYTES) bytes of keys and values.
/// - A value is any bytes, at most
///   [`MAX_STORE_VALUE_BYTES`](crate::limits::MAX_STORE_VALUE_BYTES) of them: the program
///   chooses how it writes a number or a text in them.
/// - The writes of a call ([`store_put`], [`store_delete`]) are kept only when the call ends
///   well. When the handler fails (or the game refuses its answer), they are undone.
/// - The game writes the store to disk at most every five seconds while it changes, and when
///   the game ends or the mods are read again.
///
/// # Errors
///
/// - [`Error::BadArgument`]: a key that is not one.
/// - [`Error::NotAllowed`]: called by a course builder, which has no store.
/// - [`Error::NoGame`]: on the developer's machine, where no game runs.
///
/// # Example
///
/// A count of the races the player has won, kept as a little-endian `u32` under the key `wins`:
///
/// ```
/// use rc2k_program::error::Error;
/// use rc2k_program::guest;
///
/// /// The store's key of the count.
/// const WINS: &str = "wins";
///
/// /// The count, 0 before the first win.
/// fn wins() -> Result<u32, Error> {
///     match guest::store_get(WINS)? {
///         Some(bytes) if bytes.len() == 4 => {
///             Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
///         }
///         // No value yet, or one this program did not write.
///         _ => Ok(0),
///     }
/// }
///
/// /// One more win.
/// fn count_a_win() -> Result<(), Error> {
///     let now = wins()? + 1;
///     guest::store_put(WINS, &now.to_le_bytes())
/// }
///
/// // No game runs the documentation's examples.
/// assert_eq!(count_a_win(), Err(Error::NoGame));
/// ```
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with slices' own ranges"
)]
pub fn store_get(key: &str) -> Result<Option<Vec<u8>>, Error> {
    // Room for any value the store may hold.
    let mut value = std::vec![0u8; crate::limits::MAX_STORE_VALUE_BYTES];
    // SAFETY: both ranges are of live slices; the game checks them against the memory again.
    let got = unsafe { raw::store_get(key.as_ptr(), key.len(), value.as_mut_ptr(), value.len()) };
    match Error::count(got) {
        Ok(len) => {
            value.truncate(len);
            Ok(Some(value))
        }
        Err(Error::NotFound) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Sets a key of the mod's own store to `value`, which replaces any value the key had. The
/// write is kept only if the call it is made in ends well; [`store_get`] says what the store
/// is, with an example.
///
/// # Errors
///
/// - [`Error::BadArgument`]: a key that is not one.
/// - [`Error::TooBig`]: a value of more than
///   [`MAX_STORE_VALUE_BYTES`](crate::limits::MAX_STORE_VALUE_BYTES), a new key when the store
///   holds [`MAX_STORE_KEYS`](crate::limits::MAX_STORE_KEYS) already, or a store that would
///   hold more than [`MAX_STORE_TOTAL_BYTES`](crate::limits::MAX_STORE_TOTAL_BYTES).
/// - [`Error::QuotaUsed`]: the call has made
///   [`MAX_STORE_WRITES_PER_CALL`](crate::limits::MAX_STORE_WRITES_PER_CALL) writes.
/// - [`Error::NotAllowed`]: called by a course builder, which has no store.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with slices' own ranges"
)]
pub fn store_put(key: &str, value: &[u8]) -> Result<(), Error> {
    // SAFETY: both ranges are of live slices; the game checks them against the memory again.
    let answer = unsafe { raw::store_put(key.as_ptr(), key.len(), value.as_ptr(), value.len()) };
    Error::count(answer).map(|_| ())
}

/// Takes a key and its value out of the mod's own store; a key the store does not have is no
/// error. It counts as a write: kept only if the call ends well, one of the call's
/// [`MAX_STORE_WRITES_PER_CALL`](crate::limits::MAX_STORE_WRITES_PER_CALL).
///
/// # Errors
///
/// [`Error::BadArgument`] for a key that is not one, [`Error::QuotaUsed`] past the call's
/// writes, [`Error::NotAllowed`] for a course builder.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with a slice's own range"
)]
pub fn store_delete(key: &str) -> Result<(), Error> {
    // SAFETY: the range is a live string's.
    let answer = unsafe { raw::store_delete(key.as_ptr(), key.len()) };
    Error::count(answer).map(|_| ())
}

/// A picture the game answered as its pixels followed by its width and height: read into a
/// [`Pixels`]. `fill` is the game's function, given the room to write to; it answers how many
/// bytes the whole answer is.
fn picture_answer(fill: impl Fn(&mut [u8]) -> i32) -> Result<Pixels, Error> {
    /// The bytes of the width and the height after the pixels.
    const SIZE_BYTES: usize = 8;
    // With no room the game only says how much the answer needs.
    let needed = Error::count(fill(&mut []))?;
    let mut bytes = std::vec![0u8; needed];
    let written = Error::count(fill(&mut bytes))?;
    if written != needed || needed < SIZE_BYTES {
        return Err(Error::Unexpected);
    }
    let pixels = needed - SIZE_BYTES;
    let number =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let (width, height) = (number(pixels), number(pixels + 4));
    // The size is cut off the end: the pixels stay where the game wrote them.
    bytes.truncate(pixels);
    let picture = Pixels {
        width,
        height,
        rgba: bytes,
    };
    if picture.is_valid() {
        Ok(picture)
    } else {
        Err(Error::Unexpected)
    }
}

/// Reads a PNG file of the mod into pixels, for a program that paints on a picture of its own
/// before it hands it to the game ([`make_picture`]).
///
/// `file` is the file's path in the mod and must be a `.png` in the mod's `programs/` folder
/// (`programs/dial.png`). The game decodes the file, with the checks it makes on every picture
/// it reads, and gives the pixels as [`Pixels`]: four bytes a pixel, the PNG's own alpha kept.
///
/// For a handler of an interface program. The decoding is the game's work and costs the
/// handler none of its instructions; the pixels are copied into the program's memory (four
/// bytes a pixel), so read a picture once and keep it, not once a frame.
///
/// # Errors
///
/// - [`Error::BadPath`]: not a `.png` path of the `programs/` folder.
/// - [`Error::NotFound`]: no such file in the mod.
/// - [`Error::TooBig`]: a file of more than
///   [`MAX_PICTURE_FILE_BYTES`](crate::limits::MAX_PICTURE_FILE_BYTES) bytes, or a picture of
///   more than [`MAX_PICTURE_SIDE`](crate::limits::MAX_PICTURE_SIDE) pixels a side.
/// - [`Error::BadArgument`]: a file that is not a PNG the game can decode.
/// - [`Error::NotAllowed`]: called by a course builder.
///
/// The game's log (`rc2k.log`) says in words why a file was refused.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with slices' own ranges"
)]
pub fn read_picture(file: &str) -> Result<Pixels, Error> {
    picture_answer(|room| {
        // SAFETY: both ranges are of live slices; the game checks them against the memory again.
        unsafe { raw::picture_read(file.as_ptr(), file.len(), room.as_mut_ptr(), room.len()) }
    })
}

/// Draws one line of text in a font file of the mod and gives it as pixels, for a program
/// that paints words onto a picture of its own.
///
/// `font` is the font file's path in the mod: a TrueType or OpenType file (`.ttf`, `.otf`) in
/// the mod's `programs/` folder. `height` is the height of the line in pixels, from
/// [`MIN_TEXT_PIXELS_HEIGHT`](crate::limits::MIN_TEXT_PIXELS_HEIGHT) to
/// [`MAX_TEXT_PIXELS_HEIGHT`](crate::limits::MAX_TEXT_PIXELS_HEIGHT): the answer is that high
/// and as wide as the line (the letters' advance widths together, rounded up to a whole
/// pixel). Its pixels are white, and their alpha is how much of the pixel the letters cover;
/// [`Pixels::draw`] paints it onto another picture in any colour.
///
/// The picture is the line's box. The letters do not fill it, and what a letter draws outside
/// it is cut off; [`text_box`] tells where in the picture the letters are
/// (`text_box(font, text)?.at_size(height as f32)` is in the picture's pixels).
///
/// A text that is only drawn, and not painted into a picture, needs none of this: a
/// [`DrawCmd::Text`](crate::draw::DrawCmd::Text) names the font file itself
/// ([`Font::File`](crate::draw::Font::File)).
///
/// # Errors
///
/// - [`Error::BadPath`]: not a `.ttf` or `.otf` path of the `programs/` folder.
/// - [`Error::NotFound`]: no such file in the mod.
/// - [`Error::TooBig`]: a font file of more than
///   [`MAX_FONT_FILE_BYTES`](crate::limits::MAX_FONT_FILE_BYTES) bytes, or words that would
///   make a picture wider than [`MAX_PICTURE_SIDE`](crate::limits::MAX_PICTURE_SIDE) pixels.
/// - [`Error::BadArgument`]: a file the game cannot read as a font, a height outside the
///   limits, a text of more than
///   [`MAX_DRAW_TEXT_CHARS`](crate::limits::MAX_DRAW_TEXT_CHARS) characters or with a control
///   character in it.
/// - [`Error::QuotaUsed`]: the mod already uses
///   [`MAX_FONT_FILES`](crate::limits::MAX_FONT_FILES) other font files.
/// - [`Error::NotAllowed`]: called by a course builder.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with slices' own ranges"
)]
pub fn text_pixels(font: &str, text: &str, height: u32) -> Result<Pixels, Error> {
    picture_answer(|room| {
        // SAFETY: the ranges are of live slices; the game checks them against the memory again.
        unsafe {
            raw::text_pixels(
                font.as_ptr(),
                font.len(),
                text.as_ptr(),
                text.len(),
                height,
                room.as_mut_ptr(),
                room.len(),
            )
        }
    })
}

/// Measures one line of text in a font file of the mod: how wide the line is and which part of
/// it the letters cover ([`TextBox`]). For a program that places a text by what is seen of it:
/// a letter centred in a frame, a number that ends at a mark.
///
/// `font` is the font file's path in the mod, as [`Font::File`](crate::draw::Font::File) and
/// [`text_pixels`] take it. `text` is the line, 1 to
/// [`MAX_DRAW_TEXT_CHARS`](crate::limits::MAX_DRAW_TEXT_CHARS) characters. The answer is in
/// line heights, so one measure holds for every size; [`TextBox::at_size`] gives it for a size.
/// A text of spaces only has an empty ink box at the line's start (all four edges 0).
///
/// For a handler of an interface program, a HUD piece's too. The measuring is the game's work
/// and costs the handler none of its instructions.
///
/// The gear's letter centred in a frame's window, whatever room the font leaves round its
/// letters:
///
/// ```no_run
/// use rc2k_program::draw::{DrawCmd, Font, Point, RectF, TextAlign};
/// use rc2k_program::guest;
///
/// # fn main() -> Result<(), rc2k_program::error::Error> {
/// // The window to centre in, in units, and the height of the line.
/// let window = RectF { x: 20.0, y: 500.0, w: 30.0, h: 44.0 };
/// let size = 38.0;
/// // The letter's box at that size, in units from the line's left end and top edge.
/// let letter = guest::text_box("programs/digits.ttf", "3")?.at_size(size);
/// // The middle of what the letter covers.
/// let ink_middle_x = (letter.left + letter.right) / 2.0;
/// let ink_middle_y = (letter.top + letter.bottom) / 2.0;
/// let text = DrawCmd::Text {
///     font: Font::File("programs/digits.ttf".into()),
///     text: "3".into(),
///     // The line's left end and top edge, placed so that the ink's middle is the window's.
///     at: Point {
///         x: window.x + window.w / 2.0 - ink_middle_x,
///         y: window.y + window.h / 2.0 - ink_middle_y,
///     },
///     size,
///     align: TextAlign::Left,
///     color: [255, 70, 50, 255],
/// };
/// # let _ = text;
/// # Ok(())
/// # }
/// ```
///
/// The texts of the game's own fonts ([`Font::Game`](crate::draw::Font::Game)) are measured
/// by [`text_widths`].
///
/// # Errors
///
/// - [`Error::BadPath`]: not a `.ttf` or `.otf` path of the `programs/` folder.
/// - [`Error::NotFound`]: no such file in the mod.
/// - [`Error::TooBig`]: a font file of more than
///   [`MAX_FONT_FILE_BYTES`](crate::limits::MAX_FONT_FILE_BYTES) bytes.
/// - [`Error::BadArgument`]: a file the game cannot read as a font, an empty text, a text of
///   more than [`MAX_DRAW_TEXT_CHARS`](crate::limits::MAX_DRAW_TEXT_CHARS) characters or with
///   a control character in it.
/// - [`Error::QuotaUsed`]: the mod already uses
///   [`MAX_FONT_FILES`](crate::limits::MAX_FONT_FILES) other font files.
/// - [`Error::NotAllowed`]: called by a course builder.
///
/// The game's log (`rc2k.log`) says in words why a font or a text was refused.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with slices' own ranges"
)]
pub fn text_box(font: &str, text: &str) -> Result<TextBox, Error> {
    let mut answer = [0u8; TextBox::BYTES];
    // SAFETY: the ranges are of live slices; the game checks them against the memory again.
    let written = unsafe {
        raw::text_box(
            font.as_ptr(),
            font.len(),
            text.as_ptr(),
            text.len(),
            answer.as_mut_ptr(),
            answer.len(),
        )
    };
    if Error::count(written)? != TextBox::BYTES {
        return Err(Error::Unexpected);
    }
    TextBox::from_bytes(&answer).ok_or(Error::Unexpected)
}

/// The number the game takes in place of an id for a picture that is new.
const NEW_PICTURE: i32 = -1;

/// Hands the game a picture: a new one for `id` [`NEW_PICTURE`], else new pixels for `id`.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with a slice's own range"
)]
fn put_picture(id: i32, pixels: &Pixels) -> Result<PictureId, Error> {
    if !pixels.is_valid() {
        return Err(Error::BadArgument);
    }
    // SAFETY: the range is a live slice's; the game checks it against the memory again.
    let answer = unsafe {
        raw::picture_put(
            id,
            pixels.width,
            pixels.height,
            pixels.rgba.as_ptr(),
            pixels.rgba.len(),
        )
    };
    let number = Error::count(answer)?;
    Ok(PictureId::from_number(number as u32))
}

/// Hands the game a picture the program made, and gives the id to draw it by
/// ([`PictureRef::Made`](crate::picture::PictureRef::Made)).
///
/// The game copies the pixels; the program may change or free its own afterwards. The picture
/// can be drawn from the next drawing on. It stays until the program drops it
/// ([`drop_picture`]) or is started anew. For a handler of an interface program, a HUD
/// piece's too; [`picture`](crate::picture) has an example and the limits.
///
/// # Errors
///
/// - [`Error::BadArgument`]: a picture that is not valid ([`Pixels::is_valid`]).
/// - [`Error::QuotaUsed`]: the program already holds
///   [`MAX_PICTURES_HELD`](crate::limits::MAX_PICTURES_HELD) pictures. Drop one first.
/// - [`Error::TooBig`]: with this one, the program's pictures would hold more than
///   [`MAX_PICTURE_BYTES_HELD`](crate::limits::MAX_PICTURE_BYTES_HELD) bytes of pixels.
/// - [`Error::NotAllowed`]: called by a course builder.
pub fn make_picture(pixels: &Pixels) -> Result<PictureId, Error> {
    put_picture(NEW_PICTURE, pixels)
}

/// Gives a picture the program made new pixels. The id stays, so drawings that name it show
/// the new picture; the size may change.
///
/// The game compares the pixels with those it holds: handing the same again costs only the
/// copy. New pixels reach the screen in the frame's allowance
/// ([`MAX_PICTURE_UPLOAD_BYTES_PER_FRAME`](crate::limits::MAX_PICTURE_UPLOAD_BYTES_PER_FRAME));
/// until they do, the picture shows as it was.
///
/// # Errors
///
/// As [`make_picture`], and [`Error::NotKept`] for an id the program does not hold.
pub fn replace_picture(id: PictureId, pixels: &Pixels) -> Result<(), Error> {
    let number = i32::try_from(id.number()).map_err(|_| Error::NotKept)?;
    put_picture(number, pixels).map(|_| ())
}

/// Lets go of a picture the program made. Its room is free at once, and its id means nothing
/// from now on: a drawing that still names it is refused.
///
/// # Errors
///
/// [`Error::NotKept`] for an id the program does not hold.
#[allow(unsafe_code, reason = "a call across the module's boundary")]
pub fn drop_picture(id: PictureId) -> Result<(), Error> {
    let number = i32::try_from(id.number()).map_err(|_| Error::NotKept)?;
    // SAFETY: the function takes a number and no memory.
    let answer = unsafe { raw::picture_drop(number) };
    Error::count(answer).map(|_| ())
}

/// Asks the stage editor a question about the open course, its selection, its camera or the
/// mode's document, and reads the answer as records of the type `T`.
///
/// Only a handler of an editor mode ([`EditorMode`](crate::handlers::EditorMode)) may ask, while
/// the game calls it; anywhere else the game answers [`Error::NotAllowed`]. `T` is the record
/// type of the query's answer ([`EditorItem`](crate::editor::query::EditorItem) lists them); a
/// type that is not the query's is [`Error::BadArgument`], and the game is not asked. `room` is
/// the most bytes of the answer the program takes: a larger answer is [`Error::TooBig`]. The
/// queries a call may ask, and the most items an answer holds, are in [`limits`](crate::limits)
/// (`MAX_EDITOR_QUERIES_PER_CALL` and the `MAX_EDITOR_*` items).
///
/// ```
/// use rc2k_program::editor::query::{EditorAnswer, EditorQuery, SelectionRecord};
/// use rc2k_program::error::Error;
/// use rc2k_program::guest;
///
/// /// The faces the player has picked in the editor.
/// fn picked_faces() -> Result<Vec<u32>, Error> {
///     let answer: EditorAnswer<SelectionRecord> =
///         guest::editor_query(&EditorQuery::Selection, 64 * 1024)?;
///     // The selection is one record.
///     Ok(answer.items.into_iter().flat_map(|selection| selection.faces).collect())
/// }
///
/// // No game runs the documentation's examples.
/// assert_eq!(picked_faces(), Err(Error::NoGame));
/// ```
pub fn editor_query<T: crate::editor::query::EditorItem>(
    query: &crate::editor::query::EditorQuery,
    room: usize,
) -> Result<crate::editor::query::EditorAnswer<T>, Error> {
    let topic = query.topic();
    if !T::TOPICS.contains(&topic) {
        return Err(Error::BadArgument);
    }
    let bytes = query_bytes(topic.code(), topic.latest_version(), &query.args(), room)?;
    crate::editor::query::read_answer_of(&bytes, topic).ok_or(Error::Unexpected)
}

/// Writes a line to the game's log (`rc2k.log`), after the mod's id and the level's name.
///
/// The line is kept as text: bytes that are not UTF-8 are replaced, control characters become
/// `?`, and a line is cut at [`MAX_LOG_LINE_BYTES`](crate::limits::MAX_LOG_LINE_BYTES). A call
/// writes at most [`MAX_LOG_LINES`](crate::limits::MAX_LOG_LINES) lines, and so does an
/// interface program in its whole session (the log then says that the program's later lines
/// are dropped); the lines after them are dropped. On the developer's machine the line goes to
/// the standard error stream.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with a slice's own range"
)]
pub fn log(level: Level, text: &str) {
    let level = match level {
        Level::Error => log_level::ERROR,
        Level::Warn => log_level::WARN,
        Level::Info => log_level::INFO,
        Level::Debug => log_level::DEBUG,
    };
    // SAFETY: the range is a live string's. The answer says only that the line was dropped.
    let _ = unsafe { raw::log(level, text.as_ptr(), text.len()) };
}

/// Tells the loading bar of a course build how far the build is: `done` steps of `total`, in
/// steps of the program's own choosing.
///
/// # Errors
///
/// - [`Error::Cancelled`]: the player has cancelled the build. The builder should return at
///   once with an `Err` (the `?` of the call does it); nothing it returns is used.
/// - [`Error::BadArgument`]: `done` is greater than `total`.
/// - [`Error::NoGame`]: on the developer's machine, where no game runs.
#[allow(unsafe_code, reason = "a call across the module's boundary")]
pub fn progress(done: u32, total: u32) -> Result<(), Error> {
    // SAFETY: plain numbers.
    match unsafe { raw::progress(done, total) } {
        0 => Ok(()),
        1 => Err(Error::Cancelled),
        other => Err(Error::from_code(other)),
    }
}

/// The body of a raw course builder's `init`: the jobs it does.
#[doc(hidden)]
pub type BuilderInit = fn() -> Result<Vec<Kind>, Failure>;
/// The body of a raw course builder's `call`: the job, the input block in, the output block out.
#[doc(hidden)]
pub type BuilderCall = fn(Kind, &[u8]) -> Result<Vec<u8>, Failure>;
/// The function of a course builder: what the game tells in, the course out.
#[doc(hidden)]
pub type CourseBuild = for<'a> fn(BuildIn<'a>) -> Result<Course, Failure>;
/// The body of an interface program's `init`: what the game says in, the program's handlers out.
#[doc(hidden)]
pub type InterfaceInit = fn(InitIn) -> Result<Handlers, Failure>;

/// Runs a course builder's function on the game's input block: the block is read as a
/// [`BuildIn`], and the [`Course`] is written as the block the game reads. A race's question of
/// the plan is answered without the function: the drive's document, whose entries the game reads
/// from the mod's modes' documents (none: the course is built in one call).
#[doc(hidden)]
pub fn run_course_build(build: CourseBuild, input: &[u8]) -> Result<Vec<u8>, Failure> {
    let unread = |why: String| {
        Failure(std::format!(
            "what the game sent for the course cannot be read: {why}"
        ))
    };
    let job = BuildIn::parse(input).map_err(unread)?;
    if crate::editor::build_in::plan_asked(input).map_err(unread)? {
        let plan = match job.document {
            Some(document) => crate::editor::build_in::RacePlan::of_mode_documents(document),
            None => crate::editor::build_in::RacePlan::new("", Vec::new()),
        };
        return plan
            .write()
            .map_err(|e| Failure(std::format!("the plan does not fit a block: {e}")));
    }
    build(job)?.block().map_err(|e| {
        Failure(std::format!(
            "the course does not fit what the game reads: {e}"
        ))
    })
}

/// Runs an interface program's `init` and keeps the handlers it returns: the answer of
/// `rc2k_init`, the registrations and the editor modes as a block.
#[doc(hidden)]
pub fn run_interface_init(init: InterfaceInit, game: InitIn) -> Result<Vec<u8>, Failure> {
    let mut registered = init(game)?;
    if let Some(missing) = registered.mode_missing() {
        return Err(Failure(missing));
    }
    let block = registered
        .init_block()
        .map_err(|e| Failure(std::format!("the handlers do not fit a block: {e}")))?;
    HANDLERS.with(|handlers| *handlers.borrow_mut() = registered);
    Ok(block)
}

/// What a call of a handler came to.
#[doc(hidden)]
pub struct Called {
    /// The handler's answer, or why it failed. `None`: the program has no handler of the number.
    pub answer: Option<Result<Vec<u8>, Failure>>,
    /// The new list of registrations for the game, when the handler changed the handlers.
    pub handlers: Option<Vec<u8>>,
}

/// Runs the handler the game names by `number` on the game's input block.
#[doc(hidden)]
pub fn run_interface_call(number: u32, input: &[u8]) -> Called {
    // The function is copied out and the list let go of: the handler may change the list.
    let function = HANDLERS.with(|handlers| handlers.borrow().function_of(number));
    let Some(function) = function else {
        return Called {
            answer: None,
            handlers: None,
        };
    };
    let answer = function.call(input);
    match HANDLERS.with(|handlers| handlers.borrow_mut().changes()) {
        Ok(handlers) => Called {
            answer: Some(answer),
            handlers,
        },
        // A change the crate itself refuses fails the call, whatever the handler answered.
        Err(why) => Called {
            answer: Some(Err(why)),
            handlers: None,
        },
    }
}

#[cfg(target_arch = "wasm32")]
pub use exports::{
    export_alloc, export_build, export_build_init, export_call, export_call_interface, export_free,
    export_init, export_init_interface,
};

/// What the macros' exports do: the game's side of a call, in the module's memory.
#[cfg(target_arch = "wasm32")]
mod exports {
    use super::{
        BuilderCall, BuilderInit, CourseBuild, Failure, InterfaceInit, Level, log, raw,
        run_course_build, run_interface_call, run_interface_init,
    };
    use crate::block::BlockWriter;
    use crate::kind::Kind;
    use crate::registration::InitIn;
    use crate::tags::general::OUT_HANDLER;
    use crate::wire::Rec;
    use std::boxed::Box;
    use std::string::ToString;
    use std::vec::Vec;

    #[allow(
        unsafe_code,
        reason = "a call across the module's boundary, with a slice's own range"
    )]
    fn fail(text: &str) {
        // SAFETY: the range is a live string's.
        let _ = unsafe { raw::fail(text.as_ptr(), text.len()) };
    }

    /// The status a handler that gave up answers with.
    const STATUS_FAILED: i32 = -1;
    /// The status for a handler number the program did not register.
    const STATUS_NO_HANDLER: i32 = -2;

    /// Room for the game to put its input in (`rc2k_alloc`).
    #[doc(hidden)]
    pub fn export_alloc(len: usize) -> *mut u8 {
        if len == 0 {
            return core::ptr::null_mut();
        }
        Box::into_raw(std::vec![0u8; len].into_boxed_slice()).cast::<u8>()
    }

    /// Gives back room made by `export_alloc` or by a handler's output (`rc2k_free`).
    ///
    /// # Safety
    /// `ptr` and `len` are what `export_alloc` or an answer gave, not freed before.
    #[doc(hidden)]
    #[allow(unsafe_code, reason = "frees what the game was handed")]
    pub unsafe fn export_free(ptr: *mut u8, len: usize) {
        if !ptr.is_null() && len != 0 {
            // SAFETY: by this function's contract the pair is a leaked boxed slice.
            drop(unsafe { Box::from_raw(core::ptr::slice_from_raw_parts_mut(ptr, len)) });
        }
    }

    #[allow(unsafe_code, reason = "writes the answer's place for the game to read")]
    fn export_answer(bytes: Vec<u8>, out: *mut u8) -> i32 {
        let len = bytes.len();
        let ptr = if len == 0 {
            core::ptr::null_mut()
        } else {
            Box::into_raw(bytes.into_boxed_slice()).cast::<u8>()
        };
        // A pointer is 32 bits in this target.
        let at = ptr as usize as u32;
        // SAFETY: the game gave `out` as the room of two u32 (`rc2k_alloc(8)`); no alignment is assumed.
        unsafe {
            out.cast::<u32>().write_unaligned(at.to_le());
            out.add(4)
                .cast::<u32>()
                .write_unaligned((len as u32).to_le());
        }
        0
    }

    /// The end of a call: the answer goes to the game, a failure's reason too.
    fn export_result(answer: Result<Vec<u8>, Failure>, out: *mut u8) -> i32 {
        match answer {
            Ok(bytes) => export_answer(bytes, out),
            Err(Failure(text)) => {
                fail(&text);
                STATUS_FAILED
            }
        }
    }

    #[allow(
        unsafe_code,
        reason = "reads the game's input from the memory it was put in"
    )]
    fn input_of<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
        if ptr.is_null() || len == 0 {
            return &[];
        }
        // SAFETY: the game put `len` bytes at `ptr` by `rc2k_alloc` and keeps them until it frees them.
        unsafe { core::slice::from_raw_parts(ptr, len) }
    }

    std::thread_local! {
        /// Whether a panic's words already go to the game's log.
        static PANICS_ARE_LOGGED: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
    }

    /// Sends a panic's words to the game's log. Every export does it first, so none relies on
    /// another having been called before it.
    fn log_panics() {
        if !PANICS_ARE_LOGGED.replace(true) {
            std::panic::set_hook(Box::new(|info| log(Level::Error, &info.to_string())));
        }
    }

    /// The answer of a course builder's `rc2k_init`: the jobs it does.
    fn kinds_block(kinds: Vec<Kind>) -> Vec<u8> {
        let mut block = BlockWriter::new();
        for kind in kinds {
            block.record_u32(OUT_HANDLER, kind.code());
        }
        block.finish()
    }

    /// `rc2k_init` of a raw course builder: the jobs `init` names, as the output block.
    #[doc(hidden)]
    pub fn export_init(init: BuilderInit, out: *mut u8) -> i32 {
        log_panics();
        export_result(init().map(kinds_block), out)
    }

    /// `rc2k_call` of a raw course builder: one job.
    #[doc(hidden)]
    pub fn export_call(
        call: BuilderCall,
        handler: u32,
        input: *const u8,
        len: usize,
        out: *mut u8,
    ) -> i32 {
        log_panics();
        let Some(kind) = Kind::from_code(handler) else {
            return STATUS_NO_HANDLER;
        };
        export_result(call(kind, input_of(input, len)), out)
    }

    /// `rc2k_init` of a course builder: its one job.
    #[doc(hidden)]
    pub fn export_build_init(out: *mut u8) -> i32 {
        log_panics();
        export_answer(kinds_block(std::vec![Kind::CourseBuilder]), out)
    }

    /// `rc2k_call` of a course builder: the course.
    #[doc(hidden)]
    pub fn export_build(
        build: CourseBuild,
        handler: u32,
        input: *const u8,
        len: usize,
        out: *mut u8,
    ) -> i32 {
        log_panics();
        if Kind::from_code(handler) != Some(Kind::CourseBuilder) {
            return STATUS_NO_HANDLER;
        }
        export_result(run_course_build(build, input_of(input, len)), out)
    }

    /// `rc2k_init` of an interface program: it is told what the game says of itself, and its
    /// registrations and editor modes are the output block.
    #[doc(hidden)]
    pub fn export_init_interface(
        init: InterfaceInit,
        input: *const u8,
        len: usize,
        out: *mut u8,
    ) -> i32 {
        log_panics();
        let answer =
            told_at_init(input_of(input, len)).and_then(|game| run_interface_init(init, game));
        export_result(answer, out)
    }

    /// What the game says when it starts an interface program: the one record of `rc2k_init`'s input.
    fn told_at_init(input: &[u8]) -> Result<InitIn, Failure> {
        Rec::open(input)
            .and_then(|mut record| InitIn::read(&mut record.fields))
            .ok_or_else(|| Failure("what the game says at start-up cannot be read".into()))
    }

    /// Gives the game the program's new list of registrations.
    #[allow(
        unsafe_code,
        reason = "a call across the module's boundary, with a slice's own range"
    )]
    fn tell_handlers(block: &[u8]) -> Result<(), Failure> {
        // SAFETY: the range is a live slice's.
        match unsafe { raw::set_handlers(block.as_ptr(), block.len()) } {
            0 => Ok(()),
            code => Err(Failure(std::format!(
                "the game did not take the new list of handlers: {}",
                crate::error::Error::from_code(code)
            ))),
        }
    }

    /// `rc2k_call` of an interface program: the handler is the number the crate gave it. A
    /// change of the handlers made during the call is told to the game before the call ends.
    #[doc(hidden)]
    pub fn export_call_interface(handler: u32, input: *const u8, len: usize, out: *mut u8) -> i32 {
        log_panics();
        let called = run_interface_call(handler, input_of(input, len));
        let Some(answer) = called.answer else {
            return STATUS_NO_HANDLER;
        };
        let told = match &called.handlers {
            Some(block) => tell_handlers(block),
            None => Ok(()),
        };
        export_result(told.and(answer), out)
    }
}

/// The five exports, whatever the kind of program is: `$api` the version the module is built
/// for, `$init` and `$call` the bodies of `rc2k_init` and `rc2k_call`. Only the game's target has
/// them.
#[doc(hidden)]
#[macro_export]
macro_rules! __program_exports {
    ($api:expr, $init:expr, $call:expr) => {
        #[cfg(target_arch = "wasm32")]
        #[allow(unsafe_code, reason = "an export the game calls")]
        #[unsafe(no_mangle)]
        pub extern "C" fn rc2k_api() -> u32 {
            $api
        }

        #[cfg(target_arch = "wasm32")]
        #[allow(unsafe_code, reason = "an export the game calls")]
        #[unsafe(no_mangle)]
        pub extern "C" fn rc2k_alloc(len: usize) -> *mut u8 {
            $crate::guest::export_alloc(len)
        }

        #[cfg(target_arch = "wasm32")]
        #[allow(
            unsafe_code,
            clippy::not_unsafe_ptr_arg_deref,
            reason = "an export the game calls, with a pointer the program gave it"
        )]
        #[unsafe(no_mangle)]
        pub extern "C" fn rc2k_free(ptr: *mut u8, len: usize) {
            // SAFETY: the game gives back only what `rc2k_alloc` and the answers gave it.
            unsafe { $crate::guest::export_free(ptr, len) }
        }

        #[cfg(target_arch = "wasm32")]
        #[allow(unsafe_code, reason = "an export the game calls")]
        #[unsafe(no_mangle)]
        pub extern "C" fn rc2k_init(input: *const u8, len: usize, out: *mut u8) -> i32 {
            let init: fn(*const u8, usize, *mut u8) -> i32 = $init;
            init(input, len, out)
        }

        #[cfg(target_arch = "wasm32")]
        #[allow(unsafe_code, reason = "an export the game calls")]
        #[unsafe(no_mangle)]
        pub extern "C" fn rc2k_call(
            handler: u32,
            input: *const u8,
            len: usize,
            out: *mut u8,
        ) -> i32 {
            let call: fn(u32, *const u8, usize, *mut u8) -> i32 = $call;
            call(handler, input, len, out)
        }
    };
}

/// Makes a course builder of one function: exports what the game calls (`rc2k_api`,
/// `rc2k_alloc`, `rc2k_free`, `rc2k_init` and `rc2k_call`).
///
/// `$build` is `fn(BuildIn) -> Result<Course, Failure>`: the rally's stages and arguments in
/// ([`BuildIn`](crate::builder::BuildIn)), the course out ([`Course`](crate::builder::Course)).
/// The crate reads the game's input into the one and writes the other as the game reads it.
///
/// The game starts a new copy of the program for each course it builds: nothing stays in the
/// program's memory from one build to the next, and the function it calls is always this one.
/// [`builder`](crate::builder) has a whole builder with its mod's files, and says what the game
/// does with the course.
#[macro_export]
macro_rules! course_builder {
    ($build:path) => {
        // The function, held to its signature on every target.
        const _: $crate::guest::CourseBuild = $build;

        $crate::__program_exports!(
            $crate::api::API_VERSION,
            |_input, _len, out| $crate::guest::export_build_init(out),
            |handler, input, len, out| {
                $crate::guest::export_build($build, handler, input, len, out)
            }
        );
    };
}

/// A course builder in the raw form: `$init` names the jobs the program does, `$call` is given
/// a job and its input block and returns the output block.
/// [`course_builder!`](crate::course_builder) is this with the reading and the writing done.
#[doc(hidden)]
#[macro_export]
macro_rules! program {
    ($init:path, $call:path) => {
        // The two functions, held to their signatures on every target.
        const _: ($crate::guest::BuilderInit, $crate::guest::BuilderCall) = ($init, $call);

        $crate::__program_exports!(
            $crate::api::API_VERSION,
            |_input, _len, out| $crate::guest::export_init($init, out),
            |handler, input, len, out| $crate::guest::export_call($call, handler, input, len, out)
        );
    };
}

/// Makes an interface program (menus, pages, the HUD, editor modes) of its `init` function:
/// exports what the game calls (`rc2k_api`, `rc2k_alloc`, `rc2k_free`, `rc2k_init` and
/// `rc2k_call`).
///
/// `$init` is `fn(InitIn) -> Result<Handlers, Failure>`: what the game says of itself in
/// ([`InitIn`]), the program's handlers out ([`Handlers`]). The game calls it once, when it
/// starts the program; from then on it calls the functions the handlers name, and the crate
/// finds the function for each call, reads the game's input into the event's record and writes
/// the function's answer as the game reads it.
///
/// The program's memory stays from one call to the next for as long as its session lasts (see
/// *session* in the [glossary](crate::docs::glossary)): a `static` keeps what the program wants
/// to remember. The example is in [`handlers`](crate::handlers), and
/// [`Event`](crate::event::Event) lists what a handler is called for.
#[macro_export]
macro_rules! interface_program {
    ($init:path) => {
        // The function, held to its signature on every target.
        const _: $crate::guest::InterfaceInit = $init;

        $crate::__program_exports!(
            $crate::api::API_VERSION,
            |input, len, out| $crate::guest::export_init_interface($init, input, len, out),
            |handler, input, len, out| {
                $crate::guest::export_call_interface(handler, input, len, out)
            }
        );
    };
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::block::Block;
    use crate::event::Event;
    use crate::handlers::Races;
    use crate::menu::{EntriesIn, EntriesOut, Entry, Pick, PickIn, Place};
    use crate::registration::{Param, Registration};
    use crate::results::ResultsIn;
    use crate::tags::interface as tag;

    #[test]
    fn with_no_game_every_question_is_answered_no_game() {
        assert_eq!(
            file_size("files/levels/level41/localdat"),
            Err(Error::NoGame)
        );
        assert_eq!(
            read_file("files/levels/level41/localdat"),
            Err(Error::NoGame)
        );
        assert_eq!(read_at("a", 0, &mut [0; 4]), Err(Error::NoGame));
        assert_eq!(store_get("key"), Err(Error::NoGame));
        assert_eq!(store_put("key", b"value"), Err(Error::NoGame));
        assert_eq!(store_delete("key"), Err(Error::NoGame));
        assert_eq!(progress(1, 2), Err(Error::NoGame));
        assert_eq!(text_widths(0, &["a"]), Err(Error::NoGame));
        log(Level::Info, "a line for the standard error stream");
    }

    #[test]
    fn a_failure_is_made_of_the_errors_a_handler_meets() {
        let from_game: Failure = Error::NotFound.into();
        assert_eq!(from_game, Failure("nothing of that name".into()));
        let from_block: Failure = BlockError::TooLong.into();
        assert_eq!(
            from_block,
            Failure("a record too long for its length".into())
        );
        assert_eq!(Failure::from("why"), Failure("why".into()));
    }

    fn entries(menu: EntriesIn) -> Result<EntriesOut, Failure> {
        let mut answer = EntriesOut::new();
        answer.add.push(Entry::new(
            "hello",
            std::format!("In {}", menu.place.name()),
        ));
        Ok(answer)
    }

    /// Picking "watch" starts the watching of every race, "fail" changes the handlers and
    /// fails, anything else stops the watching.
    fn picked(picked: PickIn) -> Result<Action, Failure> {
        match picked.pick.key.as_str() {
            "watch" => change_handlers(|handlers| handlers.race_finished(Races::All, finished)),
            "fail" => {
                change_handlers(|handlers| handlers.race_finished(Races::Own, finished));
                return Err("the pick failed".into());
            }
            "same" => change_handlers(|handlers| handlers.menu_pick(picked_again)),
            _ => change_handlers(|handlers| {
                handlers.remove(Event::RaceFinished, &Param::None);
            }),
        }
        Ok(Action::Nothing)
    }

    fn picked_again(_picked: PickIn) -> Result<Action, Failure> {
        Ok(Action::ClosePage)
    }

    fn finished(_race: ResultsIn) -> Result<Action, Failure> {
        Ok(Action::Nothing)
    }

    fn init(_game: InitIn) -> Result<Handlers, Failure> {
        let mut handlers = Handlers::new();
        handlers.menu_entries(Place::RallyModes, entries);
        handlers.menu_pick(picked);
        Ok(handlers)
    }

    fn pick_of(key: &str) -> Vec<u8> {
        PickIn {
            pick: Pick {
                place: Place::RallyModes,
                key: key.into(),
                page: 0,
            },
        }
        .block()
        .unwrap()
    }

    /// The registrations a block of `set_handlers` (or of `rc2k_init`) holds.
    fn registrations_of(block: &[u8]) -> Vec<Registration> {
        Block::parse(block)
            .unwrap()
            .all(tag::OUT_REGISTER)
            .map(|data| {
                Registration::read(&mut crate::wire::Rec::open(data).unwrap().fields).unwrap()
            })
            .collect()
    }

    #[test]
    fn a_program_is_called_by_the_numbers_the_crate_gave_and_tells_the_game_its_changes() {
        let told = run_interface_init(init, InitIn::new(1, 1)).unwrap();
        let entries_handler =
            Registration::new(Event::MenuEntries, 1, Param::Place(Place::RallyModes));
        let pick_handler = Registration::new(Event::MenuPick, 2, Param::None);
        assert_eq!(
            registrations_of(&told),
            [entries_handler.clone(), pick_handler.clone()]
        );

        // The typed function is given the record and its answer is the block the game reads.
        let input = EntriesIn {
            place: Place::RallyModes,
            base: Vec::new(),
            drive_documents: Vec::new(),
        }
        .block()
        .unwrap();
        let called = run_interface_call(1, &input);
        let mut expected = EntriesOut::new();
        expected.add.push(Entry::new("hello", "In rally.modes"));
        assert_eq!(called.answer, Some(Ok(expected.block().unwrap())));
        assert_eq!(called.handlers, None);
        assert!(run_interface_call(9, &input).answer.is_none());
        // An input that is not the event's record is the handler's failure, with a reason.
        let Some(Err(Failure(why))) = run_interface_call(2, &input).answer else {
            panic!("an entries input was read as a pick");
        };
        assert!(why.contains("menu.pick"), "{why}");

        // A handler added inside a handler: the game is told the whole new list.
        let called = run_interface_call(2, &pick_of("watch"));
        assert_eq!(
            called.answer,
            Some(Action::Nothing.block().map_err(Into::into))
        );
        let watching = Registration::new(Event::RaceFinished, 3, Param::AllRaces);
        assert_eq!(
            registrations_of(&called.handlers.unwrap()),
            [entries_handler.clone(), pick_handler.clone(), watching]
        );
        assert!(run_interface_call(3, &[]).answer.is_some());

        // A handler taken away: told again, and its number is no longer answered.
        let called = run_interface_call(2, &pick_of("stop"));
        assert_eq!(
            registrations_of(&called.handlers.unwrap()),
            [entries_handler.clone(), pick_handler.clone()]
        );
        assert!(run_interface_call(3, &[]).answer.is_none());
        // Nothing changed: nothing is told.
        assert_eq!(run_interface_call(2, &pick_of("stop")).handlers, None);

        // The change of a handler that fails holds too, and the game is told.
        let called = run_interface_call(2, &pick_of("fail"));
        assert_eq!(called.answer, Some(Err(Failure("the pick failed".into()))));
        assert_eq!(
            registrations_of(&called.handlers.unwrap()).last(),
            Some(&Registration::new(Event::RaceFinished, 4, Param::None))
        );

        // Another function for the same event keeps its number: the game has nothing to hear.
        let called = run_interface_call(2, &pick_of("same"));
        assert_eq!(called.handlers, None);
        assert_eq!(
            run_interface_call(2, &pick_of("any")).answer,
            Some(Action::ClosePage.block().map_err(Into::into))
        );
    }

    fn adds_a_mode(_picked: PickIn) -> Result<Action, Failure> {
        change_handlers(|handlers| {
            handlers.editor_mode(crate::handlers::EditorMode::new(
                crate::editor::mode::ModeSpec::new("m:late", "Late"),
            ));
        });
        Ok(Action::Nothing)
    }

    fn init_with_a_mode(_game: InitIn) -> Result<Handlers, Failure> {
        let mut handlers = Handlers::new();
        handlers.menu_pick(adds_a_mode);
        handlers.editor_mode(crate::handlers::EditorMode::new(
            crate::editor::mode::ModeSpec::new("m:first", "First"),
        ));
        Ok(handlers)
    }

    #[test]
    fn an_editor_mode_added_after_init_fails_the_call_and_is_not_kept() {
        let told = run_interface_init(init_with_a_mode, InitIn::new(1, 1)).unwrap();
        assert_eq!(
            Block::parse(&told)
                .unwrap()
                .all(tag::OUT_EDITOR_MODE)
                .count(),
            1
        );
        let called = run_interface_call(1, &pick_of("any"));
        let Some(Err(Failure(why))) = called.answer else {
            panic!("a mode was added after init");
        };
        assert!(why.contains("in init only"), "{why}");
        assert_eq!(called.handlers, None);
        HANDLERS.with(|handlers| {
            let modes = handlers.borrow().modes();
            assert_eq!(modes.len(), 1);
            assert_eq!((modes[0].id.as_str(), modes[0].handler), ("m:first", 2));
        });
    }

    fn a_menu(
        _run: crate::editor::calls::CommandIn,
    ) -> Result<Vec<crate::editor::ops::Op>, Failure> {
        Ok(std::vec![crate::editor::ops::Op::Popup {
            items: std::vec![crate::editor::ops::PopupItem::new("One", 1)],
        }])
    }

    /// A mode with a tool and no function for it.
    fn init_with_a_lone_tool(_game: InitIn) -> Result<Handlers, Failure> {
        let mut spec = crate::editor::mode::ModeSpec::new("m:tool", "Tool");
        spec.tools.push(crate::editor::mode::ToolSpec::new(
            "put",
            "Put",
            crate::editor::mode::PickMode::Face,
        ));
        let mut handlers = Handlers::new();
        handlers.editor_mode(crate::handlers::EditorMode::new(spec));
        Ok(handlers)
    }

    /// A mode with a command whose answer shows a menu, and no function for its pick.
    fn init_with_a_menu(_game: InitIn) -> Result<Handlers, Failure> {
        let mut spec = crate::editor::mode::ModeSpec::new("m:menu", "Menu");
        spec.commands
            .push(crate::editor::mode::CommandSpec::new("ask", "Ask"));
        let mut mode = crate::handlers::EditorMode::new(spec);
        mode.command(a_menu);
        let mut handlers = Handlers::new();
        handlers.editor_mode(mode);
        Ok(handlers)
    }

    #[test]
    fn what_a_mode_made_needs_its_function() {
        let Err(Failure(why)) = run_interface_init(init_with_a_lone_tool, InitIn::new(1, 1)) else {
            panic!("a tool with no function was taken");
        };
        assert!(why.contains("EditorMode::tool"), "{why}");

        run_interface_init(init_with_a_menu, InitIn::new(1, 1)).unwrap();
        let command =
            crate::editor::calls::EditorCallIn::Command(crate::editor::calls::CommandIn {
                command: "ask".into(),
                modifiers: 0,
                entries: Vec::new(),
            })
            .block()
            .unwrap();
        let Some(Err(Failure(why))) = run_interface_call(1, &command).answer else {
            panic!("a menu with no function for its pick was shown");
        };
        assert!(why.contains("EditorMode::menu_pick"), "{why}");
    }

    fn one_stage(job: BuildIn<'_>) -> Result<Course, Failure> {
        let stage = job.stages.first().ok_or("no stage")?;
        let mut course = Course::new(std::vec![stage.number as u8]);
        course.report = std::format!("arg {:?}\n", job.arg("stage"));
        Ok(course)
    }

    #[test]
    fn a_course_builders_function_is_given_the_input_read_and_its_course_is_written() {
        use crate::tags::course_builder as tag;
        let mut input = crate::block::BlockWriter::new();
        input.record_u32(tag::IN_REVISION, 1);
        input.record(tag::IN_STAGE, &[41, 0, 0, 0, 0]).unwrap();
        let built = run_course_build(one_stage, &input.finish()).unwrap();
        let course = Course::parse(&built).unwrap();
        assert_eq!(course.course_file, [41]);
        assert_eq!(course.report, "arg None\n");
        let Err(Failure(why)) = run_course_build(one_stage, &[1, 2, 3]) else {
            panic!("three bytes were read as an input");
        };
        assert!(why.contains("cannot be read"), "{why}");
    }

    fn never_called(_job: BuildIn<'_>) -> Result<Course, Failure> {
        Err("a plan was answered by the builder's function".into())
    }

    #[test]
    fn a_races_plan_is_answered_by_the_crate_with_the_drives_document() {
        use crate::editor::build_in::RacePlan;
        use crate::tags::course_builder as tag;
        let mut input = crate::block::BlockWriter::new();
        input.record_u32(tag::IN_REVISION, 1);
        input.record(tag::IN_STAGE, &[41, 0, 0, 0, 0]).unwrap();
        input.record(tag::IN_RACE_PLAN, &[]).unwrap();
        let no_document = input.clone().finish();
        input.record(tag::IN_DOCUMENT, b"sample_fwd").unwrap();
        let answer = run_course_build(never_called, &input.finish()).unwrap();
        assert_eq!(
            RacePlan::read(&answer),
            Ok(Some(RacePlan::of_mode_documents("sample_fwd")))
        );
        // A drive with no document: a plan with an empty target, so the course is built in one
        // call.
        let answer = run_course_build(never_called, &no_document).unwrap();
        assert_eq!(
            RacePlan::read(&answer),
            Ok(Some(RacePlan::new("", Vec::new())))
        );
    }
}
