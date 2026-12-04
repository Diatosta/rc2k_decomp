//! The limits of the interface events: what a program may say in one call and what the game
//! answers it. The game's side counts and enforces every one; a program (which links this crate)
//! can read them to stay inside.

/// The most bytes of an id (`game:3`, `modid:name`, a car's or a rally's).
pub const MAX_ID_BYTES: usize = 80;
/// The most bytes of an entry's key (its id is `modid:key`).
pub const MAX_KEY_BYTES: usize = 48;
/// The most characters of a label (an entry, a button, a title).
pub const MAX_LABEL_CHARS: usize = 64;
/// The most characters of the reason a locked entry gives.
pub const MAX_REASON_CHARS: usize = 128;
/// The most characters of a message box's text.
pub const MAX_MESSAGE_CHARS: usize = 512;
/// The most bytes of a setting's or a HUD piece's name.
pub const MAX_NAME_BYTES: usize = 32;
/// The most handlers a program registers.
pub const MAX_REGISTRATIONS: usize = 256;

/// The most entries one `menu.entries` call adds, hides or replaces, each.
pub const MAX_ENTRIES_PER_CALL: usize = 64;
/// The most entries a place holds from one mod.
pub const MAX_ENTRIES_PER_PLACE: usize = 512;

/// The most widgets a page has.
pub const MAX_PAGE_WIDGETS: usize = 64;
/// The most list items of all a page's lists together.
pub const MAX_LIST_ITEMS: usize = 512;
/// The most bytes of text a page holds (its texts, labels and values together).
pub const MAX_PAGE_TEXT_BYTES: usize = 4096;
/// The most options a choice has.
pub const MAX_CHOICE_OPTIONS: usize = 64;

/// The most arguments (ids, numbers) a query takes, of each.
pub const MAX_QUERY_ARGS: usize = 8;
/// The most bytes a query's arguments are.
pub const MAX_QUERY_ARG_BYTES: usize = 1024;
/// The most queries one call makes, and the most bytes they return together.
pub const MAX_QUERIES_PER_CALL: u32 = 8;
pub const MAX_QUERY_BYTES_PER_CALL: usize = 256 << 10;
/// The most queries the start-up call makes, and the most bytes they return together.
pub const MAX_QUERIES_PER_INIT: u32 = 64;
pub const MAX_QUERY_BYTES_PER_INIT: usize = 4 << 20;

/// The most bytes a course builder's report text may be.
pub const MAX_COURSE_REPORT_BYTES: usize = 64 << 10;

/// The most bytes of a handler's output block (every interface event but the HUD's).
pub const MAX_INTERFACE_OUTPUT_BYTES: usize = 256 << 10;

/// The most bytes of a HUD call's output.
pub const MAX_HUD_OUTPUT_BYTES: usize = 16 << 10;
/// The most commands a draw list has.
pub const MAX_DRAW_COMMANDS: usize = 256;
/// The most vertices a view's draw list may cost (a rectangle is 4, text is 4 a glyph).
pub const MAX_VERTICES_PER_VIEW: u32 = 512;
/// The most points of a polygon.
pub const MIN_POLY_POINTS: usize = 3;
pub const MAX_POLY_POINTS: usize = 16;
/// How deep clips nest.
pub const MAX_CLIP_DEPTH: usize = 4;
/// The most characters of drawn text.
pub const MAX_DRAW_TEXT_CHARS: usize = 64;
/// The height of a line of drawn text, in HUD units: not less, not more.
pub const MIN_TEXT_SIZE: f32 = 6.0;
pub const MAX_TEXT_SIZE: f32 = 200.0;
/// The most pictures a program lists at its start, and the longest side of one.
pub const MAX_RESOURCES: usize = 32;
pub const MAX_PICTURE_SIDE: u32 = 1024;
/// A coordinate or size in a draw list is within this either way (HUD units).
pub const MAX_COORDINATE: f32 = 4096.0;
/// The steps a full turn of an arc is cut into (an arc's cost in vertices follows from it).
pub const ARC_STEPS_PER_TURN: u32 = 48;
/// The most frames a `Frames` validity may name, and the slowest rate a program may ask for.
pub const MAX_VALID_FRAMES: u32 = 3600;
pub const MAX_RATE_DIVISOR: u8 = 8;
/// A HUD call's instruction allowance.
pub const HUD_FUEL_PER_CALL: u64 = 400_000;

/// The most cars a HUD call is told about.
pub const MAX_HUD_CARS: usize = 8;
/// The damage gauges of a car, and the wheels.
pub const DAMAGE_GAUGES: usize = 51;
pub const WHEELS: usize = 4;
/// The most split times of a car in a record.
pub const MAX_SPLITS: usize = 64;

/// The most players a race has from one start, and the most opponents it may add.
pub const MAX_PLAYERS: usize = 4;
pub const MAX_OPPONENTS: usize = 7;
/// The most stages of a stage list, the most bytes of a course source's arguments, the most setup
/// items of a player.
pub const MAX_STAGE_LIST: usize = 32;
pub const MAX_SOURCE_ARGS_BYTES: usize = 4096;
pub const MAX_SETUP_ITEMS: usize = 16;
/// A modifier's outer bounds, in thousandths (1000 is the car as it is). A mode may narrow them.
pub const MODIFIER_NEUTRAL: u16 = 1000;
pub const MODIFIER_MIN: u16 = 250;
pub const MODIFIER_MAX: u16 = 4000;
/// A skill is 0 to this.
pub const MAX_SKILL: u8 = 100;
/// The most bytes of a records key.
pub const MAX_RECORDS_KEY_BYTES: usize = 64;

const _: () = {
    assert!(MAX_HUD_CARS <= 8);
    assert!(MAX_OPPONENTS < MAX_HUD_CARS);
    assert!(MAX_PLAYERS <= MAX_HUD_CARS);
    assert!(MODIFIER_MIN <= MODIFIER_NEUTRAL && MODIFIER_NEUTRAL <= MODIFIER_MAX);
};
