//! The program API (one version): the names a module imports from the game and exports to it, their
//! signatures, and the codes the game's functions return.
//!
//! The game refuses a module that imports anything outside the list, or asks for a version the
//! game does not run.

use core::fmt;

/// The API's version this crate describes: the one the game runs. A module built for another is
/// refused.
pub const API_VERSION: u32 = 1;

/// The module every import is taken from.
pub const IMPORT_MODULE: &str = "rc2k";

/// An import's or export's value type (the core types a signature uses).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Value {
    I32,
    I64,
}

/// A function the game gives a module: its name and signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Import {
    pub name: &'static str,
    pub params: &'static [Value],
    pub result: Value,
}

/// `read(path_ptr, path_len, offset: u64, dst_ptr, dst_len) -> bytes copied or a [`HostError`]: a game
/// file (by its game path) from `offset` into the module's memory.
pub const READ: &str = "read";
/// `size(path_ptr, path_len) -> the file's size or a [`HostError`].
pub const SIZE: &str = "size";
/// `log(level, ptr, len) -> 0`: a line for the game's log (rate limited, made printable).
pub const LOG: &str = "log";
/// `progress(done, total) -> 0, or 1 when the player cancelled (the module should return)`.
pub const PROGRESS: &str = "progress";
/// `fail(ptr, len) -> 0`: the reason the module is about to give up with.
pub const FAIL: &str = "fail";

/// `query(topic, version, args_ptr, args_len, dst_ptr, dst_len) -> the answer's length or a [`HostError`]`: a
/// read-only answer from the game (its content, the module's settings, where the menus are) copied
/// into the module's memory as a block of records.
pub const QUERY: &str = "query";

/// `store_get(key_ptr, key_len, dst_ptr, dst_len) -> the value's length or a [`HostError`]`: the value
/// of a key of the mod's own store (see `rc2k_core::programs::store`) copied into the module's
/// memory; `NotFound` for a key that is not there, `NotAllowed` for a program that has no store.
pub const STORE_GET: &str = "store_get";
/// `store_put(key_ptr, key_len, value_ptr, value_len) -> 0 or a [`HostError`]`: sets a key of the
/// mod's own store; the writes of a call stay only if the call ends well.
pub const STORE_PUT: &str = "store_put";
/// `store_delete(key_ptr, key_len) -> 0 or a [`HostError`]`: takes a key away (one that is not
/// there is fine).
pub const STORE_DELETE: &str = "store_delete";

/// `set_handlers(block_ptr, block_len) -> 0 or a [`HostError`]`: an interface program's new list
/// of registrations, as the block `rc2k_init` answers with (its registration records; editor
/// modes are given at `rc2k_init` only). The game takes the last list given during a call when
/// the call returns, checks it as it checked `rc2k_init`'s and calls only what it holds from then
/// on; a list it refuses stops the program. [`HostError::NotAllowed`] outside a call of an
/// interface program's handler, [`HostError::TooBig`] for a block larger than an answer may be.
pub const SET_HANDLERS: &str = "set_handlers";

/// `picture_read(path_ptr, path_len, dst_ptr, dst_len) -> the bytes of the answer or a
/// [`HostError`]`: a PNG file of the mod's `programs/` folder decoded into the module's memory
/// as its pixels, four bytes each (red, green, blue, alpha), rows from the top, followed by the
/// picture's width and height (two little-endian u32). The answer is `width * height * 4 + 8`
/// bytes; when `dst_len` is less, nothing is written and the count says how much room to give
/// (a call with `dst_len` 0 asks the size). [`HostError::NotFound`] for no such file,
/// [`HostError::BadPath`] for a path that is not a `.png` of `programs/`,
/// [`HostError::TooBig`] for a file or picture over the limits, [`HostError::BadArgument`] for a
/// file that does not decode, [`HostError::NotAllowed`] outside an interface program.
pub const PICTURE_READ: &str = "picture_read";
/// `text_pixels(font_ptr, font_len, text_ptr, text_len, height, dst_ptr, dst_len) -> the bytes
/// of the answer or a [`HostError`]`: one line of text drawn in a font file of the mod's
/// `programs/` folder (TrueType or OpenType), `height` pixels to the line, as a picture in the
/// form of `picture_read`: white pixels whose alpha is the letters' cover. Sized and refused as
/// `picture_read`; [`HostError::BadArgument`] also for a height outside the limits, a text too
/// long or one that would make a picture wider than a picture may be.
pub const TEXT_PIXELS: &str = "text_pixels";
/// `text_box(font_ptr, font_len, text_ptr, text_len, dst_ptr, dst_len) -> the bytes of the
/// answer or a [`HostError`]`: where one line of text in a font file of the mod's `programs/`
/// folder lies and what its letters cover, as five little-endian f32 (20 bytes): the line's
/// width, then the left, top, right and bottom of the box round the letters' ink, all in line
/// heights from the line's left end and top edge ([`TextBox`](crate::draw::TextBox)). When
/// `dst_len` is less than 20 nothing is written. Refused as `text_pixels` refuses a font and a
/// text.
pub const TEXT_BOX: &str = "text_box";
/// `picture_put(id, width, height, ptr, len) -> the picture's id or a [`HostError`]`: hands the
/// game a picture of the program's making, `width * height * 4` bytes of pixels (red, green,
/// blue, alpha; rows from the top) at `ptr`. `id` -1 makes a new picture and answers its id (0
/// or more); the id of a picture the program holds replaces that picture's pixels and answers
/// the same id. [`HostError::BadArgument`] for a size outside the limits or a `len` that is not
/// the picture's, [`HostError::NotKept`] for an id the program does not hold,
/// [`HostError::Quota`] when the program holds as many pictures as it may,
/// [`HostError::TooBig`] when their pixels together would pass the limit,
/// [`HostError::NotAllowed`] outside an interface program.
pub const PICTURE_PUT: &str = "picture_put";
/// `picture_drop(id) -> 0 or a [`HostError`]`: the game lets go of a picture the program made;
/// its room is free at once. [`HostError::NotKept`] for an id the program does not hold.
pub const PICTURE_DROP: &str = "picture_drop";

const READ_PARAMS: &[Value] = &[Value::I32, Value::I32, Value::I64, Value::I32, Value::I32];
const PATH_PARAMS: &[Value] = &[Value::I32, Value::I32];
const LOG_PARAMS: &[Value] = &[Value::I32, Value::I32, Value::I32];
const PROGRESS_PARAMS: &[Value] = &[Value::I32, Value::I32];
const STORE_GET_PARAMS: &[Value] = &[Value::I32, Value::I32, Value::I32, Value::I32];
const STORE_PUT_PARAMS: &[Value] = &[Value::I32, Value::I32, Value::I32, Value::I32];
const PICTURE_READ_PARAMS: &[Value] = &[Value::I32, Value::I32, Value::I32, Value::I32];
const TEXT_PIXELS_PARAMS: &[Value] = &[
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
];
const TEXT_BOX_PARAMS: &[Value] = &[
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
];
const PICTURE_PUT_PARAMS: &[Value] = &[Value::I32, Value::I32, Value::I32, Value::I32, Value::I32];
const PICTURE_DROP_PARAMS: &[Value] = &[Value::I32];
const QUERY_PARAMS: &[Value] = &[
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
];

/// The functions the game gives a module: `read`, `size`, `log`, `progress`, `fail`, `query`, the
/// store's three, `set_handlers`, the pictures' four and `text_box`.
pub const IMPORTS: &[Import] = &[
    Import {
        name: READ,
        params: READ_PARAMS,
        result: Value::I32,
    },
    Import {
        name: SIZE,
        params: PATH_PARAMS,
        result: Value::I64,
    },
    Import {
        name: LOG,
        params: LOG_PARAMS,
        result: Value::I32,
    },
    Import {
        name: PROGRESS,
        params: PROGRESS_PARAMS,
        result: Value::I32,
    },
    Import {
        name: FAIL,
        params: PATH_PARAMS,
        result: Value::I32,
    },
    Import {
        name: QUERY,
        params: QUERY_PARAMS,
        result: Value::I32,
    },
    Import {
        name: STORE_GET,
        params: STORE_GET_PARAMS,
        result: Value::I32,
    },
    Import {
        name: STORE_PUT,
        params: STORE_PUT_PARAMS,
        result: Value::I32,
    },
    Import {
        name: STORE_DELETE,
        params: PATH_PARAMS,
        result: Value::I32,
    },
    Import {
        name: SET_HANDLERS,
        params: PATH_PARAMS,
        result: Value::I32,
    },
    Import {
        name: PICTURE_READ,
        params: PICTURE_READ_PARAMS,
        result: Value::I32,
    },
    Import {
        name: TEXT_PIXELS,
        params: TEXT_PIXELS_PARAMS,
        result: Value::I32,
    },
    Import {
        name: PICTURE_PUT,
        params: PICTURE_PUT_PARAMS,
        result: Value::I32,
    },
    Import {
        name: PICTURE_DROP,
        params: PICTURE_DROP_PARAMS,
        result: Value::I32,
    },
    Import {
        name: TEXT_BOX,
        params: TEXT_BOX_PARAMS,
        result: Value::I32,
    },
];

/// The functions the game gives a module of API `version`: `None` for a version the game does not
/// run.
pub fn imports_of(version: u32) -> Option<&'static [Import]> {
    (version == API_VERSION).then_some(IMPORTS)
}

/// The import of that name, if the module may have it.
pub fn import_named(name: &str) -> Option<&'static Import> {
    IMPORTS.iter().find(|i| i.name == name)
}

/// The module's linear memory.
pub const EXPORT_MEMORY: &str = "memory";
/// `rc2k_api() -> the API version the module was built for`.
pub const EXPORT_API: &str = "rc2k_api";
/// `rc2k_alloc(len) -> ptr`: room for the game to put the input in (0 when there is none).
pub const EXPORT_ALLOC: &str = "rc2k_alloc";
/// `rc2k_free(ptr, len)`: gives back room the game was handed (the input, the output).
pub const EXPORT_FREE: &str = "rc2k_free";
/// `rc2k_init(in_ptr, in_len, out_ptr_ptr) -> status`: called once, when the instance is made; the
/// module sets itself up and answers with what it registers, as an output block. A course builder
/// is given no input and answers one `tags::general::OUT_HANDLER` record for each job it does. An
/// interface program is given what the game says of itself (`registration::InitIn`) and answers
/// its handlers and editor modes (`registration::InitOut`: `tags::interface::OUT_REGISTER` and
/// `OUT_EDITOR_MODE` records). The game reads the output block's pointer and length (two
/// little-endian u32) at `out_ptr_ptr`, copies it at once, and frees it.
pub const EXPORT_INIT: &str = "rc2k_init";
/// `rc2k_call(handler, in_ptr, in_len, out_ptr_ptr) -> status`: runs one of the registered
/// handlers, as often as the game has a moment for it. The instance lives for the session: what the
/// module keeps in its memory stays between calls. Output as `rc2k_init`'s.
pub const EXPORT_CALL: &str = "rc2k_call";

/// The module's status from `rc2k_init` and `rc2k_call`: 0 means it built its output; a negative
/// number is a failure the module reports (the game shows it with the module's own `fail` text, if
/// any).
pub const STATUS_OK: i32 = 0;

/// The levels `log` takes.
pub mod log_level {
    pub const ERROR: u32 = 0;
    pub const WARN: u32 = 1;
    pub const INFO: u32 = 2;
    pub const DEBUG: u32 = 3;
}

/// Why a game function did not do what the module asked: the closed list of negative codes the
/// functions return in place of a count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum HostError {
    /// A pointer and length that are not inside the module's memory (or whose sum wraps).
    BadRange = -1,
    /// A path that is not a game path (empty, absolute, `..`, too long, not text).
    BadPath = -2,
    /// A game path that no file answers.
    NotFound = -3,
    /// A game path the kind of program is not allowed to read.
    NotAllowed = -4,
    /// A read or a size past what one call or the run may take.
    TooBig = -5,
    /// More calls than the run may make (reads, log lines).
    Quota = -6,
    /// An argument that is not one of the values the function takes (a log level).
    BadArgument = -7,
    /// A thing the game does not keep now (a topic of progress it has no record of).
    NotKept = -8,
}

impl HostError {
    /// Every error.
    pub const ALL: [HostError; 8] = [
        HostError::BadRange,
        HostError::BadPath,
        HostError::NotFound,
        HostError::NotAllowed,
        HostError::TooBig,
        HostError::Quota,
        HostError::BadArgument,
        HostError::NotKept,
    ];

    /// The code the module sees.
    pub const fn code(self) -> i32 {
        self as i32
    }

    /// The error a code stands for.
    pub fn from_code(code: i32) -> Option<HostError> {
        Self::ALL.into_iter().find(|e| e.code() == code)
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            HostError::BadRange => "a pointer and length outside the module's memory",
            HostError::BadPath => "not a game path",
            HostError::NotFound => "no such game file",
            HostError::NotAllowed => "a file this kind of program may not read",
            HostError::TooBig => "more than one call or the run may take",
            HostError::Quota => "more calls than the run may make",
            HostError::BadArgument => "an argument the function does not take",
            HostError::NotKept => "something the game does not keep now",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_are_distinct_negatives_that_round_trip() {
        for (n, e) in HostError::ALL.into_iter().enumerate() {
            assert_eq!(e.code(), -(n as i32) - 1);
            assert_eq!(HostError::from_code(e.code()), Some(e));
        }
        assert_eq!(HostError::from_code(0), None);
        assert_eq!(HostError::from_code(-9), None);
    }

    #[test]
    fn the_imports_are_the_fifteen_functions() {
        let names: alloc::vec::Vec<_> = IMPORTS.iter().map(|i| i.name).collect();
        assert_eq!(
            names,
            [
                "read",
                "size",
                "log",
                "progress",
                "fail",
                "query",
                "store_get",
                "store_put",
                "store_delete",
                "set_handlers",
                "picture_read",
                "text_pixels",
                "picture_put",
                "picture_drop",
                "text_box"
            ]
        );
        assert_eq!(import_named("read").unwrap().params.len(), 5);
        assert_eq!(import_named("query").unwrap().params.len(), 6);
        assert!(import_named("clock_time_get").is_none());
        assert!(imports_of(API_VERSION).is_some());
        assert!(imports_of(0).is_none() && imports_of(2).is_none());
    }
}
