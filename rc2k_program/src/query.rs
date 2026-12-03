//! The `query` import: read-only snapshots of what the game has (content, the player's progress).
//!
//! A query names a topic, the newest version of its records the caller understands, and a few
//! arguments (ids, small numbers). The answer is a block of records, one per item, each starting
//! with its own version: the game answers the highest version it has that is not above the one
//! asked for, and a newer version of a record only appends fields.

use crate::action::{Mode, StageRef};
use crate::block::Fields;
use crate::event::Class;
use crate::tags::query as tag;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// A topic. The codes are part of the API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Topic {
    /// The rallies of the game and of the mods, one list, in the order the menus show them.
    Rallies = 1,
    Stages = 2,
    Cars = 3,
    /// The modes and what a start may set in each.
    Modes = 4,
    /// The mod's own settings and the game's gameplay options a start may name.
    Settings = 5,
    /// Where the menus are now.
    MenuState = 6,
    /// What the player has done in each rally and mode.
    ProgressRallies = 7,
    /// The best times.
    ProgressRecords = 8,
    /// The standings of the championship now.
    ProgressChampionship = 9,
    Profile = 10,
    Stats = 11,
}

/// Which handlers may ask a topic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    /// Presentation and play handlers: a function of the mod set and the settings, which a replay
    /// already holds.
    Static,
    /// Presentation handlers only.
    PresentationOnly,
}

impl Topic {
    pub const ALL: [Topic; 11] = [
        Topic::Rallies,
        Topic::Stages,
        Topic::Cars,
        Topic::Modes,
        Topic::Settings,
        Topic::MenuState,
        Topic::ProgressRallies,
        Topic::ProgressRecords,
        Topic::ProgressChampionship,
        Topic::Profile,
        Topic::Stats,
    ];

    pub const fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(code: u32) -> Option<Topic> {
        Self::ALL.into_iter().find(|t| t.code() == code)
    }

    pub const fn availability(self) -> Availability {
        match self {
            Topic::Rallies | Topic::Stages | Topic::Cars | Topic::Modes | Topic::Settings => {
                Availability::Static
            }
            _ => Availability::PresentationOnly,
        }
    }

    /// Whether a handler of `class` may ask the topic.
    pub const fn allowed_in(self, class: Class) -> bool {
        match (self.availability(), class) {
            (Availability::Static, _) => true,
            (Availability::PresentationOnly, Class::Presentation) => true,
            (Availability::PresentationOnly, Class::Play) => false,
        }
    }

    /// The tag of the topic's answer records.
    pub const fn answer_tag(self) -> u16 {
        match self {
            Topic::Rallies => tag::ANSWER_RALLY,
            Topic::Stages => tag::ANSWER_STAGE,
            Topic::Cars => tag::ANSWER_CAR,
            Topic::Modes => tag::ANSWER_MODE,
            Topic::Settings => tag::ANSWER_SETTING,
            Topic::MenuState => tag::ANSWER_MENU_STATE,
            Topic::ProgressRallies => tag::ANSWER_RALLY_PROGRESS,
            Topic::ProgressRecords => tag::ANSWER_RECORD,
            Topic::ProgressChampionship => tag::ANSWER_STANDING,
            Topic::Profile => tag::ANSWER_PROFILE,
            Topic::Stats => tag::ANSWER_STATS,
        }
    }

    /// The newest version of the topic's records.
    pub const fn latest_version(self) -> u16 {
        1
    }
}

/// A query's arguments: ids and small numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueryArgs {
    pub ids: Vec<String>,
    pub ints: Vec<i64>,
}

impl QueryArgs {
    pub fn write(&self, out: &mut Out) {
        out.count(self.ids.len());
        for id in &self.ids {
            out.text(id);
        }
        out.count(self.ints.len());
        for int in &self.ints {
            out.i64(*int);
        }
    }

    pub fn read(f: &mut Fields<'_>) -> Option<QueryArgs> {
        let n = usize::from(f.u16()?);
        let mut ids = Vec::new();
        for _ in 0..n {
            ids.push(String::from(f.text()?));
        }
        let n = usize::from(f.u16()?);
        let mut ints = Vec::new();
        for _ in 0..n {
            ints.push(f.i64()?);
        }
        Some(QueryArgs { ids, ints })
    }
}

/// A rally.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RallyRecord {
    /// `game:3` or `modid:name`.
    pub id: String,
    pub name: String,
    pub stages: Vec<StageRef>,
    /// Surface and class tags.
    pub tags: Vec<String>,
    pub records_key: String,
    /// `game`, or the mod's id.
    pub source: String,
    /// The modes it may be played in, as a mask of `Mode::bit`.
    pub playable_in: u32,
}

/// A stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageRecord {
    pub place: u32,
    pub name: String,
    pub length_m: u32,
    pub country: String,
    /// The map's picture, by its game path.
    pub map_picture: String,
    pub forwards: bool,
    pub backwards: bool,
}

/// A car's public figures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarRecord {
    pub id: String,
    pub name: String,
    pub class: String,
    /// 0 two driven wheels (the front, in every such car of the game), 1 any other drive, 2 all
    /// four wheels.
    pub drive: u8,
    pub image: String,
    pub power_hp: u32,
    pub mass_kg: u32,
}

/// A mode and what a start in it may set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeRecord {
    pub mode: Mode,
    pub name: String,
    /// The places that offer it (`Place` codes).
    pub places: Vec<u32>,
    /// The bounds of a modifier, in thousandths.
    pub modifier_min: u16,
    pub modifier_max: u16,
    pub max_players: u8,
    pub max_opponents: u8,
    pub allows_stage_lists: bool,
}

/// A setting's value as the player set it now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingRecord {
    /// Whether it is the mod's own (else one of the game's gameplay options).
    pub own: bool,
    pub name: String,
    /// `course_builder::SETTING_*`.
    pub kind: u8,
    pub value: i64,
}

/// Where the menus are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuState {
    /// The page open now (0 for a game page).
    pub page: u32,
    /// The key of the entry the player is on, empty for none.
    pub entry: String,
    pub players: u8,
    /// The cars chosen so far.
    pub cars: Vec<String>,
}

/// What a player has done in a rally in a mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RallyProgress {
    pub rally: String,
    pub mode: Mode,
    pub finished: bool,
    /// 0 for none.
    pub best_position: u8,
    pub points: u32,
    pub best_time_ms: u32,
    pub count: u32,
}

/// A best time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordRecord {
    /// The stage's or the rally's id.
    pub scope: String,
    pub class: String,
    pub car: String,
    pub time_ms: u32,
    /// Whether it is the mod's own (else the game's).
    pub own: bool,
}

/// A row of the standings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub driver: String,
    pub points: u32,
    pub position: u8,
}

/// The player's profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileRecord {
    pub id: u32,
    pub name: String,
    pub play_count: u32,
    pub unlocked_cars: Vec<String>,
    pub unlocked_stages: Vec<u32>,
}

/// Totals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stats {
    pub races: u32,
    pub wins: u32,
    pub distance_m: u64,
    pub time_ms: u64,
}

fn write_texts(out: &mut Out, texts: &[String]) {
    out.count(texts.len());
    for t in texts {
        out.text(t);
    }
}

fn read_texts(f: &mut Fields<'_>) -> Option<Vec<String>> {
    let n = usize::from(f.u16()?);
    let mut texts = Vec::new();
    for _ in 0..n {
        texts.push(String::from(f.text()?));
    }
    Some(texts)
}

impl RallyRecord {
    pub fn write(&self, out: &mut Out) {
        out.text(&self.id).text(&self.name).count(self.stages.len());
        for stage in &self.stages {
            stage.write(out);
        }
        write_texts(out, &self.tags);
        out.text(&self.records_key)
            .text(&self.source)
            .u32(self.playable_in);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<RallyRecord> {
        let id = String::from(f.text()?);
        let name = String::from(f.text()?);
        let n = usize::from(f.u16()?);
        let mut stages = Vec::new();
        for _ in 0..n {
            stages.push(StageRef::read(f)?);
        }
        Some(RallyRecord {
            id,
            name,
            stages,
            tags: read_texts(f)?,
            records_key: String::from(f.text()?),
            source: String::from(f.text()?),
            playable_in: f.u32()?,
        })
    }
}

impl StageRecord {
    pub fn write(&self, out: &mut Out) {
        out.u32(self.place)
            .text(&self.name)
            .u32(self.length_m)
            .text(&self.country)
            .text(&self.map_picture)
            .bool(self.forwards)
            .bool(self.backwards);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<StageRecord> {
        Some(StageRecord {
            place: f.u32()?,
            name: String::from(f.text()?),
            length_m: f.u32()?,
            country: String::from(f.text()?),
            map_picture: String::from(f.text()?),
            forwards: f.bool()?,
            backwards: f.bool()?,
        })
    }
}

impl CarRecord {
    pub fn write(&self, out: &mut Out) {
        out.text(&self.id)
            .text(&self.name)
            .text(&self.class)
            .u8(self.drive)
            .text(&self.image)
            .u32(self.power_hp)
            .u32(self.mass_kg);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<CarRecord> {
        Some(CarRecord {
            id: String::from(f.text()?),
            name: String::from(f.text()?),
            class: String::from(f.text()?),
            drive: f.u8()?,
            image: String::from(f.text()?),
            power_hp: f.u32()?,
            mass_kg: f.u32()?,
        })
    }
}

impl ModeRecord {
    pub fn write(&self, out: &mut Out) {
        out.u32(self.mode.code())
            .text(&self.name)
            .count(self.places.len());
        for place in &self.places {
            out.u32(*place);
        }
        out.u16(self.modifier_min)
            .u16(self.modifier_max)
            .u8(self.max_players)
            .u8(self.max_opponents)
            .bool(self.allows_stage_lists);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<ModeRecord> {
        let mode = Mode::from_code(f.u32()?)?;
        let name = String::from(f.text()?);
        let n = usize::from(f.u16()?);
        let mut places = Vec::new();
        for _ in 0..n {
            places.push(f.u32()?);
        }
        Some(ModeRecord {
            mode,
            name,
            places,
            modifier_min: f.u16()?,
            modifier_max: f.u16()?,
            max_players: f.u8()?,
            max_opponents: f.u8()?,
            allows_stage_lists: f.bool()?,
        })
    }
}

impl SettingRecord {
    pub fn write(&self, out: &mut Out) {
        out.bool(self.own)
            .text(&self.name)
            .u8(self.kind)
            .i64(self.value);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<SettingRecord> {
        Some(SettingRecord {
            own: f.bool()?,
            name: String::from(f.text()?),
            kind: f.u8()?,
            value: f.i64()?,
        })
    }
}

impl MenuState {
    pub fn write(&self, out: &mut Out) {
        out.u32(self.page).text(&self.entry).u8(self.players);
        write_texts(out, &self.cars);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<MenuState> {
        Some(MenuState {
            page: f.u32()?,
            entry: String::from(f.text()?),
            players: f.u8()?,
            cars: read_texts(f)?,
        })
    }
}

impl RallyProgress {
    pub fn write(&self, out: &mut Out) {
        out.text(&self.rally)
            .u32(self.mode.code())
            .bool(self.finished)
            .u8(self.best_position)
            .u32(self.points)
            .u32(self.best_time_ms)
            .u32(self.count);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<RallyProgress> {
        Some(RallyProgress {
            rally: String::from(f.text()?),
            mode: Mode::from_code(f.u32()?)?,
            finished: f.bool()?,
            best_position: f.u8()?,
            points: f.u32()?,
            best_time_ms: f.u32()?,
            count: f.u32()?,
        })
    }
}

impl RecordRecord {
    pub fn write(&self, out: &mut Out) {
        out.text(&self.scope)
            .text(&self.class)
            .text(&self.car)
            .u32(self.time_ms)
            .bool(self.own);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<RecordRecord> {
        Some(RecordRecord {
            scope: String::from(f.text()?),
            class: String::from(f.text()?),
            car: String::from(f.text()?),
            time_ms: f.u32()?,
            own: f.bool()?,
        })
    }
}

impl Standing {
    pub fn write(&self, out: &mut Out) {
        out.text(&self.driver).u32(self.points).u8(self.position);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<Standing> {
        Some(Standing {
            driver: String::from(f.text()?),
            points: f.u32()?,
            position: f.u8()?,
        })
    }
}

impl ProfileRecord {
    pub fn write(&self, out: &mut Out) {
        out.u32(self.id).text(&self.name).u32(self.play_count);
        write_texts(out, &self.unlocked_cars);
        out.count(self.unlocked_stages.len());
        for stage in &self.unlocked_stages {
            out.u32(*stage);
        }
    }

    pub fn read(f: &mut Fields<'_>) -> Option<ProfileRecord> {
        let id = f.u32()?;
        let name = String::from(f.text()?);
        let play_count = f.u32()?;
        let unlocked_cars = read_texts(f)?;
        let n = usize::from(f.u16()?);
        let mut unlocked_stages = Vec::new();
        for _ in 0..n {
            unlocked_stages.push(f.u32()?);
        }
        Some(ProfileRecord {
            id,
            name,
            play_count,
            unlocked_cars,
            unlocked_stages,
        })
    }
}

impl Stats {
    pub fn write(&self, out: &mut Out) {
        out.u32(self.races)
            .u32(self.wins)
            .u64(self.distance_m)
            .u64(self.time_ms);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<Stats> {
        Some(Stats {
            races: f.u32()?,
            wins: f.u32()?,
            distance_m: f.u64()?,
            time_ms: f.u64()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Rec;
    use alloc::vec;

    /// Writes with `write`, reads with `read`, and checks the round trip, that every cut is refused
    /// and that a newer version may carry more.
    fn check<T: PartialEq + core::fmt::Debug>(
        value: T,
        write: impl Fn(&T, &mut Out),
        read: impl Fn(&mut Fields<'_>) -> Option<T>,
    ) {
        let mut out = Out::new(1);
        write(&value, &mut out);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        assert_eq!(read(&mut rec.fields), Some(value));
        assert!(rec.ends(1));
        for cut in 2..bytes.len() {
            assert_eq!(
                read(&mut Rec::open(&bytes[..cut]).unwrap().fields),
                None,
                "cut at {cut} of {}",
                bytes.len()
            );
        }
        let mut longer = bytes.clone();
        longer[0] = 2;
        longer.push(0xAB);
        let mut rec = Rec::open(&longer).unwrap();
        assert!(read(&mut rec.fields).is_some());
        assert!(rec.ends(1), "a newer version may append");
    }

    #[test]
    fn topics_have_codes_tags_and_classes() {
        for (n, t) in Topic::ALL.into_iter().enumerate() {
            assert_eq!(Topic::from_code(t.code()), Some(t));
            for u in &Topic::ALL[..n] {
                assert_ne!(u.answer_tag(), t.answer_tag());
            }
            assert!(t.allowed_in(Class::Presentation));
            assert_eq!(
                t.allowed_in(Class::Play),
                t.availability() == Availability::Static
            );
            assert_eq!(t.latest_version(), 1);
        }
        assert_eq!(Topic::from_code(0), None);
        assert!(!Topic::MenuState.allowed_in(Class::Play));
        assert!(!Topic::ProgressRallies.allowed_in(Class::Play));
        assert!(Topic::Rallies.allowed_in(Class::Play));
    }

    #[test]
    fn query_args_round_trip() {
        check(
            QueryArgs {
                ids: vec!["game:3".into(), "x:y".into()],
                ints: vec![-1, 5],
            },
            QueryArgs::write,
            QueryArgs::read,
        );
    }

    #[test]
    fn content_records_round_trip() {
        check(
            RallyRecord {
                id: "game:3".into(),
                name: "Wales".into(),
                stages: vec![
                    StageRef {
                        place: 1,
                        backwards: false,
                    },
                    StageRef {
                        place: 2,
                        backwards: true,
                    },
                ],
                tags: vec!["gravel".into()],
                records_key: "game/3".into(),
                source: "game".into(),
                playable_in: Mode::SingleRally.bit() | Mode::Arcade.bit(),
            },
            RallyRecord::write,
            RallyRecord::read,
        );
        check(
            StageRecord {
                place: 4,
                name: "Stage".into(),
                length_m: 5000,
                country: "Wales".into(),
                map_picture: "maps\\w1.pcx".into(),
                forwards: true,
                backwards: false,
            },
            StageRecord::write,
            StageRecord::read,
        );
        check(
            CarRecord {
                id: "game:1".into(),
                name: "Car".into(),
                class: "A".into(),
                drive: 2,
                image: "cars\\1.pcx".into(),
                power_hp: 300,
                mass_kg: 1230,
            },
            CarRecord::write,
            CarRecord::read,
        );
        check(
            ModeRecord {
                mode: Mode::TimeTrial,
                name: "Time trial".into(),
                places: vec![1, 3],
                modifier_min: 500,
                modifier_max: 2000,
                max_players: 4,
                max_opponents: 7,
                allows_stage_lists: true,
            },
            ModeRecord::write,
            ModeRecord::read,
        );
        check(
            SettingRecord {
                own: true,
                name: "tyres".into(),
                kind: 2,
                value: 1,
            },
            SettingRecord::write,
            SettingRecord::read,
        );
        check(
            MenuState {
                page: 3,
                entry: "joined:a".into(),
                players: 2,
                cars: vec!["game:1".into()],
            },
            MenuState::write,
            MenuState::read,
        );
    }

    #[test]
    fn progress_records_round_trip() {
        check(
            RallyProgress {
                rally: "game:2".into(),
                mode: Mode::Arcade,
                finished: true,
                best_position: 1,
                points: 40,
                best_time_ms: 3_600_000,
                count: 3,
            },
            RallyProgress::write,
            RallyProgress::read,
        );
        check(
            RecordRecord {
                scope: "game:2".into(),
                class: "A".into(),
                car: "game:1".into(),
                time_ms: 99,
                own: false,
            },
            RecordRecord::write,
            RecordRecord::read,
        );
        check(
            Standing {
                driver: "A. Driver".into(),
                points: 12,
                position: 2,
            },
            Standing::write,
            Standing::read,
        );
        check(
            ProfileRecord {
                id: 1,
                name: "Name".into(),
                play_count: 9,
                unlocked_cars: vec!["game:5".into()],
                unlocked_stages: vec![1, 2, 3],
            },
            ProfileRecord::write,
            ProfileRecord::read,
        );
        check(
            Stats {
                races: 5,
                wins: 1,
                distance_m: 1 << 40,
                time_ms: 1 << 41,
            },
            Stats::write,
            Stats::read,
        );
    }
}
