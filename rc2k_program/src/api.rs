//! The program API as the module itself sees it: the functions a module imports from the game,
//! the functions it exports for the game to call, their signatures, and the codes the game's
//! functions answer.
//!
//! A program written with this crate never uses these names: [`guest`](crate::guest) wraps each
//! game function in a Rust function, and the macros
//! ([`interface_program!`](crate::interface_program), [`course_builder!`](crate::course_builder))
//! make the exports. This module is the reference for what passes underneath, and for a program
//! written in another language.
//!
//! # The module
//!
//! A program is a WebAssembly module with one memory, exported as [`EXPORT_MEMORY`]. It imports
//! only functions of the module [`IMPORT_MODULE`] (`rc2k`) named in [`IMPORTS`], and exports the
//! five functions [`EXPORT_API`], [`EXPORT_ALLOC`], [`EXPORT_FREE`], [`EXPORT_INIT`] and
//! [`EXPORT_CALL`]. The game refuses to start a module that imports anything else, lacks an
//! export, or was built for an API version ([`EXPORT_API`]) other than the one its mod's
//! manifest names (`api = 1` in `mod.toml`). Pointers and lengths are `i32` (the module's
//! memory is 32-bit); a pointer and length the game is given are checked against the memory,
//! and a range outside it is answered [`HostError::BadRange`].
//!
//! # A call
//!
//! The game puts the call's input (a [block](crate::block)) into the module's memory, at room the
//! module gives with `rc2k_alloc`, and calls `rc2k_init` or `rc2k_call` with its place and the
//! place of eight bytes for the answer. The module writes its answer block somewhere in its
//! memory, writes the answer's pointer and length there (two little-endian `u32`), and returns
//! [`STATUS_OK`]. The game copies the answer and gives the input's and the answer's room back
//! with `rc2k_free`.

use core::fmt;

/// The version of the API this crate describes, and the one the game runs: 1.
///
/// A mod's manifest names the version each program was built for (`api = 1`), and the module
/// answers the same from [`EXPORT_API`]. A manifest that names another version, or a module whose
/// answer differs from its manifest's, is refused, and the program does not run.
pub const API_VERSION: u32 = 1;

/// The name of the module every import is taken from: `rc2k`.
pub const IMPORT_MODULE: &str = "rc2k";

/// A WebAssembly value type, as a signature of [`IMPORTS`] uses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Value {
    /// A 32-bit integer (`i32`): a pointer, a length, a count, a code.
    I32,
    /// A 64-bit integer (`i64`): a file's offset or size.
    I64,
}

/// A function the game gives a module: its name and its signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Import {
    /// The function's name in the module [`IMPORT_MODULE`] (one of the constants of this module:
    /// [`READ`], [`SIZE`], ...).
    pub name: &'static str,
    /// The types of its parameters, in order.
    pub params: &'static [Value],
    /// The type of its result.
    pub result: Value,
}

/// `read(path_ptr, path_len, offset: i64, dst_ptr, dst_len) -> i32`: copies a game file's bytes
/// from `offset` into the module's memory, at most `dst_len` of them. Answers how many bytes it
/// copied (0 for an offset at or past the file's end), or a [`HostError`].
///
/// The path is a game path, as the game names its files (`files/levels/level41/localdat`; `/`
/// or `\` between the parts, any case of letters), at most
/// [`MAX_PATH_BYTES`](crate::limits::MAX_PATH_BYTES) bytes of UTF-8. The file is the one the
/// game would open: a mod's file in force before the game's own. A path under `programs/` is a
/// file of the program's own mod. A course builder may read that folder and the files a build
/// needs (stages' courses, preferences and maps, the object models, the texture info); an
/// interface program only its `programs/` folder. Neither may read in `rc2k_init`.
///
/// [`guest::read_at`](crate::guest::read_at) wraps it; it lists the errors.
pub const READ: &str = "read";
/// `size(path_ptr, path_len) -> i64`: a game file's size in bytes, or a [`HostError`]. The path
/// and what may be asked are as for [`READ`], and it counts as one of the call's reads.
pub const SIZE: &str = "size";
/// `log(level, ptr, len) -> i32`: writes a line of text to the game's log (`rc2k.log`), and
/// answers 0 or a [`HostError`]. `level` is one of [`log_level`];
/// [`guest::log`](crate::guest::log) wraps it and says what is kept of a line.
pub const LOG: &str = "log";
/// `progress(done, total) -> i32`: moves the loading bar of a course build to `done` of
/// `total`. Answers 0, or 1 when the player has cancelled the build (the module should return
/// at once), or [`HostError::BadArgument`] for `done` greater than `total`.
pub const PROGRESS: &str = "progress";
/// `fail(ptr, len) -> i32`: the reason the module is about to give up with, as text. The game
/// keeps it until the call returns a status other than [`STATUS_OK`], and then shows it as the
/// reason the call failed (cut to [`MAX_LOG_LINE_BYTES`](crate::limits::MAX_LOG_LINE_BYTES)).
/// Answers 0, or [`HostError::BadRange`].
pub const FAIL: &str = "fail";

/// `query(topic, version, args_ptr, args_len, dst_ptr, dst_len) -> i32`: asks the game one of
/// its topics (its cars, its rallies, the player's settings, ...). `topic` is a
/// [`Topic`](crate::query::Topic)'s code and `version` the version of its records the module
/// reads; the arguments are one record of [`QueryArgs`](crate::query::QueryArgs). The answer, a
/// block of one record per item, is copied to `dst`; answers its length in bytes, or a
/// [`HostError`]. [`guest::query`](crate::guest::query) wraps it and lists the errors.
pub const QUERY: &str = "query";

/// `store_get(key_ptr, key_len, dst_ptr, dst_len) -> i32`: copies the value of a key of the
/// mod's own store into the module's memory. Answers the value's length, or a [`HostError`]:
/// [`HostError::NotFound`] for a key that is not there. [`guest::store_get`](crate::guest::store_get)
/// wraps it and says what the store is.
pub const STORE_GET: &str = "store_get";
/// `store_put(key_ptr, key_len, value_ptr, value_len) -> i32`: sets a key of the mod's own
/// store to a value. Answers 0 or a [`HostError`]. [`guest::store_put`](crate::guest::store_put)
/// wraps it.
pub const STORE_PUT: &str = "store_put";
/// `store_delete(key_ptr, key_len) -> i32`: takes a key out of the mod's own store (one that is
/// not there is no error). Answers 0 or a [`HostError`].
/// [`guest::store_delete`](crate::guest::store_delete) wraps it.
pub const STORE_DELETE: &str = "store_delete";

/// `set_handlers(block_ptr, block_len) -> i32`: an interface program's new list of
/// registrations, as the block `rc2k_init` answers with (its registration records; editor
/// modes are given at `rc2k_init` only). The game takes the last list given during a call when
/// the call returns, checks it as it checked `rc2k_init`'s and calls only what it holds from then
/// on; a list it refuses stops the program. Answers 0 or a [`HostError`]:
/// [`HostError::NotAllowed`] outside a call of an interface program's handler,
/// [`HostError::TooBig`] for a block of more than
/// [`MAX_INTERFACE_OUTPUT_BYTES`](crate::limits::MAX_INTERFACE_OUTPUT_BYTES).
/// [`guest::change_handlers`](crate::guest::change_handlers) is how a program written with the
/// crate uses it.
pub const SET_HANDLERS: &str = "set_handlers";

/// `picture_read(path_ptr, path_len, dst_ptr, dst_len) -> i32`: a PNG file of the mod's
/// `programs/` folder decoded into the module's memory as its pixels, four bytes each (red,
/// green, blue, alpha), rows from the top, followed by the picture's width and height (two
/// little-endian `u32`). The answer is `width * height * 4 + 8` bytes; when `dst_len` is less,
/// nothing is written and the count says how much room to give (a call with `dst_len` 0 asks
/// the size). [`HostError::NotFound`] for no such file, [`HostError::BadPath`] for a path that
/// is not a `.png` of `programs/`, [`HostError::TooBig`] for a file or picture over the limits,
/// [`HostError::BadArgument`] for a file that does not decode, [`HostError::NotAllowed`] for a
/// course builder. [`guest::read_picture`](crate::guest::read_picture) wraps it.
pub const PICTURE_READ: &str = "picture_read";
/// `text_pixels(font_ptr, font_len, text_ptr, text_len, height, dst_ptr, dst_len) -> i32`: one
/// line of text drawn in a font file of the mod's `programs/` folder (TrueType or OpenType),
/// `height` pixels to the line, as a picture in the form of [`PICTURE_READ`]: white pixels whose
/// alpha is the letters' cover. Sized and refused as [`PICTURE_READ`];
/// [`HostError::BadArgument`] also for a height outside the limits, a text too long or one that
/// would make a picture wider than a picture may be.
/// [`guest::text_pixels`](crate::guest::text_pixels) wraps it.
pub const TEXT_PIXELS: &str = "text_pixels";
/// `text_box(font_ptr, font_len, text_ptr, text_len, dst_ptr, dst_len) -> i32`: where one
/// line of text in a font file of the mod's `programs/` folder lies and what its letters cover,
/// as five little-endian `f32` (20 bytes): the line's width, then the left, top, right and
/// bottom of the box round the letters' ink, all in line heights from the line's left end and
/// top edge ([`TextBox`](crate::draw::TextBox)). Answers 20, or a [`HostError`]; when `dst_len`
/// is less than 20 nothing is written. Refused as [`TEXT_PIXELS`] refuses a font and a text.
/// [`guest::text_box`](crate::guest::text_box) wraps it.
pub const TEXT_BOX: &str = "text_box";
/// `picture_put(id, width, height, ptr, len) -> i32`: hands the game a picture of the
/// program's making, `width * height * 4` bytes of pixels (red, green, blue, alpha; rows from
/// the top) at `ptr`. `id` -1 makes a new picture and answers its id (0 or more); the id of a
/// picture the program holds replaces that picture's pixels and answers the same id.
/// [`HostError::BadArgument`] for a size outside the limits or a `len` that is not the
/// picture's, [`HostError::NotKept`] for an id the program does not hold,
/// [`HostError::QuotaUsed`] when the program holds as many pictures as it may,
/// [`HostError::TooBig`] when their pixels together would pass the limit,
/// [`HostError::NotAllowed`] for a course builder.
/// [`guest::make_picture`](crate::guest::make_picture) and
/// [`guest::replace_picture`](crate::guest::replace_picture) wrap it.
pub const PICTURE_PUT: &str = "picture_put";
/// `picture_drop(id) -> i32`: the game lets go of a picture the program made; its room is free
/// at once. Answers 0, or [`HostError::NotKept`] for an id the program does not hold.
/// [`guest::drop_picture`](crate::guest::drop_picture) wraps it.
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

/// Every function the game gives a module of API version 1, with its signature: [`READ`],
/// [`SIZE`], [`LOG`], [`PROGRESS`], [`FAIL`], [`QUERY`], the store's three ([`STORE_GET`],
/// [`STORE_PUT`], [`STORE_DELETE`]), [`SET_HANDLERS`], the pictures' four ([`PICTURE_READ`],
/// [`TEXT_PIXELS`], [`PICTURE_PUT`], [`PICTURE_DROP`]) and [`TEXT_BOX`]. Every kind of program
/// may import all of them; a function a kind or a moment does not allow answers
/// [`HostError::NotAllowed`] when it is called.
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
#[doc(hidden)]
pub fn imports_of(version: u32) -> Option<&'static [Import]> {
    (version == API_VERSION).then_some(IMPORTS)
}

/// The import of that name, if the module may have it.
#[doc(hidden)]
pub fn import_named(name: &str) -> Option<&'static Import> {
    IMPORTS.iter().find(|i| i.name == name)
}

/// The name of the module's one memory, which the module exports: `memory`.
pub const EXPORT_MEMORY: &str = "memory";
/// `rc2k_api() -> i32`: the API version the module was built for. It must be the version its
/// mod's manifest names.
pub const EXPORT_API: &str = "rc2k_api";
/// `rc2k_alloc(len) -> ptr`: room of `len` bytes in the module's memory, which the game fills
/// with a call's input (and room of 8 bytes for the answer's place). The room stays the game's
/// until it gives it back with [`EXPORT_FREE`]. Answers 0 for `len` 0.
pub const EXPORT_ALLOC: &str = "rc2k_alloc";
/// `rc2k_free(ptr, len)`: gives back room the game was handed: room of [`EXPORT_ALLOC`], or an
/// answer block, once the game has copied it.
pub const EXPORT_FREE: &str = "rc2k_free";
/// `rc2k_init(in_ptr, in_len, out_ptr_ptr) -> status`: called once, when the game makes the
/// program's instance. The module sets itself up and answers what it registers, as a block,
/// with [`STATUS_OK`]:
///
/// - A course builder is given no input. It answers one record of the tag `0x0081` (one `u32`:
///   [`Kind::CourseBuilder`](crate::kind::Kind::CourseBuilder)'s code) for its one job; the game
///   refuses an answer without it, or with any other job in it.
/// - An interface program is given one record that says what the game is
///   ([`InitIn`](crate::registration::InitIn)). It answers its registrations and editor modes,
///   which [`Handlers`](crate::handlers::Handlers) writes for a program of the crate.
///
/// The game reads the answer block's pointer and length (two little-endian `u32`) at
/// `out_ptr_ptr`, copies the block and gives it back with [`EXPORT_FREE`]. No bytes at all are
/// an empty block.
pub const EXPORT_INIT: &str = "rc2k_init";
/// `rc2k_call(handler, in_ptr, in_len, out_ptr_ptr) -> status`: runs one of the module's
/// handlers. `handler` is the number the module registered for the event (a course builder's
/// is [`Kind::CourseBuilder`](crate::kind::Kind::CourseBuilder)'s code); the input is the event's
/// block, and the answer is given as `rc2k_init`'s is. An interface program's instance lives for
/// its session, so what the module keeps in its memory stays between calls; a course builder's
/// instance is made anew for each build.
pub const EXPORT_CALL: &str = "rc2k_call";

/// The status of `rc2k_init` and `rc2k_call` when the module has written its answer: 0. Any
/// other status is a failure: the game takes no answer, and the reason the module gave with
/// [`FAIL`] (if any) is the reason the player and the log read.
pub const STATUS_OK: i32 = 0;

/// The levels [`LOG`] takes: how serious a line is. The log shows the level's name before the
/// line. [`guest::Level`](crate::guest::Level) is the same list for a program of the crate.
pub mod log_level {
    /// Something went wrong.
    pub const ERROR: u32 = 0;
    /// Something is not as it should be, and the program goes on.
    pub const WARN: u32 = 1;
    /// What the program is doing.
    pub const INFO: u32 = 2;
    /// A detail for the program's author.
    pub const DEBUG: u32 = 3;
}

/// Why a game function did not do what the module asked: the negative numbers a function
/// answers in place of a count. A program of the crate meets them as
/// [`Error`](crate::error::Error), whose variants say which function gives which. The codes
/// never change, and a code is never given a new meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum HostError {
    /// -1: a pointer and length that are not inside the module's memory.
    BadRange = -1,
    /// -2: a path that is not one the function takes (empty, absolute, `..`, a character a game
    /// path cannot hold, too long, not UTF-8; for a picture or a font, not a file of the right
    /// kind in `programs/`).
    BadPath = -2,
    /// -3: no file answers to the path, no key of the store, no item of a query's id.
    NotFound = -3,
    /// -4: the function is not for this program or this moment (a file its kind may not read,
    /// a store or a picture asked by a course builder, a query of a topic its handler may not
    /// ask).
    NotAllowed = -4,
    /// -5: more than the function or the call may take (a file, a read, a store value, an
    /// answer larger than the room given).
    TooBig = -5,
    /// -6: more calls of a kind than one call of the program may make (reads, log lines, store
    /// writes, queries), or more things held than the program may hold (pictures, fonts).
    QuotaUsed = -6,
    /// -7: an argument that is not one of the values the function takes (a log level, a store
    /// key, a query's arguments, a picture's size).
    BadArgument = -7,
    /// -8: something the game does not have now (the championship's standings when there are
    /// none, a picture id the program does not hold).
    NotKept = -8,
}

impl HostError {
    /// Every error, in the order of their codes.
    pub const ALL: [HostError; 8] = [
        HostError::BadRange,
        HostError::BadPath,
        HostError::NotFound,
        HostError::NotAllowed,
        HostError::TooBig,
        HostError::QuotaUsed,
        HostError::BadArgument,
        HostError::NotKept,
    ];

    /// The code the module is answered (-1 to -8).
    pub const fn code(self) -> i32 {
        self as i32
    }

    /// The error a code stands for.
    #[doc(hidden)]
    pub fn from_code(code: i32) -> Option<HostError> {
        Self::ALL.into_iter().find(|e| e.code() == code)
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            HostError::BadRange => "a pointer and length outside the module's memory",
            HostError::BadPath => "not a path the game takes",
            HostError::NotFound => "nothing of that name",
            HostError::NotAllowed => "not allowed to this program now",
            HostError::TooBig => "more than the game takes or gives at once",
            HostError::QuotaUsed => "more of these than a program may make or hold",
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
