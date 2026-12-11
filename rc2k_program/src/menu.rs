//! Menu places and the entries a program puts in them (`menu.entries`, `menu.pick`).
//!
//! A place is a list the game fills: the base game's own rows, then what the programs add. A
//! program may add entries, hide the base game's and replace them; the game keeps what makes the
//! mods manageable out of reach (`is_protected`).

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
pub enum Place {
    /// The main menu's modes.
    MainModes = 1,
    /// The rallies of a single rally.
    SingleRallies = 2,
    /// The rallies of a time trial.
    TimeTrialRallies = 3,
    /// The rallies of the arcade mode.
    ArcadeRallies = 4,
    /// The pages of the options.
    OptionsPages = 5,
    /// The Mods page's own list.
    ModsPages = 6,
    /// The rally modes' menu, the one that lists a single rally, the simulation, the arcade and
    /// the time trial: a program's entries go after the game's own and open its pages.
    RallyModes = 7,
}

impl Place {
    pub const ALL: [Place; 7] = [
        Place::MainModes,
        Place::SingleRallies,
        Place::TimeTrialRallies,
        Place::ArcadeRallies,
        Place::OptionsPages,
        Place::ModsPages,
        Place::RallyModes,
    ];

    pub const fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(code: u32) -> Option<Place> {
        Self::ALL.into_iter().find(|p| p.code() == code)
    }

    /// The name of the place in a manifest and in logs.
    pub const fn name(self) -> &'static str {
        match self {
            Place::MainModes => "main.modes",
            Place::SingleRallies => "single.rallies",
            Place::TimeTrialRallies => "time_trial.rallies",
            Place::ArcadeRallies => "arcade.rallies",
            Place::OptionsPages => "options.pages",
            Place::ModsPages => "mods.pages",
            Place::RallyModes => "rally.modes",
        }
    }

    pub fn from_name(name: &str) -> Option<Place> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// The base entries no program may hide or replace: the ways to the Mods page (the main menu's
/// options and the options' mods), so a player can always get to the mods and switch them off.
/// The Mods page's own rows and the rally modes' are the game's alone: a program only adds there.
pub const PROTECTED_BASE_KEYS: &[&str] = &["main.options", "options.mods"];

/// Whether a program may not hide or replace the base entry `key` of `place`.
pub fn is_protected(place: Place, key: &str) -> bool {
    matches!(place, Place::ModsPages | Place::RallyModes) || PROTECTED_BASE_KEYS.contains(&key)
}

/// Where an entry goes among the place's.
#[derive(Clone, Debug, PartialEq, Eq)]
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
pub enum Visibility {
    Shown,
    /// Not in the list.
    Hidden,
    /// In the list, greyed, with the reason (a text).
    Locked(String),
}

/// An entry a program gives a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The program's name for it; the game's id is `modid:key`.
    pub key: String,
    pub label: String,
    pub order: Order,
    pub enabled: bool,
    pub visibility: Visibility,
}

const ORDER_LAST: u8 = 0;
const ORDER_BEFORE: u8 = 1;
const ORDER_AFTER: u8 = 2;
const VISIBLE_SHOWN: u8 = 0;
const VISIBLE_HIDDEN: u8 = 1;
const VISIBLE_LOCKED: u8 = 2;

impl Entry {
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
    }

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
        Some(Entry {
            key,
            label,
            order,
            enabled,
            visibility,
        })
    }
}

/// A base entry replaced by another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replacement {
    /// The base entry's key.
    pub target: String,
    pub entry: Entry,
}

/// What a `menu.entries` call returns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntriesOut {
    pub add: Vec<Entry>,
    /// Keys of base entries to hide.
    pub hide: Vec<String>,
    pub replace: Vec<Replacement>,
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
        for key in &self.hide {
            let mut out = Out::new(1);
            out.text(key);
            block.record(tag::OUT_ENTRY_HIDE, &out.finish()?)?;
        }
        for replacement in &self.replace {
            let mut out = Out::new(1);
            out.text(&replacement.target);
            replacement.entry.write(&mut out);
            block.record(tag::OUT_ENTRY_REPLACE, &out.finish()?)?;
        }
        Ok(block.finish())
    }
}

/// A row the place already has, as `menu.entries` is told of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseEntry {
    pub key: String,
    pub label: String,
}

impl BaseEntry {
    pub fn write(&self, out: &mut Out) {
        out.text(&self.key).text(&self.label);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<BaseEntry> {
        Some(BaseEntry {
            key: String::from(f.text()?),
            label: String::from(f.text()?),
        })
    }
}

/// Which entry the player picked, for `menu.pick`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub place: Place,
    /// The key of the entry (the program's own key, or the base entry's it replaced).
    pub key: String,
    /// The player who picked (0 to 3).
    pub player: u8,
    /// The page of the place's list that was showing.
    pub page: u32,
}

impl Pick {
    pub fn write(&self, out: &mut Out) {
        out.u32(self.place.code())
            .text(&self.key)
            .u8(self.player)
            .u32(self.page);
    }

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
pub struct DriveDocument {
    /// The document's key, which is the editor target (`a-z 0-9 _ -`).
    pub target: String,
    /// What a list calls it.
    pub title: String,
}

impl DriveDocument {
    pub fn write(&self, out: &mut Out) {
        out.text(&self.target).text(&self.title);
    }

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
pub struct EntriesIn {
    pub place: Place,
    pub base: Vec<BaseEntry>,
    pub state: MenuState,
    pub drive_documents: Vec<DriveDocument>,
}

impl EntriesIn {
    /// The input block. Refused: more rows than a place may hold.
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
pub struct PickIn {
    pub pick: Pick,
    pub state: MenuState,
}

impl PickIn {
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
        }
    }

    #[test]
    fn places_round_trip() {
        for p in Place::ALL {
            assert_eq!(Place::from_code(p.code()), Some(p));
            assert_eq!(Place::from_name(p.name()), Some(p));
        }
        assert_eq!(Place::from_code(0), None);
        assert_eq!(Place::from_code(8), None);
    }

    #[test]
    fn the_mods_page_and_the_off_switch_are_protected() {
        assert!(is_protected(Place::ModsPages, "anything"));
        // The rally modes' rows are the game's alone as well.
        assert!(is_protected(Place::RallyModes, "rally.arcade"));
        assert!(is_protected(Place::MainModes, "main.options"));
        assert!(!is_protected(Place::MainModes, "main.single"));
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
            place: Place::ArcadeRallies,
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
