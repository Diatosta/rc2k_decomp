//! The records of each kind's input and output blocks, by tag.
//!
//! Tags are `0xKKNN`: the kind's code in the high byte, the record's number in the low. Inputs
//! have numbers below 0x80, outputs 0x80 and up. A record's contents are fields (`block::Fields`)
//! in the order given here. This is the first version of the course builder's records: a later
//! version of the kind adds records, it does not change these.

/// The records every program has, whatever its handlers.
#[doc(hidden)]
pub mod general {
    /// Output of `rc2k_init`, once per handler the program registers: `u32` the handler's number
    /// (a `Kind`'s code: the handler of that job).
    pub const OUT_HANDLER: u16 = 0x0081;
}

/// The course builder's records (`Kind::CourseBuilder`).
pub mod course_builder {
    /// Input, once: `u32` the build revision the game asks for (a program that was written for an
    /// older one may refuse).
    pub const IN_REVISION: u16 = 0x0101;
    /// Input, once per stage of the course in its order: `u32` place (the game's course number; for
    /// a stage of a mod, the game's stage it is driven as), `u8` direction (0 forwards, 1
    /// backwards), and for a stage of a mod after them `u8` the length of the stage's folder name
    /// and the name (the stage is the files `stages/<name>/...`).
    pub const IN_STAGE: u16 = 0x0102;
    /// Input, once per setting the program asked for: `u8` name length, the name (text), `u8`
    /// kind (see `SETTING_*`), `i64` value (a bool is 0 or 1, a choice its number).
    pub const IN_SETTING: u16 = 0x0103;
    /// Input, optional, once: the editor opened the course on a target. The target's key (text of
    /// `a-z 0-9 _ -`).
    pub const IN_TARGET: u16 = 0x0104;
    /// Input, once when `IN_TARGET` is: the handler the mode registered for this build (`u32`).
    pub const IN_HANDLER: u16 = 0x0105;
    /// Input, optional, once: the second phase. The first phase's output block as it was given;
    /// the program applies the after-build entries to its course and answers with a full result
    /// whose faces and points keep the first phase's numbers.
    pub const IN_EDIT_BASE: u16 = 0x0106;
    /// Input, once per entry of the mode's document, in its order: `u8` phase (0 before the build, 1
    /// after it), `u16` kind, `u32` the entry's number, then the payload up to the record's end.
    /// The first phase is given the before-build entries, the second the after-build ones.
    pub const IN_ENTRY: u16 = 0x0107;
    /// Input, optional, once, with `IN_EDIT_BASE`: the second phase is a race's (the course is
    /// made for the loader, as a build with the entries in it is) and not the editor's (whose faces
    /// keep the first phase's numbers). Empty.
    pub const IN_EDIT_PACK: u16 = 0x0108;
    /// Input, optional, once, in a race's input (no `IN_TARGET`): the game asks which document
    /// the build reads and what it holds, to build the course in the editor's two phases. The
    /// program answers with `OUT_PLAN_TARGET` and either `OUT_PLAN_ENTRY` records (a document it
    /// reads itself) or `OUT_PLAN_MODE_DOCUMENTS` (the game reads the documents of the mod's modes);
    /// a program that does not know it answers with the whole course. Empty.
    pub const IN_RACE_PLAN: u16 = 0x0109;
    /// Input, optional, once, in a race's input (no `IN_TARGET`): the key of the document (text of
    /// `a-z 0-9 _ -`) the rally keeps this drive's hand work in, when the drive has one. A build
    /// told none has no document.
    pub const IN_DOCUMENT: u16 = 0x010A;

    /// An `IN_SETTING`'s kinds.
    pub const SETTING_BOOL: u8 = 0;
    pub const SETTING_INT: u8 = 1;
    pub const SETTING_CHOICE: u8 = 2;

    /// Output, once: the course (a course file, plain or extended).
    pub const OUT_COURSE: u16 = 0x0181;
    /// Output, once per bank, in the bank's number: `u32` sky slot, then the stage preferences
    /// (their exact size).
    pub const OUT_BANK: u16 = 0x0182;
    /// Output, once: the sections, `u32` count then per section three `u32`: first checkpoint,
    /// last checkpoint, bank.
    pub const OUT_SECTIONS: u16 = 0x0183;
    /// Output, once: the timed places, `u32` count then per place `u8` role (see `ROLE_*`) and `u32`
    /// checkpoint.
    pub const OUT_PLACES: u16 = 0x0184;
    /// Output, once: the report's text (UTF-8, lines ended by a newline).
    pub const OUT_REPORT: u16 = 0x0185;
    /// Output, optional, once: the preferences the race loads (their exact size).
    pub const OUT_PREFS: u16 = 0x0186;
    /// Output, optional, once: the course's one texture table (`built::TextureEntry`s).
    pub const OUT_TEXTURES: u16 = 0x0187;
    /// Output, optional, once: the kinds of the object slots beyond the stage table's.
    pub const OUT_SLOTS: u16 = 0x0188;
    /// Output, optional, once: the pictures the course loads beyond the stage's lists.
    pub const OUT_PICTURES: u16 = 0x0189;
    /// Output, optional, once per fade sheet (`built::Sheet`).
    pub const OUT_SHEET: u16 = 0x018A;
    /// Output, optional, once: the texture info records the game's info has none of.
    pub const OUT_INFO: u16 = 0x018B;
    /// Output, optional, once: the route's map (`built::Map`).
    pub const OUT_MAP: u16 = 0x018C;
    /// Output, optional, once: the timed places with their stages (`built::TimedPlace`).
    pub const OUT_TIMED: u16 = 0x018D;
    /// Output, optional, once: where each face of the course came from (`built::Origins`).
    pub const OUT_ORIGINS: u16 = 0x018E;
    /// Output, optional, once: the entries of the document that did not apply (`built::Skipped`):
    /// the build left them out and went on with the rest.
    pub const OUT_SKIPPED: u16 = 0x018F;
    /// Output of a plan, once, when the race's course has a document: the target's key (text of
    /// `a-z 0-9 _ -`); a plan with none has no such record.
    pub const OUT_PLAN_TARGET: u16 = 0x0190;
    /// Output of a plan, once per entry of the document, in its order: as `IN_ENTRY`.
    pub const OUT_PLAN_ENTRY: u16 = 0x0191;
    /// Output, optional, once: the info records of table entries of the course's own (an entry past
    /// the first 256 that shows a kind's picture another way: `built::TextureRecord`).
    pub const OUT_TEXTURE_RECORDS: u16 = 0x0192;
    /// Output of a plan, optional, once, with `OUT_PLAN_TARGET` and no `OUT_PLAN_ENTRY`: the
    /// entries are those of the target's documents of the mod's stage editor modes on a built
    /// course, which the game reads from the mod's files as the editor does. Empty.
    pub const OUT_PLAN_MODE_DOCUMENTS: u16 = 0x0193;
    /// Output, optional, once: the faces that carry picture corners of their own
    /// (`built::FacePicture`).
    pub const OUT_FACE_PICTURES: u16 = 0x0194;
    /// Output, optional, once, never with `OUT_MAP`: why the course has no map of its own though
    /// it should have one (`built::Parts::no_map`); the game tells the player.
    pub const OUT_NO_MAP: u16 = 0x0195;

    /// An `OUT_PLACES` role: the start line.
    pub const ROLE_START: u8 = 0;
    /// A split.
    pub const ROLE_SPLIT: u8 = 1;
    /// The finish.
    pub const ROLE_FINISH: u8 = 2;
}

/// The interface's records (`Kind::Interface`): menus, pages and the HUD. Inputs below 0x80,
/// outputs 0x80 and up, as every kind's.
#[doc(hidden)]
pub mod interface {
    /// Input of `rc2k_init`, once: the API version and the content version the game has.
    pub const IN_INIT: u16 = 0x0201;
    /// Input of `menu.entries`, once: the place.
    pub const IN_PLACE: u16 = 0x0202;
    /// Input of `menu.entries`, once per entry the place has already, in its order.
    pub const IN_BASE_ENTRY: u16 = 0x0203;
    /// Input of `menu.pick`, once: the entry picked.
    pub const IN_PICK: u16 = 0x0205;
    /// Input of `page.build`, once: the page's number.
    pub const IN_PAGE_BUILD: u16 = 0x0206;
    /// Input of `page.event`, once: the page, the widget's token and the new value.
    pub const IN_PAGE_EVENT: u16 = 0x0207;
    /// Input of `hud.frame`, once: the view.
    pub const IN_HUD_VIEW: u16 = 0x0208;
    /// Input of `hud.frame`, once per car shown.
    pub const IN_HUD_CAR: u16 = 0x0209;
    /// Input of `hud.frame`, at most once: the map, its route and the cars on it.
    pub const IN_HUD_MAP: u16 = 0x021B;
    /// Input of `hud.frame`, once per setting of the mod (`query::SettingRecord`).
    pub const IN_HUD_SETTING: u16 = 0x021E;
    /// Input of `editor.overlay`, once: which overlay and what the drawing depends on.
    pub const IN_EDITOR_OVERLAY: u16 = 0x020C;
    /// Input of `editor.open`, `editor.tool`, `editor.command`, `editor.menu_pick`, `editor.panel`
    /// and `editor.panel_event`, once each (`editor::calls`).
    pub const IN_EDITOR_OPEN: u16 = 0x020D;
    pub const IN_EDITOR_TOOL: u16 = 0x020E;
    pub const IN_EDITOR_COMMAND: u16 = 0x020F;
    pub const IN_EDITOR_MENU_PICK: u16 = 0x0210;
    pub const IN_EDITOR_PANEL: u16 = 0x0211;
    pub const IN_EDITOR_PANEL_EVENT: u16 = 0x0212;
    /// Input of `editor.places`, once: the revisions the places are asked for
    /// (`editor::places::PlacesIn`).
    pub const IN_EDITOR_PLACES: u16 = 0x0213;
    /// Input of `hud.frame` (with the `course` input) and `debug.section`, at most once: the timed
    /// places of the course, in order (`course::CoursePlace`), all in the one record.
    pub const IN_COURSE_PLACES: u16 = 0x0221;
    /// Input of `hud.frame` (with the `course` input), once per car shown (`course::CarCourse`).
    pub const IN_COURSE_CAR: u16 = 0x0215;
    /// Input of `editor.translate`, once: one of the editor's own edits of faces
    /// (`editor::calls::TranslateIn`).
    pub const IN_EDITOR_TRANSLATE: u16 = 0x0216;
    /// Input of `menu.entries`, once per document of a drive whose course this mod's course
    /// builder builds (`menu::DriveDocument`).
    pub const IN_DRIVE_DOCUMENT: u16 = 0x0217;
    /// Input of the race events, once: the race's results.
    pub const IN_RESULTS: u16 = 0x020A;
    /// Input of `rally.finished`, once, for a rally a program started (`results::RallyResults`).
    pub const IN_RALLY_RESULTS: u16 = 0x021C;
    /// Input of `rally.finished`, once, for the game's championship: the players' standings.
    pub const IN_CHAMPIONSHIP_RESULTS: u16 = 0x021D;
    /// Input of `stage.finished`, `race.finished` and `rally.finished`, optional, once, beside
    /// `IN_RESULTS` or `IN_RALLY_RESULTS`: whether each car's race counts, a `bool` for each car
    /// of the results in their order (one for a rally). Without it every one counts
    /// (`results::CarResult::counts`, `results::RallyResults::counts`).
    pub const IN_RESULTS_COUNT: u16 = 0x0222;
    /// Input of `race.started`, once: the token the program gave the race.
    pub const IN_TOKEN: u16 = 0x020B;
    /// Input of `rally.service`, once: the service's time and the car's parts (`results::ServiceIn`).
    pub const IN_SERVICE: u16 = 0x0218;
    /// Input of `car.picked`, once: the picker's token and the car chosen (`picker::CarPickedIn`).
    pub const IN_CAR_PICKED: u16 = 0x0219;
    /// Input of `race.refused`, once: the start's token and why it was refused (`results::RaceRefusedIn`).
    pub const IN_RACE_REFUSED: u16 = 0x021A;
    /// Input of `series.progress`, once: where a series stands and its kept state
    /// (`results::SeriesProgressIn`).
    pub const IN_SERIES_PROGRESS: u16 = 0x021F;
    /// Input of `screen.closed`, once: the screen's token and the player's answer
    /// (`screen::ScreenClosedIn`).
    pub const IN_SCREEN_CLOSED: u16 = 0x0220;

    /// Output of `rc2k_init`, once per handler the program registers.
    pub const OUT_REGISTER: u16 = 0x0281;
    /// Output of `menu.entries`: an entry to add.
    pub const OUT_ENTRY_ADD: u16 = 0x0283;
    /// Output of the events that take a verb, once.
    pub const OUT_ACTION: u16 = 0x0286;
    /// Output of `page.build`, once: the title.
    pub const OUT_PAGE_TITLE: u16 = 0x0287;
    /// Output of `page.build`, once per widget, in the page's order.
    pub const OUT_WIDGET_TEXT: u16 = 0x0288;
    pub const OUT_WIDGET_LIST: u16 = 0x0289;
    pub const OUT_WIDGET_CHOICE: u16 = 0x028A;
    pub const OUT_WIDGET_TOGGLE: u16 = 0x028B;
    pub const OUT_WIDGET_NUMBER: u16 = 0x028C;
    pub const OUT_WIDGET_BUTTON: u16 = 0x028D;
    /// A two-column line: a label and a value that cannot be changed.
    pub const OUT_WIDGET_FACT: u16 = 0x028E;
    /// A line of the game's heading style over the rows that follow.
    pub const OUT_WIDGET_HEADING: u16 = 0x029C;
    /// A read-only bar with a label, filled to a share of its maximum.
    pub const OUT_WIDGET_GAUGE: u16 = 0x029D;
    /// A table: column heads and rows of cells, a row optionally picked or highlighted.
    pub const OUT_WIDGET_TABLE: u16 = 0x029E;
    /// How the widget (or list item, or table row) with a token is shown: switched off, highlighted,
    /// a switch drawn as a tick or cross, and a line of help while it is the row chosen.
    pub const OUT_WIDGET_STATE: u16 = 0x029F;
    /// A line of text the player types: a label and the text, as the game's name fields show one.
    pub const OUT_WIDGET_ENTRY: u16 = 0x029B;
    /// A row that asks a yes or no question when picked, as the game's own questions are asked.
    pub const OUT_WIDGET_ASK: u16 = 0x02A9;
    /// A picture laid on the page over a few of its rows: a picture file of the mod or one of the
    /// game's car slideshow pictures.
    pub const OUT_WIDGET_PICTURE: u16 = 0x02AA;
    /// A bar with a marker, worked with the left and right keys: a number as the game's setup bars
    /// show one.
    pub const OUT_WIDGET_SLIDER: u16 = 0x028F;
    /// Ends the page's header (a record with no fields).
    pub const OUT_WIDGET_DIVIDER: u16 = 0x0284;
    /// Gives the page one of the game's see-through backdrops (a record of one byte, the style).
    pub const OUT_WIDGET_BACKDROP: u16 = 0x02AB;
    /// Picks the page's layout (a record of one byte, the layout).
    pub const OUT_WIDGET_LAYOUT: u16 = 0x02AC;
    /// A choice among pictures with captions (a record of a token, the items, the chosen one and the rows).
    pub const OUT_WIDGET_CAROUSEL: u16 = 0x02AD;

    /// Output of `hud.frame`: a draw command each, in the order they are drawn.
    pub const OUT_DRAW_ANCHOR: u16 = 0x0290;
    pub const OUT_DRAW_BLEND: u16 = 0x0291;
    pub const OUT_DRAW_RECT: u16 = 0x0292;
    pub const OUT_DRAW_LINE: u16 = 0x0293;
    pub const OUT_DRAW_POLY: u16 = 0x0294;
    pub const OUT_DRAW_ARC: u16 = 0x0295;
    pub const OUT_DRAW_PICTURE: u16 = 0x0296;
    pub const OUT_DRAW_TEXT: u16 = 0x0297;
    pub const OUT_DRAW_CLIP: u16 = 0x0298;
    pub const OUT_DRAW_END_CLIP: u16 = 0x0299;
    pub const OUT_DRAW_META: u16 = 0x029A;
    pub const OUT_DRAW_CLIP_CIRCLE: u16 = 0x02B3;

    /// Output of `rc2k_init`, once per editor mode the program registers (`editor::mode`).
    pub const OUT_EDITOR_MODE: u16 = 0x02A0;
    /// Output of the editor events that take ops, once per top-level op (`editor::ops`).
    pub const OUT_EDITOR_OP: u16 = 0x02A1;

    /// Output of `debug.section`: the section's title, once; then a button and a mark each.
    pub const OUT_DEBUG_TITLE: u16 = 0x02B0;
    pub const OUT_DEBUG_BUTTON: u16 = 0x02B1;
    pub const OUT_DEBUG_MARK: u16 = 0x02B2;

    /// Output of `editor.overlay`: the place the following coordinates are offsets from.
    pub const OUT_OVERLAY_ORIGIN: u16 = 0x02A4;
    /// Output of `editor.overlay`: a line, a polygon, a marker and a label, in drawing order.
    pub const OUT_OVERLAY_LINE: u16 = 0x02A5;
    pub const OUT_OVERLAY_POLY: u16 = 0x02A6;
    pub const OUT_OVERLAY_MARKER: u16 = 0x02A7;
    pub const OUT_OVERLAY_LABEL: u16 = 0x02A8;
    /// Output of `editor.places`: a place each, in the list's order (`editor::places::ModePlace`).
    pub const OUT_EDITOR_PLACE: u16 = 0x02B4;

    /// Every tag a program may output, by the reply it belongs to.
    pub const REGISTRATION_TAGS: &[u16] = &[OUT_REGISTER, OUT_EDITOR_MODE];
    pub const EDITOR_OPS_TAGS: &[u16] = &[OUT_EDITOR_OP];
    pub const EDITOR_OVERLAY_TAGS: &[u16] = &[
        OUT_OVERLAY_ORIGIN,
        OUT_OVERLAY_LINE,
        OUT_OVERLAY_POLY,
        OUT_OVERLAY_MARKER,
        OUT_OVERLAY_LABEL,
    ];
    pub const EDITOR_PLACES_TAGS: &[u16] = &[OUT_EDITOR_PLACE];
    pub const DEBUG_TAGS: &[u16] = &[OUT_DEBUG_TITLE, OUT_DEBUG_BUTTON, OUT_DEBUG_MARK];
    pub const ENTRIES_TAGS: &[u16] = &[OUT_ENTRY_ADD];
    pub const ACTION_TAGS: &[u16] = &[OUT_ACTION];
    pub const PAGE_TAGS: &[u16] = &[
        OUT_PAGE_TITLE,
        OUT_WIDGET_TEXT,
        OUT_WIDGET_LIST,
        OUT_WIDGET_CHOICE,
        OUT_WIDGET_TOGGLE,
        OUT_WIDGET_NUMBER,
        OUT_WIDGET_BUTTON,
        OUT_WIDGET_FACT,
        OUT_WIDGET_HEADING,
        OUT_WIDGET_GAUGE,
        OUT_WIDGET_TABLE,
        OUT_WIDGET_STATE,
        OUT_WIDGET_ENTRY,
        OUT_WIDGET_ASK,
        OUT_WIDGET_PICTURE,
        OUT_WIDGET_SLIDER,
        OUT_WIDGET_DIVIDER,
        OUT_WIDGET_BACKDROP,
        OUT_WIDGET_LAYOUT,
        OUT_WIDGET_CAROUSEL,
    ];
    pub const DRAW_TAGS: &[u16] = &[
        OUT_DRAW_ANCHOR,
        OUT_DRAW_BLEND,
        OUT_DRAW_RECT,
        OUT_DRAW_LINE,
        OUT_DRAW_POLY,
        OUT_DRAW_ARC,
        OUT_DRAW_PICTURE,
        OUT_DRAW_TEXT,
        OUT_DRAW_CLIP,
        OUT_DRAW_END_CLIP,
        OUT_DRAW_META,
        OUT_DRAW_CLIP_CIRCLE,
    ];
}

/// The records a query answers with: one record per item, whose tag names the topic.
#[doc(hidden)]
pub mod query {
    pub const ANSWER_RALLY: u16 = 0x0301;
    pub const ANSWER_STAGE: u16 = 0x0302;
    pub const ANSWER_CAR: u16 = 0x0303;
    pub const ANSWER_MODE: u16 = 0x0304;
    pub const ANSWER_SETTING: u16 = 0x0305;
    pub const ANSWER_TEXT_WIDTH: u16 = 0x0307;
    pub const ANSWER_SERVICE_TABLE: u16 = 0x0308;
    pub const ANSWER_MOD: u16 = 0x0309;
    pub const ANSWER_RECORD: u16 = 0x030A;
    pub const ANSWER_STANDING: u16 = 0x030B;
    pub const ANSWER_RANKING: u16 = 0x030C;
    pub const ANSWER_ARCADE_LEVEL: u16 = 0x030D;
    pub const ANSWER_GAME_OPTION: u16 = 0x030E;
    pub const ANSWER_BINDING: u16 = 0x030F;
    pub const ANSWER_SLOT: u16 = 0x0310;

    /// The answers of the editor's topics (`editor::query`): a header, then one record per item.
    pub const ANSWER_EDITOR_HEADER: u16 = 0x0320;
    pub const ANSWER_EDITOR_INFO: u16 = 0x0321;
    pub const ANSWER_EDITOR_FACE: u16 = 0x0322;
    pub const ANSWER_EDITOR_POINT: u16 = 0x0323;
    pub const ANSWER_EDITOR_SELECTION: u16 = 0x0324;
    pub const ANSWER_EDITOR_CAMERA: u16 = 0x0325;
    pub const ANSWER_EDITOR_HIT: u16 = 0x0326;
    pub const ANSWER_EDITOR_GAP: u16 = 0x0327;
    pub const ANSWER_EDITOR_ENTRY: u16 = 0x0328;
    pub const ANSWER_EDITOR_CHECKPOINT: u16 = 0x0329;
}

/// A record's tag with the name it has in this file.
macro_rules! named {
    ($module:ident :: $name:ident) => {
        ($module::$name, stringify!($name))
    };
}

/// Every record's tag and its name here, in the order of the file.
const NAMES: &[(u16, &str)] = &[
    named!(general::OUT_HANDLER),
    named!(course_builder::IN_REVISION),
    named!(course_builder::IN_STAGE),
    named!(course_builder::IN_SETTING),
    named!(course_builder::IN_TARGET),
    named!(course_builder::IN_HANDLER),
    named!(course_builder::IN_EDIT_BASE),
    named!(course_builder::IN_ENTRY),
    named!(course_builder::IN_EDIT_PACK),
    named!(course_builder::IN_RACE_PLAN),
    named!(course_builder::IN_DOCUMENT),
    named!(course_builder::OUT_COURSE),
    named!(course_builder::OUT_BANK),
    named!(course_builder::OUT_SECTIONS),
    named!(course_builder::OUT_PLACES),
    named!(course_builder::OUT_REPORT),
    named!(course_builder::OUT_PREFS),
    named!(course_builder::OUT_TEXTURES),
    named!(course_builder::OUT_SLOTS),
    named!(course_builder::OUT_PICTURES),
    named!(course_builder::OUT_SHEET),
    named!(course_builder::OUT_INFO),
    named!(course_builder::OUT_MAP),
    named!(course_builder::OUT_TIMED),
    named!(course_builder::OUT_ORIGINS),
    named!(course_builder::OUT_SKIPPED),
    named!(course_builder::OUT_PLAN_TARGET),
    named!(course_builder::OUT_PLAN_ENTRY),
    named!(course_builder::OUT_TEXTURE_RECORDS),
    named!(course_builder::OUT_PLAN_MODE_DOCUMENTS),
    named!(course_builder::OUT_FACE_PICTURES),
    named!(course_builder::OUT_NO_MAP),
    named!(interface::IN_INIT),
    named!(interface::IN_PLACE),
    named!(interface::IN_BASE_ENTRY),
    named!(interface::IN_PICK),
    named!(interface::IN_PAGE_BUILD),
    named!(interface::IN_PAGE_EVENT),
    named!(interface::IN_HUD_VIEW),
    named!(interface::IN_HUD_CAR),
    named!(interface::IN_HUD_MAP),
    named!(interface::IN_HUD_SETTING),
    named!(interface::IN_EDITOR_OVERLAY),
    named!(interface::IN_EDITOR_OPEN),
    named!(interface::IN_EDITOR_TOOL),
    named!(interface::IN_EDITOR_COMMAND),
    named!(interface::IN_EDITOR_MENU_PICK),
    named!(interface::IN_EDITOR_PANEL),
    named!(interface::IN_EDITOR_PANEL_EVENT),
    named!(interface::IN_EDITOR_PLACES),
    named!(interface::IN_COURSE_PLACES),
    named!(interface::IN_COURSE_CAR),
    named!(interface::IN_EDITOR_TRANSLATE),
    named!(interface::IN_DRIVE_DOCUMENT),
    named!(interface::IN_RESULTS),
    named!(interface::IN_RALLY_RESULTS),
    named!(interface::IN_CHAMPIONSHIP_RESULTS),
    named!(interface::IN_RESULTS_COUNT),
    named!(interface::IN_TOKEN),
    named!(interface::IN_SERVICE),
    named!(interface::IN_CAR_PICKED),
    named!(interface::IN_RACE_REFUSED),
    named!(interface::IN_SERIES_PROGRESS),
    named!(interface::IN_SCREEN_CLOSED),
    named!(interface::OUT_REGISTER),
    named!(interface::OUT_ENTRY_ADD),
    named!(interface::OUT_ACTION),
    named!(interface::OUT_PAGE_TITLE),
    named!(interface::OUT_WIDGET_TEXT),
    named!(interface::OUT_WIDGET_LIST),
    named!(interface::OUT_WIDGET_CHOICE),
    named!(interface::OUT_WIDGET_TOGGLE),
    named!(interface::OUT_WIDGET_NUMBER),
    named!(interface::OUT_WIDGET_BUTTON),
    named!(interface::OUT_WIDGET_FACT),
    named!(interface::OUT_WIDGET_HEADING),
    named!(interface::OUT_WIDGET_GAUGE),
    named!(interface::OUT_WIDGET_TABLE),
    named!(interface::OUT_WIDGET_STATE),
    named!(interface::OUT_WIDGET_ENTRY),
    named!(interface::OUT_WIDGET_ASK),
    named!(interface::OUT_WIDGET_PICTURE),
    named!(interface::OUT_WIDGET_SLIDER),
    named!(interface::OUT_WIDGET_DIVIDER),
    named!(interface::OUT_WIDGET_BACKDROP),
    named!(interface::OUT_WIDGET_LAYOUT),
    named!(interface::OUT_WIDGET_CAROUSEL),
    named!(interface::OUT_DRAW_ANCHOR),
    named!(interface::OUT_DRAW_BLEND),
    named!(interface::OUT_DRAW_RECT),
    named!(interface::OUT_DRAW_LINE),
    named!(interface::OUT_DRAW_POLY),
    named!(interface::OUT_DRAW_ARC),
    named!(interface::OUT_DRAW_PICTURE),
    named!(interface::OUT_DRAW_TEXT),
    named!(interface::OUT_DRAW_CLIP),
    named!(interface::OUT_DRAW_END_CLIP),
    named!(interface::OUT_DRAW_META),
    named!(interface::OUT_DRAW_CLIP_CIRCLE),
    named!(interface::OUT_EDITOR_MODE),
    named!(interface::OUT_EDITOR_OP),
    named!(interface::OUT_EDITOR_PLACE),
    named!(interface::OUT_DEBUG_TITLE),
    named!(interface::OUT_DEBUG_BUTTON),
    named!(interface::OUT_DEBUG_MARK),
    named!(interface::OUT_OVERLAY_ORIGIN),
    named!(interface::OUT_OVERLAY_LINE),
    named!(interface::OUT_OVERLAY_POLY),
    named!(interface::OUT_OVERLAY_MARKER),
    named!(interface::OUT_OVERLAY_LABEL),
    named!(query::ANSWER_RALLY),
    named!(query::ANSWER_STAGE),
    named!(query::ANSWER_CAR),
    named!(query::ANSWER_MODE),
    named!(query::ANSWER_SETTING),
    named!(query::ANSWER_TEXT_WIDTH),
    named!(query::ANSWER_SERVICE_TABLE),
    named!(query::ANSWER_MOD),
    named!(query::ANSWER_RECORD),
    named!(query::ANSWER_STANDING),
    named!(query::ANSWER_RANKING),
    named!(query::ANSWER_ARCADE_LEVEL),
    named!(query::ANSWER_GAME_OPTION),
    named!(query::ANSWER_BINDING),
    named!(query::ANSWER_SLOT),
    named!(query::ANSWER_EDITOR_HEADER),
    named!(query::ANSWER_EDITOR_INFO),
    named!(query::ANSWER_EDITOR_FACE),
    named!(query::ANSWER_EDITOR_POINT),
    named!(query::ANSWER_EDITOR_SELECTION),
    named!(query::ANSWER_EDITOR_CAMERA),
    named!(query::ANSWER_EDITOR_HIT),
    named!(query::ANSWER_EDITOR_GAP),
    named!(query::ANSWER_EDITOR_ENTRY),
    named!(query::ANSWER_EDITOR_CHECKPOINT),
];

/// The name `tag` has in this file (`OUT_ENTRY_ADD`), for a message about a record: none for a
/// number that is no record's.
#[doc(hidden)]
pub fn name(tag: u16) -> Option<&'static str> {
    NAMES
        .iter()
        .find(|(known, _)| *known == tag)
        .map(|(_, name)| *name)
}

/// How a message names the record `tag`: its name with its number (`OUT_ENTRY_ADD (0x0281)`), or
/// the number alone for one that is no record's.
#[doc(hidden)]
pub fn described(tag: u16) -> alloc::string::String {
    match name(tag) {
        Some(name) => alloc::format!("{name} ({tag:#06x})"),
        None => alloc::format!("{tag:#06x}"),
    }
}

#[cfg(test)]
mod tests {
    use super::course_builder::*;
    use crate::kind::Kind;
    use alloc::vec::Vec;

    #[test]
    fn tags_carry_the_kind_and_split_inputs_from_outputs() {
        let kind = Kind::CourseBuilder.code() as u16;
        for tag in [
            IN_REVISION,
            IN_STAGE,
            IN_SETTING,
            IN_TARGET,
            IN_HANDLER,
            IN_EDIT_BASE,
            IN_ENTRY,
            IN_DOCUMENT,
        ] {
            assert_eq!(tag >> 8, kind);
            assert!(tag & 0xFF < 0x80);
        }
        let outputs = [
            OUT_COURSE,
            OUT_BANK,
            OUT_SECTIONS,
            OUT_PLACES,
            OUT_REPORT,
            OUT_PREFS,
            OUT_TEXTURES,
            OUT_SLOTS,
            OUT_PICTURES,
            OUT_SHEET,
            OUT_INFO,
            OUT_MAP,
            OUT_TIMED,
            OUT_ORIGINS,
            OUT_SKIPPED,
            OUT_PLAN_TARGET,
            OUT_PLAN_ENTRY,
            OUT_TEXTURE_RECORDS,
            OUT_PLAN_MODE_DOCUMENTS,
            OUT_FACE_PICTURES,
            OUT_NO_MAP,
        ];
        for (n, tag) in outputs.into_iter().enumerate() {
            assert_eq!(tag >> 8, kind);
            assert!(tag & 0xFF >= 0x80);
            assert!(!outputs[..n].contains(&tag));
        }
    }

    #[test]
    fn the_interface_tags_are_its_own_and_distinct() {
        use super::interface::*;
        let kind = Kind::Interface.code() as u16;
        let inputs = [
            IN_INIT,
            IN_PLACE,
            IN_BASE_ENTRY,
            IN_DRIVE_DOCUMENT,
            IN_PICK,
            IN_PAGE_BUILD,
            IN_PAGE_EVENT,
            IN_HUD_VIEW,
            IN_HUD_CAR,
            IN_HUD_MAP,
            IN_HUD_SETTING,
            IN_COURSE_PLACES,
            IN_COURSE_CAR,
            IN_RESULTS,
            IN_RALLY_RESULTS,
            IN_CHAMPIONSHIP_RESULTS,
            IN_RESULTS_COUNT,
            IN_TOKEN,
            IN_SERVICE,
            IN_CAR_PICKED,
            IN_SERIES_PROGRESS,
            IN_SCREEN_CLOSED,
            IN_EDITOR_OVERLAY,
            IN_EDITOR_OPEN,
            IN_EDITOR_TOOL,
            IN_EDITOR_COMMAND,
            IN_EDITOR_MENU_PICK,
            IN_EDITOR_PANEL,
            IN_EDITOR_PANEL_EVENT,
            IN_EDITOR_PLACES,
            IN_EDITOR_TRANSLATE,
        ];
        let mut outputs = Vec::new();
        for set in [
            REGISTRATION_TAGS,
            ENTRIES_TAGS,
            ACTION_TAGS,
            PAGE_TAGS,
            DRAW_TAGS,
            DEBUG_TAGS,
            EDITOR_OPS_TAGS,
            EDITOR_OVERLAY_TAGS,
            EDITOR_PLACES_TAGS,
        ] {
            outputs.extend_from_slice(set);
        }
        for (n, tag) in inputs.into_iter().enumerate() {
            assert_eq!(tag >> 8, kind);
            assert!(tag & 0xFF < 0x80);
            assert!(!inputs[..n].contains(&tag));
        }
        for (n, tag) in outputs.iter().enumerate() {
            assert_eq!(tag >> 8, kind);
            assert!(tag & 0xFF >= 0x80);
            assert!(!outputs[..n].contains(tag), "{tag:#06x} twice");
        }
    }

    #[test]
    fn the_answers_have_a_namespace_and_distinct_tags() {
        use super::query::*;
        let all = [
            ANSWER_RALLY,
            ANSWER_STAGE,
            ANSWER_CAR,
            ANSWER_MODE,
            ANSWER_SETTING,
            ANSWER_TEXT_WIDTH,
            ANSWER_SERVICE_TABLE,
            ANSWER_MOD,
            ANSWER_RECORD,
            ANSWER_STANDING,
            ANSWER_RANKING,
            ANSWER_ARCADE_LEVEL,
            ANSWER_GAME_OPTION,
            ANSWER_BINDING,
            ANSWER_SLOT,
            ANSWER_EDITOR_HEADER,
            ANSWER_EDITOR_INFO,
            ANSWER_EDITOR_FACE,
            ANSWER_EDITOR_POINT,
            ANSWER_EDITOR_SELECTION,
            ANSWER_EDITOR_CAMERA,
            ANSWER_EDITOR_HIT,
            ANSWER_EDITOR_GAP,
            ANSWER_EDITOR_ENTRY,
            ANSWER_EDITOR_CHECKPOINT,
        ];
        for (n, tag) in all.into_iter().enumerate() {
            assert_eq!(tag >> 8, 3);
            assert!(!all[..n].contains(&tag));
        }
    }

    /// The table of names is this file's constants: every `u16` tag declared here is in it under
    /// its own name, and nothing else is.
    #[test]
    fn every_tag_of_the_file_has_its_name() {
        let source = include_str!("tags.rs");
        let mut declared = 0;
        for line in source.lines() {
            let Some(rest) = line.trim_start().strip_prefix("pub const ") else {
                continue;
            };
            let Some((name, value)) = rest.split_once(": u16 = 0x") else {
                continue;
            };
            let tag = u16::from_str_radix(value.trim_end_matches(';'), 16).unwrap();
            assert_eq!(super::name(tag), Some(name), "{name}");
            declared += 1;
        }
        assert_eq!(declared, super::NAMES.len());
        assert_eq!(super::name(0xFFFF), None);
        assert_eq!(
            super::described(super::interface::OUT_ENTRY_ADD),
            alloc::format!("OUT_ENTRY_ADD ({:#06x})", super::interface::OUT_ENTRY_ADD)
        );
        assert_eq!(super::described(0xFFFF), "0xffff");
    }
}
