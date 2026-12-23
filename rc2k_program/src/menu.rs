//! Menu entries: the rows a program adds to the game's menus, and what the game tells the
//! program when the player picks one.
//!
//! A [`Place`] is a menu of the game that programs may add rows to. The game asks a program
//! for its rows each time the menu opens ([`Event::MenuEntries`]): the program is given an
//! [`EntriesIn`] and answers an [`EntriesOut`], a list of [`Entry`]. When the player picks one of
//! those rows the game asks the program what the row does ([`Event::MenuPick`]): the program is
//! given a [`PickIn`] and answers one verb ([`Action`](crate::action::Action)).
//!
//! A program only adds rows. It cannot change or remove the game's own rows, nor the rows of
//! another mod.
//!
//! # Example
//!
//! A program that adds the row "Cup" after the game's time trial in the rally modes menu, and
//! opens its page 1 when the player picks it:
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::action::Action;
//! use rc2k_program::guest::Failure;
//! use rc2k_program::handlers::Handlers;
//! use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, PickIn, Place};
//! use rc2k_program::registration::InitIn;
//!
//! fn init(_game: InitIn) -> Result<Handlers, Failure> {
//!     let mut handlers = Handlers::new();
//!     // "Call `rally_modes_entries` each time the rally modes menu opens."
//!     handlers.menu_entries(Place::RallyModes, rally_modes_entries);
//!     // "Call `entry_picked` when the player picks one of my entries."
//!     handlers.menu_pick(entry_picked);
//!     Ok(handlers)
//! }
//!
//! /// The handler of `Event::MenuEntries` for `Place::RallyModes`.
//! fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
//!     // "cup" is the program's own name for the row; the player reads "Cup".
//!     let mut cup = Entry::new("cup", "Cup");
//!     // The game's own row of the time trial has the key "rally.time_trial".
//!     cup.order = Order::After("rally.time_trial".into());
//!
//!     let mut answer = EntriesOut::new();
//!     answer.add.push(cup);
//!     Ok(answer)
//! }
//!
//! /// The handler of `Event::MenuPick`.
//! fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
//!     if picked.pick.key == "cup" {
//!         // The game then asks `Event::PageBuild` for the program's page 1.
//!         return Ok(Action::OpenPage(1));
//!     }
//!     Ok(Action::Nothing)
//! }
//!
//! rc2k_program::interface_program!(init);
//! # }
//! ```
//!
//! [`Event::MenuEntries`]: crate::event::Event::MenuEntries
//! [`Event::MenuPick`]: crate::event::Event::MenuPick

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::limits::MAX_DRIVE_DOCUMENTS;

/// The most rows of the game's own a place's input holds ([`EntriesIn::base`]): a bound on the
/// reading of the input. The game's menus have far fewer.
const MOST_BASE_ENTRIES: usize = 512;
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// A menu of the game that programs may add entries to.
///
/// A program names the place when it gives its handler
/// ([`Handlers::menu_entries`](crate::handlers::Handlers::menu_entries)), one handler for each
/// place it adds to. The numbers are the places' codes in what passes between the game and a
/// program; a code is never given to another place, which is why they have gaps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Place {
    /// The mod's own page of the Mods list: the page the player opens on the mod's row of the
    /// game's Mods page. It lists the entries of this mod's program and nothing else, ten to a
    /// screen. The game asks for the entries when the player opens the page, and again after
    /// each pick of one of them.
    ModsPages = 6,
    /// The rally modes menu: the menu that lists the single rally, the two simulations, the
    /// arcade and the time trial. A program's entries stand after the game's own on the menu's
    /// ring, each with an object that turns ([`MenuObject`]). The ring takes the entries of every
    /// mod, as many as they give (each program up to
    /// [`MAX_ENTRIES_PER_CALL`](crate::limits::MAX_ENTRIES_PER_CALL)), and turns through them one
    /// at a time with Left and Right, as it turns through the game's own objects; the player reads
    /// the label of the entry in front. The game asks for the entries each time the menu opens.
    ///
    /// The ring has 256 places: past the game's five objects and the way back, the mods together
    /// may have 250 entries. A program whose entries would make more is refused, and stopped
    /// ([When a handler fails](crate::event::Event#when-a-handler-fails)); the entries of the
    /// mods that come earlier in the mods' order stay.
    RallyModes = 7,
    /// The load screen's Mods pages: the saved states a program can go on from (a series it kept
    /// with [`Event::SeriesProgress`](crate::event::Event::SeriesProgress), say), listed as the
    /// game lists its own saved games. The pages follow the game's Auto page, ten entries to a
    /// page, the entries of every mod in force in the mods' order; with no entry there is no such
    /// page and the screen is the game's. The game asks for the entries each time the load screen
    /// opens, and again after a pick of one of them.
    ///
    /// The entry's [`Entry::label`] is the row's name, as a saved game's name is (cut to the
    /// row's width); its [`Entry::saved`] is what the panel under the list shows of it when the
    /// row is highlighted (with none, the panel of an empty slot). A locked entry
    /// ([`Visibility::Locked`]) shows its reason as the panel's title line, and cannot be picked.
    /// An entry may have no object ([`MenuObject`]).
    ///
    /// The pick ([`Event::MenuPick`](crate::event::Event::MenuPick), [`Pick::page`] the Mods
    /// page's number from 0) is answered as any other: typically with
    /// [`Action::StartRace`](crate::action::Action::StartRace) of the series with its
    /// [`Series::resume`](crate::action::Series::resume). A race the game cannot start is told
    /// to the program ([`Event::RaceRefused`](crate::event::Event::RaceRefused)) and the player
    /// stays on the load screen; when the race has run, the load screen is left, as after a
    /// saved game of the game's. The load screen cannot delete a saved game, so neither can it
    /// delete an entry: a program lets one go on a page of its own (a pick of
    /// [`Place::ModsPages`]).
    ///
    /// The mods together may have [`MAX_SAVED_GAME_ENTRIES`](crate::limits::MAX_SAVED_GAME_ENTRIES)
    /// entries here; a program whose entries would make more is refused, and stopped
    /// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
    SavedGames = 8,
}

impl Place {
    /// Every place, in the order of the codes.
    pub const ALL: [Place; 3] = [Place::ModsPages, Place::RallyModes, Place::SavedGames];

    /// The place's code: its number in what passes between the game and a program.
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// The place of a code. `None` for a code no place has.
    #[doc(hidden)]
    pub fn from_code(code: u32) -> Option<Place> {
        Self::ALL.into_iter().find(|p| p.code() == code)
    }

    /// The place's name in the game's log and in the reason the player reads when a program
    /// is stopped: `mods.pages`, `rally.modes` or `load.saved`.
    pub const fn name(self) -> &'static str {
        match self {
            Place::ModsPages => "mods.pages",
            Place::RallyModes => "rally.modes",
            Place::SavedGames => "load.saved",
        }
    }

    /// The place of a name ([`Place::name`]). `None` for a name no place has.
    #[doc(hidden)]
    pub fn from_name(name: &str) -> Option<Place> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// Where an entry goes among the rows of its place ([`Entry::order`]).
///
/// The game puts the entries of an answer on the menu one by one, in the answer's order. The
/// key of [`Order::Before`] and [`Order::After`] names a row that is on the menu by then:
///
/// - one of the game's own rows, by its key ([`BaseEntry::key`]);
/// - an entry of the program's own, earlier in the same answer, by its key ([`Entry::key`]);
/// - an entry of another mod that comes earlier in the mods' order, as `modid:key`.
///
/// The key is 1 to [`MAX_ID_BYTES`](crate::limits::MAX_ID_BYTES) bytes of lower-case letters,
/// digits and `_ . : / -`. An answer whose key names no row of the menu, or names the entry
/// itself, is refused and the program stopped
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)). An entry that is
/// [`Visibility::Hidden`] is not on the menu, so no other entry can be ordered against it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Order {
    /// After every row that is on the menu by then. [`Entry::new`] sets this.
    Last,
    /// Just before the row with this key.
    Before(String),
    /// Just after the row with this key.
    After(String),
}

/// Whether the player sees an entry and can pick it ([`Entry::visibility`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Visibility {
    /// The entry is on the menu. [`Entry::new`] sets this.
    Shown,
    /// The entry is not on the menu at all, and takes none of the menu's room.
    Hidden,
    /// The entry is on the menu and cannot be picked. The player reads the text beside the
    /// entry's label: the reason why, one line of 1 to
    /// [`MAX_REASON_CHARS`](crate::limits::MAX_REASON_CHARS) characters. Write `text:<key>` to
    /// have the words of the mod's language files in the player's language, as for
    /// [`Entry::label`].
    Locked(String),
}

/// The object that turns for a menu entry on the menu's ring: what [`Entry::object`] chooses.
///
/// The rally modes menu ([`Place::RallyModes`]) shows its entries as objects on a ring, one for
/// each entry; the entry in front is the one the player is on.
///
/// The game checks the object when it takes the answer of
/// [`Event::MenuEntries`](crate::event::Event::MenuEntries), as it checks the items of a page's
/// carousel. The answer is refused, and the program stopped with the reason, when:
///
/// - the number of [`MenuObject::Game`] is not below [`MENU_OBJECTS`], or the objects of the
///   entries on the menu need more pictures than the menu has room for;
/// - the car of [`MenuObject::Car`] is not one of the cars in force;
/// - the file of [`MenuObject::Picture`] is not a `.png` file of the mod's `programs/` folder,
///   is not there, cannot be read as a picture, or is more than
///   [`MAX_MENU_PICTURE_SIDE`](crate::limits::MAX_MENU_PICTURE_SIDE) pixels a side or
///   [`MAX_MENU_PICTURE_FILE_BYTES`](crate::limits::MAX_MENU_PICTURE_FILE_BYTES) bytes;
/// - the id of [`MenuObject::Model`] is not the id of a model a mod in force adds, the model lists
///   more than [`MODEL_PICTURES`] pictures, a face of it names a picture of the game's, or it has
///   no extent to show; or the entries name more than [`MODEL_ROOM`] different models, or their
///   models need more object memory than the menu has left;
/// - the entry is for a menu that has no ring ([`Place::ModsPages`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum MenuObject {
    /// One of the objects the game's own menus turn, by its number from 0 to
    /// [`MENU_OBJECTS`] - 1 (the game's menus show which is which: 0 to 5 are the numbers 1 to
    /// 6 of the arcade's levels, 18 is the time trial's stopwatch).
    Game(u8),
    /// A car of the game's (0 to 255; the cars the mods in force add count), as its 3D model,
    /// standing and turning as the cars do on the car choice.
    Car(u8),
    /// A picture of the mod's own: a PNG file of its `programs/` folder, by its path there
    /// (`programs/cup.png`). It stands on the ring as a flat picture facing the player and does
    /// not turn.
    Picture(String),
    /// A 3D model a mod adds, standing and turning on the ring as the game's own objects do, by
    /// its id: `modid/name` (the mod's id, a slash, and the `name` of its `[[model]]` in the
    /// mod's `assets.toml`), or just `name` for a model of the program's own mod. The mod
    /// holds the model's object file (`.ro3`, by default `models/<name>.ro3`) and the pictures
    /// its faces use (`[[picture]]` in the same `assets.toml`); the game reads them as it reads a
    /// model that is placed in a stage, so a file that is not a model is found when the mod is
    /// installed.
    ///
    /// The model turns about its own origin (0, 0, 0), so it should be centred there; the game
    /// scales it, whatever its own size, so that its farthest point from the origin is 95 pixels
    /// (of the game's 800 by 600 screen) from the middle when the entry is in front: it fills a
    /// circle as wide as the square a [`MenuObject::Picture`] is fitted into.
    ///
    /// The game keeps room for [`MODEL_ROOM`] different models on the menu, however many entries
    /// it has. Two entries that name the same model share it. A model lists at
    /// most [`MODEL_PICTURES`] pictures (`pictures` of its `[[model]]`), and a face of it may be a
    /// plain colour or name one of those pictures by its place in the list (the way a car's model
    /// does); a face that names a picture of the game's is refused, as the menu has no room to
    /// hold one.
    Model(String),
}

/// How many different [`MenuObject::Model`] models the rally modes menu holds at once. Any number
/// of entries may show them: entries that name the same model share it. The entries of the menu
/// that name a model past this many different ones are refused with their program
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
pub const MODEL_ROOM: usize = 3;

/// The most pictures a [`MenuObject::Model`] may list: as many as a car's model has.
pub const MODEL_PICTURES: usize = 8;

/// How many objects the game's own menus have for [`MenuObject::Game`].
pub const MENU_OBJECTS: u8 = 40;

const OBJECT_NONE: u8 = 0;
const OBJECT_GAME: u8 = 1;
const OBJECT_CAR: u8 = 2;
const OBJECT_PICTURE: u8 = 3;
const OBJECT_MODEL: u8 = 4;

impl MenuObject {
    pub(crate) fn write(object: &Option<MenuObject>, out: &mut Out) {
        match object {
            None => out.u8(OBJECT_NONE),
            Some(MenuObject::Game(number)) => out.u8(OBJECT_GAME).u8(*number),
            Some(MenuObject::Car(car)) => out.u8(OBJECT_CAR).u8(*car),
            Some(MenuObject::Picture(file)) => out.u8(OBJECT_PICTURE).text(file),
            Some(MenuObject::Model(id)) => out.u8(OBJECT_MODEL).text(id),
        };
    }

    pub(crate) fn read(f: &mut Fields<'_>) -> Option<Option<MenuObject>> {
        Some(match f.u8()? {
            OBJECT_NONE => None,
            OBJECT_GAME => Some(MenuObject::Game(f.u8()?)),
            OBJECT_CAR => Some(MenuObject::Car(f.u8()?)),
            OBJECT_PICTURE => Some(MenuObject::Picture(String::from(f.text()?))),
            OBJECT_MODEL => Some(MenuObject::Model(String::from(f.text()?))),
            _ => return None,
        })
    }
}

/// A row a program adds to a [`Place`]: one item of the answer to
/// [`Event::MenuEntries`](crate::event::Event::MenuEntries) ([`EntriesOut::add`]).
///
/// Make it with [`Entry::new`] and set the fields that differ:
///
/// ```
/// use rc2k_program::menu::{Entry, Order, Visibility};
///
/// // The row "Cup", listed after the game's time trial.
/// let mut cup = Entry::new("cup", "Cup");
/// cup.order = Order::After("rally.time_trial".into());
///
/// // The row "Final", which the player sees and cannot pick yet.
/// let mut last_round = Entry::new("final", "Final");
/// last_round.visibility = Visibility::Locked("Win the cup first".into());
/// ```
///
/// The game refuses an answer with an entry that breaks one of the rules below, and stops the
/// program ([When a handler fails](crate::event::Event#when-a-handler-fails)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Entry {
    /// The program's own name for the entry: 1 to
    /// [`MAX_KEY_BYTES`](crate::limits::MAX_KEY_BYTES) bytes of lower-case letters, digits and
    /// `_ . : / -`, used once in an answer. The player never reads it. It comes back in
    /// [`Pick::key`] when the player picks the entry, and other entries are ordered against it
    /// ([`Order`]). To the game and to other mods the entry is `modid:key`, with the mod's id
    /// before it.
    pub key: String,
    /// What the player reads: one line of 1 to
    /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters. Write `text:<key>` to
    /// have the words of the mod's language files in the player's language.
    pub label: String,
    /// Where the entry goes among the rows of the place. [`Entry::new`] sets [`Order::Last`].
    pub order: Order,
    /// `false`: the entry is on the menu and cannot be picked, with no reason given (to give
    /// one, use [`Visibility::Locked`]). [`Entry::new`] sets `true`.
    pub enabled: bool,
    /// Whether the entry is on the menu, and whether it is locked. [`Entry::new`] sets
    /// [`Visibility::Shown`].
    pub visibility: Visibility,
    /// The object that turns for the entry on the menu's ring ([`MenuObject`]). `None`, which
    /// [`Entry::new`] sets, is the object the game gives every program's entry: the stopwatch
    /// of the game's time trial entry ([`MenuObject::Game`] 18). Only for an entry of a menu
    /// with a ring ([`Place::RallyModes`]).
    pub object: Option<MenuObject>,
    /// What the load screen's panel shows of a saved state when the entry is highlighted
    /// ([`SavedGame`]). `None`, which [`Entry::new`] sets, shows the panel of an empty slot. Only
    /// for an entry of [`Place::SavedGames`].
    pub saved: Option<SavedGame>,
}

impl Entry {
    /// An entry with the program's own name `key` for it and the words `label`, put last in its
    /// place, shown and pickable. Set the fields to change it.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Entry {
        Entry {
            key: key.into(),
            label: label.into(),
            order: Order::Last,
            enabled: true,
            visibility: Visibility::Shown,
            object: None,
            saved: None,
        }
    }
}

const ORDER_LAST: u8 = 0;
const ORDER_BEFORE: u8 = 1;
const ORDER_AFTER: u8 = 2;
const VISIBLE_SHOWN: u8 = 0;
const VISIBLE_HIDDEN: u8 = 1;
const VISIBLE_LOCKED: u8 = 2;

impl Entry {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.key).text(&self.label);
        match &self.order {
            Order::Last => out.u8(ORDER_LAST),
            Order::Before(key) => out.u8(ORDER_BEFORE).text(key),
            Order::After(key) => out.u8(ORDER_AFTER).text(key),
        };
        out.bool(self.enabled);
        match &self.visibility {
            Visibility::Shown => out.u8(VISIBLE_SHOWN),
            Visibility::Hidden => out.u8(VISIBLE_HIDDEN),
            Visibility::Locked(reason) => out.u8(VISIBLE_LOCKED).text(reason),
        };
        MenuObject::write(&self.object, out);
        match &self.saved {
            None => {
                out.u8(0);
            }
            Some(saved) => {
                out.u8(1);
                saved.write(out);
            }
        }
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<Entry> {
        let key = String::from(f.text()?);
        let label = String::from(f.text()?);
        let order = match f.u8()? {
            ORDER_LAST => Order::Last,
            ORDER_BEFORE => Order::Before(String::from(f.text()?)),
            ORDER_AFTER => Order::After(String::from(f.text()?)),
            _ => return None,
        };
        let enabled = f.bool()?;
        let visibility = match f.u8()? {
            VISIBLE_SHOWN => Visibility::Shown,
            VISIBLE_HIDDEN => Visibility::Hidden,
            VISIBLE_LOCKED => Visibility::Locked(String::from(f.text()?)),
            _ => return None,
        };
        let object = MenuObject::read(f)?;
        let saved = match f.u8()? {
            0 => None,
            1 => Some(SavedGame::read(f)?),
            _ => return None,
        };
        Some(Entry {
            key,
            label,
            order,
            enabled,
            visibility,
            object,
            saved,
        })
    }
}

/// What the load screen's panel shows of a saved state of a program's ([`Entry::saved`], an
/// entry of [`Place::SavedGames`]), as it shows a saved game of the game's: a title line, then a
/// row for each player with the flag, the name, the car and the places under the panel's
/// headings, the rally and the championship (the series); and when the state was kept.
///
/// ```
/// use rc2k_program::menu::{Entry, SavedGame};
/// use rc2k_program::results::{SeriesPlayer, Stamp};
///
/// let mut ana = SeriesPlayer::new("Ana", "game:206_wrc");
/// ana.class_place = 2;
/// let mut saved = SavedGame::new("Moor Rally 2/3, stage 4/6");
/// saved.players.push(ana);
/// saved.kept = Some(Stamp::new(2026, 12, 19, 21, 4));
/// let mut entry = Entry::new("continue.0", "Ana 2/3");
/// entry.saved = Some(saved);
/// ```
///
/// The game refuses an answer whose saved state breaks one of the rules of its fields, and stops
/// the program ([When a handler fails](crate::event::Event#when-a-handler-fails)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SavedGame {
    /// The panel's title line: where the state goes on from, as the game's own line reads
    /// "Championship - Rally of Wales 2/6". One line of 1 to
    /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters, cut to the panel's width;
    /// `text:<key>` for the words of the mod's language files.
    pub title: String,
    /// The players, the first player first, at most
    /// [`MAX_PLAYERS`](crate::limits::MAX_PLAYERS): one row each, the rows after them empty, as
    /// for a saved game of fewer players. The players of
    /// [`SeriesProgressIn::players`](crate::results::SeriesProgressIn::players) are what a
    /// series' state holds: a program keeps them with the state. A row shows the player's flag
    /// ([`nation`](crate::results::SeriesPlayer::nation)), name and car
    /// ([`car`](crate::results::SeriesPlayer::car); an empty id or one of a car not in force
    /// shows none), then the places: under the rally heading
    /// [`rally_class_place`](crate::results::SeriesPlayer::rally_class_place) and
    /// [`rally_overall_place`](crate::results::SeriesPlayer::rally_overall_place), under the
    /// championship's [`class_place`](crate::results::SeriesPlayer::class_place) and
    /// [`overall_place`](crate::results::SeriesPlayer::overall_place); a place of 0 shows "-". A
    /// name is 1 to [`MAX_PLAYER_NAME_CHARS`] characters.
    pub players: Vec<crate::results::SeriesPlayer>,
    /// When the state was kept, shown at the end of the title line: the
    /// [`SeriesProgressIn::kept`](crate::results::SeriesProgressIn::kept) of the state, or
    /// `None` to show no date. A stamp that is no date (a month past 12, say) is refused.
    pub kept: Option<crate::results::Stamp>,
}

/// The longest a player's name of a [`SavedGame`] may be, in characters: a name of the game's is
/// at most 31.
pub const MAX_PLAYER_NAME_CHARS: usize = 31;

impl SavedGame {
    /// A saved state with the title line `title`, no player and no date. Push the players and set
    /// the date.
    pub fn new(title: impl Into<String>) -> SavedGame {
        SavedGame {
            title: title.into(),
            players: Vec::new(),
            kept: None,
        }
    }
}

impl SavedGame {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.title).count(self.players.len());
        for player in &self.players {
            player.write(out);
        }
        match &self.kept {
            None => {
                out.u8(0);
            }
            Some(stamp) => {
                out.u8(1);
                stamp.write(out);
            }
        }
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<SavedGame> {
        let title = String::from(f.text()?);
        let n = usize::from(f.u16()?);
        if n > crate::limits::MAX_PLAYERS {
            return None;
        }
        let mut players = Vec::new();
        for _ in 0..n {
            players.push(crate::results::SeriesPlayer::read(f)?);
        }
        let kept = match f.u8()? {
            0 => None,
            1 => Some(crate::results::Stamp::read(f)?),
            _ => return None,
        };
        Some(SavedGame {
            title,
            players,
            kept,
        })
    }
}

/// The answer to [`Event::MenuEntries`](crate::event::Event::MenuEntries): the entries the
/// program adds to the place it was asked about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EntriesOut {
    /// The entries, in the order the game puts them on the menu: at most
    /// [`MAX_ENTRIES_PER_CALL`](crate::limits::MAX_ENTRIES_PER_CALL), each key once. Empty adds
    /// nothing. An answer with more, or with a key twice, is refused and the program stopped
    /// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
    pub add: Vec<Entry>,
}

impl EntriesOut {
    /// An answer that adds no entry yet: push the entries to `add`.
    pub fn new() -> EntriesOut {
        EntriesOut::default()
    }
}

impl EntriesOut {
    /// The answer as the bytes the game reads. A handler given to
    /// [`Handlers`](crate::handlers::Handlers) returns the `EntriesOut` itself and has no need
    /// of this. `Err`: a text of an entry is longer than a block's text may be (65 535 bytes).
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        for entry in &self.add {
            let mut out = Out::new(1);
            entry.write(&mut out);
            block.record(tag::OUT_ENTRY_ADD, &out.finish()?)?;
        }
        Ok(block.finish())
    }
}

/// One of the game's own rows of a place, as [`EntriesIn::base`] lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct BaseEntry {
    /// The game's name for the row, which never changes: what [`Order::Before`] and
    /// [`Order::After`] take. The rows of [`Place::RallyModes`] are `rally.simple`,
    /// `rally.simulation`, `rally.simulation_next`, `rally.arcade` and `rally.time_trial`.
    pub key: String,
    /// What the player reads on the row, in the player's language.
    pub label: String,
}

impl BaseEntry {
    /// A row of the game's own with its key and its label. For a program's own tests, which call
    /// its handlers with inputs of their making: the game makes the ones a handler is given.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> BaseEntry {
        BaseEntry {
            key: key.into(),
            label: label.into(),
        }
    }
}

impl BaseEntry {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.key).text(&self.label);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<BaseEntry> {
        Some(BaseEntry {
            key: String::from(f.text()?),
            label: String::from(f.text()?),
        })
    }
}

/// Which entry the player picked ([`PickIn::pick`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Pick {
    /// The menu the entry is in.
    pub place: Place,
    /// The entry's key, as the program wrote it in [`Entry::key`] (without the mod's id).
    pub key: String,
    /// Which screen of the menu's rows was showing, counted from 0. The mod's page of the Mods
    /// list ([`Place::ModsPages`]) shows ten entries to a screen, so the eleventh entry is
    /// picked on screen 1. Always 0 for [`Place::RallyModes`], which has one screen.
    pub page: u32,
}

impl Pick {
    /// The pick of the program's entry `key` on the menu of `place`, on no page of the program's
    /// (`page` 0). For a program's own tests, which call its handlers with inputs of their making:
    /// the game makes the ones a handler is given.
    pub fn new(place: Place, key: impl Into<String>) -> Pick {
        Pick {
            place,
            key: key.into(),
            page: 0,
        }
    }
}

impl Pick {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.place.code()).text(&self.key).u32(self.page);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<Pick> {
        Some(Pick {
            place: Place::from_code(f.u32()?)?,
            key: String::from(f.text()?),
            page: f.u32()?,
        })
    }
}

/// A document the stage editor can be opened on, for a course that the program's mod builds.
///
/// A rally of a mod may name a course builder for the course of each of its drives, and such a
/// course has a document: what the editor's modes of the mod change of it. The game lists the
/// documents of the rallies in force whose course builder is in the program's mod
/// ([`EntriesIn::drive_documents`]), so the program can make an entry for each and answer its
/// pick with [`Action::OpenEditor`](crate::action::Action::OpenEditor).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct DriveDocument {
    /// The document's name, which is the `target` of
    /// [`Action::OpenEditor`](crate::action::Action::OpenEditor): lower-case letters, digits,
    /// `_` and `-`.
    pub target: String,
    /// What to call the document in a list the player reads.
    pub title: String,
}

impl DriveDocument {
    /// A document of a drive, by its target's key and its title. For a program's own tests, which
    /// call its handlers with inputs of their making: the game makes the ones a handler is given.
    pub fn new(target: impl Into<String>, title: impl Into<String>) -> DriveDocument {
        DriveDocument {
            target: target.into(),
            title: title.into(),
        }
    }
}

impl DriveDocument {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.target).text(&self.title);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<DriveDocument> {
        Some(DriveDocument {
            target: String::from(f.text()?),
            title: String::from(f.text()?),
        })
    }
}

/// What the handler of [`Event::MenuEntries`](crate::event::Event::MenuEntries) is given: the
/// menu the game is filling, and what the program may need to choose its entries.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EntriesIn {
    /// The menu being filled: the place the handler was given for.
    pub place: Place,
    /// The game's own rows of the menu, in the menu's order, for [`Order`] to name. Five rows
    /// for [`Place::RallyModes`] ([`BaseEntry::key`] lists them). Empty for
    /// [`Place::ModsPages`], which holds only the program's entries.
    pub base: Vec<BaseEntry>,
    /// The documents the stage editor can be opened on for the courses this mod builds, at most
    /// [`MAX_DRIVE_DOCUMENTS`]. Empty for a mod that builds no course of a rally in force.
    pub drive_documents: Vec<DriveDocument>,
}

impl EntriesIn {
    /// The input of a menu of `place` with no rows of the game's own and no documents of drives.
    /// For a program's own tests, which call its handlers with inputs of their making: the game
    /// makes the ones a handler is given.
    pub fn new(place: Place) -> EntriesIn {
        EntriesIn {
            place,
            base: Vec::new(),
            drive_documents: Vec::new(),
        }
    }
}

impl EntriesIn {
    /// The input block. Refused: more rows than a place may hold.
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        if self.base.len() > MOST_BASE_ENTRIES {
            return Err(BlockError::TooLong);
        }
        let mut block = BlockWriter::new();
        let mut place = Out::new(1);
        place.u32(self.place.code());
        block.record(tag::IN_PLACE, &place.finish()?)?;
        for base in &self.base {
            let mut out = Out::new(1);
            base.write(&mut out);
            block.record(tag::IN_BASE_ENTRY, &out.finish()?)?;
        }
        if self.drive_documents.len() > MAX_DRIVE_DOCUMENTS {
            return Err(BlockError::TooLong);
        }
        for document in &self.drive_documents {
            let mut out = Out::new(1);
            document.write(&mut out);
            block.record(tag::IN_DRIVE_DOCUMENT, &out.finish()?)?;
        }
        Ok(block.finish())
    }

    /// Reads the input of an [`Event::MenuEntries`](crate::event::Event::MenuEntries) call from
    /// its bytes. A handler given to [`Handlers`](crate::handlers::Handlers) is given the
    /// `EntriesIn` itself and has no need of this. `None`: the bytes are not such an input.
    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<EntriesIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_PLACE).ok()?)?;
        let place = Place::from_code(rec.fields.u32()?)?;
        let mut base = Vec::new();
        for record in block.all(tag::IN_BASE_ENTRY) {
            if base.len() == MOST_BASE_ENTRIES {
                return None;
            }
            base.push(BaseEntry::read(&mut Rec::open(record)?.fields)?);
        }
        let mut drive_documents = Vec::new();
        for record in block.all(tag::IN_DRIVE_DOCUMENT) {
            if drive_documents.len() == MAX_DRIVE_DOCUMENTS {
                return None;
            }
            drive_documents.push(DriveDocument::read(&mut Rec::open(record)?.fields)?);
        }
        Some(EntriesIn {
            place,
            base,
            drive_documents,
        })
    }
}

/// What the handler of [`Event::MenuPick`](crate::event::Event::MenuPick) is given: the entry
/// of the program's that the player picked.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PickIn {
    /// The entry picked and the menu it is in.
    pub pick: Pick,
}

impl PickIn {
    /// The input of the pick `pick`. For a program's own tests, which call its handlers with inputs
    /// of their making: the game makes the ones a handler is given.
    pub fn new(pick: Pick) -> PickIn {
        PickIn { pick }
    }
}

impl PickIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        let mut pick = Out::new(1);
        self.pick.write(&mut pick);
        block.record(tag::IN_PICK, &pick.finish()?)?;
        Ok(block.finish())
    }

    /// Reads the input of an [`Event::MenuPick`](crate::event::Event::MenuPick) call from its
    /// bytes. A handler given to [`Handlers`](crate::handlers::Handlers) is given the `PickIn`
    /// itself and has no need of this. `None`: the bytes are not such an input.
    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<PickIn> {
        let block = Block::parse(bytes).ok()?;
        let pick = Pick::read(&mut Rec::open(block.required(tag::IN_PICK).ok()?)?.fields)?;
        Some(PickIn { pick })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Rec;

    pub(crate) fn sample_entry(key: &str) -> Entry {
        Entry {
            key: key.into(),
            label: "A rally".into(),
            order: Order::After("game:2".into()),
            enabled: true,
            visibility: Visibility::Locked("Win Wales".into()),
            object: None,
            saved: None,
        }
    }

    fn sample_saved() -> SavedGame {
        let mut ana = crate::results::SeriesPlayer::new("Ana", "game:3");
        ana.class_place = 2;
        ana.rally_overall_place = 11;
        ana.nation = 4;
        let mut saved = SavedGame::new("Moor Rally 2/3");
        saved.players = alloc::vec![ana, crate::results::SeriesPlayer::new("Rui", "")];
        saved.kept = Some(crate::results::Stamp::new(2026, 12, 19, 21, 4));
        saved
    }

    #[test]
    fn an_entry_with_a_saved_state_round_trips_and_a_cut_one_does_not() {
        for saved in [
            sample_saved(),
            SavedGame {
                kept: None,
                players: Vec::new(),
                ..sample_saved()
            },
        ] {
            let mut entry = Entry::new("continue.0", "Ana & Rui 2/3");
            entry.saved = Some(saved);
            let mut out = Out::new(1);
            entry.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(Entry::read(&mut rec.fields), Some(entry.clone()));
            assert!(rec.ends(1));
            for cut in 1..bytes.len() {
                let read = Rec::open(&bytes[..cut]).and_then(|mut r| Entry::read(&mut r.fields));
                assert_eq!(read, None, "cut at {cut}");
            }
        }
        // More players than a game has do not read.
        let mut many = sample_saved();
        many.players = alloc::vec![many.players[0].clone(); crate::limits::MAX_PLAYERS + 1];
        let mut out = Out::new(1);
        many.write(&mut out);
        let bytes = out.finish().unwrap();
        assert_eq!(
            SavedGame::read(&mut Rec::open(&bytes).unwrap().fields),
            None
        );
    }

    #[test]
    fn an_entry_round_trips_with_each_object_and_an_unknown_object_is_refused() {
        for object in [
            None,
            Some(MenuObject::Game(18)),
            Some(MenuObject::Car(3)),
            Some(MenuObject::Picture("programs/cup.png".into())),
            Some(MenuObject::Model("post".into())),
            Some(MenuObject::Model("assets/post".into())),
        ] {
            let mut entry = Entry::new("cup", "The cup");
            entry.object = object;
            let mut out = Out::new(1);
            entry.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(Entry::read(&mut rec.fields), Some(entry.clone()));
            assert!(rec.ends(1));
            // An entry cut before its object does not read.
            let cut = &bytes[..bytes.len() - 1];
            assert_eq!(Entry::read(&mut Rec::open(cut).unwrap().fields), None);
        }
        let mut out = Out::new(1);
        Entry::new("cup", "The cup").write(&mut out);
        let mut bytes = out.finish().unwrap();
        *bytes.last_mut().unwrap() = 9;
        assert_eq!(Entry::read(&mut Rec::open(&bytes).unwrap().fields), None);
    }

    #[test]
    fn places_round_trip() {
        for p in Place::ALL {
            assert_eq!(Place::from_code(p.code()), Some(p));
            assert_eq!(Place::from_name(p.name()), Some(p));
        }
        assert_eq!(Place::from_code(0), None);
        assert_eq!(Place::from_code(9), None);
        for retired in 1..=5 {
            assert_eq!(Place::from_code(retired), None);
        }
    }

    #[test]
    fn an_entry_round_trips_in_every_shape() {
        for order in [
            Order::Last,
            Order::Before("a".into()),
            Order::After("b".into()),
        ] {
            for visibility in [
                Visibility::Shown,
                Visibility::Hidden,
                Visibility::Locked("why".into()),
            ] {
                let entry = Entry {
                    order: order.clone(),
                    visibility,
                    ..sample_entry("k")
                };
                let mut out = Out::new(1);
                entry.write(&mut out);
                let bytes = out.finish().unwrap();
                let mut rec = Rec::open(&bytes).unwrap();
                assert_eq!(Entry::read(&mut rec.fields), Some(entry.clone()));
                assert!(rec.ends(1));
            }
        }
    }

    #[test]
    fn the_inputs_of_a_menu_call_round_trip_and_a_cut_block_is_not_one() {
        let entries = EntriesIn {
            place: Place::ModsPages,
            base: alloc::vec![BaseEntry {
                key: "a".into(),
                label: "A".into()
            }],
            drive_documents: alloc::vec![DriveDocument {
                target: "wales_fwd".into(),
                title: "Wales, forwards".into(),
            }],
        };
        let bytes = entries.block().unwrap();
        assert_eq!(EntriesIn::parse(&bytes), Some(entries.clone()));
        assert_eq!(EntriesIn::parse(&bytes[..bytes.len() - 2]), None);
        assert_eq!(EntriesIn::parse(&[]), None);
        let pick = PickIn {
            pick: Pick {
                place: Place::ModsPages,
                key: "k".into(),
                page: 1,
            },
        };
        let bytes = pick.block().unwrap();
        assert_eq!(PickIn::parse(&bytes), Some(pick));
        assert_eq!(PickIn::parse(&EntriesIn::block(&entries).unwrap()), None);
        let many = EntriesIn {
            base: alloc::vec![entries.base[0].clone(); MOST_BASE_ENTRIES + 1],
            ..entries
        };
        assert!(many.block().is_err());
    }

    #[test]
    fn a_pick_and_a_base_entry_round_trip_and_bad_codes_are_refused() {
        let pick = Pick {
            place: Place::RallyModes,
            key: "joined:game:3".into(),
            page: 2,
        };
        let mut out = Out::new(1);
        pick.write(&mut out);
        let bytes = out.finish().unwrap();
        assert_eq!(
            Pick::read(&mut Rec::open(&bytes).unwrap().fields),
            Some(pick)
        );
        let mut bad = bytes.clone();
        bad[2] = 99;
        assert_eq!(Pick::read(&mut Rec::open(&bad).unwrap().fields), None);

        let base = BaseEntry {
            key: "game:1".into(),
            label: "Finland".into(),
        };
        let mut out = Out::new(1);
        base.write(&mut out);
        let bytes = out.finish().unwrap();
        assert_eq!(
            BaseEntry::read(&mut Rec::open(&bytes).unwrap().fields),
            Some(base)
        );
        assert_eq!(BaseEntry::read(&mut Fields::new(&[1, 0, b'a'])), None);
    }
}
