//! The limits a program's run and result are held to. The game's side counts and enforces every
//! one; a program cannot ask for more. Sizes are bytes. Those a program's author meets are
//! `rc2k_program::limits`' and named here as the game's code names them; the rest are the game's
//! own (the cache, the input it makes, how often it looks at the clock).

/// The most a course image in a program's result may be.
pub const MAX_COURSE_BYTES: usize = rc2k_program::limits::MAX_COURSE_BYTES;
/// The most a result's report text may be.
pub const MAX_REPORT_BYTES: usize = rc2k_program::limits::MAX_COURSE_REPORT_BYTES;
/// The most a whole output block may be: the course, the report, and room for the tables (the banks,
/// sections and places, whose counts are bounded below).
pub const MAX_OUTPUT_BYTES: usize = rc2k_program::limits::MAX_BUILDER_OUTPUT_BYTES;
/// The most an input block may be.
pub const MAX_INPUT_BYTES: usize = 1 << 20;
/// The most the input of the editor's second phase may be: it holds the first phase's whole output.
pub const MAX_EDITOR_INPUT_BYTES: usize = MAX_INPUT_BYTES + MAX_OUTPUT_BYTES;

/// The most banks (a texture table with its preferences and sky) a result lists.
pub const MOST_BANKS: usize = rc2k_program::limits::MAX_COURSE_BANKS;
/// The most sections a result lists: what a race takes, so a course is refused for its count when
/// it is read and not when its race is set up.
pub const MOST_SECTIONS: usize = rc2k_program::limits::MAX_COURSE_SECTIONS;
const _: () = assert!(MOST_SECTIONS == crate::race::sections::MOST_SECTIONS);
/// The most timed places a result lists.
pub const MOST_PLACES: usize = rc2k_program::limits::MAX_COURSE_LINES;

/// The module's linear memory may declare up to this much.
pub const MAX_DECLARED_MEMORY: u64 = rc2k_program::limits::MAX_DECLARED_MEMORY;
/// The memory a run may actually take (`memory.grow` past it fails for the module).
pub const MAX_MEMORY: u64 = rc2k_program::limits::BUILDER_MEMORY_BYTES;
/// The most elements a module's tables may have.
pub const MAX_TABLE_ELEMENTS: u32 = rc2k_program::limits::MAX_TABLE_ELEMENTS;
/// The largest module the game loads.
pub const MAX_MODULE_BYTES: usize = rc2k_program::limits::MAX_MODULE_BYTES;
/// The most functions a module may define (the interpreter's strict set of limits holds the module's
/// other counts: globals, tables, segments, parameters).
pub const MAX_FUNCTIONS: u32 = rc2k_program::limits::MAX_FUNCTIONS;
/// The most memories a module may have.
pub const MAX_MEMORIES: usize = rc2k_program::limits::MAX_MEMORIES;
/// The most tables a module may have.
pub const MAX_TABLES: usize = rc2k_program::limits::MAX_TABLES;
/// How deep a module's calls may nest before the call stops: a runaway recursion traps.
pub const MAX_CALL_DEPTH: usize = rc2k_program::limits::MAX_CALL_DEPTH;
/// The most bytes the module's value stack may take.
pub const MAX_VALUE_STACK_BYTES: usize = rc2k_program::limits::MAX_VALUE_STACK_BYTES;

/// The most instructions one call (`rc2k_init` or `rc2k_call`) may run: the interpreter runs about five
/// thousand million a second here, so this is past the time limit and the time is the limit that is
/// met first; the count is what keeps a call the same on every machine. The longest build of a
/// long rally of joined stages measured (Great Britain, 6 stages, 22 600 checkpoints) runs 191 thousand million.
pub const MAX_FUEL_PER_CALL: u64 = rc2k_program::limits::BUILDER_FUEL;

/// A call's instructions are counted in slices of this many; between slices the game checks the
/// call's time and the player's cancel.
pub const FUEL_SLICE: u64 = 50_000_000;
/// A call that runs longer than this many seconds of processor time is stopped and refused.
pub const MAX_CALL_SECONDS: u64 = rc2k_program::limits::BUILDER_SECONDS;

/// The largest game file the host loads whole to answer reads of it.
pub const MAX_FILE_BYTES: u64 = rc2k_program::limits::MAX_FILE_BYTES;
/// The most bytes of files the host keeps between reads (the module's repeated reads of one file
/// are cheap); past it the host forgets them all.
pub const MAX_HELD_FILE_BYTES: u64 = 256 << 20;
/// The most bytes one `read` call may copy.
pub const MAX_READ_BYTES: u64 = rc2k_program::limits::MAX_READ_BYTES;
/// The most bytes all of one call's reads may copy.
pub const MAX_TOTAL_READ_BYTES: u64 = rc2k_program::limits::MAX_TOTAL_READ_BYTES;
/// The most `read` and `size` calls one call of the module may make.
pub const MAX_READ_CALLS: u32 = rc2k_program::limits::MAX_READ_CALLS;
/// The most log lines one call may write, and the most bytes of each.
pub const MAX_LOG_LINES: u32 = rc2k_program::limits::MAX_LOG_LINES;
pub const MAX_LOG_LINE_BYTES: usize = rc2k_program::limits::MAX_LOG_LINE_BYTES;

/// The longest game path a program may name.
pub const MAX_PATH_BYTES: usize = rc2k_program::limits::MAX_PATH_BYTES;

const _: () = {
    assert!(MAX_MEMORY <= MAX_DECLARED_MEMORY);
    assert!(MAX_READ_BYTES <= MAX_TOTAL_READ_BYTES);
    assert!(MAX_COURSE_BYTES < MAX_OUTPUT_BYTES);
};
