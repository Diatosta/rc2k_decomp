//! The stages' tables: the track pack (its head and the 36 tracks' entries), the lists that
//! pick a record table (by stage group, by arcade level, and the results'), the championship's
//! records (66 and the -1 that ends them), the twelve events' tables (seven records and a -1
//! each), then 0xB2 bytes nothing names.
//!
//! The records, the pack and the tail are plain fields of the values they hold, by name, in one
//! record (`StageTables`) that the system keeps in a cell (`system::owner::Records`). The lists
//! are constants of handles (`Listed`, `StageList`, `RecordTable`, `TimesVariable`). The old
//! layout's order survives as one explicit chain (`Piece::ORDER`): a read past a piece's end
//! goes on into the next piece (a track number from the player's files, `records::trakpak_entry`;
//! the record kind scan, `menu::next_record_kind`), each piece read as the dwords it held there
//! (a list's handle as the address it stood for). Past the last piece a read is refused. The old
//! addresses are kept only in the tests, as the oracle of the chain's order.

use super::stages_data::{CHAMPIONSHIP, EVENTS, TRACKS};
use crate::errors::BadInput;
use crate::menu::champ_store::TimesVariable;
use crate::screens::game_screen::Held;
use rc2k_core::files::records::RecordKind;
use rc2k_core::menu::arcade::ModLevel;

/// A record (0xA4 bytes in the options file): a stage, a service area, a rally's end or a
/// welcome (`tag`), with its two record holders.
#[derive(Clone, Copy)]
pub struct Record {
    /// 0 a stage, 1 a service area, 3 or 4 a rally's end, 5 a welcome, -1 a table's end.
    pub tag: u32,
    /// The track's entry in the track pack (`records::trakpak_entry`).
    pub track: u32,
    /// The track pack's id.
    pub pack_id: u32,
    /// What a service area hands its step (`Var::ServiceRecordC`); 1 on a stage.
    pub service_figure: u32,
    /// The time of day it starts at (hhmm).
    pub hhmm: u32,
    /// A service area's time (`Var::ServiceTime`); a small number on a stage.
    pub service_time: u32,
    /// The four classes' times (`menu::calc_cpu_times`; the made-up times
    /// read the first and last, `saves::default_times`).
    pub class_times: [u32; 4],
    /// Read by no code by name (a read on through the tables reaches it).
    pub unread_28: u32,
    /// The time trial's record holder's top speed (or figure).
    pub time_trial_speed: u32,
    /// The fastest record holder's speed (or figure, signed: `menu::bests::takes_record`).
    pub fastest_speed: u32,
    /// The race's stage (`RACE_STATE.settings.stage`), the time a bonus counts from.
    pub race_stage: u32,
    /// The stage's name string.
    pub name: u32,
    /// Which ten entries of a stage table are the stage's best times.
    pub event_slot: u32,
    /// The stage's number.
    pub number: u32,
    /// The two points on the map its markers go at, (x, y) each
    /// (`gfx::blit_marker_pair`).
    pub markers: [[i32; 2]; 2],
    /// The fastest record holder's name (no NUL when it fills its bytes).
    pub fastest_name: [u8; HOLDER_NAME_LEN],
    /// The fastest record holder's nationality.
    pub fastest_nation: u32,
    /// The fastest record holder's car.
    pub fastest_car: u32,
    /// The time trial's record holder's name (set by `menu::keep_stage_best`).
    pub time_trial_name: [u8; HOLDER_NAME_LEN],
    /// The time trial's record holder's nationality.
    pub time_trial_nation: u32,
    /// The time trial's record holder's car.
    pub time_trial_car: u32,
}

/// A record's two record holders.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Holder {
    /// The stage's fastest holder (arcade, championship and stage panels).
    Fastest,
    /// The time trial's holder: the top speed (figure) `menu::keep_stage_best` keeps.
    TimeTrial,
}

impl Holder {
    /// Where its name (0x20 bytes) is in the record's bytes (`RecordRef::holder_text` reads on
    /// from there).
    pub const fn name_at(self) -> u32 {
        match self {
            Holder::Fastest => 0x54,
            Holder::TimeTrial => 0x7C,
        }
    }
}

/// The bytes a record holder's name has.
pub const HOLDER_NAME_LEN: usize = 0x20;

/// A record holder's numbers.
pub struct HolderRow {
    pub nation: u32,
    pub car: u32,
    pub speed: u32,
}

impl Record {
    /// The dwords a record has.
    pub const WORDS: usize = 41;

    /// A record of all zeros: the base the tables' records name their other fields over.
    pub const EMPTY: Record = Record::from_words([0; Record::WORDS]);

    /// The tag.
    pub fn tag(&self) -> u32 {
        self.tag
    }

    /// What the record is, by its tag.
    pub fn kind(&self) -> RecordKind {
        RecordKind::of(self.tag)
    }

    /// The track's entry in the track pack.
    pub fn track(&self) -> u32 {
        self.track
    }

    /// The track pack's id.
    pub fn pack_id(&self) -> u32 {
        self.pack_id
    }

    /// The time of day it starts at (hhmm).
    pub fn hhmm(&self) -> u32 {
        self.hhmm
    }

    /// The four classes' times.
    pub fn class_times(&self) -> [u32; 4] {
        self.class_times
    }

    /// The race's stage.
    pub fn race_stage(&self) -> u32 {
        self.race_stage
    }

    /// The stage's name string.
    pub fn name(&self) -> u32 {
        self.name
    }

    /// Which ten entries of a stage table are the stage's best times.
    pub fn event_slot(&self) -> u32 {
        self.event_slot
    }

    /// The stage's number.
    pub fn number(&self) -> u32 {
        self.number
    }

    /// One of its two record holders: nationality, car and speed (or figure, signed:
    /// `menu::bests::takes_record`).
    pub fn holder(&self, h: Holder) -> HolderRow {
        match h {
            Holder::Fastest => HolderRow {
                nation: self.fastest_nation,
                car: self.fastest_car,
                speed: self.fastest_speed,
            },
            Holder::TimeTrial => HolderRow {
                nation: self.time_trial_nation,
                car: self.time_trial_car,
                speed: self.time_trial_speed,
            },
        }
    }

    /// A record holder's name (the bytes as kept: no NUL when it fills them).
    pub(super) fn holder_name(&self, h: Holder) -> [u8; HOLDER_NAME_LEN] {
        match h {
            Holder::Fastest => self.fastest_name,
            Holder::TimeTrial => self.time_trial_name,
        }
    }

    /// Makes `row` and `name` (at most `HOLDER_NAME_LEN` bytes; written without a NUL, the
    /// bytes after it kept) its holder `h`.
    pub fn set_holder(&mut self, h: Holder, row: &HolderRow, name: &[u8]) {
        let (nation, car, speed, kept) = match h {
            Holder::Fastest => (
                &mut self.fastest_nation,
                &mut self.fastest_car,
                &mut self.fastest_speed,
                &mut self.fastest_name,
            ),
            Holder::TimeTrial => (
                &mut self.time_trial_nation,
                &mut self.time_trial_car,
                &mut self.time_trial_speed,
                &mut self.time_trial_name,
            ),
        };
        *nation = row.nation;
        *car = row.car;
        *speed = row.speed;
        kept[..name.len()].copy_from_slice(name);
    }

    /// The two points on the map its markers go at (`gfx::blit_marker_pair`).
    pub fn markers(&self) -> [(i32, i32); 2] {
        self.markers.map(|[x, y]| (x, y))
    }

    /// Its dwords in the options file's order: the one place that knows the record's byte
    /// layout.
    pub fn to_words(self) -> [u32; Record::WORDS] {
        let mut v = [0; Record::WORDS];
        let [[x0, y0], [x1, y1]] = self.markers;
        let [t0, t1, t2, t3] = self.class_times;
        v[..21].copy_from_slice(&[
            self.tag,
            self.track,
            self.pack_id,
            self.service_figure,
            self.hhmm,
            self.service_time,
            t0,
            t1,
            t2,
            t3,
            self.unread_28,
            self.time_trial_speed,
            self.fastest_speed,
            self.race_stage,
            self.name,
            self.event_slot,
            self.number,
            x0 as u32,
            y0 as u32,
            x1 as u32,
            y1 as u32,
        ]);
        for (k, bytes) in self.fastest_name.as_chunks::<4>().0.iter().enumerate() {
            v[21 + k] = u32::from_le_bytes(*bytes);
        }
        v[29] = self.fastest_nation;
        v[30] = self.fastest_car;
        for (k, bytes) in self.time_trial_name.as_chunks::<4>().0.iter().enumerate() {
            v[31 + k] = u32::from_le_bytes(*bytes);
        }
        v[39] = self.time_trial_nation;
        v[40] = self.time_trial_car;
        v
    }

    /// Its bytes as the old layout and the options file hold them.
    fn image_bytes(&self) -> impl Iterator<Item = u8> {
        self.to_words().into_iter().flat_map(u32::to_le_bytes)
    }

    /// The dword at byte `at` of the record, for callers that name a field by its offset
    /// (the flows' `Var::Record`; refused off a dword or past the record).
    pub fn word_at(&self, at: u32) -> Result<u32, BadInput> {
        if !at.is_multiple_of(4) {
            return Err(BadInput("a record's field off a dword"));
        }
        self.to_words()
            .get(at as usize / 4)
            .copied()
            .ok_or(BadInput("a record's field past its end"))
    }

    /// The record of the options file's dwords `v`.
    pub(in crate::records) const fn from_words(v: [u32; Record::WORDS]) -> Self {
        const fn name(v: &[u32; Record::WORDS], first: usize) -> [u8; HOLDER_NAME_LEN] {
            let mut bytes = [0; HOLDER_NAME_LEN];
            let mut k = 0;
            while k < HOLDER_NAME_LEN {
                bytes[k] = v[first + k / 4].to_le_bytes()[k % 4];
                k += 1;
            }
            bytes
        }
        Self {
            tag: v[0],
            track: v[1],
            pack_id: v[2],
            service_figure: v[3],
            hhmm: v[4],
            service_time: v[5],
            class_times: [v[6], v[7], v[8], v[9]],
            unread_28: v[10],
            time_trial_speed: v[11],
            fastest_speed: v[12],
            race_stage: v[13],
            name: v[14],
            event_slot: v[15],
            number: v[16],
            markers: [[v[17] as i32, v[18] as i32], [v[19] as i32, v[20] as i32]],
            fastest_name: name(&v, 21),
            fastest_nation: v[29],
            fastest_car: v[30],
            time_trial_name: name(&v, 31),
            time_trial_nation: v[39],
            time_trial_car: v[40],
        }
    }

    /// Dword `i` of the record set to `value`.
    pub fn set_word(&mut self, i: usize, value: u32) {
        let mut words = self.to_words();
        words[i] = value;
        *self = Self::from_words(words);
    }
}

/// A record's bytes.
pub const RECORD_LEN: u32 = 0xA4;

const _: () = assert!(Record::WORDS * 4 == RECORD_LEN as usize);

/// An event's table: seven records and the -1 that ends them.
#[derive(Clone, Copy)]
pub struct EventRecords {
    pub records: [Record; 7],
    pub end: u32,
}

impl EventRecords {
    /// The dwords of the table in the old layout: the records', then the end mark.
    const WORDS: usize = 7 * Record::WORDS + 1;

    /// Its dword `i`.
    fn word(&self, i: usize) -> u32 {
        match self.records.get(i / Record::WORDS) {
            Some(record) => record.to_words()[i % Record::WORDS],
            None => self.end,
        }
    }
}

/// A track's entry in the track pack (0x40 bytes in the old layout; fields read from
/// `screens::stage_panel`, `menu::calc_cpu_times`, `menu::run_event_races` and
/// `race::single_rally`).
#[derive(Clone, Copy)]
pub struct TrackEntry {
    /// The track's name (a string id; also the first word `race::single_rally`
    /// checks for the pack's closing -1).
    pub name: u32,
    /// 0 in all 36 entries and read by no code (probably a spare word between the
    /// name and the duration).
    pub unread_zero_04: u32,
    /// The index into `MenuLists::durations`.
    pub duration: u32,
    /// The stage's length.
    pub length: u32,
    /// The description's string id.
    pub description: u32,
    /// The weather.
    pub weather: u32,
    /// 1 in all 36 entries and read by no code (probably a spare word after the
    /// weather).
    pub unread_one_18: u32,
    /// The temperature (signed on the panel, a plain dword in the race's settings).
    pub temperature: u32,
    /// The wind.
    pub wind: u32,
    /// The four surfaces.
    pub surfaces: [u32; 4],
    /// The stage number (what `race::single_rally` looks the entry up by).
    pub stage: u32,
    /// The stage's number on the panel.
    pub number: u32,
    /// 1 when the number's label is the singular.
    pub number_label_one: u32,
}

/// A field of a track's entry, by name (`records::trakpak_entry::Track::get`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackField {
    Name,
    Duration,
    Length,
    Description,
    Weather,
    Temperature,
    Wind,
    Surface0,
    Surface1,
    Surface2,
    Surface3,
    Stage,
    Number,
    NumberLabelOne,
}

impl TrackField {
    /// The four surfaces, in order.
    pub const SURFACES: [TrackField; 4] = [
        TrackField::Surface0,
        TrackField::Surface1,
        TrackField::Surface2,
        TrackField::Surface3,
    ];

    /// Its dword in the entry's file layout (the name first).
    pub const fn word(self) -> usize {
        match self {
            TrackField::Name => 0,
            TrackField::Duration => 2,
            TrackField::Length => 3,
            TrackField::Description => 4,
            TrackField::Weather => 5,
            TrackField::Temperature => 7,
            TrackField::Wind => 8,
            TrackField::Surface0 => 9,
            TrackField::Surface1 => 10,
            TrackField::Surface2 => 11,
            TrackField::Surface3 => 12,
            TrackField::Stage => 13,
            TrackField::Number => 14,
            TrackField::NumberLabelOne => 15,
        }
    }
}

impl TrackEntry {
    /// The dwords an entry has.
    pub const WORDS: usize = 16;

    /// Its dwords in the file's order.
    pub fn to_words(self) -> [u32; TrackEntry::WORDS] {
        let [s0, s1, s2, s3] = self.surfaces;
        [
            self.name,
            self.unread_zero_04,
            self.duration,
            self.length,
            self.description,
            self.weather,
            self.unread_one_18,
            self.temperature,
            self.wind,
            s0,
            s1,
            s2,
            s3,
            self.stage,
            self.number,
            self.number_label_one,
        ]
    }

    pub fn get(&self, field: TrackField) -> u32 {
        self.to_words()[field.word()]
    }
    /// The entry of the file's dwords `v`.
    #[cfg(test)]
    fn from_words(v: [u32; 16]) -> Self {
        TrackEntry {
            name: v[0],
            unread_zero_04: v[1],
            duration: v[2],
            length: v[3],
            description: v[4],
            weather: v[5],
            unread_one_18: v[6],
            temperature: v[7],
            wind: v[8],
            surfaces: [v[9], v[10], v[11], v[12]],
            stage: v[13],
            number: v[14],
            number_label_one: v[15],
        }
    }
}

/// The track pack: the link, the pack's id, its name, the count, the entries
/// (`records::trakpak_entry`, `race::single_rally`) and a -1.
pub struct TrakPak {
    pub link: u32,
    pub pack_id: u32,
    /// "Track Pack 1".
    pub name: [u8; 0x28],
    pub count: u32,
    pub tracks: [TrackEntry; 36],
    pub end: u32,
}

/// The stages' tables (the lists are constants: `GROUP_LISTS` and the others).
pub struct StageTables {
    /// The track pack.
    pub trak_pak: TrakPak,
    /// The championship's records.
    pub championship: [Record; 66],
    pub championship_end: u32,
    /// The events' tables.
    pub events: [EventRecords; 12],
    /// Bytes nothing names.
    pub tail: [u8; TAIL_LEN],
    /// The rallies the mods in force add, made when first asked for and again after the mods in
    /// force change (`remake_mod_rallies`). They are in no file of the game's: `mod_rallies`.
    pub mod_rallies: crate::records::mod_rallies::Generations,
}

/// The tail's bytes.
const TAIL_LEN: usize = 0xB2;

/// An entry of a built-in list: a thing, or the -1 that ends the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed<T> {
    Entry(T),
    End,
}

/// A thing a built-in list names, as the address it stood for in the old layout (what a read on
/// through the tables sees in the list's dword).
pub trait ImageName: Copy {
    fn image_name(self) -> u32;
}

impl<T: ImageName> Listed<T> {
    /// The dword the old layout held: the thing's address, or -1.
    fn image_word(self) -> u32 {
        match self {
            Listed::Entry(thing) => thing.image_name(),
            Listed::End => u32::MAX,
        }
    }
}

impl ImageName for TimesVariable {
    fn image_name(self) -> u32 {
        TimesVariable::image_name(self)
    }
}

impl ImageName for RecordTable {
    fn image_name(self) -> u32 {
        match self {
            RecordTable::Championship => 0x735576,
            RecordTable::Event(k) => 0x737FC2 + 0x480 * k as u32,
            // No place in the old image: past all of it.
            RecordTable::Mod(k) => 0x800000 + 0x480 * k as u32,
            RecordTable::ModReversed(k) => 0x900000 + 0x480 * k as u32,
            RecordTable::ModRun(k) => 0xB00000 + 0x480 * k as u32,
            RecordTable::ModDrive(k, drive) => {
                0xA00000 + 0x480 * (k * rc2k_core::mods::rally::STAGES + drive) as u32
            }
        }
    }
}

/// One of the three lists of event tables, one after the other: the two stage groups' and the
/// arcade levels'; a list read past its -1 reads on into the next (`group_event_table`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StageList {
    GroupA,
    GroupB,
    Levels,
}

impl ImageName for StageList {
    fn image_name(self) -> u32 {
        match self {
            StageList::GroupA => 0x735522,
            StageList::GroupB => 0x73553E,
            StageList::Levels => 0x73555A,
        }
    }
}

impl StageList {
    /// The three lists in the old layout's order.
    const ORDER: [StageList; 3] = [StageList::GroupA, StageList::GroupB, StageList::Levels];

    const fn entries(self) -> &'static [Listed<RecordTable>; 7] {
        match self {
            StageList::GroupA => &GROUP_LIST_A,
            StageList::GroupB => &GROUP_LIST_B,
            StageList::Levels => &LEVEL_TABLES,
        }
    }

    /// Entry `n` from this list's first on, reading on into the lists after it; `None` past
    /// the last (refused, not read on into the championship's records).
    fn entry_on(self, n: usize) -> Option<Listed<RecordTable>> {
        StageList::ORDER
            .into_iter()
            .skip_while(|&list| list != self)
            .flat_map(|list| list.entries().iter().copied())
            .nth(n)
    }
}

/// The stage results' four best-times tables and a -1 (`screens::stage_results`).
pub const RESULT_TABLES: [Listed<TimesVariable>; 5] = [
    Listed::Entry(TimesVariable::StageTimes),
    Listed::Entry(TimesVariable::CourseTimes),
    Listed::Entry(TimesVariable::TimeTrialTimes),
    Listed::Entry(TimesVariable::StageTimesAlt),
    Listed::End,
];

/// Per stage group, its list of event tables.
const GROUP_LISTS: [StageList; 4] = [
    StageList::GroupB,
    StageList::GroupA,
    StageList::GroupB,
    StageList::GroupA,
];

/// The rallies of a stage group.
pub const RALLIES_IN_GROUP: usize = 6;

/// The event tables `Event(5)` down to `Event(0)` and a -1.
const EVENTS_DOWN: [Listed<RecordTable>; 7] = [
    Listed::Entry(RecordTable::Event(5)),
    Listed::Entry(RecordTable::Event(4)),
    Listed::Entry(RecordTable::Event(3)),
    Listed::Entry(RecordTable::Event(2)),
    Listed::Entry(RecordTable::Event(1)),
    Listed::Entry(RecordTable::Event(0)),
    Listed::End,
];

/// The first stage group's six event tables and a -1.
const GROUP_LIST_A: [Listed<RecordTable>; 7] = EVENTS_DOWN;

/// The second stage group's six event tables and a -1.
const GROUP_LIST_B: [Listed<RecordTable>; 7] = [
    Listed::Entry(RecordTable::Event(6)),
    Listed::Entry(RecordTable::Event(7)),
    Listed::Entry(RecordTable::Event(8)),
    Listed::Entry(RecordTable::Event(9)),
    Listed::Entry(RecordTable::Event(10)),
    Listed::Entry(RecordTable::Event(11)),
    Listed::End,
];

/// Per arcade level (and the championship's stages), an event table, and a -1.
const LEVEL_TABLES: [Listed<RecordTable>; 7] = EVENTS_DOWN;

/// The tables' pieces in the old layout's order: the chain a read on goes along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// The pack's link, id, name (10 dwords) and count.
    PackHead,
    Tracks,
    PackEnd,
    ResultTables,
    GroupLists,
    GroupListA,
    GroupListB,
    LevelTables,
    Championship,
    ChampionshipEnd,
    Events,
    /// 0xB2 bytes: 44 whole dwords and two bytes no dword read reaches whole.
    Tail,
}

impl Piece {
    /// The chain, in the old layout's order (`chain_tests` checks it against the old addresses).
    pub const ORDER: [Piece; 12] = [
        Piece::PackHead,
        Piece::Tracks,
        Piece::PackEnd,
        Piece::ResultTables,
        Piece::GroupLists,
        Piece::GroupListA,
        Piece::GroupListB,
        Piece::LevelTables,
        Piece::Championship,
        Piece::ChampionshipEnd,
        Piece::Events,
        Piece::Tail,
    ];

    fn count(self, t: &StageTables) -> usize {
        match self {
            Piece::PackHead => 3 + t.trak_pak.name.len() / 4,
            Piece::Tracks => t.trak_pak.tracks.len() * TrackEntry::WORDS,
            Piece::PackEnd | Piece::ChampionshipEnd => 1,
            Piece::ResultTables => RESULT_TABLES.len(),
            Piece::GroupLists => GROUP_LISTS.len(),
            Piece::GroupListA => GROUP_LIST_A.len(),
            Piece::GroupListB => GROUP_LIST_B.len(),
            Piece::LevelTables => LEVEL_TABLES.len(),
            Piece::Championship => t.championship.len() * Record::WORDS,
            Piece::Events => t.events.len() * EventRecords::WORDS,
            Piece::Tail => t.tail.len() / 4,
        }
    }

    fn len(self, t: &StageTables) -> usize {
        match self {
            Piece::Tail => TAIL_LEN,
            _ => 4 * self.count(t),
        }
    }

    /// Its dword `i` (below `count`), as the old layout held it.
    fn word(self, t: &StageTables, i: usize) -> u32 {
        let pack = &t.trak_pak;
        match self {
            Piece::PackHead => match i {
                0 => pack.link,
                1 => pack.pack_id,
                _ if i - 2 < pack.name.len() / 4 => {
                    let at = 4 * (i - 2);
                    u32::from_le_bytes([
                        pack.name[at],
                        pack.name[at + 1],
                        pack.name[at + 2],
                        pack.name[at + 3],
                    ])
                }
                _ => pack.count,
            },
            Piece::Tracks => pack.tracks[i / TrackEntry::WORDS].to_words()[i % TrackEntry::WORDS],
            Piece::PackEnd => pack.end,
            Piece::ResultTables => RESULT_TABLES[i].image_word(),
            Piece::GroupLists => GROUP_LISTS[i].image_name(),
            Piece::GroupListA => GROUP_LIST_A[i].image_word(),
            Piece::GroupListB => GROUP_LIST_B[i].image_word(),
            Piece::LevelTables => LEVEL_TABLES[i].image_word(),
            Piece::Championship => t.championship[i / Record::WORDS].to_words()[i % Record::WORDS],
            Piece::ChampionshipEnd => t.championship_end,
            Piece::Events => t.events[i / EventRecords::WORDS].word(i % EventRecords::WORDS),
            Piece::Tail => {
                let at = 4 * i;
                u32::from_le_bytes([t.tail[at], t.tail[at + 1], t.tail[at + 2], t.tail[at + 3]])
            }
        }
    }

    fn byte(self, t: &StageTables, k: usize) -> u8 {
        match self {
            Piece::Tail => t.tail[k],
            _ => self.word(t, k / 4).to_le_bytes()[k % 4],
        }
    }

    fn and_after(self) -> impl Iterator<Item = Piece> {
        Piece::ORDER.into_iter().skip_while(move |&p| p != self)
    }
}

impl StageTables {
    /// Dword `n` from piece `from`'s first on, reading on into the pieces after it; `None` past
    /// the last piece.
    pub(super) fn word_on(&self, from: Piece, n: usize) -> Option<u32> {
        let mut n = n;
        for piece in from.and_after() {
            let count = piece.count(self);
            if n < count {
                return Some(piece.word(self, n));
            }
            n -= count;
        }
        None
    }

    /// Byte `at` from piece `from`'s first on (`word_on`'s bytes, and the tail's last two).
    fn byte_on(&self, from: Piece, at: usize) -> Option<u8> {
        let mut at = at;
        for piece in from.and_after() {
            let len = piece.len(self);
            if at < len {
                return Some(piece.byte(self, at));
            }
            at -= len;
        }
        None
    }

    /// The tables from piece `from` on as a reader of bytes (for `rc2k_core`'s walks).
    pub fn bytes_on(&self, from: Piece) -> BytesOn<'_> {
        BytesOn { tables: self, from }
    }
}

/// The stage tables' bytes from a piece on, in the old layout's order (`StageTables::bytes_on`).
pub struct BytesOn<'a> {
    tables: &'a StageTables,
    from: Piece,
}

impl rc2k_core::strings::bytes::Bytes for BytesOn<'_> {
    fn byte(&self, at: usize) -> Option<u8> {
        self.tables.byte_on(self.from, at)
    }
}

impl StageTables {
    /// The length the stage table has for track `track`, in hundredths of a mile (0 for a track
    /// the table does not have).
    pub fn track_length(&self, track: u32) -> u32 {
        self.trak_pak
            .tracks
            .get(track as usize)
            .map_or(0, |entry| entry.get(TrackField::Length))
    }
}

impl StageTables {
    pub const fn new() -> Self {
        let mut events = [EventRecords::new([Record::EMPTY; 7]); 12];
        let mut n = 0;
        while n < 12 {
            events[n] = EventRecords::new(EVENTS[n]);
            n += 1;
        }
        StageTables {
            trak_pak: TrakPak {
                link: 0x0,
                pack_id: 0x0,
                name: PACK_NAME,
                count: 0x24,
                tracks: TRACKS,
                end: 0xffffffff,
            },
            championship: CHAMPIONSHIP,
            championship_end: 0xffffffff,
            events,
            tail: TAIL_BYTES,
            mod_rallies: crate::records::mod_rallies::Generations::new(),
        }
    }
}

impl EventRecords {
    /// An event's table of `records` and the -1 that ends it.
    pub(in crate::records) const fn new(records: [Record; 7]) -> Self {
        EventRecords {
            records,
            end: 0xffffffff,
        }
    }
}

/// The track pack's name, NUL-padded to its field.
const PACK_NAME: [u8; 0x28] = {
    let text = b"Track Pack 1";
    let mut name = [0; 0x28];
    let mut k = 0;
    while k < text.len() {
        name[k] = text[k];
        k += 1;
    }
    name
};

/// The bytes nothing names.
#[rustfmt::skip]
const TAIL_BYTES: [u8; TAIL_LEN] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 100, 0, 0, 0, 100, 0, 0, 0, 100, 0, 0, 0, 100, 0, 0,
    0, 100, 0, 0, 0, 100, 0, 0, 0, 100, 0, 0, 0, 100, 0, 0, 0, 100, 0, 0, 0, 100, 0, 0, 0, 100, 0,
    0, 0, 100, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 0, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255,
];

/// The event table a list's entry names; refused for the -1 that ends the list.
fn listed_table(entry: Listed<RecordTable>) -> Result<RecordTable, BadInput> {
    match entry {
        Listed::Entry(table) => Ok(table),
        Listed::End => Err(BadInput("a stage list's end mark read as a table")),
    }
}

impl StageTables {
    /// The event table (a stage group's rally) `sub` of stage group `group`. A `sub` past the
    /// group's list reads on into the lists after it; refused for a group past the four, past
    /// the lists, or on a list's -1.
    pub fn group_event_table(&self, group: u32, sub: u32) -> Result<RecordTable, BadInput> {
        let list = GROUP_LISTS
            .get(group as usize)
            .ok_or(BadInput("a stage group past the four"))?;
        // Past the six rallies of a group are the mods' (the same in both groups), and after
        // them the rally made for a program's race, while there is one.
        if let Some(k) = (sub as usize).checked_sub(RALLIES_IN_GROUP)
            && self.mod_table(k).is_some()
        {
            return Ok(RecordTable::of_mod_in_group(k, group));
        }
        let entry = list
            .entry_on(sub as usize)
            .ok_or(BadInput("a stage list read past the lists"))?;
        listed_table(entry)
    }

    /// Arcade level `level`'s event table: the game's six levels', then the mods' levels';
    /// refused for a level past those (the -1 ends the game's list).
    pub fn level_table(&self, level: u32) -> Result<RecordTable, BadInput> {
        // Past the game's levels are the mods' rallies, a level each.
        if let Some(n) = rc2k_core::menu::arcade::mod_level_of(level)
            && let Some(mod_level) = self.mod_levels().get(n)
        {
            // The arcade goes through the rallies as the second stage group does; a rally of drives
            // has a level for each drive.
            return Ok(match *mod_level {
                ModLevel::Rally(k) => RecordTable::of_mod_in_group(k, 1),
                ModLevel::Drive { rally, drive, .. } => RecordTable::ModDrive(rally, drive),
            });
        }
        let entry = LEVEL_TABLES
            .get(level as usize)
            .ok_or(BadInput("an arcade level past the list"))?;
        listed_table(*entry)
    }

    /// The variable that holds best-times table `n` (the list's four, in
    /// `menu::champ_store::ChampView`); refused for a place past the four.
    pub fn result_table(&self, n: u32) -> Result<TimesVariable, BadInput> {
        match RESULT_TABLES.get(n as usize) {
            Some(Listed::Entry(variable)) => Ok(*variable),
            _ => Err(BadInput("a results table past the four")),
        }
    }

    /// The championship's records: while a program runs a mod's rally whole, the section made of
    /// that rally's stages instead.
    pub fn championship(&self) -> RecordTable {
        match crate::programs::race_setup::rally_of_mod() {
            Some(k) if self.mod_table(k).is_some() => RecordTable::ModRun(k),
            _ => RecordTable::Championship,
        }
    }

    /// Event table `k`.
    pub fn event_table(&self, k: usize) -> RecordTable {
        RecordTable::Event(k)
    }

    /// The record tables that get made-up records and are kept in the game's files: the game's own
    /// championship and the twelve events'. Always the game's championship, whatever rally runs:
    /// a mod's rally is made from the mods in force and never written.
    pub fn made_up_tables(&self) -> [RecordTable; 13] {
        let mut all = [RecordTable::Championship; 13];
        for (n, k) in [5, 4, 3, 2, 1, 0, 6, 7, 8, 9, 10, 11]
            .into_iter()
            .enumerate()
        {
            all[n + 1] = self.event_table(k);
        }
        all
    }
}

/// A table of records: the championship's or one of the twelve events'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordTable {
    Championship,
    Event(usize),
    /// The rally `k` of the mods in force (`mod_rallies`), its stages in the order the simulation
    /// drives them.
    Mod(usize),
    /// The same rally as the game's other lists show it (the second stage group's and the
    /// arcade's, which go through the rallies the other way round): the stages of a rally of
    /// drives in the reverse order, the stage's records its own.
    ModReversed(usize),
    /// One drive of a rally of drives (the rally `k` of the mods, the drive's place in its file) as
    /// an arcade level of its own: the heading and the one stage.
    ModDrive(usize, usize),
    /// The rally `k` of the mods run whole, as a section of the championship's records: the
    /// welcome, the stages with a service area between, and the end.
    ModRun(usize),
}

impl RecordTable {
    /// The mod rally this table shows, in either order.
    pub fn mod_rally(self) -> Option<usize> {
        match self {
            RecordTable::Mod(k)
            | RecordTable::ModReversed(k)
            | RecordTable::ModDrive(k, _)
            | RecordTable::ModRun(k) => Some(k),
            _ => None,
        }
    }

    /// The mod's table for stage group `group`: the list of the first and third groups, and the
    /// second and fourth groups' (the arcade's too), which the game runs the other way round.
    fn of_mod_in_group(k: usize, group: u32) -> RecordTable {
        if group.is_multiple_of(2) {
            RecordTable::Mod(k)
        } else {
            RecordTable::ModReversed(k)
        }
    }
}

/// A record of a table: row `index`, or (at `index` == the rows' count) the -1 that ends
/// the table, whose tag a walk may read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordRef {
    pub table: RecordTable,
    pub index: usize,
}

impl RecordTable {
    pub fn rows(self, stages: &StageTables) -> &[Record] {
        match self {
            RecordTable::Championship => &stages.championship,
            RecordTable::Event(k) => &stages.events[k].records,
            RecordTable::Mod(k) => {
                let table = stages.mod_rally(k);
                &table.events.records[..=table.stage_count]
            }
            RecordTable::ModReversed(k) => {
                let table = stages.mod_rally(k);
                &table.reversed.records[..=table.stage_count]
            }
            RecordTable::ModDrive(k, drive) => {
                &stages.mod_rally(k).drive_levels[drive].records[..=1]
            }
            RecordTable::ModRun(k) => {
                let table = stages.mod_rally(k);
                &table.run[..table.run_len]
            }
        }
    }

    fn end(self, stages: &StageTables) -> u32 {
        match self {
            RecordTable::Championship => stages.championship_end,
            RecordTable::Event(k) => stages.events[k].end,
            RecordTable::Mod(k)
            | RecordTable::ModReversed(k)
            | RecordTable::ModDrive(k, _)
            | RecordTable::ModRun(k) => stages.mod_rally(k).events.end,
        }
    }

    /// Its rows, to write. Refused for a mod's rally, which is made from the mods in force and
    /// kept in no file.
    pub fn rows_mut(self, stages: &mut StageTables) -> Result<&mut [Record], BadInput> {
        match self {
            RecordTable::Championship => Ok(&mut stages.championship),
            RecordTable::Event(k) => Ok(&mut stages.events[k].records),
            RecordTable::Mod(_)
            | RecordTable::ModReversed(_)
            | RecordTable::ModDrive(..)
            | RecordTable::ModRun(_) => Err(BadInput("a mod's rally table is made, not written")),
        }
    }

    /// Its rows (without the end mark) as the options file holds them.
    pub fn rows_bytes(self, stages: &StageTables) -> Vec<u8> {
        self.rows(stages)
            .iter()
            .flat_map(Record::image_bytes)
            .collect()
    }

    /// Its rows set from the options file's bytes.
    pub fn set_rows_bytes(self, stages: &mut StageTables, bytes: &[u8]) -> Result<(), BadInput> {
        for (row, at) in self
            .rows_mut(stages)?
            .iter_mut()
            .zip(bytes.chunks(RECORD_LEN as usize))
        {
            *row = Record::from_words(std::array::from_fn(|k| {
                u32::from_le_bytes([at[4 * k], at[4 * k + 1], at[4 * k + 2], at[4 * k + 3]])
            }));
        }
        Ok(())
    }

    /// Its title string: its first record's name.
    pub fn title(self, stages: &StageTables) -> Result<u32, BadInput> {
        Ok(self.row(stages, 0)?.record(stages)?.name())
    }

    /// Its rows and end mark as bytes, for the walks.
    pub fn bytes(self, stages: &StageTables) -> Vec<u8> {
        self.rows(stages)
            .iter()
            .flat_map(Record::image_bytes)
            .chain(self.end(stages).to_le_bytes())
            .collect()
    }

    /// Row `n` (or the end mark). Refused past the end mark.
    pub fn row(self, stages: &StageTables, n: u32) -> Result<RecordRef, BadInput> {
        let index = n as usize;
        if index > self.rows(stages).len() {
            return Err(BadInput("a record index past its table's end"));
        }
        Ok(RecordRef { table: self, index })
    }
}

impl RecordRef {
    /// The record; refused for the end mark.
    pub fn record(self, stages: &StageTables) -> Result<&Record, BadInput> {
        self.table
            .rows(stages)
            .get(self.index)
            .ok_or(BadInput("a table's end mark read as a record"))
    }

    /// Holder `h`'s name up to its NUL. A name that fills its bytes runs on into the words
    /// after it, then into the next rows; refused without a NUL before the table's end mark
    /// (or in more than a `Held` has room for).
    pub fn holder_text(self, stages: &StageTables, h: Holder) -> Result<Held, BadInput> {
        let bytes = self.table.bytes(stages);
        let from = self.index * RECORD_LEN as usize + h.name_at() as usize;
        let text = bytes
            .get(from..)
            .and_then(|rest| {
                rest.split(|&b| b == 0)
                    .next()
                    .filter(|t| t.len() < rest.len())
            })
            .ok_or(BadInput("a record holder's name without its end"))?;
        Held::new(text).ok_or(BadInput("a record holder's name past its room"))
    }

    /// The record, to write; refused for the end mark.
    pub fn record_mut(self, stages: &mut StageTables) -> Result<&mut Record, BadInput> {
        self.table
            .rows_mut(stages)?
            .get_mut(self.index)
            .ok_or(BadInput("a table's end mark read as a record"))
    }

    /// Its holder `h` becomes `row` and `name`: in the record of a game's table, in its rally's own
    /// table for a stage of a mod's rally (`StageTables::keep_mod_holder`), which the mods' records
    /// keep. Refused for the end mark, or a mod rally's row that is no stage.
    pub fn keep_holder(
        self,
        stages: &mut StageTables,
        h: Holder,
        row: &HolderRow,
        name: &[u8],
    ) -> Result<(), BadInput> {
        if self.table.mod_rally().is_some() {
            return stages.keep_mod_holder(self, h, row, name);
        }
        self.record_mut(stages)?.set_holder(h, row, name);
        Ok(())
    }

    /// Its tag (the end mark's: -1).
    pub fn tag(self, stages: &StageTables) -> u32 {
        self.record(stages)
            .map_or(self.table.end(stages), Record::tag)
    }

    /// What it is, by its tag (the table's end for the end mark).
    pub fn kind(self, stages: &StageTables) -> RecordKind {
        RecordKind::of(self.tag(stages))
    }

    /// Its dword at byte `at` (the end mark's tag only).
    pub fn word_at(self, stages: &StageTables, at: u32) -> Result<u32, BadInput> {
        match at {
            0 => Ok(self.tag(stages)),
            _ => self.record(stages)?.word_at(at),
        }
    }

    /// The record `n` rows on (wrapping); refused past the table's end mark or before its
    /// first row.
    pub fn offset(self, stages: &StageTables, n: u32) -> Result<Self, BadInput> {
        self.table.row(stages, (self.index as u32).wrapping_add(n))
    }
}

/// Row `n` of `table` (or its end mark); refused past it.
pub fn row(stages: &StageTables, table: RecordTable, n: u32) -> Result<RecordRef, BadInput> {
    table.row(stages, n)
}

/// The record of stage `number` of the event the chosen stage names (`kind` its group of
/// stages, `sub` its rally); refused for a kind past the event stage tables' four or a table
/// that is not there.
pub fn event_stage_row(
    stages: &StageTables,
    kind: u32,
    sub: u32,
    number: u32,
) -> Result<RecordRef, BadInput> {
    if kind >= EVENT_STAGE_KINDS {
        return Err(BadInput("a stage kind past the event stage tables' four"));
    }
    row(stages, stages.group_event_table(kind, sub)?, number)
}

/// How many kinds of stage the event stage tables hold.
const EVENT_STAGE_KINDS: u32 = 4;

#[cfg(test)]
/// The old layout's lists, as its dwords.
const OLD_LISTS: [u32; 30] = [
    0x7556d8, 0x7556e0, 0x7556e8, 0x7556e4, 0xffffffff, // the results' variables
    0x73553e, 0x735522, 0x73553e, 0x735522, // per stage group
    0x739642, 0x7391c2, 0x738d42, 0x7388c2, 0x738442, 0x737fc2,
    0xffffffff, // first group's tables
    0x739ac2, 0x739f42, 0x73a3c2, 0x73a842, 0x73acc2, 0x73b142,
    0xffffffff, // second group's tables
    0x739642, 0x7391c2, 0x738d42, 0x7388c2, 0x738442, 0x737fc2,
    0xffffffff, // the levels' tables
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every table of a mod's rally says it is one and refuses a write, so a holder kept on one goes
    /// through `RecordRef::keep_holder` (to the rally's own table) by `mod_rally`.
    #[test]
    fn a_mod_rallys_tables_are_known_and_refuse_writes() {
        let mut stages = StageTables::new();
        for table in [
            RecordTable::Mod(0),
            RecordTable::ModReversed(0),
            RecordTable::ModDrive(0, 1),
            RecordTable::ModRun(0),
        ] {
            assert_eq!(table.mod_rally(), Some(0));
            assert!(table.rows_mut(&mut stages).is_err());
        }
        assert_eq!(RecordTable::Event(0).mod_rally(), None);
        assert_eq!(RecordTable::Championship.mod_rally(), None);
    }

    /// The event tables the old lists named, by the old dwords (the addresses of the tables'
    /// first records).
    fn table_at(address: u32) -> Option<RecordTable> {
        let k = address.checked_sub(0x737FC2)?;
        (k.is_multiple_of(0x480) && k / 0x480 < 12)
            .then_some(RecordTable::Event(k as usize / 0x480))
    }

    /// The lists resolve to what the old dwords named: each group's entries through its list, the
    /// levels' tables, the results' variables.
    #[test]
    fn the_lists_resolve_to_what_they_name() {
        let t = StageTables::new();
        let lists = &OLD_LISTS[9..];
        for group in 0..4u32 {
            let first = (OLD_LISTS[5 + group as usize] - 0x735522) as usize / 4;
            for sub in 0..(lists.len() - first) as u32 + 2 {
                let old = lists
                    .get(first + sub as usize)
                    .and_then(|&name| table_at(name));
                assert_eq!(t.group_event_table(group, sub).ok(), old, "{group} {sub}");
            }
        }
        assert!(t.group_event_table(4, 0).is_err());
        for level in 0..9u32 {
            let old = OLD_LISTS[23..]
                .get(level as usize)
                .and_then(|&n| table_at(n));
            assert_eq!(t.level_table(level).ok(), old, "level {level}");
        }
        for n in 0..8u32 {
            let old = OLD_LISTS[..4]
                .get(n as usize)
                .and_then(|&name| TimesVariable::named(name));
            assert_eq!(t.result_table(n).ok(), old, "result {n}");
        }
    }

    #[test]
    fn holders_are_written_by_name() {
        let mut record = Record::from_words([0x5555_5555; 41]);
        let row = HolderRow {
            nation: 1,
            car: 2,
            speed: 8,
        };
        record.set_holder(Holder::TimeTrial, &row, b"Jill");
        let held = record.holder(Holder::TimeTrial);
        assert_eq!((held.nation, held.car, held.speed), (1, 2, 8));
        assert_eq!(record.word_at(0x2C), Ok(8));
        assert_eq!(record.word_at(0xA0), Ok(2));
        // No NUL written: the bytes after the name stay.
        let name = record.holder_name(Holder::TimeTrial);
        assert_eq!((&name[..4], name[4]), (&b"Jill"[..], 0x55));
        assert_eq!(record.word_at(0x7C), Ok(u32::from_le_bytes(*b"Jill")));
        // The other holder untouched.
        assert_eq!(record.holder(Holder::Fastest).speed, 0x5555_5555);
        assert_eq!(record.word_at(0x54), Ok(0x5555_5555));
    }

    /// The named fields sit where the old dword array had them (`words[k]` at +4 k): each
    /// accessor reads the dword of its old offset, and the record's old layout is the dwords in.
    #[test]
    fn record_fields_keep_the_old_offsets() {
        let v: [u32; 41] = std::array::from_fn(|k| 0x0101_0000 * (k as u32 + 1) + k as u32);
        let mut r = Record::from_words(v);
        assert_eq!(
            (r.tag(), r.track(), r.pack_id(), r.hhmm()),
            (v[0], v[1], v[2], v[4])
        );
        assert_eq!(r.class_times(), [v[6], v[7], v[8], v[9]]);
        assert_eq!(
            (r.race_stage(), r.name(), r.event_slot(), r.number()),
            (v[13], v[14], v[15], v[16])
        );
        assert_eq!((r.service_figure, r.service_time), (v[3], v[5]));
        assert_eq!(
            r.markers(),
            [(v[17] as i32, v[18] as i32), (v[19] as i32, v[20] as i32)]
        );
        for (h, [nation, car, speed], name) in [
            (Holder::Fastest, [29, 30, 12], 21),
            (Holder::TimeTrial, [39, 40, 11], 31),
        ] {
            let row = r.holder(h);
            assert_eq!(
                (row.nation, row.car, row.speed),
                (v[nation], v[car], v[speed])
            );
            let old: Vec<u8> = v[name..name + 8]
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect();
            assert_eq!(r.holder_name(h)[..], old[..]);
            assert_eq!(h.name_at() as usize, 4 * name);
        }
        let image: Vec<u8> = v.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(r.image_bytes().collect::<Vec<_>>(), image);
        for (k, &word) in v.iter().enumerate() {
            assert_eq!(r.word_at(4 * k as u32), Ok(word));
            assert_eq!(r.to_words()[k], word);
            r.set_word(k, !word);
            assert_eq!(r.word_at(4 * k as u32), Ok(!word));
        }
        assert!(r.word_at(0xA4).is_err() && r.word_at(2).is_err());
    }

    #[test]
    fn records_stay_in_their_table() {
        let _g = crate::test_support::test_lock();
        let t = &*crate::test_support::own::system().records().stage_tables();
        let champ = RecordTable::Championship;
        assert_eq!(champ.row(t, 66).map(|r| r.index), Ok(66), "the end mark");
        assert!(champ.row(t, 67).is_err());
        assert!(RecordTable::Event(0).row(t, 8).is_err());
        let third = champ.row(t, 3).unwrap();
        assert_eq!(third.offset(t, u32::MAX).map(|r| r.index), Ok(2));
        assert_eq!(row(t, RecordTable::Event(1), 7).map(|r| r.index), Ok(7));
        assert!(row(t, RecordTable::Event(1), 8).is_err());
        assert_eq!(
            RecordTable::Event(1).row(t, 7).map(|r| r.tag(t)),
            Ok(u32::MAX)
        );
        assert!(RecordTable::Event(1).row(t, 7).unwrap().record(t).is_err());
    }
}

/// The chain against the old layout's addresses: each piece starts where it did there, the
/// lists read as the old dwords, and a read on goes from piece to piece in that order up to
/// the end.
#[cfg(test)]
mod chain_tests {
    use super::*;

    /// The old address of the first byte.
    const START: usize = 0x734BC6;
    /// The old address of the end.
    const END: usize = 0x73B674;

    /// Where each piece of `Piece::ORDER` began in the old layout.
    const IDA_STARTS: [usize; 12] = [
        0x734BC6, // the pack head
        0x734BFA, // its entries
        0x7354FA, // the pack's -1
        0x7354FE, // the results' variables
        0x735512, // per stage group
        0x735522, // first group's tables
        0x73553E, // second group's tables
        0x73555A, // the levels' tables
        0x735576, // the championship's records
        0x737FBE, // its -1
        0x737FC2, // the events' tables
        0x73B5C2, // the tail
    ];

    #[test]
    fn pieces_start_at_their_ida_addresses() {
        let t = StageTables::new();
        let mut at = START;
        for (piece, ida) in Piece::ORDER.into_iter().zip(IDA_STARTS) {
            assert_eq!(at, ida, "{piece:?}");
            at += piece.len(&t);
        }
        assert_eq!(at, END);
        // The handles' addresses are the pieces' own.
        for (list, piece) in [
            (StageList::GroupA, Piece::GroupListA),
            (StageList::GroupB, Piece::GroupListB),
            (StageList::Levels, Piece::LevelTables),
        ] {
            let k = Piece::ORDER.iter().position(|&p| p == piece).unwrap();
            assert_eq!(list.image_name() as usize, IDA_STARTS[k]);
        }
        let champ = Piece::ORDER
            .iter()
            .position(|&p| p == Piece::Championship)
            .unwrap();
        assert_eq!(
            RecordTable::Championship.image_name() as usize,
            IDA_STARTS[champ]
        );
        assert_eq!(
            RecordTable::Event(0).image_name() as usize,
            IDA_STARTS[champ + 2]
        );
    }

    #[test]
    fn the_lists_read_as_the_images_dwords() {
        let t = StageTables::new();
        let lists: Vec<u32> = (0..30)
            .map(|n| t.word_on(Piece::ResultTables, n).unwrap())
            .collect();
        assert_eq!(lists[..], OLD_LISTS[..]);
    }

    /// Every dword from the pack's entries on reads the cell at its old byte offset: the
    /// chain's dword `n` is the old dword at the entries' start + 4 n, which the typed fields hold
    /// at their old places (numbered cells, read back by name).
    #[test]
    fn a_read_on_reaches_the_fields_in_the_images_order() {
        let mut t = Box::new(StageTables::new());
        let mut n = 0u32;
        let mut next = || {
            n += 1;
            0x5000_0000 + n
        };
        for entry in &mut t.trak_pak.tracks {
            *entry = TrackEntry::from_words(std::array::from_fn(|_| next()));
        }
        t.trak_pak.end = next();
        for record in t
            .championship
            .iter_mut()
            .chain(t.events.iter_mut().flat_map(|e| &mut e.records))
        {
            *record = Record::from_words(std::array::from_fn(|_| next()));
        }
        // By the old address: what each named place holds.
        let at = |address: usize| -> Option<u32> {
            let tracks = 0x734BFA;
            let lists = 0x7354FE;
            let champ = 0x735576;
            let events = 0x737FC2;
            let tail = 0x73B5C2;
            Some(match address {
                a if a < tracks => return None,
                a if a < 0x7354FA => {
                    let d = (a - tracks) / 4;
                    t.trak_pak.tracks[d / 16].get(match d % 16 {
                        0 => TrackField::Name,
                        2 => TrackField::Duration,
                        3 => TrackField::Length,
                        13 => TrackField::Stage,
                        _ => return Some(t.trak_pak.tracks[d / 16].to_words()[d % 16]),
                    })
                }
                a if a < lists => t.trak_pak.end,
                a if a < champ => OLD_LISTS[(a - lists) / 4],
                a if a < 0x737FBE => {
                    let d = (a - champ) / 4;
                    t.championship[d / 41].word_at(4 * (d % 41) as u32).unwrap()
                }
                a if a < events => t.championship_end,
                a if a < tail => {
                    let d = (a - events) / 4;
                    let event = &t.events[d / 288];
                    match event.records.get((d % 288) / 41) {
                        Some(r) => r.word_at(4 * (d % 288 % 41) as u32).unwrap(),
                        None => event.end,
                    }
                }
                a if a + 4 <= END => {
                    let at = a - tail;
                    u32::from_le_bytes(t.tail[at..at + 4].try_into().unwrap())
                }
                _ => return None,
            })
        };
        let words = (END - 0x734BFA) / 4 + 2;
        for k in 0..words {
            assert_eq!(t.word_on(Piece::Tracks, k), at(0x734BFA + 4 * k), "{k}");
        }
        // The bytes: the dwords' (little-endian), then the tail's last two, then none.
        let len = END - 0x735576;
        for k in 0..len - 2 {
            let word = t.word_on(Piece::Championship, k / 4).unwrap();
            assert_eq!(
                t.byte_on(Piece::Championship, k),
                Some(word.to_le_bytes()[k % 4])
            );
        }
        for k in [len - 2, len - 1] {
            let tail = k - (0x73B5C2 - 0x735576);
            assert_eq!(t.byte_on(Piece::Championship, k), Some(t.tail[tail]));
        }
        assert_eq!(t.byte_on(Piece::Championship, len), None);
    }
}

#[cfg(test)]
mod image_bytes_tests {
    use super::*;

    fn dump(t: &StageTables) -> Vec<u8> {
        let mut out = Vec::new();
        let mut words = |w: &[u32]| out.extend(w.iter().flat_map(|w| w.to_le_bytes()));
        words(&[t.trak_pak.link, t.trak_pak.pack_id]);
        for chunk in t.trak_pak.name.as_chunks::<4>().0 {
            words(&[u32::from_le_bytes(*chunk)]);
        }
        words(&[t.trak_pak.count]);
        for e in &t.trak_pak.tracks {
            words(&e.to_words());
        }
        words(&[t.trak_pak.end]);
        for r in &t.championship {
            words(&r.to_words());
        }
        words(&[t.championship_end]);
        for e in &t.events {
            for r in &e.records {
                words(&r.to_words());
            }
            words(&[e.end]);
        }
        out.extend(t.tail);
        out
    }

    /// The record's whole bytes, as a checksum: a wrong dword in a table shows here.
    #[test]
    fn the_stage_tables_keep_the_bytes_of_the_image() {
        let bytes = dump(&StageTables::new());
        let hash = rc2k_core::checksum::fnv1a(&bytes);
        assert_eq!(bytes.len(), 27190);
        assert_eq!(hash, 0xaee702843be35d25);
    }
}
