//! Menu places and the entries a program puts in them (`menu.entries`, `menu.pick`).
//!
//! A place is a list the game fills: the base game's own rows, then what the programs add. A
//! program only adds entries; the game's own rows stay as they are.

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::limits::{MAX_DRIVE_DOCUMENTS, MAX_ENTRIES_PER_PLACE};
use crate::query::MenuState;
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// A named list the game fills. The codes are part of the API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Place {
    /// The Mods page's own list.
    ModsPages = 6,
    /// The rally modes' menu, the one that lists a single rally, the simulation, the arcade and
    /// the time trial: a program's entries go after the game's own and open its pages.
    RallyModes = 7,
}

impl Place {
    pub const ALL: [Place; 2] = [Place::ModsPages, Place::RallyModes];

    pub const fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(code: u32) -> Option<Place> {
        Self::ALL.into_iter().find(|p| p.code() == code)
    }

    /// The name of the place in a manifest and in logs.
    pub const fn name(self) -> &'static str {
        match self {
            Place::ModsPages => "mods.pages",
            Place::RallyModes => "rally.modes",
        }
    }

    pub fn from_name(name: &str) -> Option<Place> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// Where an entry goes among the place's.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Order {
    /// After everything that was already there.
    Last,
    /// Before the entry with this key (the base game's, or another of the program's).
    Before(String),
    /// After it.
    After(String),
}

/// Whether the player sees an entry and can pick it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Visibility {
    Shown,
    /// Not in the list.
    Hidden,
    /// In the list, greyed, with the reason (a text).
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
///   is not there, cannot be read as a picture, or is more than 2048 pixels a side;
/// - the id of [`MenuObject::Model`] is not the id of a model a mod in force adds, the model lists
///   more than [`MODEL_PICTURES`] pictures, a face of it names a picture of the game's, or it has
///   no extent to show; or the models of the entries need more object memory than the menu has left;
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
    /// The game keeps room for [`MODEL_ROOM`] different models on the menu, as many as the menu has
    /// entries of the programs. Two entries that name the same model share it. A model lists at
    /// most [`MODEL_PICTURES`] pictures (`pictures` of its `[[model]]`), and a face of it may be a
    /// plain colour or name one of those pictures by its place in the list (the way a car's model
    /// does); a face that names a picture of the game's is refused, as the menu has no room to
    /// hold one.
    Model(String),
}

/// How many different [`MenuObject::Model`] models the rally modes menu holds at once: one for each
/// entry the programs may have there.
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
    fn write(object: &Option<MenuObject>, out: &mut Out) {
        match object {
            None => out.u8(OBJECT_NONE),
            Some(MenuObject::Game(number)) => out.u8(OBJECT_GAME).u8(*number),
            Some(MenuObject::Car(car)) => out.u8(OBJECT_CAR).u8(*car),
            Some(MenuObject::Picture(file)) => out.u8(OBJECT_PICTURE).text(file),
            Some(MenuObject::Model(id)) => out.u8(OBJECT_MODEL).text(id),
        };
    }

    fn read(f: &mut Fields<'_>) -> Option<Option<MenuObject>> {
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

/// An entry a program gives a place.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Entry {
    /// The program's name for it; the game's id is `modid:key`.
    pub key: String,
    pub label: String,
    pub order: Order,
    pub enabled: bool,
    pub visibility: Visibility,
    /// The object that turns for the entry on the menu's ring ([`MenuObject`]). `None`, which
    /// [`Entry::new`] sets, is the object the game gives every program's entry: the stopwatch
    /// of the game's time trial entry ([`MenuObject::Game`] 18). Only for an entry of a menu
    /// with a ring ([`Place::RallyModes`]).
    pub object: Option<MenuObject>,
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
        Some(Entry {
            key,
            label,
            order,
            enabled,
            visibility,
            object,
        })
    }
}

/// What a `menu.entries` call returns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EntriesOut {
    pub add: Vec<Entry>,
}

impl EntriesOut {
    /// A reply that adds no entry yet: push the entries to `add`.
    pub fn new() -> EntriesOut {
        EntriesOut::default()
    }
}

impl EntriesOut {
    /// The output block of a `menu.entries` call (a program's side). Refused: more than a block
    /// holds.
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

/// A row the place already has, as `menu.entries` is told of it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct BaseEntry {
    pub key: String,
    pub label: String,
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

/// Which entry the player picked, for `menu.pick`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Pick {
    pub place: Place,
    /// The key of the entry (the program's own key).
    pub key: String,
    /// The player who picked (0 to 3).
    pub player: u8,
    /// The page of the place's list that was showing.
    pub page: u32,
}

impl Pick {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.place.code())
            .text(&self.key)
            .u8(self.player)
            .u32(self.page);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<Pick> {
        Some(Pick {
            place: Place::from_code(f.u32()?)?,
            key: String::from(f.text()?),
            player: f.u8()?,
            page: f.u32()?,
        })
    }
}

/// A document of a drive of a rally in force whose course the program's mod builds: what an editor
/// mode of the mod can be opened on.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct DriveDocument {
    /// The document's key, which is the editor target (`a-z 0-9 _ -`).
    pub target: String,
    /// What a list calls it.
    pub title: String,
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

/// What `menu.entries` is called with: the place, the rows it already has (the game's own, with
/// the labels the player sees), where the menus are and the documents of the drives the mod's
/// course builder builds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EntriesIn {
    pub place: Place,
    pub base: Vec<BaseEntry>,
    pub state: MenuState,
    pub drive_documents: Vec<DriveDocument>,
}

impl EntriesIn {
    /// The input block. Refused: more rows than a place may hold.
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        if self.base.len() > MAX_ENTRIES_PER_PLACE {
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
        let mut state = Out::new(1);
        self.state.write(&mut state);
        block.record(tag::IN_MENU_STATE, &state.finish()?)?;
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

    /// The input a `menu.entries` call got, read back (a program's side). `None` for a block that
    /// is not one.
    pub fn parse(bytes: &[u8]) -> Option<EntriesIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_PLACE).ok()?)?;
        let place = Place::from_code(rec.fields.u32()?)?;
        let mut base = Vec::new();
        for record in block.all(tag::IN_BASE_ENTRY) {
            if base.len() == MAX_ENTRIES_PER_PLACE {
                return None;
            }
            base.push(BaseEntry::read(&mut Rec::open(record)?.fields)?);
        }
        let state =
            MenuState::read(&mut Rec::open(block.required(tag::IN_MENU_STATE).ok()?)?.fields)?;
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
            state,
            drive_documents,
        })
    }
}

/// What `menu.pick` is called with: the entry picked and where the menus are.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PickIn {
    pub pick: Pick,
    pub state: MenuState,
}

impl PickIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        let mut pick = Out::new(1);
        self.pick.write(&mut pick);
        block.record(tag::IN_PICK, &pick.finish()?)?;
        let mut state = Out::new(1);
        self.state.write(&mut state);
        block.record(tag::IN_MENU_STATE, &state.finish()?)?;
        Ok(block.finish())
    }

    /// The input a `menu.pick` call got, read back (a program's side).
    pub fn parse(bytes: &[u8]) -> Option<PickIn> {
        let block = Block::parse(bytes).ok()?;
        let pick = Pick::read(&mut Rec::open(block.required(tag::IN_PICK).ok()?)?.fields)?;
        let state =
            MenuState::read(&mut Rec::open(block.required(tag::IN_MENU_STATE).ok()?)?.fields)?;
        Some(PickIn { pick, state })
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
        }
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
        assert_eq!(Place::from_code(8), None);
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

    fn state() -> MenuState {
        MenuState {
            page: 0,
            entry: "game:1".into(),
            players: 2,
            cars: alloc::vec!["game:car:3".into()],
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
            state: state(),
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
                player: 0,
                page: 1,
            },
            state: state(),
        };
        let bytes = pick.block().unwrap();
        assert_eq!(PickIn::parse(&bytes), Some(pick));
        assert_eq!(PickIn::parse(&EntriesIn::block(&entries).unwrap()), None);
        let many = EntriesIn {
            base: alloc::vec![entries.base[0].clone(); MAX_ENTRIES_PER_PLACE + 1],
            ..entries
        };
        assert!(many.block().is_err());
    }

    #[test]
    fn a_pick_and_a_base_entry_round_trip_and_bad_codes_are_refused() {
        let pick = Pick {
            place: Place::RallyModes,
            key: "joined:game:3".into(),
            player: 1,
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
