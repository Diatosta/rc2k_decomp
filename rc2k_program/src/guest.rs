//! The program's side: typed wrappers over the game's functions, and the macros that export what
//! the game calls ([`program!`](crate::program) for a course builder,
//! [`interface_program!`](crate::interface_program) for menus, pages and the HUD). With the
//! `guest` feature.
//!
//! A course builder says which jobs it does and does them:
//!
//! ```
//! use rc2k_program::guest::{self, Failure};
//! use rc2k_program::kind::Kind;
//!
//! fn init() -> Result<Vec<Kind>, Failure> {
//!     Ok(vec![Kind::CourseBuilder])
//! }
//!
//! fn call(kind: Kind, input: &[u8]) -> Result<Vec<u8>, Failure> {
//!     let stage = guest::read_file("files/levels/level41/localdat")?;
//!     guest::progress(1, 2)?;
//!     Ok(stage)
//! }
//!
//! rc2k_program::program!(init, call);
//! ```
//!
//! An interface program registers handlers by number, and is called with the number:
//!
//! ```
//! use rc2k_program::event::Event;
//! use rc2k_program::guest::Failure;
//! use rc2k_program::registration::{InitIn, InitOut, Param};
//!
//! const RACE_STARTED: u32 = 1;
//!
//! fn init(_game: InitIn) -> Result<InitOut, Failure> {
//!     // The game calls handler 1 when a race this program started has started.
//!     Ok(InitOut::new().on(Event::RaceStarted, RACE_STARTED, Param::None))
//! }
//!
//! fn call(handler: u32, _input: &[u8]) -> Result<Vec<u8>, Failure> {
//!     match handler {
//!         // `race.started` takes no reply: no bytes.
//!         RACE_STARTED => Ok(Vec::new()),
//!         other => Err(Failure(format!("handler {other} was not registered"))),
//!     }
//! }
//!
//! rc2k_program::interface_program!(init, call);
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
//! nothing there; they only check the two functions' signatures.

use crate::api::log_level;
use crate::block::BlockError;
use crate::error::Error;
use crate::kind::Kind;
use crate::registration::{InitIn, InitOut};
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

/// Reads up to `into.len()` bytes of a game file from `offset`; gives how many.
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

/// A game file's size in bytes.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with a slice's own range"
)]
pub fn size(path: &str) -> Result<u64, Error> {
    // SAFETY: the range is a live string's.
    Error::size(unsafe { raw::size(path.as_ptr(), path.len()) })
}

/// A whole game file.
pub fn read_file(path: &str) -> Result<Vec<u8>, Error> {
    let len = usize::try_from(size(path)?).map_err(|_| Error::TooBig)?;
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
    let mut answer = std::vec![0u8; room];
    // SAFETY: both ranges are of live slices; the game checks them against the memory again.
    let got = unsafe {
        raw::query(
            topic,
            u32::from(version),
            told.as_ptr(),
            told.len(),
            answer.as_mut_ptr(),
            answer.len(),
        )
    };
    answer.truncate(Error::count(got)?);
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
/// - [`Error::NotAllowed`]: the topic is not for this handler (a play handler may ask only the
///   topics that are [`Availability::Static`](crate::query::Availability::Static)), or the
///   program is one that has no queries.
/// - [`Error::BadArgument`]: arguments the topic does not take.
/// - [`Error::NotFound`]: an id the game has none of.
/// - [`Error::NotKept`]: the game does not keep the topic now (the menus' state during a race).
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

/// How wide each of `texts` is when drawn in game font `font` (as a draw list names it), as the
/// shares of the line's height the game measures (`TextWidthRecord::units` turns one into a width
/// for a size): in the same order. Handlers of presentation events only. Asks for
/// a few texts at once: a call may make few queries.
pub fn text_widths(font: u8, texts: &[&str]) -> Result<Vec<crate::query::TextWidthRecord>, Error> {
    use crate::query::{QueryArgs, TextWidthRecord};
    let mut args = QueryArgs::ids(texts);
    args.ints.push(i64::from(font));
    // A record is a tag, a length, a version and four bytes: 16 is room enough for each.
    let room = 16 * texts.len().max(1) + 16;
    let widths = query::<TextWidthRecord>(&args, room)?;
    if widths.len() == texts.len() {
        Ok(widths)
    } else {
        Err(Error::Unexpected)
    }
}

/// The value of a key of the mod's own store: `None` when
/// there is no such key. `room` bounds the value's length; the game's most is
/// `limits::MAX_STORE_VALUE_BYTES`.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with slices' own ranges"
)]
pub fn store_get(key: &str, room: usize) -> Result<Option<Vec<u8>>, Error> {
    let mut value = std::vec![0u8; room];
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

/// Sets a key of the mod's own store. The write stays only if
/// the handler it is made in ends well.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with slices' own ranges"
)]
pub fn store_put(key: &str, value: &[u8]) -> Result<(), Error> {
    // SAFETY: both ranges are of live slices; the game checks them against the memory again.
    let answer = unsafe { raw::store_put(key.as_ptr(), key.len(), value.as_ptr(), value.len()) };
    Error::count(answer).map(|_| ())
}

/// Takes a key out of the mod's own store.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with a slice's own range"
)]
pub fn store_delete(key: &str) -> Result<(), Error> {
    // SAFETY: the range is a live string's.
    let answer = unsafe { raw::store_delete(key.as_ptr(), key.len()) };
    Error::count(answer).map(|_| ())
}

/// Asks one of the editor's questions (an editor handler's call only): the answer's block, which
/// `editor::query::read_answer` reads, at most `room` bytes.
pub fn editor_query(
    query: &crate::editor::query::EditorQuery,
    room: usize,
) -> Result<Vec<u8>, Error> {
    let topic = query.topic();
    query_bytes(topic.code(), topic.latest_version(), &query.args(), room)
}

/// A line for the game's log.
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

/// Tells the loading bar how far the work is; `Err(Cancelled)` when the player cancelled (return).
#[allow(unsafe_code, reason = "a call across the module's boundary")]
pub fn progress(done: u32, total: u32) -> Result<(), Error> {
    // SAFETY: plain numbers.
    match unsafe { raw::progress(done, total) } {
        0 => Ok(()),
        1 => Err(Error::Cancelled),
        other => Err(Error::from_code(other)),
    }
}

/// The body of a course builder's `init`: the jobs it does.
#[doc(hidden)]
pub type BuilderInit = fn() -> Result<Vec<Kind>, Failure>;
/// The body of a course builder's `call`: the job, the input block in, the output block out.
#[doc(hidden)]
pub type BuilderCall = fn(Kind, &[u8]) -> Result<Vec<u8>, Failure>;
/// The body of an interface program's `init`: what the game says in, what it registers out.
#[doc(hidden)]
pub type InterfaceInit = fn(InitIn) -> Result<InitOut, Failure>;
/// The body of an interface program's `call`: the handler's number, the input block in, the
/// output block out.
#[doc(hidden)]
pub type InterfaceCall = fn(u32, &[u8]) -> Result<Vec<u8>, Failure>;

#[cfg(target_arch = "wasm32")]
pub use exports::{
    export_alloc, export_call, export_call_interface, export_free, export_init,
    export_init_interface,
};

/// What the macros' exports do: the game's side of a call, in the module's memory.
#[cfg(target_arch = "wasm32")]
mod exports {
    use super::{BuilderCall, BuilderInit, Failure, InterfaceCall, InterfaceInit, Level, log, raw};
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

    fn set_panic_hook() {
        std::panic::set_hook(Box::new(|info| log(Level::Error, &info.to_string())));
    }

    /// `rc2k_init`: the handlers `init` registers, as the output block.
    #[doc(hidden)]
    pub fn export_init(init: BuilderInit, out: *mut u8) -> i32 {
        set_panic_hook();
        match init() {
            Ok(kinds) => {
                let mut block = BlockWriter::new();
                for kind in kinds {
                    block.record_u32(OUT_HANDLER, kind.code());
                }
                export_answer(block.finish(), out)
            }
            Err(Failure(text)) => {
                fail(&text);
                STATUS_FAILED
            }
        }
    }

    /// `rc2k_call`: one handler.
    #[doc(hidden)]
    pub fn export_call(
        call: BuilderCall,
        handler: u32,
        input: *const u8,
        len: usize,
        out: *mut u8,
    ) -> i32 {
        let Some(kind) = Kind::from_code(handler) else {
            return STATUS_NO_HANDLER;
        };
        match call(kind, input_of(input, len)) {
            Ok(bytes) => export_answer(bytes, out),
            Err(Failure(text)) => {
                fail(&text);
                STATUS_FAILED
            }
        }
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
        set_panic_hook();
        let answer = told_at_init(input_of(input, len))
            .and_then(init)
            .and_then(|registrations| {
                let mut block = BlockWriter::new();
                registrations.write(&mut block).map_err(|e| {
                    Failure(std::format!("the registrations do not fit a block: {e}"))
                })?;
                Ok(block.finish())
            });
        match answer {
            Ok(bytes) => export_answer(bytes, out),
            Err(Failure(text)) => {
                fail(&text);
                STATUS_FAILED
            }
        }
    }

    /// What the game says when it starts an interface program: the one record of `rc2k_init`'s input.
    fn told_at_init(input: &[u8]) -> Result<InitIn, Failure> {
        Rec::open(input)
            .and_then(|mut record| InitIn::read(&mut record.fields))
            .ok_or_else(|| Failure("what the game says at start-up cannot be read".into()))
    }

    /// `rc2k_call` of an interface program: the handler is the number it registered.
    #[doc(hidden)]
    pub fn export_call_interface(
        call: InterfaceCall,
        handler: u32,
        input: *const u8,
        len: usize,
        out: *mut u8,
    ) -> i32 {
        match call(handler, input_of(input, len)) {
            Ok(bytes) => export_answer(bytes, out),
            Err(Failure(text)) => {
                fail(&text);
                STATUS_FAILED
            }
        }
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

/// Makes a course builder of two functions: exports what the game calls (`rc2k_api`,
/// `rc2k_alloc`, `rc2k_free`, `rc2k_init` and `rc2k_call`).
///
/// - `$init` is `fn() -> Result<Vec<Kind>, Failure>`: the jobs the program does.
/// - `$call` is `fn(Kind, &[u8]) -> Result<Vec<u8>, Failure>`: one job, its input block in, its
///   output block out.
///
/// The game starts a new copy of the program for each course it builds: nothing stays in the
/// program's memory from one build to the next. The example is in [`guest`](crate::guest), and
/// [`Event::CourseBuild`](crate::event::Event::CourseBuild) says what the job is.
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

/// Makes an interface program (menus, pages, the HUD, editor modes) of two functions: exports
/// what the game calls, as [`program!`](crate::program) does.
///
/// - `$init` is `fn(InitIn) -> Result<InitOut, Failure>`: what the game says of itself in, what
///   the program registers out.
/// - `$call` is `fn(u32, &[u8]) -> Result<Vec<u8>, Failure>`: the number of a handler the program
///   registered and the call's input block in, the output block out. A handler with nothing to
///   answer returns `Ok(Vec::new())`.
///
/// The program's memory stays from one call to the next for as long as its session lasts (see
/// *session* in the [glossary](crate::docs::glossary)): a `static` keeps what the program wants
/// to remember. The example is in [`guest`](crate::guest), and
/// [`Event`](crate::event::Event) lists what a handler is called for.
#[macro_export]
macro_rules! interface_program {
    ($init:path, $call:path) => {
        // The two functions, held to their signatures on every target.
        const _: ($crate::guest::InterfaceInit, $crate::guest::InterfaceCall) = ($init, $call);

        $crate::__program_exports!(
            $crate::api::API_VERSION,
            |input, len, out| $crate::guest::export_init_interface($init, input, len, out),
            |handler, input, len, out| {
                $crate::guest::export_call_interface($call, handler, input, len, out)
            }
        );
    };
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn with_no_game_every_question_is_answered_no_game() {
        assert_eq!(size("files/levels/level41/localdat"), Err(Error::NoGame));
        assert_eq!(
            read_file("files/levels/level41/localdat"),
            Err(Error::NoGame)
        );
        assert_eq!(read_at("a", 0, &mut [0; 4]), Err(Error::NoGame));
        assert_eq!(store_get("key", 16), Err(Error::NoGame));
        assert_eq!(store_put("key", b"value"), Err(Error::NoGame));
        assert_eq!(store_delete("key"), Err(Error::NoGame));
        assert_eq!(progress(1, 2), Err(Error::NoGame));
        assert_eq!(text_widths(0, &["a"]), Err(Error::NoGame));
        log(Level::Info, "a line for the standard error stream");
    }

    #[test]
    fn a_failure_is_made_of_the_errors_a_handler_meets() {
        let from_game: Failure = Error::NotFound.into();
        assert_eq!(from_game, Failure("no such game file".into()));
        let from_block: Failure = BlockError::TooLong.into();
        assert_eq!(
            from_block,
            Failure("a record too long for its length".into())
        );
        assert_eq!(Failure::from("why"), Failure("why".into()));
    }
}
