//! The program's side: typed wrappers over the game's functions and the `program!` macro
//! that exports what the game calls. Only for the target `wasm32-unknown-unknown`, with the
//! `guest` feature.
//!
//! ```ignore
//! use rc2k_program::{guest, kind::Kind};
//!
//! fn init() -> Result<Vec<Kind>, guest::Failure> { Ok(vec![Kind::CourseBuilder]) }
//! fn call(kind: Kind, input: &[u8]) -> Result<Vec<u8>, guest::Failure> {
//!     let stage = guest::read_file("files/levels/level41/localdat")?;
//!     guest::progress(1, 2)?;
//!     Ok(stage)
//! }
//! rc2k_program::program!(init, call);
//! ```
//!
//! The program's crate is a `cdylib`, built with `panic = "abort"`; it uses `deny(unsafe_code)`
//! rather than `forbid`, for the macro's exports.

use crate::api::log_level;
use crate::block::BlockWriter;
use crate::error::Error;
use crate::kind::Kind;
use crate::registration::InitOut;
use crate::tags::general::OUT_HANDLER;
use std::string::String;
use std::vec::Vec;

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

/// How serious a log line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warn,
    Info,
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

/// Asks the game a read-only question (API version 2): the answer's block, at most `room` bytes.
/// `version` is the newest version of the topic's records this program understands.
#[allow(
    unsafe_code,
    reason = "a call across the module's boundary, with slices' own ranges"
)]
pub fn query(
    topic: u32,
    version: u32,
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
            version,
            told.as_ptr(),
            told.len(),
            answer.as_mut_ptr(),
            answer.len(),
        )
    };
    answer.truncate(Error::count(got)?);
    Ok(answer)
}

/// How wide each of `texts` is when drawn in game font `font` (as a draw list names it), as the
/// shares of the line's height the game measures (`TextWidthRecord::units` turns one into a width
/// for a size): in the same order. Handlers of presentation events only (API version 2). Asks for
/// a few texts at once: a call may make few queries.
pub fn text_widths(font: u8, texts: &[&str]) -> Result<Vec<crate::query::TextWidthRecord>, Error> {
    use crate::query::{QueryArgs, TextWidthRecord, Topic};
    let args = QueryArgs {
        ids: texts.iter().map(|t| String::from(*t)).collect(),
        ints: std::vec![i64::from(font)],
    };
    let topic = Topic::TextWidth;
    // A record is a tag, a length, a version and four bytes: 16 is room enough for each.
    let room = 16 * texts.len().max(1) + 16;
    let bytes = query(topic.code(), u32::from(topic.latest_version()), &args, room)?;
    let block = crate::block::Block::parse(&bytes).map_err(|_| Error::Unexpected)?;
    let widths: Vec<TextWidthRecord> = block
        .all(topic.answer_tag())
        .map(|data| {
            crate::wire::Rec::open(data)
                .and_then(|mut rec| TextWidthRecord::read(&mut rec.fields))
                .ok_or(Error::Unexpected)
        })
        .collect::<Result<_, _>>()?;
    if widths.len() == texts.len() {
        Ok(widths)
    } else {
        Err(Error::Unexpected)
    }
}

/// The value of a key of the mod's own store (API version 2, interface programs): `None` when
/// there is no such key. `room` bounds the value's length; the game's most is 16 KB.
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

/// Sets a key of the mod's own store (API version 2, interface programs). The write stays only if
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

/// Takes a key out of the mod's own store (API version 2, interface programs).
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
    self::query(
        topic.code(),
        u32::from(topic.latest_version()),
        &query.args(),
        room,
    )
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
pub fn export_init(init: fn() -> Result<Vec<Kind>, Failure>, out: *mut u8) -> i32 {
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
    call: fn(Kind, &[u8]) -> Result<Vec<u8>, Failure>,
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

/// `rc2k_init` of an interface program: its registrations and editor modes as the output block.
#[doc(hidden)]
pub fn export_init_interface(init: fn() -> Result<InitOut, Failure>, out: *mut u8) -> i32 {
    set_panic_hook();
    let answer = init().and_then(|registrations| {
        let mut block = BlockWriter::new();
        registrations
            .write(&mut block)
            .map_err(|e| Failure(std::format!("the registrations do not fit a block: {e}")))?;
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

/// `rc2k_call` of an interface program: the handler is the number it registered.
#[doc(hidden)]
pub fn export_call_interface(
    call: fn(u32, &[u8]) -> Result<Vec<u8>, Failure>,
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

/// The five exports, whatever the kind of program is: `$api` the version the module is built
/// for, `$init` and `$call` the bodies of `rc2k_init` and `rc2k_call`.
#[doc(hidden)]
#[macro_export]
macro_rules! __program_exports {
    ($api:expr, $init:expr, $call:expr) => {
        #[allow(unsafe_code, reason = "an export the game calls")]
        #[unsafe(no_mangle)]
        pub extern "C" fn rc2k_api() -> u32 {
            $api
        }

        #[allow(unsafe_code, reason = "an export the game calls")]
        #[unsafe(no_mangle)]
        pub extern "C" fn rc2k_alloc(len: usize) -> *mut u8 {
            $crate::guest::export_alloc(len)
        }

        #[allow(unsafe_code, reason = "an export the game calls")]
        #[unsafe(no_mangle)]
        pub extern "C" fn rc2k_free(ptr: *mut u8, len: usize) {
            // SAFETY: the game gives back only what `rc2k_alloc` and the answers gave it.
            unsafe { $crate::guest::export_free(ptr, len) }
        }

        #[allow(unsafe_code, reason = "an export the game calls")]
        #[unsafe(no_mangle)]
        pub extern "C" fn rc2k_init(_input: *const u8, _len: usize, out: *mut u8) -> i32 {
            let init: fn(*mut u8) -> i32 = $init;
            init(out)
        }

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

/// Exports what the game calls: `rc2k_api`, `rc2k_alloc`, `rc2k_free`, `rc2k_init` and `rc2k_call`.
/// `$init` is `fn() -> Result<Vec<Kind>, Failure>` (the handlers to register); `$call` is
/// `fn(Kind, &[u8]) -> Result<Vec<u8>, Failure>` (one handler: its input block in, its output block
/// out). The instance lives for the session: statics keep what the program wants between calls.
#[macro_export]
macro_rules! program {
    ($init:path, $call:path) => {
        $crate::__program_exports!(
            $crate::api::GUEST_API_VERSION,
            |out| $crate::guest::export_init($init, out),
            |handler, input, len, out| $crate::guest::export_call($call, handler, input, len, out)
        );
    };
}

/// The exports of an interface program (API 2: menus, pages and the HUD). `$init` is
/// `fn() -> Result<InitOut, Failure>` (what the program registers);
/// `$call` is `fn(u32, &[u8]) -> Result<Vec<u8>, Failure>`: the handler number the program
/// registered and the call's input block in, the output block out. The instance lives for the
/// session, as for `program!`.
#[macro_export]
macro_rules! interface_program {
    ($init:path, $call:path) => {
        $crate::__program_exports!(
            $crate::api::API_VERSION,
            |out| $crate::guest::export_init_interface($init, out),
            |handler, input, len, out| {
                $crate::guest::export_call_interface($call, handler, input, len, out)
            }
        );
    };
}
