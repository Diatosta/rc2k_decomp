//! The program API, version 1: the names a module imports from the game and exports to it, their
//! signatures, and the codes the game's functions return.
//!
//! A newer version only adds functions or kinds: a module built for version N gets its functions
//! exactly as version N defined them. The game refuses a module that imports anything outside the
//! list of its version, or asks for a version the game does not have.

use core::fmt;

/// The API's version this crate describes. Version 2 adds the `query` function (what the interface
/// kind of program reads of the game); version 1 modules run as they did.
pub const API_VERSION: u32 = 2;
/// The versions the game runs a module of.
pub const SUPPORTED_VERSIONS: core::ops::RangeInclusive<u32> = 1..=API_VERSION;

/// The version the `program!` macro of the guest feature builds for: the course builder's, which
/// needs nothing version 2 adds.
pub const GUEST_API_VERSION: u32 = 1;

/// The module every import is taken from.
pub const IMPORT_MODULE: &str = "rc2k";

/// An import's or export's value type (the core types a signature uses).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
/// into the module's memory as a block of records. Version 2.
pub const QUERY: &str = "query";

/// `store_get(key_ptr, key_len, dst_ptr, dst_len) -> the value's length or a [`HostError`]`: the value
/// of a key of the mod's own store (see `rc2k_core::programs::store`) copied into the module's
/// memory; `NotFound` for a key that is not there, `NotAllowed` for a program that has no store.
/// Version 2, interface programs only.
pub const STORE_GET: &str = "store_get";
/// `store_put(key_ptr, key_len, value_ptr, value_len) -> 0 or a [`HostError`]`: sets a key of the
/// mod's own store; the writes of a call stay only if the call ends well. Version 2.
pub const STORE_PUT: &str = "store_put";
/// `store_delete(key_ptr, key_len) -> 0 or a [`HostError`]`: takes a key away (one that is not
/// there is fine). Version 2.
pub const STORE_DELETE: &str = "store_delete";

const READ_PARAMS: &[Value] = &[Value::I32, Value::I32, Value::I64, Value::I32, Value::I32];
const PATH_PARAMS: &[Value] = &[Value::I32, Value::I32];
const LOG_PARAMS: &[Value] = &[Value::I32, Value::I32, Value::I32];
const PROGRESS_PARAMS: &[Value] = &[Value::I32, Value::I32];
const STORE_GET_PARAMS: &[Value] = &[Value::I32, Value::I32, Value::I32, Value::I32];
const STORE_PUT_PARAMS: &[Value] = &[Value::I32, Value::I32, Value::I32, Value::I32];
const QUERY_PARAMS: &[Value] = &[
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
    Value::I32,
];

/// What version 1 gives a module.
pub const IMPORTS_V1: &[Import] = &[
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
];

/// What version 2 gives a module: version 1's functions, `query` and the store's three.
pub const IMPORTS_V2: &[Import] = &[
    IMPORTS_V1[0],
    IMPORTS_V1[1],
    IMPORTS_V1[2],
    IMPORTS_V1[3],
    IMPORTS_V1[4],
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
];

/// The functions the game gives a module of API `version`: `None` for a version the game does not
/// know.
pub fn imports_of(version: u32) -> Option<&'static [Import]> {
    match version {
        1 => Some(IMPORTS_V1),
        2 => Some(IMPORTS_V2),
        _ => None,
    }
}

/// The import of that name in `version`'s list, if the module may have it.
pub fn import_named(version: u32, name: &str) -> Option<&'static Import> {
    imports_of(version)?.iter().find(|i| i.name == name)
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
/// module sets itself up and answers with the handlers it registers (an output block of
/// `tags::general::OUT_HANDLER` records). The game reads the output block's pointer and length (two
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
    fn version_one_imports_are_the_five_functions() {
        let names: alloc::vec::Vec<_> = IMPORTS_V1.iter().map(|i| i.name).collect();
        assert_eq!(names, ["read", "size", "log", "progress", "fail"]);
        assert_eq!(import_named(1, "read").unwrap().params.len(), 5);
        assert!(import_named(1, "clock_time_get").is_none());
        assert!(imports_of(0).is_none() && imports_of(3).is_none());
        assert!(SUPPORTED_VERSIONS.contains(&API_VERSION));
    }

    #[test]
    fn version_two_adds_query_and_the_store() {
        let one: alloc::vec::Vec<_> = IMPORTS_V1.iter().map(|i| i.name).collect();
        let two: alloc::vec::Vec<_> = IMPORTS_V2.iter().map(|i| i.name).collect();
        assert_eq!(two[..5], one[..]);
        assert_eq!(
            two[5..],
            ["query", "store_get", "store_put", "store_delete"]
        );
        assert_eq!(import_named(2, "query").unwrap().params.len(), 6);
        assert!(import_named(1, "query").is_none());
    }
}
