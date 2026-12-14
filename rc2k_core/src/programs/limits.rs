//! The limits a program's run and result are held to. The game's side counts and enforces every
//! one; a program cannot ask for more. Sizes are bytes.

/// The most a course image in a program's result may be.
pub const MAX_COURSE_BYTES: usize = 64 << 20;
/// The most a result's report text may be.
pub const MAX_REPORT_BYTES: usize = rc2k_program::limits::MAX_COURSE_REPORT_BYTES;
/// The most a whole output block may be: the course, the report, and room for the tables (the banks,
/// sections and places, whose counts are bounded below).
pub const MAX_OUTPUT_BYTES: usize = MAX_COURSE_BYTES + MAX_REPORT_BYTES + (16 << 20);
/// The most an input block may be.
pub const MAX_INPUT_BYTES: usize = 1 << 20;
/// The most the input of the editor's second phase may be: it holds the first phase's whole output.
pub const MAX_EDITOR_INPUT_BYTES: usize = MAX_INPUT_BYTES + MAX_OUTPUT_BYTES;

/// The most banks (a texture table with its preferences and sky) a result lists.
pub const MOST_BANKS: usize = 64;
/// The most sections a result lists.
pub const MOST_SECTIONS: usize = 4096;
/// The most timed places a result lists.
pub const MOST_PLACES: usize = 256;

/// The module's linear memory may declare up to this much.
pub const MAX_DECLARED_MEMORY: u64 = 1 << 30;
/// The memory a run may actually take (`memory.grow` past it fails for the module).
pub const MAX_MEMORY: u64 = 768 << 20;
/// The most elements a module's tables may have.
pub const MAX_TABLE_ELEMENTS: u32 = 10_000;
/// The largest module the game loads.
pub const MAX_MODULE_BYTES: usize = 64 << 20;
/// The most functions a module may define (the interpreter's strict set of limits holds the module's
/// other counts: globals, tables, segments, parameters).
pub const MAX_FUNCTIONS: u32 = 10_000;
/// The most memories a module may have.
pub const MAX_MEMORIES: usize = 1;
/// The most tables a module may have.
pub const MAX_TABLES: usize = 4;
/// How deep a module's calls may nest before the call stops: a runaway recursion traps.
pub const MAX_CALL_DEPTH: usize = 4096;
/// The most bytes the module's value stack may take.
pub const MAX_VALUE_STACK_BYTES: usize = 8 << 20;

/// The most instructions one call (`rc2k_init` or `rc2k_call`) may run: the interpreter runs about five
/// thousand million a second here, so this is past the time limit and the clock is the limit that is
/// met first; the count is what keeps a call the same on every machine. The longest build of a
/// long rally of joined stages measured (Great Britain, 6 stages, 22 600 checkpoints) runs 191 thousand million.
pub const MAX_FUEL_PER_CALL: u64 = 2_000_000_000_000;

/// A call's instructions are counted in slices of this many; between slices the game checks the
/// clock and the player's cancel.
pub const FUEL_SLICE: u64 = 50_000_000;
/// A call that takes longer than this many seconds is stopped and refused.
pub const MAX_CALL_SECONDS: u64 = 300;

/// The largest game file the host loads whole to answer reads of it.
pub const MAX_FILE_BYTES: u64 = 256 << 20;
/// The most bytes of files the host keeps between reads (the module's repeated reads of one file
/// are cheap); past it the host forgets them all.
pub const MAX_HELD_FILE_BYTES: u64 = 256 << 20;
/// The most bytes one `read` call may copy.
pub const MAX_READ_BYTES: u64 = 64 << 20;
/// The most bytes all of one call's reads may copy.
pub const MAX_TOTAL_READ_BYTES: u64 = 512 << 20;
/// The most `read` and `size` calls one call of the module may make.
pub const MAX_READ_CALLS: u32 = 4096;
/// The most log lines one call may write, and the most bytes of each.
pub const MAX_LOG_LINES: u32 = 1000;
pub const MAX_LOG_LINE_BYTES: usize = 512;

/// The longest game path a program may name.
pub const MAX_PATH_BYTES: usize = 260;

/// The most builds the cache keeps, and the most bytes they may take together.
pub const MAX_CACHED_BUILDS: usize = 8;
pub const MAX_CACHE_BYTES: u64 = 1 << 30;

const _: () = {
    assert!(MAX_MEMORY <= MAX_DECLARED_MEMORY);
    assert!(MAX_READ_BYTES <= MAX_TOTAL_READ_BYTES);
    assert!(MAX_COURSE_BYTES < MAX_OUTPUT_BYTES);
};
