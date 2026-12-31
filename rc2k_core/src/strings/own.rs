//! The texts of the pages this game adds to the base game's (the controller axes page, the
//! controller buttons page's new rows and the H shifter's switch). The base game's language file
//! holds none of them, so they are kept in one file per language, `assets/locale/<name>.rc2k.toml`
//! (`<name>` the language's `.LOC` file name), and every file is built into the program: the
//! game's folder never supplies them, so they always match the program. A language with no file,
//! or a file that lacks a text, shows it in English.
//!
//! A file is TOML, UTF-8, one `key = "text"` for each text, the key's dots standing for tables
//! (`axis_page.dead_zone` is `dead_zone` in `[axis_page]`). `KEYS` names every key and the id a
//! menu item gives for it. The texts are converted to the letters of the language's fonts
//! (`strings::letters`).
//! A translator adds a language by writing a file, no code.
//!
//! Their string ids are past the language file's (`FIRST ..= LAST`); a menu item names one as it
//! names a text of the file.

use super::letters::Layout;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The first id of an own text.
pub const FIRST: u32 = 0x2000;
/// The last id of an own text.
pub const LAST: u32 = 0x21FF;

/// Whether `id` is an own text's.
pub(crate) fn is_own(id: u32) -> bool {
    (FIRST..=LAST).contains(&id)
}

/// The first and last id of a text a mod gives (the name of a rally it adds): the program makes
/// them at start from the mods in force, so they have no file. The rally at place `k` of the
/// rallies in force has its name at `MOD_FIRST + k`, up to `MOD_RALLIES` of them; the ids after
/// those are the level names' and the made rally's.
pub const MOD_FIRST: u32 = 0x2200;
pub const MOD_LAST: u32 = 0x22FF;
/// The rallies whose names have an id: the most the mods in force may add.
pub const MOD_RALLIES: u32 = MOD_LEVEL_NAME - MOD_FIRST;
/// The id of the name of the mods' arcade level the level choice's mods' item stands for (after the
/// room for the rallies' and their drives' names): a rally's own name, or a rally of drives' name
/// and the drive's number.
pub const MOD_LEVEL_NAME: u32 = MOD_FIRST + 0xF8;
/// The id of the name of the rally made for a program's race from its list of stages (after the
/// six level names): the name of the program's mod, while the race lasts.
pub const MOD_MADE_RALLY_NAME: u32 = MOD_FIRST + 0xFE;

/// The first and last id of the texts of the cars mods add, far past every other text's: each car
/// has `MOD_CAR_IDS` ids in a row, the car in slot `34 + k` of the cars in force the `k`th row
/// (`mod_car_text_id`).
pub const MOD_CAR_FIRST: u32 = 0x0100_0000;
pub const MOD_CAR_LAST: u32 = 0x01FF_FFFF;
/// The ids one car's texts take: its name, the lines of its description, the words of its sheet.
pub const MOD_CAR_IDS: u32 = 0x20;
/// Where, in a car's ids, the lines of its description and the words of its sheet begin.
const MOD_CAR_DESCRIPTION_AT: u32 = 1;
const MOD_CAR_SHEET_AT: u32 = 0x10;
/// The most cars mods can add: each has ids for its texts.
pub const MOST_MOD_CARS: usize = ((MOD_CAR_LAST - MOD_CAR_FIRST + 1) / MOD_CAR_IDS) as usize;

/// One of the texts of a car a mod adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModCarText {
    Name,
    /// A line of its description (from 0).
    DescriptionLine(usize),
    /// A word of its sheet (from 0).
    SheetWord(usize),
}

/// The id of the text `text` of the new car in slot `34 + car`. The lines of a description have ids
/// in a row, and so have the words of a sheet. None past the room, or for a line or word a car has not.
pub fn mod_car_text_id(car: usize, text: ModCarText) -> Option<u32> {
    use crate::race::{car_def::DESCRIPTION_LINES, car_sheet::TEXTS};
    let within = match text {
        ModCarText::Name => 0,
        ModCarText::DescriptionLine(line) if line < DESCRIPTION_LINES => {
            MOD_CAR_DESCRIPTION_AT + line as u32
        }
        ModCarText::SheetWord(word) if word < TEXTS => MOD_CAR_SHEET_AT + word as u32,
        _ => return None,
    };
    (car < MOST_MOD_CARS).then(|| MOD_CAR_FIRST + car as u32 * MOD_CAR_IDS + within)
}

/// The car (its place among the new cars) and the text an id of `mod_car_text_id` names.
pub fn mod_car_text_of(id: u32) -> Option<(usize, ModCarText)> {
    use crate::race::{car_def::DESCRIPTION_LINES, car_sheet::TEXTS};
    if !(MOD_CAR_FIRST..=MOD_CAR_LAST).contains(&id) {
        return None;
    }
    let (car, within) = (
        ((id - MOD_CAR_FIRST) / MOD_CAR_IDS) as usize,
        (id - MOD_CAR_FIRST) % MOD_CAR_IDS,
    );
    let line = within.wrapping_sub(MOD_CAR_DESCRIPTION_AT) as usize;
    let word = within.wrapping_sub(MOD_CAR_SHEET_AT) as usize;
    let text = if within == 0 {
        ModCarText::Name
    } else if line < DESCRIPTION_LINES {
        ModCarText::DescriptionLine(line)
    } else if word < TEXTS {
        ModCarText::SheetWord(word)
    } else {
        return None;
    };
    Some((car, text))
}

/// The first id of the names of the stages a mod adds, six to a rally (the rally at place `k` of
/// the rallies in force has its stage `n`'s at `MOD_STAGE_NAME_FIRST + 6 * k + n`), room for every
/// rally the mods may add (`mods::switch::MOST_RALLIES`).
pub const MOD_STAGE_NAME_FIRST: u32 = 0x2400;
/// The last id of the names of a mod's stages.
pub const MOD_STAGE_NAME_LAST: u32 = MOD_STAGE_NAME_FIRST + 6 * 256 - 1;
/// The first and last id of a text of a game screen a mod's program shows: the program's words
/// for the game's items it labels while the screen is open (in the player's language), none when
/// no such screen is.
pub const PROGRAM_SCREEN_FIRST: u32 = MOD_STAGE_NAME_LAST + 1;
pub const PROGRAM_SCREEN_LAST: u32 = PROGRAM_SCREEN_FIRST + 0xF;
/// The label of a program's review's first item, which goes on to the program's next race.
pub const PROGRAM_REVIEW_NEXT: u32 = PROGRAM_SCREEN_FIRST;
/// The label of a program's review's last item, which leaves it.
pub const PROGRAM_REVIEW_LEAVE: u32 = PROGRAM_SCREEN_FIRST + 1;
/// The first and last id of the names of the drives of the mods' rallies of drives, six to a
/// rally as the stages' names are: room for every rally the mods may add. Apart from the other
/// mods' texts, so that the room for those can grow.
pub const MOD_DRIVE_NAME_FIRST: u32 = 0x4000;
pub const MOD_DRIVE_NAME_LAST: u32 = MOD_DRIVE_NAME_FIRST + STAGE_NAMES_A_RALLY * MOD_RALLIES - 1;
const _: () = assert!(MOD_DRIVE_NAME_LAST < MOD_CAR_FIRST);
const _: () = assert!(MOD_MADE_RALLY_NAME <= MOD_LAST);
/// The stages a rally lists: the names' ids of one rally are this many.
const STAGE_NAMES_A_RALLY: u32 = 6;

/// The id of the name of drive `drive` (from 0) of the rally at `rally` of the rallies in force,
/// a rally of drives. None past the room.
pub fn mod_drive_name_id(rally: usize, drive: usize) -> Option<u32> {
    let (rally, drive) = (u32::try_from(rally).ok()?, u32::try_from(drive).ok()?);
    (drive < STAGE_NAMES_A_RALLY && rally < MOD_RALLIES)
        .then(|| MOD_DRIVE_NAME_FIRST + rally * STAGE_NAMES_A_RALLY + drive)
}

/// The rally and the drive (both from 0) a drive name's id (`mod_drive_name_id`) is of.
pub fn mod_drive_name_place(id: u32) -> Option<(usize, usize)> {
    let offset = id.checked_sub(MOD_DRIVE_NAME_FIRST)?;
    (id <= MOD_DRIVE_NAME_LAST).then_some((
        (offset / STAGE_NAMES_A_RALLY) as usize,
        (offset % STAGE_NAMES_A_RALLY) as usize,
    ))
}

/// The id of the name of stage `stage` (from 0) of the rally at `rally` of the rallies in force:
/// the name its mod's stage gives it. None past the room.
pub fn mod_stage_name_id(rally: usize, stage: usize) -> Option<u32> {
    let (rally, stage) = (u32::try_from(rally).ok()?, u32::try_from(stage).ok()?);
    (stage < STAGE_NAMES_A_RALLY && rally < 256)
        .then(|| MOD_STAGE_NAME_FIRST + rally * STAGE_NAMES_A_RALLY + stage)
}

/// The rally and the stage (both from 0) a stage name's id (`mod_stage_name_id`) is of.
pub fn mod_stage_name_place(id: u32) -> Option<(usize, usize)> {
    let offset = id.checked_sub(MOD_STAGE_NAME_FIRST)?;
    (id <= MOD_STAGE_NAME_LAST).then_some((
        (offset / STAGE_NAMES_A_RALLY) as usize,
        (offset % STAGE_NAMES_A_RALLY) as usize,
    ))
}

/// Whether `id` is a mod's text.
pub fn is_mod_text(id: u32) -> bool {
    (MOD_FIRST..=MOD_LAST).contains(&id)
        || (MOD_CAR_FIRST..=MOD_CAR_LAST).contains(&id)
        || (MOD_STAGE_NAME_FIRST..=MOD_STAGE_NAME_LAST).contains(&id)
        || (PROGRAM_SCREEN_FIRST..=PROGRAM_SCREEN_LAST).contains(&id)
        || (MOD_DRIVE_NAME_FIRST..=MOD_DRIVE_NAME_LAST).contains(&id)
}

/// A page's text ids.
pub mod id {
    use super::FIRST;

    /// An empty text.
    pub const BLANK: u32 = FIRST;
    /// The controller page's item that opens the axes page.
    pub const AXES: u32 = FIRST + 1;
    /// The buttons page's item for its second page, and for its first.
    pub const MORE_CONTROLS: u32 = FIRST + 2;
    pub const FIRST_CONTROLS: u32 = FIRST + 3;
    /// A joystick's axis `n` (0 ..= 5), a gamepad's axis `n`.
    pub const JOYSTICK_AXIS: u32 = FIRST + 0x10;
    pub const PAD_AXIS: u32 = FIRST + 0x18;
    /// The axes page's wheel row and its full rotation row.
    pub const WHEEL: u32 = FIRST + 0x20;
    pub const FULL_ROTATION: u32 = FIRST + 0x21;
    /// "yes", "no", "on", "off".
    pub const YES: u32 = FIRST + 0x28;
    pub const NO: u32 = FIRST + 0x29;
    pub const ON: u32 = FIRST + 0x2A;
    pub const OFF: u32 = FIRST + 0x2B;
    /// The row `n` of `Row::LISTED` on the buttons page.
    pub const CONTROL_ROWS: u32 = FIRST + 0x30;
    /// The prompts while a control is learnt: steering axis, pedal or axis, button.
    pub const PROMPT_STEERING: u32 = FIRST + 0x40;
    pub const PROMPT_AXIS: u32 = FIRST + 0x41;
    pub const PROMPT_BUTTON: u32 = FIRST + 0x42;
    /// The axis page's rows: the axis, dead zone, sensitivity, range, invert and the live
    /// position.
    pub const SETTINGS: u32 = FIRST + 0x50;
    /// What a sensitivity does: nothing (linear), finer near the rest, quicker near the rest.
    pub const LINEAR: u32 = FIRST + 0x58;
    pub const GENTLE: u32 = FIRST + 0x59;
    pub const QUICK: u32 = FIRST + 0x5A;
    /// The wheel's unit.
    pub const DEGREES: u32 = FIRST + 0x46;
    /// The buttons page's rows for the H shifter's gears 1 .. 7 and reverse (8 ids).
    pub const GEAR_ROWS: u32 = FIRST + 0x60;
    /// The controller page's row for the button pictures, and its five values (automatic, Xbox,
    /// PlayStation, Steam Deck, numbers).
    pub const BUTTON_ICONS: u32 = FIRST + 0x88;
    pub const ICON_STYLES: u32 = FIRST + 0x90;
    /// The controller page's switch for the engine's part of the force feedback.
    pub const ENGINE_VIBRATION: u32 = FIRST + 0x89;
    /// The buttons page's item that puts the controller's bindings back to the defaults.
    pub const DEFAULT_CONTROLS: u32 = FIRST + 0x8A;
    /// The hints beside the pictures of a question or the on-screen keyboard: yes, no, type,
    /// delete, cancel, done.
    pub const HINTS: u32 = FIRST + 0x98;
    /// The buttons page's rows for the menu controls (8 ids).
    pub const MENU_ROWS: u32 = FIRST + 0x70;
    /// The sound page's switch for sound while the window is not in front, the volume page's
    /// films slider and the network settings' port.
    pub const BACKGROUND_SOUND: u32 = FIRST + 0xC0;
    pub const FILM_VOLUME: u32 = FIRST + 0xC1;
    pub const NETWORK_PORT: u32 = FIRST + 0xC2;
    /// The network settings' password row, the answer to a refused join (wrong or missing
    /// password), the mark before a locked session's name in the list.
    pub const NETWORK_PASSWORD: u32 = FIRST + 0xD0;
    pub const PASSWORD_REFUSED: u32 = FIRST + 0xD1;
    pub const LOCK_MARK: u32 = FIRST + 0xD2;
    /// What a joiner is asked at a locked session, and when its answer was wrong.
    pub const PASSWORD_PROMPT: u32 = FIRST + 0xD3;
    pub const PASSWORD_WRONG: u32 = FIRST + 0xD4;
    /// What joining from the menu asks first: the host's address, and the keys below it.
    pub const ADDRESS_PROMPT: u32 = FIRST + 0xDB;
    pub const ADDRESS_HELP: u32 = FIRST + 0xDC;
    /// The keys pages' row for the players' names over their cars.
    pub const CAR_NAMES: u32 = CONTROL_ROWS + 14;
    /// The answer to hosting on a port another program holds ("{}" is the port's number).
    pub const PORT_IN_USE: u32 = FIRST + 0xD5;
    /// The notice that Steam has taken the controller (Steam Input is on for the application
    /// network play runs as).
    pub const STEAM_INPUT: u32 = FIRST + 0xD6;
    /// The connection list's line on why Steam is not listed: no Steam client runs; Valve's
    /// library is missing ("{}" is its file); it did not start ("{}" is the library's reason).
    pub const STEAM_NOT_RUNNING: u32 = FIRST + 0x80;
    pub const STEAM_NO_LIBRARY: u32 = FIRST + 0x81;
    pub const STEAM_FAILED: u32 = FIRST + 0x82;
    /// The lobby's answers to the host's kick command: not the host, no such player, put out,
    /// could not be put out (4 ids).
    pub const KICK_ANSWERS: u32 = FIRST + 0xA0;
    /// The controller page's switch for the H shifter.
    pub const H_SHIFTER: u32 = FIRST + 0x68;
    /// The graphics page's frame limit row, its "no limit", "display" and "frames a second".
    pub const FRAME_LIMIT: u32 = FIRST + 0xC8;
    pub const NO_LIMIT: u32 = FIRST + 0xC9;
    pub const DISPLAY: u32 = FIRST + 0xCA;
    pub const FRAMES_A_SECOND: u32 = FIRST + 0xCB;
    /// The graphics page's rows for the HUD's box and the window's mode, the window modes' names
    /// and the word for a size set by hand.
    pub const HUD_BOX: u32 = FIRST + 0xE0;
    pub const WINDOW_MODE: u32 = FIRST + 0xE1;
    pub const WINDOW: u32 = FIRST + 0xE2;
    pub const FULL_SCREEN: u32 = FIRST + 0xE3;
    pub const BORDERLESS: u32 = FIRST + 0xE4;
    pub const CUSTOM: u32 = FIRST + 0xE5;
    /// The graphics page's video card row where the 3D runs on the software rasteriser, and
    /// where no card can be listed.
    pub const GPU_SOFTWARE: u32 = FIRST + 0x1F4;
    pub const GPU_AUTOMATIC: u32 = FIRST + 0x1F5;
    /// The advanced page's row for frames drawn between the ticks.
    pub const SMOOTH_FRAMES: u32 = FIRST + 0xB9;
    /// The advanced page's row for the controls a loaded saved game brings.
    pub const SAVE_CONTROLS: u32 = FIRST + 0xBB;
    /// The advanced page's rows for saving replays and progress on their own, and the lists'
    /// last page's name.
    pub const AUTO_SAVE_REPLAYS: u32 = FIRST + 0x1D0;
    pub const AUTO_SAVE_PROGRESS: u32 = FIRST + 0x1D1;
    pub const AUTO_PAGE: u32 = FIRST + 0x1D2;
    /// The load screen's pages after the Auto page: the saved states of the mods' programs.
    pub const MODS_SAVES_PAGE: u32 = FIRST + 0x194;
    /// The advanced page's row for saving after every stage.
    pub const SAVE_EVERY_STAGE: u32 = FIRST + 0x1B9;
    /// The advanced page's button to its second part, and the second part's to the first.
    pub const ADVANCED_MORE: u32 = FIRST + 0xBC;
    pub const ADVANCED_FIRST: u32 = FIRST + 0xBD;
    /// The page selector's caption on a mod's page of several screens: the screen's number and
    /// the count ("{}" twice).
    pub const PAGE_OF: u32 = FIRST + 0x2C;
    /// The single rally's players menu: the captions of its three- and four-player split screens.
    pub const SPLIT_THREE: u32 = FIRST + 0xF2;
    pub const SPLIT_FOUR: u32 = FIRST + 0xF3;
    /// The graphics page's 3D resolution row.
    pub const RENDER_SCALE: u32 = FIRST + 0xE8;
    /// The graphics page's rows for anisotropic filtering and anti-aliasing.
    pub const ANISOTROPY: u32 = FIRST + 0x1DA;
    pub const ANTI_ALIASING: u32 = FIRST + 0x1DB;
    /// The graphics page's button to its second part.
    pub const GRAPHICS_MORE: u32 = FIRST + 0x1DC;
    /// The graphics page's row for sharp scaling.
    pub const SHARP_SCALING: u32 = FIRST + 0x1DD;
    /// The graphics page's row for the driver seen from inside the car, and its two values.
    pub const DRIVER_INSIDE: u32 = FIRST + 0x1A8;
    pub const DRIVER_SHOWN: u32 = FIRST + 0x1A9;
    pub const DRIVER_HIDDEN: u32 = FIRST + 0x1AA;
    /// The advanced page: its name (also the options menu's item), then the rows' names in
    /// the order of `options::advanced::ROWS` (the eighth text, rain and snow, names the graphics
    /// page's item), then the renderer names and the "next start" note.
    pub const ADVANCED: u32 = FIRST + 0xA8;
    pub const ADVANCED_ROWS: u32 = FIRST + 0xA9;
    pub const RENDERER_GPU: u32 = FIRST + 0xB4;
    pub const RENDERER_SOFTWARE: u32 = FIRST + 0xB5;
    pub const RENDERER_GLES: u32 = FIRST + 0xB6;
    pub const RENDERER_GL: u32 = FIRST + 0xBA;
    pub const NEXT_START: u32 = FIRST + 0xB7;
    /// The note beside the software renderer when it runs because no GPU device could be made.
    pub const NO_GPU: u32 = FIRST + 0x1B8;
    /// The advanced page's item that makes its changes real.
    pub const APPLY: u32 = FIRST + 0xB8;
    /// The network lobby's button that saves the last race's replay.
    pub const SAVE_REPLAY: u32 = FIRST + 0xF8;
    /// The network lobby's button that opens the in-race options.
    pub const LOBBY_SETTINGS: u32 = FIRST + 0xD8;
    /// The network lobby's computer drivers button, with the number of bots: off, then 1 .. 7
    /// (8 ids).
    pub const BOTS: u32 = FIRST + 0x78;
    /// The network lobby's ghost mode button: off, then on (2 ids).
    pub const GHOST: u32 = FIRST + 0xF6;
    /// The network lobby's words for the cars the bots drive when they are not those the original
    /// draws: any car, those of the host's category, those of its pace.
    pub const BOTS_ANY_CAR: u32 = FIRST + 0x15E;
    pub const BOTS_CATEGORY: u32 = FIRST + 0x168;
    pub const BOTS_PACE: u32 = FIRST + 0x169;
    /// The line a network race in ghost mode shows every player as it starts.
    pub const GHOST_NOTICE: u32 = FIRST + 0x159;
    /// The advanced page's rows of the opponents: how many different cars they drive, and which
    /// cars; then the names of the choices of which (as the original, any, the first car's
    /// category, its pace).
    pub const OPPONENT_KINDS: u32 = FIRST + 0x15A;
    pub const OPPONENTS: u32 = FIRST + 0x15B;
    pub const OPPONENTS_ORIGINAL: u32 = FIRST + 0x15C;
    pub const OPPONENTS_ANY: u32 = FIRST + 0x15D;
    pub const OPPONENTS_CATEGORY: u32 = FIRST + 0x166;
    pub const OPPONENTS_PACE: u32 = FIRST + 0x167;
    /// The advanced page's row that has the car choice by category, and that choice's value for the
    /// cars of every category.
    pub const CARS_BY_CATEGORY: u32 = FIRST + 0x16A;
    pub const EVERY_CATEGORY: u32 = FIRST + 0x16B;
    /// The message shown when a replay could not be saved.
    pub const REPLAY_NOT_SAVED: u32 = FIRST + 0xD9;
    /// The tag the replays list puts after the name of a slot that holds only the base game's
    pub const REPLAY_OLD: u32 = FIRST + 0xF4;
    /// The network lobby's ready button while the player is ready: it takes the ready back.
    pub const NOT_READY: u32 = FIRST + 0xDA;
    /// The error dialog's texts: the title of an error and of a notice, the ways on (quit,
    /// continue), the line that points to the log, the line that says what the keys do.
    pub const DIALOG_ERROR: u32 = FIRST + 0xE9;
    pub const DIALOG_NOTICE: u32 = FIRST + 0xEA;
    pub const DIALOG_QUIT: u32 = FIRST + 0xEB;
    pub const DIALOG_CONTINUE: u32 = FIRST + 0xEC;
    pub const DIALOG_LOG: u32 = FIRST + 0xED;
    pub const DIALOG_KEYS: u32 = FIRST + 0xEE;
    /// The notices of a damaged saved game ("{}" the slot's number), a damaged replay (the
    /// same), and of settings reset to their defaults ("{}" their names).
    pub const DAMAGED_SAVEGAME: u32 = FIRST + 0xE6;
    pub const DAMAGED_REPLAY: u32 = FIRST + 0xE7;
    /// Why a saved game, a replay or a mod's series cannot be used with what is installed.
    pub const SAVEGAME_REFUSED: u32 = FIRST + 0x1AC;
    pub const REPLAY_REFUSED: u32 = FIRST + 0x1AD;
    pub const SERIES_REFUSED: u32 = FIRST + 0x1AE;
    pub const SETTINGS_RESET: u32 = FIRST + 0xEF;
    /// The notice of a kept file (options, best times, settings) that is damaged and was not
    /// used: the game goes on with its defaults ("{}" the file's name).
    pub const DAMAGED_FILE: u32 = FIRST + 0x14D;
    /// The notice of a kept file (options, best times, the mods' records) that could not be
    /// written: the game goes on ("{}" the file's name).
    pub const NOT_SAVED: u32 = FIRST + 0x8B;
    /// The error that ends the game for a file of the game that is not there ("{}" the file).
    pub const MISSING_FILE: u32 = FIRST + 0x83;
    /// The notice that the graphics card was lost and the renderer made again on it ("{}" the
    /// card's name), and the error that ends the game when it is lost for good ("{}" why).
    pub const GPU_REMADE: u32 = FIRST + 0x84;
    pub const GPU_LOST: u32 = FIRST + 0x85;
    /// The dialog's way back to the main menu, and the notices of a picture, a sound, a film
    /// and a replay that could not be used ("{}" what it was), and of a player dropped from a
    /// network session ("{}" the player).
    pub const DIALOG_MENU: u32 = FIRST + 0xF9;
    pub const BAD_PICTURE: u32 = FIRST + 0xFA;
    pub const BAD_SOUND: u32 = FIRST + 0xFB;
    pub const BAD_PEER: u32 = FIRST + 0xFD;
    /// The race's message that a player left it ("{}" the player), and that the host's leaving
    /// ended the session ("{}" the host).
    pub const LEFT_RACE: u32 = FIRST + 0xFC;
    pub const HOST_LEFT: u32 = FIRST + 0xF5;
    pub const BAD_REPLAY_PLAY: u32 = FIRST + 0xFE;
    /// The notice that a test drive's `sections.toml` is not right ("{}" is what is wrong).
    pub const SECTIONS_LEFT_OUT: u32 = FIRST + 0x15F;
    /// The replay viewer's dialog before a render to video: its title, the rows' labels
    /// (size, frame rate, part, quality, sound, file, folder), the two buttons, the screen's
    /// own size ("{}" its width and height), the three parts, the four qualities (4 ids), the
    /// note when no encoder was found, and the line that says what the keys do.
    pub const RENDER_TITLE: u32 = FIRST + 0x47;
    pub const RENDER_SIZE: u32 = FIRST + 0x48;
    pub const RENDER_FPS: u32 = FIRST + 0x49;
    pub const RENDER_PART: u32 = FIRST + 0x4A;
    pub const RENDER_QUALITY: u32 = FIRST + 0x4B;
    pub const RENDER_SOUND: u32 = FIRST + 0x4C;
    pub const RENDER_FILE: u32 = FIRST + 0x4D;
    pub const RENDER_FOLDER: u32 = FIRST + 0x4E;
    pub const RENDER_GO: u32 = FIRST + 0x4F;
    pub const RENDER_CANCEL: u32 = FIRST + 0x5B;
    pub const RENDER_SCREEN: u32 = FIRST + 0x5C;
    pub const RENDER_WHOLE: u32 = FIRST + 0x5D;
    pub const RENDER_FROM_HERE: u32 = FIRST + 0x5E;
    pub const RENDER_MARKED: u32 = FIRST + 0x5F;
    pub const RENDER_QUALITIES: u32 = FIRST + 0x69;
    pub const RENDER_NO_ENCODER: u32 = FIRST + 0x6D;
    pub const RENDER_KEYS: u32 = FIRST + 0x6E;
    /// The panel shown while a render runs in a program of its own: its title, how far it has come
    /// ("{}" the percent), the frames written ("{}" their number), the line before it has begun,
    /// and the notices when the video is ready ("{}" its file) and when it could not be made
    /// ("{}" why).
    pub const RENDER_PROGRESS_TITLE: u32 = FIRST + 0x100;
    pub const RENDER_PERCENT: u32 = FIRST + 0x101;
    pub const RENDER_FRAMES: u32 = FIRST + 0x102;
    pub const RENDER_STARTING: u32 = FIRST + 0x103;
    /// The render panel once every frame is written: the picture checked, the sound joined.
    pub const RENDER_FINISHING: u32 = FIRST + 0x1BA;
    pub const RENDER_DONE: u32 = FIRST + 0x104;
    pub const RENDER_FAILED: u32 = FIRST + 0x105;
    /// The reasons for it that the game itself finds.
    pub const RENDER_WHY_PICTURE: u32 = FIRST + 0x1B5;
    pub const RENDER_WHY_FOLDER: u32 = FIRST + 0x1B6;
    pub const RENDER_WHY_COPY: u32 = FIRST + 0x1BE;
    /// The speed of the render ("{}" the frames a second) and the time it has left ("{}" as
    /// minutes and seconds).
    pub const RENDER_SPEED: u32 = FIRST + 0x170;
    pub const RENDER_LEFT: u32 = FIRST + 0x171;
    /// The dialog's encoder row and its two values (automatic, software: 0x173 and 0x174).
    pub const RENDER_ENCODER: u32 = FIRST + 0x172;
    pub const RENDER_ENCODERS: u32 = FIRST + 0x173;
    /// Notices of what went wrong with a video that was made or tried: no `ffmpeg` ("{}" the
    /// folder the numbered pictures went to), the encoder stopping ("{}" its first line), the
    /// card's encoder making a damaged picture (the render was done again in software), and
    /// the sound that could not be joined.
    pub const RENDER_NO_FFMPEG: u32 = FIRST + 0x178;
    pub const RENDER_ENCODER_FAILED: u32 = FIRST + 0x179;
    pub const RENDER_ENCODER_REDONE: u32 = FIRST + 0x17A;
    pub const RENDER_SOUND_FAILED: u32 = FIRST + 0x17B;
    /// The question asked before a render with no `ffmpeg` (its title; its text, "{}" the
    /// megabytes a second of the replay takes; how to get `ffmpeg` on Linux, Windows and macOS;
    /// the button that saves the pictures anyway) and the progress panel's name for that sink.
    pub const RENDER_PICTURES_TITLE: u32 = FIRST + 0x1ED;
    pub const RENDER_PICTURES_ASK: u32 = FIRST + 0x1EE;
    pub const RENDER_INSTALL_LINUX: u32 = FIRST + 0x1EF;
    pub const RENDER_INSTALL_WINDOWS: u32 = FIRST + 0x1F0;
    pub const RENDER_INSTALL_MAC: u32 = FIRST + 0x1F1;
    pub const RENDER_PICTURES_SAVE: u32 = FIRST + 0x1F2;
    pub const RENDER_SINK_PICTURES: u32 = FIRST + 0x1F3;
    /// The lead-in of the dialog that goes back to the main menu ("{}" the trouble).
    pub const BACK_TO_MENU: u32 = FIRST + 0xFF;
    /// The save code page (`save_code`): its texts follow each other from the options menu's
    /// item.
    pub const SAVE_CODE_ITEM: u32 = FIRST + 0x106;
    pub const SAVE_CODE_TITLE: u32 = FIRST + 0x107;
    pub const SAVE_CODE_COPY: u32 = FIRST + 0x108;
    pub const SAVE_CODE_PASTE: u32 = FIRST + 0x109;
    pub const SAVE_CODE_CAMERA: u32 = FIRST + 0x10A;
    pub const SAVE_CODE_BACK: u32 = FIRST + 0x10B;
    pub const SAVE_CODE_KEYS: u32 = FIRST + 0x10C;
    pub const SAVE_CODE_QR_WHOLE: u32 = FIRST + 0x10D;
    pub const SAVE_CODE_LENGTH: u32 = FIRST + 0x112;
    pub const SAVE_CODE_COPIED: u32 = FIRST + 0x113;
    pub const SAVE_CODE_CLIPBOARD_EMPTY: u32 = FIRST + 0x114;
    pub const SAVE_CODE_BAD_CODE: u32 = FIRST + 0x115;
    pub const SAVE_CODE_NO_CAMERA: u32 = FIRST + 0x116;
    pub const SAVE_CODE_LOOKING: u32 = FIRST + 0x117;
    pub const SAVE_CODE_CAMERA_DENIED: u32 = FIRST + 0x118;
    pub const SAVE_CODE_CONFIRM_TITLE: u32 = FIRST + 0x119;
    pub const SAVE_CODE_IN_CODE: u32 = FIRST + 0x11A;
    pub const SAVE_CODE_NOW: u32 = FIRST + 0x11B;
    pub const SAVE_CODE_ROW_MADE: u32 = FIRST + 0x11C;
    pub const SAVE_CODE_ROW_PROGRAM: u32 = FIRST + 0x11D;
    pub const SAVE_CODE_ROW_BEST: u32 = FIRST + 0x120;
    pub const SAVE_CODE_ROW_SETUPS: u32 = FIRST + 0x121;
    pub const SAVE_CODE_ROW_GAMES: u32 = FIRST + 0x122;
    pub const SAVE_CODE_YES: u32 = FIRST + 0x123;
    pub const SAVE_CODE_NO: u32 = FIRST + 0x124;
    pub const SAVE_CODE_DONE: u32 = FIRST + 0x125;
    pub const SAVE_CODE_FAILED: u32 = FIRST + 0x126;
    pub const SAVE_CODE_NOT_HELD: u32 = FIRST + 0x127;
    pub const SAVE_CODE_CONFIRM_KEYS: u32 = FIRST + 0x128;
    pub const SAVE_CODE_NOTE: u32 = FIRST + 0x129;
    /// The page's notes for a code of several QR codes ("{}" the count), a part's place
    /// ("{}" its number, "{}" the count), the camera's progress ("{}" read, "{}" of how
    /// many), the numbers read ("{}"), a part of another code, and a state too long for parts.
    pub const SAVE_CODE_PARTS_NOTE: u32 = FIRST + 0x160;
    pub const SAVE_CODE_PART_OF: u32 = FIRST + 0x161;
    pub const SAVE_CODE_PARTS_READ: u32 = FIRST + 0x162;
    pub const SAVE_CODE_PARTS_HELD: u32 = FIRST + 0x163;
    pub const SAVE_CODE_PART_OTHER: u32 = FIRST + 0x164;
    pub const SAVE_CODE_TOO_LONG: u32 = FIRST + 0x165;
    /// The save code page's density choice: the button's label while the large codes are shown
    /// (it switches to the small ones) and while the small ones are (it switches back), and the
    /// notes under the text for each.
    pub const SAVE_CODE_SMALL_BUTTON: u32 = FIRST + 0x190;
    pub const SAVE_CODE_LARGE_BUTTON: u32 = FIRST + 0x191;
    pub const SAVE_CODE_LARGE_NOTE: u32 = FIRST + 0x192;
    pub const SAVE_CODE_SMALL_NOTE: u32 = FIRST + 0x193;
    /// The scan screen's line naming the camera in use ("{}" its number, "{}" how many, "{}" its
    /// name) and the keys that choose another.
    pub const SAVE_CODE_CAMERA_NAME: u32 = FIRST + 0x180;
    pub const SAVE_CODE_CAMERA_SWITCH: u32 = FIRST + 0x181;
    /// The same line on a touch screen, where a slide sideways chooses another camera.
    pub const SAVE_CODE_CAMERA_SWITCH_TOUCH: u32 = FIRST + 0x182;
    /// The installer's folder page, on a folder that holds something already: what is wrong and
    /// what to do.
    pub const INSTALL_NOT_EMPTY: u32 = FIRST + 0x189;
    pub const INSTALL_NOT_EMPTY_HELP: u32 = FIRST + 0x18A;
    /// A debug tool drove, moved or froze the car: the race does not count for the records.
    pub const RACE_NOT_COUNTED: u32 = FIRST + 0x18B;
    /// The advanced page's row that deletes everything saved, its question, the answers' labels, and what the player is told after
    /// the deletion (all went, or some could not be removed).
    pub const DELETE_DATA: u32 = FIRST + 0x1A0;
    pub const DELETE_ASK: u32 = FIRST + 0x1A1;
    /// The deletion question's title (the row's name is lower case like every row's).
    pub const DELETE_TITLE: u32 = FIRST + 0x1A2;
    pub const DIALOG_YES: u32 = FIRST + 0x1A3;
    pub const DIALOG_NO: u32 = FIRST + 0x1A4;
    pub const DELETE_DONE: u32 = FIRST + 0x1A5;
    pub const DELETE_FAILED: u32 = FIRST + 0x1A6;
    /// The advanced page's row (phones) that opens the share sheet with the program's log.
    pub const SHARE_LOG: u32 = FIRST + 0x1A7;
    /// The notice that a course a mod's program built could not be kept on disk ("{}" the file
    /// and why): it is built again at the next start.
    pub const BUILD_NOT_KEPT: u32 = FIRST + 0x1AB;
    /// The help line of the page of a refused mod.
    pub const MODS_REFUSED_HELP: u32 = FIRST + 0x1AF;
    /// The mods' page (the options menu's last item before back): the item's name and the page's
    /// title, the page selector of the list, the label of each row, the words for a refused mod and one whose folder is gone, the line
    /// when there is none, and what the keys do.
    pub const MODS_BUTTON: u32 = FIRST + 0x1C0;
    pub const MODS_MORE: u32 = FIRST + 0x1C1;
    pub const MODS_ROW: u32 = FIRST + 0x1C2;
    pub const MODS_REFUSED: u32 = FIRST + 0x1C3;
    pub const MODS_MISSING: u32 = FIRST + 0x1C4;
    /// Safe mode (`--no-mods`): the word for a mod's state on the page, the notice at start, and
    /// the refusal of switching a mod or opening what needs mods.
    pub const MODS_SAFE: u32 = FIRST + 0x25;
    pub const SAFE_MODE_NOTICE: u32 = FIRST + 0x26;
    pub const SAFE_MODE_REFUSED: u32 = FIRST + 0x27;
    pub const MODS_NONE: u32 = FIRST + 0x1C5;
    pub const MODS_HELP: u32 = FIRST + 0x1C6;
    /// What the keys do on a mod's settings page (the page of a mod that offers settings).
    pub const MODS_SETTINGS_HELP: u32 = FIRST + 0x1CB;
    /// The replay viewer's button that opens the window saying which mods the replay was made with,
    /// and the name it shows when it has the highlight.
    /// The mods of a network game: the question the player is asked when the host plays with mods
    /// they have not ("{}" the mods, each with its size, a line each), the notice that the game
    /// was not joined ("{}" why), the line shown while the mods come ("{}" how much), and the
    /// lobby's line of the session's mods ("{}" their ids) and the same for none.
    pub const NET_MODS_ASK: u32 = FIRST + 0x1C9;
    pub const NET_MODS_NOT_JOINED: u32 = FIRST + 0x1CA;
    pub const NET_MODS_TAKING: u32 = FIRST + 0x1CC;
    pub const NET_MODS_LOBBY: u32 = FIRST + 0x1CD;
    pub const NET_MODS_NONE: u32 = FIRST + 0x1CE;
    /// The last line of the question's list: the mods' size in all ("{}").
    pub const NET_MODS_TOTAL: u32 = FIRST + 0x195;
    /// Why the game was not joined, for the notice's "{}": a mod ("{}" its id) too big to send,
    /// the mods more in all ("{}" their size) than is taken from one host, the player's "no"
    /// ("{}" the mods' ids), a host that told nothing of its mods, a mod ("{}" its id) the host
    /// does not send, the connection lost ("{}" nothing, or the transport's reason in brackets
    /// after a space), the mods not come in time, and the player's Escape while they came.
    pub const NET_MODS_TOO_BIG: u32 = FIRST + 0x196;
    pub const NET_MODS_TOO_MANY: u32 = FIRST + 0x197;
    pub const NET_MODS_DECLINED: u32 = FIRST + 0x198;
    pub const NET_MODS_NOT_TOLD: u32 = FIRST + 0x199;
    pub const NET_MODS_NOT_SENT: u32 = FIRST + 0x19A;
    pub const NET_MODS_LOST: u32 = FIRST + 0x19B;
    pub const NET_MODS_LATE: u32 = FIRST + 0x19C;
    pub const NET_MODS_NOT_TAKEN: u32 = FIRST + 0x19D;
    /// Two more reasons: the game was started without mods and the host plays with some ("{}"
    /// their ids), and a mod of the host's that cannot be used on this machine ("{}" the mod and
    /// why, as the mods' page words a mod's refusal).
    pub const NET_MODS_SAFE_MODE: u32 = FIRST + 0x19E;
    pub const NET_MODS_UNUSABLE: u32 = FIRST + 0x19F;
    pub const NET_PROGRAM_COURSE: u32 = FIRST + 0x183;
    pub const NET_RACE_CALLED_OFF: u32 = FIRST + 0x184;
    pub const NET_COURSE_HOST_NOT_BUILT: u32 = FIRST + 0x185;
    pub const NET_COURSE_NOT_BUILT: u32 = FIRST + 0x186;
    pub const NET_COURSE_DIFFERS: u32 = FIRST + 0x187;
    pub const NET_COURSE_TOO_FAR: u32 = FIRST + 0x188;
    /// The mods' page's rows that add a mod from a zip or a folder and remove one (the next mod chosen), the row's name
    /// while removing, and the line that says what Enter does then; the notices and questions of adding and removing ("{}" is
    /// the reason, the folder, the versions, the mod or the mods).
    /// The mods' page's row that makes a new mod and its form's words: the title, the line over the
    /// rows, the rows' labels, the line under the program's row, and the notices after ("{}" is the
    /// mod's folder, its project's folder, the reason).
    pub const MODS_NEW: u32 = FIRST + 0x04;
    pub const MODS_NEW_TITLE: u32 = FIRST + 0x05;
    pub const MODS_NEW_HELP: u32 = FIRST + 0x06;
    pub const MODS_NEW_ID: u32 = FIRST + 0x07;
    pub const MODS_NEW_NAME: u32 = FIRST + 0x08;
    pub const MODS_NEW_PROGRAM: u32 = FIRST + 0x09;
    pub const MODS_NEW_PROGRAM_HELP: u32 = FIRST + 0x0A;
    pub const MODS_NEW_MAKE: u32 = FIRST + 0x0B;
    pub const MODS_NEW_MADE: u32 = FIRST + 0x0C;
    pub const MODS_NEW_PROJECT: u32 = FIRST + 0x0D;
    pub const MODS_NEW_FAILED: u32 = FIRST + 0x0E;
    pub const MODS_ADD: u32 = FIRST + 0x1E4;
    pub const MODS_ADD_FOLDER: u32 = FIRST + 0x1E5;
    pub const MODS_REMOVE: u32 = FIRST + 0x1E6;
    pub const MODS_REMOVE_CANCEL: u32 = FIRST + 0x1D3;
    pub const MODS_REMOVE_HINT: u32 = FIRST + 0x1D4;
    pub const MODS_BUSY: u32 = FIRST + 0x1D5;
    pub const MODS_RESCAN: u32 = FIRST + 0x1D6;
    pub const MODS_NOT_ADDED: u32 = FIRST + 0x1D7;
    pub const MODS_REPLACE_ASK: u32 = FIRST + 0x1D8;
    pub const MODS_REMOVE_ASK: u32 = FIRST + 0x1D9;
    pub const MODS_REMOVE_NEEDED: u32 = FIRST + 0x1E7;
    pub const MODS_REMOVE_FAILED: u32 = FIRST + 0x1E8;
    /// A mod's page: the row that opens its HUD pieces, the HUD page's help line, and the names of a
    /// piece's size and its two shifts.
    pub const MODS_HUD: u32 = FIRST + 0x1E9;
    pub const MODS_HUD_HELP: u32 = FIRST + 0x1EA;
    pub const MODS_HUD_SIZE: u32 = FIRST + 0x1DE;
    pub const MODS_HUD_ACROSS: u32 = FIRST + 0x1DF;
    pub const MODS_HUD_DOWN: u32 = FIRST + 0x1E0;
    /// The button that opens the part of the mods' page with the actions (new, add, look again, remove).
    pub const MODS_ACTIONS: u32 = FIRST + 0x1E1;
    /// The mods' page selector: the places shown and the count ("{}-{} of {}").
    pub const MODS_RANGE: u32 = FIRST + 0x1BF;
    /// A mod's page, on a mod that draws HUD: the value of the HUD pieces row ("{}" of "{}" shown)
    /// and the help line that says what the row opens.
    pub const MODS_HUD_COUNT: u32 = FIRST + 0x1E2;
    pub const MODS_SETTINGS_HELP_HUD: u32 = FIRST + 0x1E3;
    /// A mod's page, on a mod whose program adds menu entries: the row that opens them, its value
    /// ("{}" entries) and the help line of the page of the entries.
    pub const MODS_MENU: u32 = FIRST + 0x1F6;
    pub const MODS_MENU_COUNT: u32 = FIRST + 0x1F7;
    pub const MODS_MENU_HELP: u32 = FIRST + 0x1F8;
    /// A mod's page, on a mod whose texts are not in the player's language: the line that says
    /// which language they are shown in ("{}" the language's code).
    pub const MODS_TEXTS_IN: u32 = FIRST + 0x1BB;
    /// The stage page of a mod's rally of one drive: what the best time and top speed rows say when no
    /// drive has been recorded, and the line that names the drive's stages when the rally has no
    /// description of its own.
    pub const DRIVE_NO_RECORD: u32 = FIRST + 0x1F9;
    pub const DRIVE_STAGES: u32 = FIRST + 0x1FA;
    /// The stage page of a stage run in a look or a rain or snow given in place of its own: what
    /// the weather line says of it (`race::look_words`), each a short sentence of its own.
    pub const CONDITIONS_DAY: u32 = FIRST + 0x14E;
    pub const CONDITIONS_DUSK: u32 = FIRST + 0x14F;
    pub const CONDITIONS_NIGHT: u32 = FIRST + 0x150;
    pub const CONDITIONS_FOG: u32 = FIRST + 0x151;
    pub const CONDITIONS_DRY: u32 = FIRST + 0x152;
    pub const CONDITIONS_LIGHT_RAIN: u32 = FIRST + 0x153;
    pub const CONDITIONS_RAIN: u32 = FIRST + 0x154;
    pub const CONDITIONS_HEAVY_RAIN: u32 = FIRST + 0x155;
    pub const CONDITIONS_LIGHT_SNOW: u32 = FIRST + 0x156;
    pub const CONDITIONS_SNOW: u32 = FIRST + 0x157;
    pub const CONDITIONS_HEAVY_SNOW: u32 = FIRST + 0x158;
    /// The panel the stage page shows while the course of a stage whose course a program builds
    /// is built for its map.
    pub const STAGE_PAGE_BUILDING: u32 = FIRST + 0x1FB;
    /// A mod's page: the button that sets every value of the mod back to its default, and the
    /// question it asks (its title and text).
    pub const MODS_DEFAULTS: u32 = FIRST + 0x1FC;
    pub const MODS_DEFAULTS_TITLE: u32 = FIRST + 0x1FD;
    pub const MODS_DEFAULTS_ASK: u32 = FIRST + 0x1FE;
    /// The notice of a mod's picture the game cannot hold ("{}" the mod, the picture and why).
    pub const MOD_PICTURE_LOST: u32 = FIRST + 0x1FF;
    /// The notice of a mod that is on with parts of its files left out, which no longer fit what
    /// they go with ("{}" the mod).
    pub const MOD_PARTS_LEFT_OUT: u32 = FIRST + 0x1BC;
    /// The question before an older replay is watched whose mods that change play are not
    /// installed, so not known to be unused by its race ("{}" the mods).
    pub const REPLAY_MODS_UNCHECKED: u32 = FIRST + 0x1BD;
    /// In that question, a mod the race had that is installed with other files ("{}" the mod's
    /// name, the version the replay names, the version here).
    pub const REPLAY_MOD_CHANGED: u32 = FIRST + 0x1B2;
    /// In that question, a mod the race had that is not here ("{}" its name, its version).
    pub const REPLAY_MOD_NOT_HERE: u32 = FIRST + 0x1B3;
    /// In that question, a course a mod's program builds that is not the one the race was
    /// driven on ("{}" the mod's name).
    pub const REPLAY_COURSE_DIFFERS: u32 = FIRST + 0x1B4;
    /// The notice of a course a mod's program built with no map of its own though it should have
    /// one ("{}" the mod, the course and the program's reason).
    pub const COURSE_NO_MAP: u32 = FIRST + 0x1B1;
    /// A mod's car choice (`PickCar`): what Enter on a car that may not be chosen says when the
    /// program gave no reason.
    pub const PICKER_REFUSED: u32 = FIRST + 0x1B7;
    /// A mod program's page: what the keys do (the help line under the rows), the line that names
    /// the mod the page is the program of ("{}" the mod's name) and the button to the next rows of
    /// a page that has more than fit.
    pub const PAGE_HELP: u32 = FIRST + 0x22;
    pub const PAGE_MOD: u32 = FIRST + 0x23;
    pub const PAGE_MORE: u32 = FIRST + 0x24;
    /// The line that names the mods whose edits a built course includes ("Built with the edits
    /// of:"), and the words "stage" and "stages" after a mod's name in it.
    pub const BUILT_EDITS: u32 = FIRST + 0x1EB;
    pub const BUILT_EDITS_STAGE: u32 = FIRST + 0x1EC;
    pub const BUILT_EDITS_STAGES: u32 = FIRST + 0x1CF;
    pub const VIEWER_MODS: u32 = FIRST + 0x1C7;
    pub const VIEWER_TIP_MODS: u32 = FIRST + 0x1C8;
    /// The error dialog's last line on a touch screen, where a tap on a way chooses it.
    pub const DIALOG_KEYS_TOUCH: u32 = FIRST + 0x1B0;
    /// The replay viewer's names of its buttons, shown when the highlight moves to one: the 28
    /// buttons (the two rows' 26 in order, then the camera buttons of the third and fourth part;
    /// a camera button's name has "{}" for the number on its icon), the render button, the name
    /// while a camera is edited ("{}" the number on the button's icon), a car's HUD shown or
    /// hidden ("{}" the car's number), and the three replay speeds.
    pub const VIEWER_TIPS: u32 = FIRST + 0x12A;
    pub const VIEWER_TIP_RENDER: u32 = FIRST + 0x146;
    pub const VIEWER_TIP_EDITING: u32 = FIRST + 0x147;
    pub const VIEWER_TIP_HUD_SHOW: u32 = FIRST + 0x148;
    pub const VIEWER_TIP_HUD_HIDE: u32 = FIRST + 0x149;
    pub const VIEWER_TIP_SPEEDS: u32 = FIRST + 0x14A;
}

/// Each text's file key and id.
pub const KEYS: &[(&str, u32)] = &[
    ("blank", id::BLANK),
    ("axes", id::AXES),
    ("more_controls", id::MORE_CONTROLS),
    ("first_controls", id::FIRST_CONTROLS),
    ("wheel", id::WHEEL),
    ("full_rotation", id::FULL_ROTATION),
    ("degrees", id::DEGREES),
    ("yes", id::YES),
    ("no", id::NO),
    ("on", id::ON),
    ("off", id::OFF),
    ("h_shifter", id::H_SHIFTER),
    ("options.background_sound", id::BACKGROUND_SOUND),
    ("options.film_volume", id::FILM_VOLUME),
    ("options.network_port", id::NETWORK_PORT),
    ("network.password", id::NETWORK_PASSWORD),
    ("network.password_refused", id::PASSWORD_REFUSED),
    ("network.lock_mark", id::LOCK_MARK),
    ("network.password_prompt", id::PASSWORD_PROMPT),
    ("network.password_wrong", id::PASSWORD_WRONG),
    ("network.address_prompt", id::ADDRESS_PROMPT),
    ("network.address_help", id::ADDRESS_HELP),
    ("network.port_in_use", id::PORT_IN_USE),
    ("network.steam_input", id::STEAM_INPUT),
    ("network.steam_not_running", id::STEAM_NOT_RUNNING),
    ("network.steam_no_library", id::STEAM_NO_LIBRARY),
    ("network.steam_failed", id::STEAM_FAILED),
    ("network.left_race", id::LEFT_RACE),
    ("network.host_left", id::HOST_LEFT),
    ("button_icons", id::BUTTON_ICONS),
    ("engine_vibration", id::ENGINE_VIBRATION),
    ("default_controls", id::DEFAULT_CONTROLS),
    ("graphics.frame_limit", id::FRAME_LIMIT),
    ("graphics.no_limit", id::NO_LIMIT),
    ("graphics.display", id::DISPLAY),
    ("graphics.frames_a_second", id::FRAMES_A_SECOND),
    ("advanced.smooth_frames", id::SMOOTH_FRAMES),
    ("advanced.saved_game_controls", id::SAVE_CONTROLS),
    ("advanced.save_every_stage", id::SAVE_EVERY_STAGE),
    ("advanced.auto_save_replays", id::AUTO_SAVE_REPLAYS),
    ("advanced.auto_save_progress", id::AUTO_SAVE_PROGRESS),
    ("saves.auto_page", id::AUTO_PAGE),
    ("saves.mods_page", id::MODS_SAVES_PAGE),
    ("advanced.more", id::ADVANCED_MORE),
    ("advanced.first", id::ADVANCED_FIRST),
    ("advanced.page_of", id::PAGE_OF),
    ("split_screen.three", id::SPLIT_THREE),
    ("split_screen.four", id::SPLIT_FOUR),
    ("graphics.render_scale", id::RENDER_SCALE),
    ("graphics.anisotropy", id::ANISOTROPY),
    ("graphics.anti_aliasing", id::ANTI_ALIASING),
    ("graphics.more", id::GRAPHICS_MORE),
    ("graphics.sharp_scaling", id::SHARP_SCALING),
    ("graphics.driver_inside", id::DRIVER_INSIDE),
    ("graphics.driver_shown", id::DRIVER_SHOWN),
    ("graphics.driver_hidden", id::DRIVER_HIDDEN),
    ("graphics.hud_box", id::HUD_BOX),
    ("graphics.window_mode", id::WINDOW_MODE),
    ("graphics.window", id::WINDOW),
    ("graphics.full_screen", id::FULL_SCREEN),
    ("graphics.borderless", id::BORDERLESS),
    ("graphics.custom", id::CUSTOM),
    ("graphics.gpu_software", id::GPU_SOFTWARE),
    ("graphics.gpu_automatic", id::GPU_AUTOMATIC),
    ("lobby.save_replay", id::SAVE_REPLAY),
    ("lobby.settings", id::LOBBY_SETTINGS),
    ("lobby.replay_not_saved", id::REPLAY_NOT_SAVED),
    ("replays.old", id::REPLAY_OLD),
    ("lobby.bots_0", id::BOTS),
    ("lobby.bots_1", id::BOTS + 1),
    ("lobby.bots_2", id::BOTS + 2),
    ("lobby.bots_3", id::BOTS + 3),
    ("lobby.bots_4", id::BOTS + 4),
    ("lobby.bots_5", id::BOTS + 5),
    ("lobby.bots_6", id::BOTS + 6),
    ("lobby.bots_7", id::BOTS + 7),
    ("lobby.ghost_off", id::GHOST),
    ("lobby.ghost_on", id::GHOST + 1),
    ("lobby.ghost_notice", id::GHOST_NOTICE),
    ("lobby.bots_any_car", id::BOTS_ANY_CAR),
    ("lobby.bots_category", id::BOTS_CATEGORY),
    ("lobby.bots_pace", id::BOTS_PACE),
    ("advanced.opponent_kinds", id::OPPONENT_KINDS),
    ("advanced.opponents", id::OPPONENTS),
    ("advanced.opponents_original", id::OPPONENTS_ORIGINAL),
    ("advanced.opponents_any", id::OPPONENTS_ANY),
    ("advanced.opponents_category", id::OPPONENTS_CATEGORY),
    ("advanced.opponents_pace", id::OPPONENTS_PACE),
    ("advanced.cars_by_category", id::CARS_BY_CATEGORY),
    ("advanced.every_category", id::EVERY_CATEGORY),
    ("lobby.not_ready", id::NOT_READY),
    ("viewer.render_title", id::RENDER_TITLE),
    ("viewer.render_size", id::RENDER_SIZE),
    ("viewer.render_fps", id::RENDER_FPS),
    ("viewer.render_part", id::RENDER_PART),
    ("viewer.render_quality", id::RENDER_QUALITY),
    ("viewer.render_sound", id::RENDER_SOUND),
    ("viewer.render_file", id::RENDER_FILE),
    ("viewer.render_folder", id::RENDER_FOLDER),
    ("viewer.render_go", id::RENDER_GO),
    ("viewer.render_cancel", id::RENDER_CANCEL),
    ("viewer.render_screen", id::RENDER_SCREEN),
    ("viewer.render_whole", id::RENDER_WHOLE),
    ("viewer.render_from_here", id::RENDER_FROM_HERE),
    ("viewer.render_marked", id::RENDER_MARKED),
    ("viewer.render_quality_low", id::RENDER_QUALITIES),
    ("viewer.render_quality_medium", id::RENDER_QUALITIES + 1),
    ("viewer.render_quality_high", id::RENDER_QUALITIES + 2),
    ("viewer.render_quality_best", id::RENDER_QUALITIES + 3),
    ("viewer.render_no_encoder", id::RENDER_NO_ENCODER),
    ("viewer.render_keys", id::RENDER_KEYS),
    ("viewer.render_progress_title", id::RENDER_PROGRESS_TITLE),
    ("viewer.render_percent", id::RENDER_PERCENT),
    ("viewer.render_frames", id::RENDER_FRAMES),
    ("viewer.render_starting", id::RENDER_STARTING),
    ("viewer.render_finishing", id::RENDER_FINISHING),
    ("viewer.render_done", id::RENDER_DONE),
    ("viewer.render_failed", id::RENDER_FAILED),
    ("viewer.render_why_picture", id::RENDER_WHY_PICTURE),
    ("viewer.render_why_folder", id::RENDER_WHY_FOLDER),
    ("viewer.render_why_copy", id::RENDER_WHY_COPY),
    ("viewer.render_speed", id::RENDER_SPEED),
    ("viewer.render_left", id::RENDER_LEFT),
    ("viewer.render_encoder", id::RENDER_ENCODER),
    ("viewer.render_encoder_automatic", id::RENDER_ENCODERS),
    ("viewer.render_encoder_software", id::RENDER_ENCODERS + 1),
    ("viewer.render_no_ffmpeg", id::RENDER_NO_FFMPEG),
    ("viewer.render_encoder_failed", id::RENDER_ENCODER_FAILED),
    ("viewer.render_encoder_redone", id::RENDER_ENCODER_REDONE),
    ("viewer.render_sound_failed", id::RENDER_SOUND_FAILED),
    ("viewer.render_pictures_title", id::RENDER_PICTURES_TITLE),
    ("viewer.render_pictures_ask", id::RENDER_PICTURES_ASK),
    ("viewer.render_install_linux", id::RENDER_INSTALL_LINUX),
    ("viewer.render_install_windows", id::RENDER_INSTALL_WINDOWS),
    ("viewer.render_install_mac", id::RENDER_INSTALL_MAC),
    ("viewer.render_pictures_save", id::RENDER_PICTURES_SAVE),
    ("viewer.render_sink_pictures", id::RENDER_SINK_PICTURES),
    ("dialog.error", id::DIALOG_ERROR),
    ("dialog.notice", id::DIALOG_NOTICE),
    ("dialog.quit", id::DIALOG_QUIT),
    ("dialog.continue", id::DIALOG_CONTINUE),
    ("dialog.log", id::DIALOG_LOG),
    ("dialog.keys", id::DIALOG_KEYS),
    ("dialog.damaged_savegame", id::DAMAGED_SAVEGAME),
    ("dialog.damaged_replay", id::DAMAGED_REPLAY),
    ("dialog.savegame_refused", id::SAVEGAME_REFUSED),
    ("dialog.replay_refused", id::REPLAY_REFUSED),
    ("dialog.series_refused", id::SERIES_REFUSED),
    ("dialog.settings_reset", id::SETTINGS_RESET),
    ("dialog.damaged_file", id::DAMAGED_FILE),
    ("dialog.not_saved", id::NOT_SAVED),
    ("dialog.missing_file", id::MISSING_FILE),
    ("dialog.gpu_remade", id::GPU_REMADE),
    ("dialog.gpu_lost", id::GPU_LOST),
    ("dialog.main_menu", id::DIALOG_MENU),
    ("dialog.bad_picture", id::BAD_PICTURE),
    ("dialog.bad_sound", id::BAD_SOUND),
    ("dialog.bad_peer", id::BAD_PEER),
    ("dialog.bad_replay_play", id::BAD_REPLAY_PLAY),
    ("dialog.sections_left_out", id::SECTIONS_LEFT_OUT),
    ("dialog.back_to_menu", id::BACK_TO_MENU),
    ("advanced.title", id::ADVANCED),
    ("advanced.threads", id::ADVANCED_ROWS),
    ("advanced.renderer", id::ADVANCED_ROWS + 1),
    ("advanced.frame_counter", id::ADVANCED_ROWS + 2),
    ("advanced.films", id::ADVANCED_ROWS + 3),
    ("advanced.screenshots", id::ADVANCED_ROWS + 4),
    ("advanced.nonlinear_steering", id::ADVANCED_ROWS + 5),
    ("advanced.automatic_neutral", id::ADVANCED_ROWS + 6),
    ("advanced.rain_and_snow", id::ADVANCED_ROWS + 7),
    ("advanced.quit_pictures", id::ADVANCED_ROWS + 10),
    ("advanced.gpu", id::RENDERER_GPU),
    ("advanced.software", id::RENDERER_SOFTWARE),
    ("advanced.gles", id::RENDERER_GLES),
    ("advanced.gl", id::RENDERER_GL),
    ("advanced.next_start", id::NEXT_START),
    ("advanced.no_gpu", id::NO_GPU),
    ("advanced.apply", id::APPLY),
    ("advanced.delete_data", id::DELETE_DATA),
    ("advanced.mods_button", id::MODS_BUTTON),
    ("advanced.mods_more", id::MODS_MORE),
    ("advanced.mods_row", id::MODS_ROW),
    ("advanced.mods_refused", id::MODS_REFUSED),
    ("advanced.mods_missing", id::MODS_MISSING),
    ("advanced.mods_none", id::MODS_NONE),
    ("advanced.mods_safe", id::MODS_SAFE),
    ("advanced.safe_mode_notice", id::SAFE_MODE_NOTICE),
    ("advanced.build_not_kept", id::BUILD_NOT_KEPT),
    ("advanced.safe_mode_refused", id::SAFE_MODE_REFUSED),
    ("advanced.mods_help", id::MODS_HELP),
    ("advanced.mods_settings_help", id::MODS_SETTINGS_HELP),
    ("advanced.mods_new", id::MODS_NEW),
    ("advanced.mods_new_title", id::MODS_NEW_TITLE),
    ("advanced.mods_new_help", id::MODS_NEW_HELP),
    ("advanced.mods_new_id", id::MODS_NEW_ID),
    ("advanced.mods_new_name", id::MODS_NEW_NAME),
    ("advanced.mods_new_program", id::MODS_NEW_PROGRAM),
    ("advanced.mods_new_program_help", id::MODS_NEW_PROGRAM_HELP),
    ("advanced.mods_new_make", id::MODS_NEW_MAKE),
    ("advanced.mods_new_made", id::MODS_NEW_MADE),
    ("advanced.mods_new_project", id::MODS_NEW_PROJECT),
    ("advanced.mods_new_failed", id::MODS_NEW_FAILED),
    ("advanced.mods_add", id::MODS_ADD),
    ("advanced.mods_add_folder", id::MODS_ADD_FOLDER),
    ("advanced.mods_remove", id::MODS_REMOVE),
    ("advanced.mods_remove_cancel", id::MODS_REMOVE_CANCEL),
    ("advanced.mods_remove_hint", id::MODS_REMOVE_HINT),
    ("advanced.mods_busy", id::MODS_BUSY),
    ("advanced.mods_rescan", id::MODS_RESCAN),
    ("advanced.mods_not_added", id::MODS_NOT_ADDED),
    ("advanced.mods_replace_ask", id::MODS_REPLACE_ASK),
    ("advanced.mods_remove_ask", id::MODS_REMOVE_ASK),
    ("advanced.mods_remove_needed", id::MODS_REMOVE_NEEDED),
    ("advanced.mods_remove_failed", id::MODS_REMOVE_FAILED),
    ("advanced.mods_hud", id::MODS_HUD),
    ("advanced.mods_hud_help", id::MODS_HUD_HELP),
    ("advanced.mods_hud_size", id::MODS_HUD_SIZE),
    ("advanced.mods_hud_across", id::MODS_HUD_ACROSS),
    ("advanced.mods_hud_down", id::MODS_HUD_DOWN),
    ("advanced.mods_actions", id::MODS_ACTIONS),
    ("advanced.mods_range", id::MODS_RANGE),
    ("advanced.mods_hud_count", id::MODS_HUD_COUNT),
    ("advanced.mods_menu", id::MODS_MENU),
    ("advanced.mods_menu_count", id::MODS_MENU_COUNT),
    ("advanced.mods_menu_help", id::MODS_MENU_HELP),
    ("advanced.mods_texts_in", id::MODS_TEXTS_IN),
    ("advanced.page_help", id::PAGE_HELP),
    ("advanced.page_mod", id::PAGE_MOD),
    ("advanced.page_more", id::PAGE_MORE),
    ("stage_page.drive_no_record", id::DRIVE_NO_RECORD),
    ("stage_page.drive_stages", id::DRIVE_STAGES),
    ("stage_page.conditions_day", id::CONDITIONS_DAY),
    ("stage_page.conditions_dusk", id::CONDITIONS_DUSK),
    ("stage_page.conditions_night", id::CONDITIONS_NIGHT),
    ("stage_page.conditions_fog", id::CONDITIONS_FOG),
    ("stage_page.conditions_dry", id::CONDITIONS_DRY),
    (
        "stage_page.conditions_light_rain",
        id::CONDITIONS_LIGHT_RAIN,
    ),
    ("stage_page.conditions_rain", id::CONDITIONS_RAIN),
    (
        "stage_page.conditions_heavy_rain",
        id::CONDITIONS_HEAVY_RAIN,
    ),
    (
        "stage_page.conditions_light_snow",
        id::CONDITIONS_LIGHT_SNOW,
    ),
    ("stage_page.conditions_snow", id::CONDITIONS_SNOW),
    (
        "stage_page.conditions_heavy_snow",
        id::CONDITIONS_HEAVY_SNOW,
    ),
    ("stage_page.building", id::STAGE_PAGE_BUILDING),
    ("advanced.mods_defaults", id::MODS_DEFAULTS),
    ("dialog.mods_defaults_title", id::MODS_DEFAULTS_TITLE),
    ("dialog.mods_defaults_ask", id::MODS_DEFAULTS_ASK),
    ("dialog.mod_picture_lost", id::MOD_PICTURE_LOST),
    ("dialog.mod_parts_left_out", id::MOD_PARTS_LEFT_OUT),
    ("dialog.replay_mods_unchecked", id::REPLAY_MODS_UNCHECKED),
    ("dialog.replay_mod_changed", id::REPLAY_MOD_CHANGED),
    ("dialog.replay_mod_not_here", id::REPLAY_MOD_NOT_HERE),
    ("dialog.replay_course_differs", id::REPLAY_COURSE_DIFFERS),
    ("dialog.course_no_map", id::COURSE_NO_MAP),
    ("car_picker.refused", id::PICKER_REFUSED),
    ("stage_page.built_edits", id::BUILT_EDITS),
    ("stage_page.built_edits_stage", id::BUILT_EDITS_STAGE),
    ("stage_page.built_edits_stages", id::BUILT_EDITS_STAGES),
    (
        "advanced.mods_settings_help_hud",
        id::MODS_SETTINGS_HELP_HUD,
    ),
    ("network.mods_ask", id::NET_MODS_ASK),
    ("network.mods_not_joined", id::NET_MODS_NOT_JOINED),
    ("network.mods_taking", id::NET_MODS_TAKING),
    ("network.mods_lobby", id::NET_MODS_LOBBY),
    ("network.mods_none", id::NET_MODS_NONE),
    ("network.mods_total", id::NET_MODS_TOTAL),
    ("network.mods_too_big", id::NET_MODS_TOO_BIG),
    ("network.mods_too_many", id::NET_MODS_TOO_MANY),
    ("network.mods_declined", id::NET_MODS_DECLINED),
    ("network.mods_not_told", id::NET_MODS_NOT_TOLD),
    ("network.mods_not_sent", id::NET_MODS_NOT_SENT),
    ("network.mods_lost", id::NET_MODS_LOST),
    ("network.mods_late", id::NET_MODS_LATE),
    ("network.mods_not_taken", id::NET_MODS_NOT_TAKEN),
    ("network.mods_safe_mode", id::NET_MODS_SAFE_MODE),
    ("network.mods_unusable", id::NET_MODS_UNUSABLE),
    ("network.program_course", id::NET_PROGRAM_COURSE),
    ("network.race_called_off", id::NET_RACE_CALLED_OFF),
    (
        "network.course_host_not_built",
        id::NET_COURSE_HOST_NOT_BUILT,
    ),
    ("network.course_not_built", id::NET_COURSE_NOT_BUILT),
    ("network.course_differs", id::NET_COURSE_DIFFERS),
    ("network.course_too_far", id::NET_COURSE_TOO_FAR),
    ("viewer.mods", id::VIEWER_MODS),
    ("viewer.tip_mods", id::VIEWER_TIP_MODS),
    ("advanced.share_log", id::SHARE_LOG),
    ("advanced.mods_refused_help", id::MODS_REFUSED_HELP),
    ("dialog.delete", id::DELETE_ASK),
    ("dialog.delete_title", id::DELETE_TITLE),
    ("dialog.yes", id::DIALOG_YES),
    ("dialog.no", id::DIALOG_NO),
    ("dialog.delete_done", id::DELETE_DONE),
    ("dialog.delete_failed", id::DELETE_FAILED),
    ("dialog.keys_touch", id::DIALOG_KEYS_TOUCH),
    ("icon_styles.automatic", id::ICON_STYLES),
    ("icon_styles.xbox", id::ICON_STYLES + 1),
    ("icon_styles.playstation", id::ICON_STYLES + 2),
    ("icon_styles.steam_deck", id::ICON_STYLES + 3),
    ("icon_styles.numbers", id::ICON_STYLES + 4),
    ("kick.not_host", id::KICK_ANSWERS),
    ("kick.no_player", id::KICK_ANSWERS + 1),
    ("kick.done", id::KICK_ANSWERS + 2),
    ("kick.failed", id::KICK_ANSWERS + 3),
    ("hints.yes", id::HINTS),
    ("hints.no", id::HINTS + 1),
    ("hints.type", id::HINTS + 2),
    ("hints.delete", id::HINTS + 3),
    ("hints.cancel", id::HINTS + 4),
    ("hints.done", id::HINTS + 5),
    ("joystick_axis.x", id::JOYSTICK_AXIS),
    ("joystick_axis.y", id::JOYSTICK_AXIS + 1),
    ("joystick_axis.z", id::JOYSTICK_AXIS + 2),
    ("joystick_axis.rx", id::JOYSTICK_AXIS + 3),
    ("joystick_axis.ry", id::JOYSTICK_AXIS + 4),
    ("joystick_axis.rz", id::JOYSTICK_AXIS + 5),
    ("pad_axis.left_stick_x", id::PAD_AXIS),
    ("pad_axis.left_stick_y", id::PAD_AXIS + 1),
    ("pad_axis.right_stick_x", id::PAD_AXIS + 2),
    ("pad_axis.right_stick_y", id::PAD_AXIS + 3),
    ("pad_axis.left_trigger", id::PAD_AXIS + 4),
    ("pad_axis.right_trigger", id::PAD_AXIS + 5),
    ("axis_page.axis", id::SETTINGS),
    ("axis_page.dead_zone", id::SETTINGS + 1),
    ("axis_page.sensitivity", id::SETTINGS + 2),
    ("axis_page.range", id::SETTINGS + 3),
    ("axis_page.invert", id::SETTINGS + 4),
    ("axis_page.position", id::SETTINGS + 5),
    ("sensitivity.linear", id::LINEAR),
    ("sensitivity.gentle", id::GENTLE),
    ("sensitivity.quick", id::QUICK),
    ("control_rows.steering_axis", id::CONTROL_ROWS),
    ("control_rows.accelerate_axis", id::CONTROL_ROWS + 1),
    ("control_rows.brake_axis", id::CONTROL_ROWS + 2),
    ("control_rows.steer_left_button", id::CONTROL_ROWS + 3),
    ("control_rows.steer_right_button", id::CONTROL_ROWS + 4),
    ("control_rows.accelerate_button", id::CONTROL_ROWS + 5),
    ("control_rows.brake_button", id::CONTROL_ROWS + 6),
    ("control_rows.gear_up", id::CONTROL_ROWS + 7),
    ("control_rows.gear_down", id::CONTROL_ROWS + 8),
    ("control_rows.handbrake", id::CONTROL_ROWS + 9),
    ("control_rows.camera", id::CONTROL_ROWS + 10),
    ("control_rows.pause", id::CONTROL_ROWS + 11),
    ("control_rows.lights", id::CONTROL_ROWS + 12),
    ("control_rows.reset_car", id::CONTROL_ROWS + 13),
    ("control_rows.names", id::CAR_NAMES),
    ("gear_rows.gear_1", id::GEAR_ROWS),
    ("gear_rows.gear_2", id::GEAR_ROWS + 1),
    ("gear_rows.gear_3", id::GEAR_ROWS + 2),
    ("gear_rows.gear_4", id::GEAR_ROWS + 3),
    ("gear_rows.gear_5", id::GEAR_ROWS + 4),
    ("gear_rows.gear_6", id::GEAR_ROWS + 5),
    ("gear_rows.gear_7", id::GEAR_ROWS + 6),
    ("gear_rows.reverse", id::GEAR_ROWS + 7),
    ("menu_rows.enter", id::MENU_ROWS),
    ("menu_rows.back", id::MENU_ROWS + 1),
    ("menu_rows.up", id::MENU_ROWS + 2),
    ("menu_rows.down", id::MENU_ROWS + 3),
    ("menu_rows.left", id::MENU_ROWS + 4),
    ("menu_rows.right", id::MENU_ROWS + 5),
    ("menu_rows.third_answer", id::MENU_ROWS + 6),
    ("menu_rows.tab", id::MENU_ROWS + 7),
    ("prompt.steering", id::PROMPT_STEERING),
    ("prompt.axis", id::PROMPT_AXIS),
    ("prompt.button", id::PROMPT_BUTTON),
    ("save_code.item", id::SAVE_CODE_ITEM),
    ("save_code.title", id::SAVE_CODE_TITLE),
    ("save_code.copy", id::SAVE_CODE_COPY),
    ("save_code.paste", id::SAVE_CODE_PASTE),
    ("save_code.camera", id::SAVE_CODE_CAMERA),
    ("save_code.back", id::SAVE_CODE_BACK),
    ("save_code.keys", id::SAVE_CODE_KEYS),
    ("save_code.qr_whole", id::SAVE_CODE_QR_WHOLE),
    ("save_code.length", id::SAVE_CODE_LENGTH),
    ("save_code.copied", id::SAVE_CODE_COPIED),
    ("save_code.clipboard_empty", id::SAVE_CODE_CLIPBOARD_EMPTY),
    ("save_code.bad_code", id::SAVE_CODE_BAD_CODE),
    ("save_code.no_camera", id::SAVE_CODE_NO_CAMERA),
    ("save_code.looking", id::SAVE_CODE_LOOKING),
    ("save_code.camera_denied", id::SAVE_CODE_CAMERA_DENIED),
    ("save_code.confirm_title", id::SAVE_CODE_CONFIRM_TITLE),
    ("save_code.in_code", id::SAVE_CODE_IN_CODE),
    ("save_code.now", id::SAVE_CODE_NOW),
    ("save_code.row_made", id::SAVE_CODE_ROW_MADE),
    ("save_code.row_program", id::SAVE_CODE_ROW_PROGRAM),
    ("save_code.row_best", id::SAVE_CODE_ROW_BEST),
    ("save_code.row_setups", id::SAVE_CODE_ROW_SETUPS),
    ("save_code.row_games", id::SAVE_CODE_ROW_GAMES),
    ("save_code.yes", id::SAVE_CODE_YES),
    ("save_code.no", id::SAVE_CODE_NO),
    ("save_code.done", id::SAVE_CODE_DONE),
    ("save_code.failed", id::SAVE_CODE_FAILED),
    ("save_code.not_held", id::SAVE_CODE_NOT_HELD),
    ("save_code.confirm_keys", id::SAVE_CODE_CONFIRM_KEYS),
    ("save_code.note", id::SAVE_CODE_NOTE),
    ("save_code.parts_note", id::SAVE_CODE_PARTS_NOTE),
    ("save_code.part_of", id::SAVE_CODE_PART_OF),
    ("save_code.parts_read", id::SAVE_CODE_PARTS_READ),
    ("save_code.parts_held", id::SAVE_CODE_PARTS_HELD),
    ("save_code.part_other", id::SAVE_CODE_PART_OTHER),
    ("save_code.too_long", id::SAVE_CODE_TOO_LONG),
    ("save_code.small_button", id::SAVE_CODE_SMALL_BUTTON),
    ("save_code.large_button", id::SAVE_CODE_LARGE_BUTTON),
    ("save_code.large_note", id::SAVE_CODE_LARGE_NOTE),
    ("save_code.small_note", id::SAVE_CODE_SMALL_NOTE),
    ("save_code.camera_name", id::SAVE_CODE_CAMERA_NAME),
    ("save_code.camera_switch", id::SAVE_CODE_CAMERA_SWITCH),
    (
        "save_code.camera_switch_touch",
        id::SAVE_CODE_CAMERA_SWITCH_TOUCH,
    ),
    ("dialog.race_not_counted", id::RACE_NOT_COUNTED),
    ("install.not_empty", id::INSTALL_NOT_EMPTY),
    ("install.not_empty_help", id::INSTALL_NOT_EMPTY_HELP),
    ("viewer.tip_render", id::VIEWER_TIP_RENDER),
    ("viewer.tip_editing", id::VIEWER_TIP_EDITING),
    ("viewer.tip_hud_show", id::VIEWER_TIP_HUD_SHOW),
    ("viewer.tip_hud_hide", id::VIEWER_TIP_HUD_HIDE),
    ("viewer.tip_speed_normal", id::VIEWER_TIP_SPEEDS),
    ("viewer.tip_speed_half", id::VIEWER_TIP_SPEEDS + 1),
    ("viewer.tip_speed_quarter", id::VIEWER_TIP_SPEEDS + 2),
    ("viewer.tip_0", id::VIEWER_TIPS),
    ("viewer.tip_1", id::VIEWER_TIPS + 1),
    ("viewer.tip_2", id::VIEWER_TIPS + 2),
    ("viewer.tip_3", id::VIEWER_TIPS + 3),
    ("viewer.tip_4", id::VIEWER_TIPS + 4),
    ("viewer.tip_5", id::VIEWER_TIPS + 5),
    ("viewer.tip_6", id::VIEWER_TIPS + 6),
    ("viewer.tip_7", id::VIEWER_TIPS + 7),
    ("viewer.tip_8", id::VIEWER_TIPS + 8),
    ("viewer.tip_9", id::VIEWER_TIPS + 9),
    ("viewer.tip_10", id::VIEWER_TIPS + 10),
    ("viewer.tip_11", id::VIEWER_TIPS + 11),
    ("viewer.tip_12", id::VIEWER_TIPS + 12),
    ("viewer.tip_13", id::VIEWER_TIPS + 13),
    ("viewer.tip_14", id::VIEWER_TIPS + 14),
    ("viewer.tip_15", id::VIEWER_TIPS + 15),
    ("viewer.tip_16", id::VIEWER_TIPS + 16),
    ("viewer.tip_17", id::VIEWER_TIPS + 17),
    ("viewer.tip_18", id::VIEWER_TIPS + 18),
    ("viewer.tip_19", id::VIEWER_TIPS + 19),
    ("viewer.tip_20", id::VIEWER_TIPS + 20),
    ("viewer.tip_21", id::VIEWER_TIPS + 21),
    ("viewer.tip_22", id::VIEWER_TIPS + 22),
    ("viewer.tip_23", id::VIEWER_TIPS + 23),
    ("viewer.tip_24", id::VIEWER_TIPS + 24),
    ("viewer.tip_25", id::VIEWER_TIPS + 25),
    ("viewer.tip_26", id::VIEWER_TIPS + 26),
    ("viewer.tip_27", id::VIEWER_TIPS + 27),
];

/// The English file, built in.
pub(crate) const ENGLISH: &str = include_str!("../../../assets/locale/english.rc2k.toml");

/// Every language's file, built in: the language's name (the `.LOC` file's, in lower case) and
/// the file's text.
pub(crate) const LANGUAGES: &[(&str, &str)] = &[
    ("english", ENGLISH),
    (
        "portuges",
        include_str!("../../../assets/locale/portuges.rc2k.toml"),
    ),
    (
        "polish",
        include_str!("../../../assets/locale/polish.rc2k.toml"),
    ),
];

/// The texts of a language file, as bytes of the language's letters by id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct File {
    texts: HashMap<u32, Vec<u8>>,
    /// The keys the file has that `KEYS` does not.
    pub unknown: Vec<String>,
}

/// The keys of `table` and their texts, each key with the tables above it joined by dots.
fn flatten(
    table: &toml::Table,
    prefix: &str,
    into: &mut Vec<(String, String)>,
) -> Result<(), String> {
    for (name, value) in table {
        let key = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}.{name}")
        };
        match value {
            toml::Value::String(text) => into.push((key, text.clone())),
            toml::Value::Table(inner) => flatten(inner, &key, into)?,
            _ => return Err(format!("{key} is not a text")),
        }
    }
    Ok(())
}

impl File {
    /// A language file's texts, as bytes of its fonts' `letters`. Refused: text that is not TOML,
    /// a value that is not a text.
    pub fn parse(text: &str, letters: Layout) -> Result<File, String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let mut pairs = Vec::new();
        flatten(&table, "", &mut pairs)?;
        let mut file = File::default();
        for (key, text) in pairs {
            match KEYS.iter().find(|(known, _)| *known == key) {
                Some(&(_, id)) => {
                    file.texts.insert(id, letters.bytes(&text));
                }
                None => file.unknown.push(key),
            }
        }
        Ok(file)
    }

    /// The text of own id `id` if the file has it.
    pub fn get(&self, id: u32) -> Option<&[u8]> {
        self.texts.get(&id).map(Vec::as_slice)
    }
}

/// The built-in English texts.
pub fn english() -> &'static File {
    static ENGLISH_TEXTS: OnceLock<File> = OnceLock::new();
    ENGLISH_TEXTS.get_or_init(|| {
        // The file is part of the program: a test keeps it parsing.
        File::parse(ENGLISH, Layout::Western).unwrap_or_default()
    })
}

/// The built-in texts of the language named `name` (any case), parsed once; none for a language
/// with no file, whose texts are English.
pub fn for_language(name: &str) -> Option<&'static File> {
    static PARSED: OnceLock<Vec<(&'static str, File)>> = OnceLock::new();
    let parsed = PARSED.get_or_init(|| {
        LANGUAGES
            .iter()
            // A file that does not parse is kept out; a test keeps every one parsing.
            .filter_map(|(name, text)| {
                Some((*name, File::parse(text, Layout::of_language(name)).ok()?))
            })
            .collect()
    });
    parsed
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .map(|(_, file)| file)
}

/// The text of own id `id`: the language's file's, else English; none for an id that is none's.
pub fn text(id: u32, language: Option<&File>) -> Option<&[u8]> {
    language
        .and_then(|file| file.get(id))
        .or_else(|| english().get(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every rally the mods may add has a name id and six drive name ids of its own, none the
    /// level names' or the made rally's.
    #[test]
    fn every_rally_has_its_name_and_its_drives_names() {
        let last = MOD_RALLIES as usize - 1;
        assert!(MOD_FIRST + (last as u32) < MOD_LEVEL_NAME);
        for rally in [0, 1, 20, 128, last] {
            for drive in 0..6 {
                let id = mod_drive_name_id(rally, drive).unwrap();
                assert_eq!(mod_drive_name_place(id), Some((rally, drive)));
                assert!(is_mod_text(id) && !(MOD_FIRST..=MOD_LAST).contains(&id));
            }
            assert_eq!(mod_drive_name_id(rally, 6), None);
        }
        assert_eq!(mod_drive_name_id(last + 1, 0), None);
        assert_eq!(mod_drive_name_place(MOD_DRIVE_NAME_LAST + 1), None);
        assert_eq!(mod_drive_name_place(MOD_DRIVE_NAME_FIRST - 1), None);
    }

    #[test]
    fn each_new_car_has_ids_of_its_own_for_its_texts() {
        use crate::race::{car_def::DESCRIPTION_LINES, car_sheet::TEXTS};
        let texts = |car: usize| {
            let lines = (0..DESCRIPTION_LINES).map(ModCarText::DescriptionLine);
            let words = (0..TEXTS).map(ModCarText::SheetWord);
            std::iter::once(ModCarText::Name)
                .chain(lines)
                .chain(words)
                .map(move |text| (car, text))
        };
        let mut seen = std::collections::BTreeSet::new();
        for (car, text) in [0, 1, 299, 70_000, MOST_MOD_CARS - 1]
            .into_iter()
            .flat_map(texts)
        {
            let id = mod_car_text_id(car, text).unwrap();
            assert!(is_mod_text(id) && seen.insert(id), "{car} {text:?}");
            assert_eq!(mod_car_text_of(id), Some((car, text)));
        }
        // The lines of a description and the words of a sheet are read as ids in a row.
        let id = |text| mod_car_text_id(5, text).unwrap();
        assert_eq!(
            id(ModCarText::DescriptionLine(6)),
            id(ModCarText::DescriptionLine(0)) + 6
        );
        assert_eq!(
            id(ModCarText::SheetWord(8)),
            id(ModCarText::SheetWord(0)) + 8
        );
        // Past the room, a line or a word a car has not, an id between a car's texts: none.
        assert_eq!(mod_car_text_id(MOST_MOD_CARS, ModCarText::Name), None);
        assert_eq!(
            mod_car_text_id(0, ModCarText::DescriptionLine(DESCRIPTION_LINES)),
            None
        );
        assert_eq!(mod_car_text_id(0, ModCarText::SheetWord(TEXTS)), None);
        assert_eq!(mod_car_text_of(MOD_CAR_FIRST + MOD_CAR_IDS - 1), None);
        assert_eq!(mod_car_text_of(MOD_CAR_FIRST - 1), None);
        assert_eq!(mod_car_text_of(MOD_CAR_LAST + 1), None);
    }

    #[test]
    fn ids_and_keys_are_unique_and_inside_the_range() {
        for (n, (key, id)) in KEYS.iter().enumerate() {
            assert!(is_own(*id), "{key}");
            assert!(KEYS[n + 1..].iter().all(|(k, i)| k != key && i != id));
        }
    }

    #[test]
    fn the_english_file_has_every_text() {
        let file = File::parse(ENGLISH, Layout::Western).unwrap();
        assert!(file.unknown.is_empty(), "{:?}", file.unknown);
        for (key, id) in KEYS {
            assert!(file.get(*id).is_some(), "english lacks {key}");
        }
        assert_eq!(english(), &file);
    }

    #[test]
    fn every_shipped_file_has_known_keys_and_texts() {
        for (name, text) in LANGUAGES {
            let file = File::parse(text, Layout::of_language(name)).unwrap();
            assert!(file.unknown.is_empty(), "{name}: {:?}", file.unknown);
            for (key, id) in KEYS {
                assert!(file.get(*id).is_some(), "{name} lacks {key}");
            }
        }
    }

    /// A text that takes a name or a number has as many places for them in every language.
    #[test]
    fn every_shipped_text_has_the_english_places() {
        let places = |text: &[u8]| text.windows(2).filter(|w| w == b"{}").count();
        for (name, text) in LANGUAGES {
            let file = File::parse(text, Layout::of_language(name)).unwrap();
            for (key, id) in KEYS {
                assert_eq!(
                    places(file.get(*id).unwrap()),
                    places(english().get(*id).unwrap()),
                    "{name} {key}"
                );
            }
        }
    }

    #[test]
    fn texts_are_in_the_fonts_letters_and_fall_back_to_english() {
        let portuguese = File::parse(
            "axes = \"eix\u{f5}s\"\nbogus = \"x\"\n[prompt]\nbutton = \"b\"",
            Layout::Western,
        )
        .unwrap();
        assert_eq!(portuguese.unknown, vec!["bogus".to_string()]);
        assert_eq!(text(id::AXES, Some(&portuguese)), Some(&b"eix\xF5s"[..]));
        assert_eq!(text(id::PROMPT_BUTTON, Some(&portuguese)), Some(&b"b"[..]));
        // Not in the file: English.
        assert_eq!(text(id::WHEEL, Some(&portuguese)), Some(&b"wheel"[..]));
        assert_eq!(text(id::WHEEL, None), Some(&b"wheel"[..]));
        assert_eq!(text(FIRST + 0xF0, None), None);
    }

    /// Every character of every shipped text is one the fonts draw: none vanishes, and none was
    /// turned into a `?` for lack of a place in its letters.
    #[test]
    fn every_shipped_text_can_be_drawn() {
        let mut problems = Vec::new();
        for (name, text) in LANGUAGES {
            let letters = Layout::of_language(name);
            let table: toml::Table = text.parse().unwrap();
            let mut pairs = Vec::new();
            flatten(&table, "", &mut pairs).unwrap();
            for (key, value) in pairs {
                let bytes = letters.bytes(&value);
                if letters.text(&bytes) != value {
                    problems.push(format!(
                        "{name} {key}: not in its fonts' letters: {value:?}"
                    ));
                }
                let lacking: String = crate::strings::font_coverage::missing(letters, &bytes)
                    .iter()
                    .map(|&code| letters.letter(code))
                    .collect();
                if !lacking.is_empty() {
                    problems.push(format!("{name} {key}: no glyph for {lacking:?}"));
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn a_language_is_found_by_its_name_in_any_case() {
        assert_eq!(for_language("PORTUGES").unwrap().unknown.len(), 0);
        assert_eq!(for_language("English"), Some(english()));
        assert!(for_language("klingon").is_none());
        assert_ne!(for_language("portuges"), for_language("english"));
    }

    #[test]
    fn a_value_that_is_not_a_text_is_refused() {
        assert!(File::parse("axes = 3", Layout::Western).is_err());
        assert!(File::parse("axes = ", Layout::Western).is_err());
    }

    #[test]
    fn a_stage_name_id_is_of_its_rally_and_its_place_in_it() {
        assert_eq!(mod_stage_name_id(0, 0), Some(MOD_STAGE_NAME_FIRST));
        assert_eq!(mod_stage_name_id(2, 3), Some(MOD_STAGE_NAME_FIRST + 15));
        assert_eq!(mod_stage_name_id(255, 5), Some(MOD_STAGE_NAME_LAST));
        assert_eq!(mod_stage_name_id(256, 0), None);
        assert_eq!(mod_stage_name_id(0, 6), None);
        for (rally, stage) in [(0, 0), (1, 5), (17, 2), (255, 5)] {
            let id = mod_stage_name_id(rally, stage).unwrap();
            assert!(is_mod_text(id));
            assert_eq!(mod_stage_name_place(id), Some((rally, stage)));
        }
        assert_eq!(mod_stage_name_place(MOD_STAGE_NAME_FIRST - 1), None);
        assert_eq!(mod_stage_name_place(MOD_STAGE_NAME_LAST + 1), None);
    }
}
