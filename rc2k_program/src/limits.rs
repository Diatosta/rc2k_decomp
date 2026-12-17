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

/// The most characters of a saved game's or a replay's name (the game's slot names are 32 bytes
/// with their end).
pub const MAX_SLOT_NAME_CHARS: usize = 31;
/// The most handlers a program registers.
pub const MAX_REGISTRATIONS: usize = 256;

/// The most entries one `menu.entries` call adds.
pub const MAX_ENTRIES_PER_CALL: usize = 64;
/// The most documents of drives a menu call is given (a rally of drives has two for each of its
/// six drives).
pub const MAX_DRIVE_DOCUMENTS: usize = 512;

/// The most widgets a page has.
pub const MAX_PAGE_WIDGETS: usize = 64;
/// The most list items of all a page's lists together.
pub const MAX_LIST_ITEMS: usize = 512;
/// The most bytes of text a page holds (its texts, labels and values together).
pub const MAX_PAGE_TEXT_BYTES: usize = 4096;
/// The most options a choice has.
pub const MAX_CHOICE_OPTIONS: usize = 64;
/// The most pages of a program open at once (each `OpenPage` puts one on, `ClosePage` takes the
/// top one off; opening a page that is already open goes back to it).
pub const MAX_OPEN_PAGES: usize = 16;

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

/// The memory an interface program's instance may grow to.
pub const INTERFACE_MEMORY_BYTES: u64 = 64 << 20;
/// The start-up call's allowance (`rc2k_init`, once per instance): instructions and milliseconds.
pub const INIT_FUEL: u64 = 200_000_000;
pub const INIT_MILLIS: u32 = 5000;
/// A call's allowance for every interface event but the HUD's (a menu, a page, a race's news):
/// instructions and milliseconds. The call comes at the player's moment, so it may take a little
/// longer than a frame.
pub const INTERFACE_FUEL_PER_CALL: u64 = 20_000_000;
pub const INTERFACE_MILLIS_PER_CALL: u32 = 500;

/// The most keys the mod's own store holds, and the most bytes of a key.
pub const MAX_STORE_KEYS: usize = 256;
pub const MAX_STORE_KEY_BYTES: usize = 64;
/// The most bytes of one value of the store, and of all its keys and values together.
pub const MAX_STORE_VALUE_BYTES: usize = 16 << 10;
pub const MAX_STORE_TOTAL_BYTES: usize = 64 << 10;
/// The most writes (puts and deletes) one call makes to the store.
pub const MAX_STORE_WRITES_PER_CALL: u32 = 64;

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
/// A coordinate or size in a draw list is within this either way (HUD units).
pub const MAX_COORDINATE: f32 = 4096.0;
/// The steps a full turn of an arc is cut into (an arc's cost in vertices follows from it).
pub const ARC_STEPS_PER_TURN: u32 = 48;
/// The most frames a `Frames` validity may name, and the slowest rate a program may ask for.
pub const MAX_VALID_FRAMES: u32 = 3600;
pub const MAX_RATE_DIVISOR: u8 = 8;
/// A HUD call's allowance: instructions and milliseconds. The instructions are what a frame can
/// afford; the clock is far past what they take, so a slow machine is not stopped for being slow
/// but a stalled call is.
pub const HUD_FUEL_PER_CALL: u64 = 400_000;
pub const HUD_MILLIS_PER_CALL: u32 = 100;
/// The instructions a mod's HUD calls may run beyond [`HUD_FUEL_PER_CALL`], kept as a reserve.
///
/// Each HUD call of a program may run [`HUD_FUEL_PER_CALL`] instructions and, on top, what the
/// program's reserve holds. The reserve is full when the program starts; a call that runs
/// longer than [`HUD_FUEL_PER_CALL`] takes the rest from it, and a call that runs shorter puts
/// back what it left (never above this). So a piece may do a larger job once in a while
/// (painting a dial for the car when the car changes) while its calls average no more than
/// [`HUD_FUEL_PER_CALL`]. A call that needs more than the allowance and the reserve together is
/// a call that ran too long.
pub const HUD_FUEL_RESERVE: u64 = 8_000_000;
/// The fonts of the game a drawn text may name ([`Font::Game`](crate::draw::Font::Game)): the
/// numbers 0 to this less one.
pub const GAME_FONTS: u8 = 2;

/// The most pixels along a side of a picture a HUD drawing uses: a PNG of the mod, or a picture
/// the program made.
pub const MAX_PICTURE_SIDE: u32 = 1024;
/// The most bytes of a PNG file a HUD drawing names.
pub const MAX_PICTURE_FILE_BYTES: u64 = 4 << 20;
/// The most different PNG files the HUD drawings of one mod name while its program runs.
pub const MAX_PICTURE_FILES: usize = 16;
/// The most pictures a program holds at once of those it made
/// ([`guest::make_picture`](crate::guest::make_picture)). A dropped picture no longer counts.
pub const MAX_PICTURES_HELD: usize = 32;
/// The most bytes of pixels (four a pixel) of the pictures a program holds at once of those it
/// made. A dropped picture no longer counts.
pub const MAX_PICTURE_BYTES_HELD: usize = 16 << 20;
/// The most bytes of new pixels of a mod's made pictures the game brings to the screen's
/// memory in one frame; a picture past it waits for the next frame (the first of a frame always
/// goes, however large).
pub const MAX_PICTURE_UPLOAD_BYTES_PER_FRAME: usize = 1 << 20;
/// The most bytes of a font file a drawing names ([`Font::File`](crate::draw::Font::File)).
pub const MAX_FONT_FILE_BYTES: u64 = 2 << 20;
/// The most different font files the drawings and the text pictures of one mod name while its
/// program runs.
pub const MAX_FONT_FILES: usize = 4;
/// The tallest line [`guest::text_pixels`](crate::guest::text_pixels) makes, in pixels, and the
/// shortest.
pub const MAX_TEXT_PIXELS_HEIGHT: u32 = 256;
pub const MIN_TEXT_PIXELS_HEIGHT: u32 = 4;
/// The most points of the route a HUD call is told of ([`RaceMap::route`](crate::hud::RaceMap::route)).
pub const MAX_MAP_ROUTE_POINTS: usize = 512;
/// The most pace notes a HUD call is told of for a car.
pub const MAX_PACE_NOTES: usize = 4;
/// The most characters of the game's message a HUD call is told of for a car.
pub const MAX_HUD_MESSAGE_CHARS: usize = 128;

/// The most cars a HUD call is told about.
pub const MAX_HUD_CARS: usize = 8;
/// The damage gauges of a car, and the wheels.
pub const DAMAGE_GAUGES: usize = 51;
/// The parts of a car the service repairs one by one: engine, body, exhaust, electrics, turbo,
/// lights, cooling, steering, clutch, suspension, differential, brakes, gearbox, tyres.
pub const SERVICE_PARTS: usize = 14;
pub const WHEELS: usize = 4;
/// The most split times of a car in a record.
pub const MAX_SPLITS: usize = 64;

/// The most timed places of a course a call is told of, and the most places of one car's record.
pub const MAX_COURSE_PLACES: usize = 256;
/// The debug window's section: the most buttons and marks, and the longest title and label.
pub const MAX_DEBUG_BUTTONS: usize = 128;
pub const MAX_DEBUG_MARKS: usize = 128;
pub const MAX_DEBUG_TITLE_BYTES: usize = 32;
pub const MAX_DEBUG_LABEL_BYTES: usize = 40;

/// The most players a race has from one start, and the most opponents it may add.
pub const MAX_PLAYERS: usize = 4;
pub const MAX_OPPONENTS: usize = 7;
/// The most stages of a stage list, the most bytes of a course source's arguments, the most setup
/// items of a player.
pub const MAX_STAGE_LIST: usize = 32;
pub const MAX_SOURCE_ARGS_BYTES: usize = 4096;
pub const MAX_SETUP_ITEMS: usize = 16;
/// A modifier's bounds, in thousandths (1000 is the car as it is): every figure a modifier can
/// hold, from none of the car's figure to about 65 times it. The game's physics was measured
/// sound (finite, no panic, replays identical) over the whole span; how wild a race gets is the
/// program's to choose (see the wiki's modifier table).
pub const MODIFIER_NEUTRAL: u16 = 1000;
pub const MODIFIER_MIN: u16 = u16::MIN;
pub const MODIFIER_MAX: u16 = u16::MAX;
/// A skill is 0 to this.
pub const MAX_SKILL: u8 = 100;
/// The car choice screen a program opens (`PickCar`): the most cars, and the most characters of a car's
/// note, of the reason a car cannot be taken, and of the title.
pub const MAX_PICKER_CARS: usize = 64;
pub const MAX_PICKER_NOTE_CHARS: usize = 18;
pub const MAX_PICKER_REASON_CHARS: usize = 48;
pub const MAX_PICKER_TITLE_CHARS: usize = 40;
/// The most bytes of a records key.
pub const MAX_RECORDS_KEY_BYTES: usize = 64;

// ---- The editor extensions (`editor`): what a mod's editor mode registers, returns and keeps. ----

/// The most bytes of a mode's help text.
pub const MAX_EDITOR_HELP_BYTES: usize = 1024;
/// The most characters of a tool's hint.
pub const MAX_EDITOR_HINT_CHARS: usize = 128;
/// The most documents, entry kinds, tools, commands, panel sections, overlays a mode has, and the
/// most modes a program registers.
pub const MAX_EDITOR_MODES: usize = 4;
pub const MAX_EDITOR_DOCUMENTS: usize = 4;
pub const MAX_EDITOR_KINDS: usize = 64;
pub const MAX_EDITOR_TOOLS: usize = 16;
pub const MAX_EDITOR_COMMANDS: usize = 32;
pub const MAX_EDITOR_PANELS: usize = 8;
pub const MAX_EDITOR_OVERLAYS: usize = 8;
/// The most fields an entry kind has, and the most options of an enum field.
pub const MAX_EDITOR_FIELDS: usize = 32;
pub const MAX_EDITOR_ENUM_OPTIONS: usize = 64;
/// The most characters of a text field.
pub const MAX_EDITOR_TEXT_FIELD_CHARS: u16 = 256;
/// The most decimals a metres field shows.
pub const MAX_EDITOR_DECIMALS: u8 = 3;
/// The most items of a popup menu.
pub const MAX_EDITOR_POPUP_ITEMS: usize = 16;
/// The most bytes of a document's file, of a file name template.
pub const MAX_EDITOR_DOCUMENT_BYTES: u32 = 1 << 20;
pub const MAX_EDITOR_TEMPLATE_BYTES: usize = 96;
/// The most bytes of a target key (`{target}` of a file name template).
pub const MAX_EDITOR_TARGET_BYTES: usize = 48;

/// The most entries a document has, the most bytes of one entry's payload and of all of them.
pub const MAX_DOCUMENT_ENTRIES: usize = 8192;
pub const MAX_ENTRY_PAYLOAD_BYTES: usize = 4096;
pub const MAX_DOCUMENT_BYTES: usize = 4 << 20;
/// The steps of a document's history and the bytes they may keep together.
pub const MAX_DOCUMENT_HISTORY: usize = 200;
pub const MAX_DOCUMENT_HISTORY_BYTES: usize = 8 << 20;

/// The most ops of one call (a group counts its ops), and the most bytes of one group's.
pub const MAX_EDITOR_OPS: usize = 256;
pub const MAX_EDITOR_GROUP_BYTES: usize = 1 << 20;
/// The most characters of a status line, the most faces / places / entries one select op names.
pub const MAX_EDITOR_STATUS_CHARS: usize = 128;
pub const MAX_EDITOR_SELECTION: usize = 8192;
/// A place's coordinates are within this either way, as the course holds them (16.16 numbers: 16 384
/// metres, a quarter of what the course's numbers reach, so sums of two stay inside them).
pub const MAX_EDITOR_COORDINATE: i32 = 1 << 30;

/// The most bytes of the output of one editor call.
pub const MAX_EDITOR_OUTPUT_BYTES: usize = 256 << 10;
/// A call's allowance: instructions and milliseconds, by what the call is.
pub const EDITOR_FUEL_UI: u64 = 100_000_000;
pub const EDITOR_MILLIS_UI: u32 = 1000;
pub const EDITOR_FUEL_OVERLAY: u64 = 40_000_000;
pub const EDITOR_MILLIS_OVERLAY: u32 = 20;
pub const EDITOR_FUEL_CODEC: u64 = 400_000_000;
pub const EDITOR_MILLIS_CODEC: u32 = 2000;
/// The most queries and bytes of answers one editor call may have (the allowance starts again with
/// every call; there is none over a whole session).
pub const MAX_EDITOR_QUERIES_PER_CALL: u32 = 64;
pub const MAX_EDITOR_QUERY_BYTES_PER_CALL: usize = 1 << 20;
/// A handler that fails this many of its last `EDITOR_FAILURE_WINDOW` calls is switched off.
pub const EDITOR_FAILURES_TO_STOP: u32 = 3;
pub const EDITOR_FAILURE_WINDOW: u32 = 20;

/// The most faces and points one query of the editor's course returns.
pub const MAX_EDITOR_QUERY_FACES: usize = 2048;
pub const MAX_EDITOR_QUERY_POINTS: usize = 4096;
/// The most hits of an `EditorPick` answer.
pub const MAX_EDITOR_PICK_HITS: usize = 16;
/// The most gap stretches one `EditorGaps` answer has, and the widest circle (metres) it looks in.
pub const MAX_EDITOR_QUERY_GAPS: usize = 4096;
pub const MAX_EDITOR_GAP_RADIUS_MM: i64 = 200_000;
/// The most entries one `EditorDocument` answer has (a document is read in chunks).
pub const MAX_EDITOR_QUERY_ENTRIES: usize = 512;
/// The most sources (labels of where faces come from) the course names: the builder's own, a course
/// of the most stages a rally file gives (64), and the faces an editor entry adds.
pub const MAX_EDITOR_SOURCES: usize = 66;

// ---- The editor's world overlays (`editor::overlay3`). ----

/// The most commands (an `Origin` counts), the most vertices (a line 2, a polygon its corners, a
/// marker or a label 1) and the most corners of a polygon one overlay's drawing has.
pub const MAX_OVERLAY_COMMANDS: usize = 2048;
pub const MAX_OVERLAY_VERTICES: usize = 16_000;
pub const MAX_OVERLAY_POLY_POINTS: usize = 16;
/// The most characters of a label.
pub const MAX_OVERLAY_LABEL_CHARS: usize = 64;
/// A line's width and a marker's size, in pixels, are within these.
pub const MAX_OVERLAY_LINE_PX: u8 = 8;
pub const MAX_OVERLAY_MARKER_PX: u8 = 32;
/// A drawn place's coordinates, and an origin's, are within this either way, in metres (the
/// course's own range: its 16.16 numbers run to 32 768 m).
pub const MAX_OVERLAY_METRES: f64 = 32_768.0;

// ---- Every program: the module the game loads, and what each call may read and write. ----

/// The most bytes of a program's module (its `.wasm` file). A mod with a larger program is
/// refused, and the Mods page says why.
pub const MAX_MODULE_BYTES: usize = 64 << 20;
/// The most functions a module may define. A module with more is not started.
pub const MAX_FUNCTIONS: u32 = 10_000;
/// The most memories a module may have. A module with more is not started.
pub const MAX_MEMORIES: usize = 1;
/// The most tables a module may have. A module with more is not started.
pub const MAX_TABLES: usize = 4;
/// The most elements of a module's tables. A module whose tables start with more is not started,
/// and a table does not grow past it (`table.grow` answers -1).
pub const MAX_TABLE_ELEMENTS: u32 = 10_000;
/// The most bytes of memory a module may declare as its maximum (1 GiB). A module that declares
/// more is not started. What it may really use is less: [`BUILDER_MEMORY_BYTES`]
/// for a course builder, [`INTERFACE_MEMORY_BYTES`] for an interface program.
pub const MAX_DECLARED_MEMORY: u64 = 1 << 30;
/// How deep a program's calls may nest. A call deeper than this (a recursion that does not end)
/// traps, and the program's call fails.
pub const MAX_CALL_DEPTH: usize = 4096;
/// The most bytes the program's value stack may take. A call that needs more traps, and the
/// program's call fails.
pub const MAX_VALUE_STACK_BYTES: usize = 8 << 20;

/// The most bytes of a game path a program names (to read a file, ask its size, read a
/// picture). A longer path is answered [`Error::BadPath`](crate::error::Error::BadPath).
pub const MAX_PATH_BYTES: usize = 260;
/// The most bytes of a game file a program may read: a larger file is answered
/// [`Error::TooBig`](crate::error::Error::TooBig), whatever part of it is asked for.
pub const MAX_FILE_BYTES: u64 = 256 << 20;
/// The most bytes one read copies ([`guest::read_at`](crate::guest::read_at)): a read into
/// more room than this is answered [`Error::TooBig`](crate::error::Error::TooBig).
pub const MAX_READ_BYTES: u64 = 64 << 20;
/// The most bytes all the reads of one call copy together. The read that would pass it is
/// answered [`Error::TooBig`](crate::error::Error::TooBig).
pub const MAX_TOTAL_READ_BYTES: u64 = 512 << 20;
/// The most reads and size questions one call makes together
/// ([`guest::read_at`](crate::guest::read_at), [`guest::size`](crate::guest::size); a
/// [`guest::read_file`](crate::guest::read_file) is one of each). The next is answered
/// [`Error::QuotaUsed`](crate::error::Error::QuotaUsed).
pub const MAX_READ_CALLS: u32 = 4096;
/// The most lines one call writes to the game's log ([`guest::log`](crate::guest::log)). The
/// lines past it are dropped.
pub const MAX_LOG_LINES: u32 = 1000;
/// The most bytes of a line of the log, and of the reason a failed call gives: a longer one is
/// cut (at a whole character).
pub const MAX_LOG_LINE_BYTES: usize = 512;

// ---- A course builder (`Kind::CourseBuilder`): its call and the course it makes. ----

/// The memory a course builder's instance may grow to (768 MiB). The memory does not grow past
/// it (`memory.grow` answers -1): a Rust program then stops with an allocation failure, and the
/// build fails ([`Event::CourseBuild`](crate::event::Event::CourseBuild) says what the player
/// sees).
pub const BUILDER_MEMORY_BYTES: u64 = 768 << 20;
/// The most instructions a course builder's call runs. Past it the build is stopped and fails.
/// The clock ([`BUILDER_SECONDS`]) is met long before it on any machine;
/// the count keeps a build the same everywhere.
pub const BUILDER_FUEL: u64 = 2_000_000_000_000;
/// The most seconds a course builder's call may take. Past it the build is stopped and fails.
/// The player may cancel it before then.
pub const BUILDER_SECONDS: u64 = 300;
/// The most bytes of the course file of a course ([`Course::course_file`](crate::builder::Course::course_file)).
/// A larger one refuses the course.
pub const MAX_COURSE_BYTES: usize = 64 << 20;
/// The most bytes of the whole answer of a course builder: the course file, the report and the
/// rest of the course's parts. A larger answer refuses the course.
pub const MAX_BUILDER_OUTPUT_BYTES: usize = MAX_COURSE_BYTES + MAX_COURSE_REPORT_BYTES + (16 << 20);
/// The most banks of a course ([`Course::banks`](crate::builder::Course::banks)); a course has at
/// least one. More, or none, refuses the course.
pub const MAX_COURSE_BANKS: usize = 64;
/// The most sections of a course ([`Course::sections`](crate::builder::Course::sections)). More
/// refuses the course.
pub const MAX_COURSE_SECTIONS: usize = 4096;
/// The most timed lines of a course ([`Course::lines`](crate::builder::Course::lines)): the start,
/// the splits and the finish. More refuses the course.
pub const MAX_COURSE_LINES: usize = 256;

// ---- Pages and menus: the numbers the game holds a page, a picker and a menu's pictures to. ----

/// The rows a screen of a page shows. A page of more rows has several screens, turned by a
/// button of the page.
pub const PAGE_ROWS_PER_SCREEN: usize = 10;
/// The fewest rows of a page's body a screen shows beside the page's header (the widgets before
/// a [`Widget::Divider`](crate::page::Widget::Divider)). A header longer than
/// `PAGE_ROWS_PER_SCREEN - MIN_PAGE_BODY_ROWS` rows is not kept on every screen: it scrolls with
/// the body.
pub const MIN_PAGE_BODY_ROWS: usize = 3;
/// The most bytes of a PNG file a page or a menu entry shows (8 MiB). A larger file stops the
/// program when the page or the menu is opened.
pub const MAX_MENU_PICTURE_FILE_BYTES: u64 = 8 << 20;
/// The most pixels along a side of a picture a page or a menu entry shows. A larger picture
/// stops the program when the page or the menu is opened.
pub const MAX_MENU_PICTURE_SIDE: u32 = 2048;
/// The place of the first stage of the mods, as the game numbers stages: the game's own stages
/// are numbered by their course numbers (below this), the mods' stages from this up, in the
/// order of the mods in force.
pub const FIRST_MOD_STAGE_PLACE: u32 = 1000;
/// The most stage places a picture of a page may name past [`FIRST_MOD_STAGE_PLACE`]: a mod's
/// stage is `FIRST_MOD_STAGE_PLACE` to `FIRST_MOD_STAGE_PLACE + MOD_STAGE_PLACES - 1`.
pub const MOD_STAGE_PLACES: u32 = 10_000;
/// The most characters of a `text:<key>` a car choice screen's title, note or reason may be (the
/// key's own length; the words it becomes are cut to fit their place).
pub const MAX_PICKER_TEXT_KEY_CHARS: usize = 64;

const _: () = {
    assert!(MAX_HUD_CARS <= 8);
    assert!(MAX_OPPONENTS < MAX_HUD_CARS);
    assert!(MAX_PLAYERS <= MAX_HUD_CARS);
    assert!(MAX_ENTRY_PAYLOAD_BYTES * MAX_DOCUMENT_ENTRIES >= MAX_DOCUMENT_BYTES);
    assert!(MAX_EDITOR_GROUP_BYTES <= MAX_DOCUMENT_HISTORY_BYTES);
    assert!(MAX_EDITOR_OPS <= MAX_DOCUMENT_ENTRIES);
    assert!(HUD_FUEL_PER_CALL < INTERFACE_FUEL_PER_CALL);
    assert!(INTERFACE_FUEL_PER_CALL < INIT_FUEL);
    assert!(MAX_STORE_VALUE_BYTES <= MAX_STORE_TOTAL_BYTES);
    assert!(BUILDER_MEMORY_BYTES <= MAX_DECLARED_MEMORY);
    assert!(INTERFACE_MEMORY_BYTES <= MAX_DECLARED_MEMORY);
    assert!(MAX_READ_BYTES <= MAX_TOTAL_READ_BYTES);
    assert!(MAX_COURSE_BYTES < MAX_BUILDER_OUTPUT_BYTES);
    assert!(MIN_PAGE_BODY_ROWS < PAGE_ROWS_PER_SCREEN);
};
