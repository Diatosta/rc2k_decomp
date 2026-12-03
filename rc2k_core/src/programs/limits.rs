//! The limits a program's run and result are held to. The game's side counts and enforces every
//! one; a program cannot ask for more. Sizes are bytes.

/// The most a course image in a program's result may be.
pub const MAX_COURSE_BYTES: usize = 64 << 20;
/// The most a result's report text may be.
pub const MAX_REPORT_BYTES: usize = 64 << 10;
/// The most a whole output block may be: the course, the report, and room for the tables (the banks,
/// sections and places, whose counts are bounded below).
pub const MAX_OUTPUT_BYTES: usize = MAX_COURSE_BYTES + MAX_REPORT_BYTES + (16 << 20);
/// The most an input block may be.
pub const MAX_INPUT_BYTES: usize = 1 << 20;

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
/// The most functions a module may define.
pub const MAX_FUNCTIONS: u32 = 100_000;

/// A run's instructions are counted in slices of this many; between slices the game checks the clock,
/// the player's cancel and the progress.
pub const FUEL_SLICE: u64 = 50_000_000;
/// A run that takes longer than this many seconds is stopped and refused.
pub const MAX_RUN_SECONDS: u64 = 120;

/// The most bytes one `read` call may copy.
pub const MAX_READ_BYTES: u64 = 64 << 20;
/// The most bytes all of a run's reads may copy.
pub const MAX_TOTAL_READ_BYTES: u64 = 512 << 20;
/// The most `read` and `size` calls a run may make.
pub const MAX_READ_CALLS: u32 = 4096;
/// The most log lines a run may write, and the most bytes of each.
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
