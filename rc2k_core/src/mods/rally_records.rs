//! The records the mods keep apart from the game's own: `var/mods/records.toml`.
//!
//! The game's own record files hold the 36 stages and nothing more, so the best times of a
//! rally a mod adds are kept here, by the rally's content id (`mod:rally`) and the fingerprint
//! it was set with (the race fingerprint of the mod, `fingerprint::race_fingerprint`, mixed with
//! those of the other mods that change play, `play_set`). It covers the files that decide a race's
//! times only (courses, car and scenery models, data tables, course programs), so changing a
//! picture, sound, text or menu keeps the records. A rally whose mod has other such files now
//! starts with fresh records (the old ones are replaced when the new are saved, never read).
//!
//! While mods that change the game's own play are in force (`play_set::PlaySet`), the game's own
//! records (its best times, scores, rally times and record holders) are not touched either: the
//! set's own are kept here, under its mods and their fingerprints, one `[[game]]` for each set
//! (`GameRecords`).
//!
//! A rally whose course a program builds is one drive of the whole course (its menus show one
//! stage, `rally::COURSE_STAGES`), so it keeps one table set, `[rally.route]`, in place of six
//! `[[rally.stage]]`, and with each of the best times the time the drive had at each place the
//! course times.
//!
//! ```toml
//! version = 1
//!
//! [[rally]]
//! id = "tours:grand"
//! fingerprint = "0123456789abcdef"
//!
//! scores = "<bytes>"            # the rally's ten best arcade scores (absent: not kept yet)
//!
//! [[rally.stage]]               # six, in the rally's order (a rally of a mod's own stages has one to
//!                               # six, `rally::stage_count_problem`;
//!                               # one stage is kept as a route)
//! times = ["<bytes>", ...]     # four times ten best times, one per table of times
//! holders = [ ... ]             # the record holders' words (`HOLDER_WORDS` of the stage's record)
//! rally_holders = [ ... ]       # the same words of the stage's row of the rally run whole (absent:
//!                               # none kept yet, the stage's own are shown)
//!
//! [[rally]]
//! id = "tours:joined"           # a rally with a course program: no stages, a route
//! fingerprint = "..."
//!
//! [rally.route]                 # what a stage keeps, once, for the whole course
//! times = ["<bytes>", ...]
//! holders = [ ... ]
//!
//! [[rally.route.drive]]         # a best drive's time at each place the course times
//! set = 2                       # the table of times it is one of (0 .. 3)
//! time = 123456                 # its time in the table (hundredths), to find it there
//! times = [30000, 61000, 123456]
//!
//! [[rally]]
//! id = "tours:all"              # a rally of drives: six stages, each a built course
//! fingerprint = "..."
//!
//! [[rally.stage]]               # six, as for any rally
//! times = ["<bytes>", ...]
//! holders = [ ... ]
//!
//! [[rally.drive]]               # a best drive's time at each place its stage's course times
//! stage = 2                     # the stage (0 .. 5) the drive is of
//! set = 0
//! time = 123456
//! times = [30000, 61000, 123456]
//!
//! [[game]]
//! mods = ["tuning:0123456789abcdef"]   # the mods in force that change play, in order
//! tables = ["<bytes>", ...]     # the best times file's six tables, as the file holds them
//! rally_times = "<bytes>"       # the six championship rallies' best times (`RALLY_TIMES_LEN` bytes)
//! holders = [ ... ]             # every stage record's holder words, table by table
//! ```
//!
//! Every `<bytes>` is text for the bytes the game's own files hold: `z:` and the base 64 of the
//! bytes deflated, `b:` and the base 64 of the bytes as they are (when deflating does not make
//! them shorter). A set of the game's own
//! records is some 260 KB, which as hexadecimal made the file over 500 KB for each set of mods;
//! deflated and in base 64 the tables, which are mostly made-up entries of a few kinds, take a
//! small part of that, and the file stays one text file written in one go.

use super::fingerprint::Fingerprint;
use super::play_set::PlaySet;
use super::rally::{COURSE_STAGES, LEAST_STAGES, STAGES};
use crate::saves::entries::{ENTRY_LEN, PER_LIST, STAGE_LEN, TIME_LEN};
use serde::{Deserialize, Serialize};

/// The file's version; a file of another is not read.
pub const VERSION: u32 = 1;
/// The most places a drive's times are kept for (the most a course times).
pub const MOST_PLACES: usize = crate::programs::limits::MOST_PLACES;
/// The tables of times each stage keeps: the stage page's two (the first group's, the second
/// group's) and the time trial's two, in the order of `src/saves/mod_records.rs`.
pub const SETS: usize = 4;
/// The words of a stage record that hold its two record holders (speeds, names, nations and
/// cars), by their place in the record.
pub const HOLDER_WORDS: [usize; 22] = [
    11, 12, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40,
];

/// One stage's records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageRecords {
    /// Per set, the ten best times as the game's file holds them (`STAGE_LEN` bytes).
    pub times: [Vec<u8>; SETS],
    /// The holders of the stage's own record (`HOLDER_WORDS`): the fastest is the arcade's, the
    /// other the time trial's top speed, as on the game's stage records.
    pub holders: [u32; HOLDER_WORDS.len()],
    /// The holders of the stage's row in the rally run whole (a section of the championship's
    /// kind), which the game keeps apart from the stage's own record; none when none were kept.
    pub rally_holders: Option<[u32; HOLDER_WORDS.len()]>,
}

impl StageRecords {
    /// The holders the stage's row in the rally run whole starts with: those kept for it, else the
    /// stage's own (what a rally that never kept its own shows).
    pub fn run_holders(&self) -> [u32; HOLDER_WORDS.len()] {
        self.rally_holders.unwrap_or(self.holders)
    }
}

/// What a best drive of a course of sections crossed: its stage time at each place the course
/// times (the sections' ends among them), in order; the last is the drive's own time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionDrive {
    /// The stage of the rally (0 .. `STAGES`) the drive is of: always 0 for a rally of one drive.
    pub stage: usize,
    /// The table of times (0 .. `SETS`) the drive is one of.
    pub set: usize,
    /// The drive's time in that table, to find its entry there.
    pub time: u32,
    pub times: Vec<u32>,
}

/// The bytes of a rally's ten best arcade scores, as the game's file holds them.
pub const SCORES_LEN: usize = PER_LIST * ENTRY_LEN;

/// The tables of the best times file the game's records are kept from: its second to fifth and its
/// eighth and ninth (`saves::tables`), in the file's order.
pub const GAME_TABLES: usize = 6;
/// The six championship rallies' best times: twenty entries of `TIME_LEN` bytes each.
pub const RALLY_TIMES_LEN: usize = 6 * 20 * TIME_LEN;

/// The game's own records as a set of mods that change play left them. The sizes of the tables and
/// of the holders are the program's to check (they follow the game's data).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameRecords {
    pub set: PlaySet,
    /// The best times file's tables, as the file holds them.
    pub tables: [Vec<u8>; GAME_TABLES],
    /// The championship rallies' best times as the options file holds them.
    pub rally_times: Vec<u8>,
    /// The holder words (`HOLDER_WORDS`) of every record of the stage tables, in order.
    pub holders: Vec<u32>,
}

/// One rally's records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RallyRecords {
    pub id: String,
    pub fingerprint: Fingerprint,
    /// The records of the rally's stages: `STAGES` of them, or the one of a rally whose course a
    /// program builds (`rally::COURSE_STAGES`).
    pub stages: Vec<StageRecords>,
    /// What the best drives of a course of sections crossed (only a rally with a course program
    /// has any).
    pub drives: Vec<SectionDrive>,
    /// The ten best arcade scores (`SCORES_LEN` bytes); none when the rally was never put in the
    /// arcade's records .
    pub scores: Option<Vec<u8>>,
}

impl RallyRecords {
    /// Whether these are the records of a rally of one drive (`rally::COURSE_STAGES`), kept as a
    /// route.
    pub fn is_route(&self) -> bool {
        self.stages.len() == COURSE_STAGES
    }
}

/// The file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecordsFile {
    pub rallies: Vec<RallyRecords>,
    pub games: Vec<GameRecords>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStage {
    times: Vec<String>,
    holders: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rally_holders: Vec<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDrive {
    #[serde(default, skip_serializing_if = "is_zero")]
    stage: usize,
    set: usize,
    time: u32,
    times: Vec<u32>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRoute {
    times: Vec<String>,
    holders: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rally_holders: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    drive: Vec<RawDrive>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRally {
    id: String,
    fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scores: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stage: Vec<RawStage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    route: Option<RawRoute>,
    /// The best drives of a rally of six stages that are courses a program builds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    drive: Vec<RawDrive>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGame {
    mods: Vec<String>,
    tables: Vec<String>,
    rally_times: String,
    holders: Vec<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    version: u32,
    #[serde(default)]
    rally: Vec<RawRally>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    game: Vec<RawGame>,
}

/// The most bytes a field may inflate to (the game's own tables are 260 KB).
const MOST_BYTES: usize = 1 << 20;

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let word = chunk
            .iter()
            .enumerate()
            .fold(0u32, |w, (k, b)| w | u32::from(*b) << (16 - 8 * k));
        for k in 0..=chunk.len() {
            out.push(char::from(BASE64[(word >> (18 - 6 * k) & 63) as usize]));
        }
    }
    out
}

/// The bytes of base 64 text without padding; none for a character that is not one, or a length
/// no bytes make.
fn unbase64(text: &str) -> Option<Vec<u8>> {
    if text.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 2);
    for chunk in text.as_bytes().chunks(4) {
        let mut word = 0u32;
        for (k, c) in chunk.iter().enumerate() {
            let digit = BASE64.iter().position(|d| d == c)? as u32;
            word |= digit << (18 - 6 * k);
        }
        let bytes = word.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    Some(out)
}

/// The text a field of bytes is written as (see the module's text).
fn pack(bytes: &[u8]) -> String {
    let deflated = miniz_oxide::deflate::compress_to_vec(bytes, 9);
    if deflated.len() < bytes.len() {
        format!("z:{}", base64(&deflated))
    } else {
        format!("b:{}", base64(bytes))
    }
}

/// The bytes a field's text stands for; none when it is not one of the forms.
fn unpack(text: &str) -> Option<Vec<u8>> {
    if let Some(rest) = text.strip_prefix("z:") {
        miniz_oxide::inflate::decompress_to_vec_with_limit(&unbase64(rest)?, MOST_BYTES).ok()
    } else if let Some(rest) = text.strip_prefix("b:") {
        unbase64(rest).filter(|b| b.len() <= MOST_BYTES)
    } else {
        None
    }
}

impl RecordsFile {
    /// The file `text` holds; the reason when it is not a records file of this version.
    pub fn parse(text: &str) -> Result<RecordsFile, String> {
        let raw: Raw = toml::from_str(text).map_err(|e| crate::mods::toml_error::first_line(&e))?;
        if raw.version != VERSION {
            return Err(format!(
                "version {} is not the one this program reads ({VERSION})",
                raw.version
            ));
        }
        let mut rallies: Vec<RallyRecords> = Vec::new();
        for r in raw.rally {
            let bad = |why: &str| format!("the rally {}: {why}", r.id);
            if rallies.iter().any(|o| o.id == r.id) {
                return Err(bad("it is there twice"));
            }
            let fingerprint = u64::from_str_radix(&r.fingerprint, 16)
                .map(Fingerprint)
                .map_err(|_| bad("the fingerprint is not 16 hex digits"))?;
            let stage_records = |times: &[String], holders: &[u32], rally_holders: &[u32]| {
                let times = times
                    .iter()
                    .map(|t| unpack(t).filter(|b| b.len() == STAGE_LEN))
                    .collect::<Option<Vec<_>>>()
                    .and_then(|t| <[Vec<u8>; SETS]>::try_from(t).ok())
                    .ok_or_else(|| bad("a stage's times are not four sets of ten"))?;
                let holders = <[u32; HOLDER_WORDS.len()]>::try_from(holders)
                    .map_err(|_| bad("a stage's record holders are not 22 words"))?;
                let rally_holders = match rally_holders {
                    [] => None,
                    words => Some(
                        <[u32; HOLDER_WORDS.len()]>::try_from(words)
                            .map_err(|_| bad("a stage's rally record holders are not 22 words"))?,
                    ),
                };
                Ok::<_, String>(StageRecords {
                    times,
                    holders,
                    rally_holders,
                })
            };
            let drive_of = |d: &RawDrive, stages: usize| {
                if d.stage >= stages
                    || d.set >= SETS
                    || d.times.is_empty()
                    || d.times.len() > MOST_PLACES
                {
                    return Err(bad(
                        "a drive is not of a stage, a table of times and places",
                    ));
                }
                Ok(SectionDrive {
                    stage: d.stage,
                    set: d.set,
                    time: d.time,
                    times: d.times.clone(),
                })
            };
            let (stages, drives) = match &r.route {
                None => {
                    let stages = r
                        .stage
                        .iter()
                        .map(|s| stage_records(&s.times, &s.holders, &s.rally_holders))
                        .collect::<Result<Vec<_>, _>>()?;
                    if !(LEAST_STAGES..=STAGES).contains(&stages.len()) {
                        return Err(bad(&format!(
                            "it does not have {LEAST_STAGES} to {STAGES} stages"
                        )));
                    }
                    let drives = r
                        .drive
                        .iter()
                        .map(|d| drive_of(d, stages.len()))
                        .collect::<Result<Vec<_>, String>>()?;
                    (stages, drives)
                }
                Some(route) => {
                    if !r.stage.is_empty() || !r.drive.is_empty() {
                        return Err(bad("it has both stages and a route"));
                    }
                    let drives = route
                        .drive
                        .iter()
                        .map(|d| drive_of(d, COURSE_STAGES))
                        .collect::<Result<Vec<_>, String>>()?;
                    (
                        vec![stage_records(
                            &route.times,
                            &route.holders,
                            &route.rally_holders,
                        )?],
                        drives,
                    )
                }
            };
            let scores = match &r.scores {
                None => None,
                Some(text) => Some(
                    unpack(text)
                        .filter(|b| b.len() == SCORES_LEN)
                        .ok_or_else(|| bad("the arcade scores are not ten entries"))?,
                ),
            };
            rallies.push(RallyRecords {
                id: r.id.clone(),
                fingerprint,
                stages,
                drives,
                scores,
            });
        }
        let mut games: Vec<GameRecords> = Vec::new();
        for g in raw.game {
            let set =
                PlaySet::from_names(&g.mods).map_err(|why| format!("a game record: {why}"))?;
            let bad = |why: &str| {
                format!(
                    "the game's records set with {}: {why}",
                    set.to_names().join(", ")
                )
            };
            if set.is_vanilla() {
                return Err(bad("the game's own records are not kept here"));
            }
            if games.iter().any(|o| o.set == set) {
                return Err(bad("they are there twice"));
            }
            let tables = g
                .tables
                .iter()
                .map(|t| unpack(t).filter(|b| !b.is_empty()))
                .collect::<Option<Vec<_>>>()
                .and_then(|t| <[Vec<u8>; GAME_TABLES]>::try_from(t).ok())
                .ok_or_else(|| bad("the tables are not six"))?;
            let rally_times = unpack(&g.rally_times)
                .filter(|b| b.len() == RALLY_TIMES_LEN)
                .ok_or_else(|| bad("the rallies' times are not six tables of twenty"))?;
            games.push(GameRecords {
                set,
                tables,
                rally_times,
                holders: g.holders,
            });
        }
        Ok(RecordsFile { rallies, games })
    }

    /// The file as text.
    pub fn to_text(&self) -> String {
        let raw = Raw {
            version: VERSION,
            rally: self
                .rallies
                .iter()
                .map(|r| {
                    let times = |s: &StageRecords| s.times.iter().map(|t| pack(t)).collect();
                    let rally_holders =
                        |s: &StageRecords| s.rally_holders.map(|w| w.to_vec()).unwrap_or_default();
                    let stage = |s: &StageRecords| RawStage {
                        times: times(s),
                        holders: s.holders.to_vec(),
                        rally_holders: rally_holders(s),
                    };
                    // A rally of one drive keeps its one record as the route.
                    let route = r.is_route().then(|| RawRoute {
                        times: r.stages.first().map(times).unwrap_or_default(),
                        holders: r
                            .stages
                            .first()
                            .map(|s| s.holders.to_vec())
                            .unwrap_or_default(),
                        rally_holders: r.stages.first().map(rally_holders).unwrap_or_default(),
                        drive: r
                            .drives
                            .iter()
                            .map(|d| RawDrive {
                                stage: d.stage,
                                set: d.set,
                                time: d.time,
                                times: d.times.clone(),
                            })
                            .collect(),
                    });
                    RawRally {
                        id: r.id.clone(),
                        fingerprint: format!("{}", r.fingerprint),
                        scores: r.scores.as_deref().map(pack),
                        stage: if route.is_some() {
                            Vec::new()
                        } else {
                            r.stages.iter().map(stage).collect()
                        },
                        drive: if route.is_some() {
                            Vec::new()
                        } else {
                            r.drives
                                .iter()
                                .map(|d| RawDrive {
                                    stage: d.stage,
                                    set: d.set,
                                    time: d.time,
                                    times: d.times.clone(),
                                })
                                .collect()
                        },
                        route,
                    }
                })
                .collect(),
            game: self
                .games
                .iter()
                .map(|g| RawGame {
                    mods: g.set.to_names(),
                    tables: g.tables.iter().map(|t| pack(t)).collect(),
                    rally_times: pack(&g.rally_times),
                    holders: g.holders.clone(),
                })
                .collect(),
        };
        toml::to_string(&raw).expect("plain values serialise")
    }

    /// The records of rally `id` as set with a mod of this race `fingerprint`: none when there are
    /// none or they were set with other files that decide the times.
    pub fn of(&self, id: &str, fingerprint: Fingerprint) -> Option<&RallyRecords> {
        self.rallies
            .iter()
            .find(|r| r.id == id && r.fingerprint == fingerprint)
    }

    /// Whether records of rally `id` are kept but were set with other race files than those of
    /// `fingerprint`: they are replaced, not read, when the new are saved.
    pub fn of_other_race(&self, id: &str, fingerprint: Fingerprint) -> bool {
        self.rallies
            .iter()
            .any(|r| r.id == id && r.fingerprint != fingerprint)
    }

    /// The game's records as `set` left them.
    pub fn game_of(&self, set: &PlaySet) -> Option<&GameRecords> {
        self.games.iter().find(|g| g.set == *set)
    }

    /// `records` kept, in place of those of the same set.
    pub fn put_game(&mut self, records: GameRecords) {
        match self.games.iter_mut().find(|g| g.set == records.set) {
            Some(old) => *old = records,
            None => self.games.push(records),
        }
    }

    /// `records` kept: those of the same rally (whatever their fingerprint) replaced, the
    /// records of other rallies left as they are.
    pub fn put(&mut self, records: RallyRecords) {
        match self.rallies.iter_mut().find(|r| r.id == records.id) {
            Some(old) => *old = records,
            None => self.rallies.push(records),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn records(id: &str, fp: u64, seed: u8) -> RallyRecords {
        let stage = |k: u8| StageRecords {
            times: [
                (0..STAGE_LEN).map(|n| (n as u8) ^ seed ^ k).collect(),
                vec![seed.wrapping_add(k); STAGE_LEN],
                vec![1; STAGE_LEN],
                vec![seed; STAGE_LEN],
            ],
            holders: std::array::from_fn(|n| n as u32 * 7 + u32::from(seed)),
            rally_holders: (k % 2 == 1).then(|| std::array::from_fn(|n| n as u32 + u32::from(k))),
        };
        RallyRecords {
            id: id.to_owned(),
            fingerprint: Fingerprint(fp),
            stages: (0..STAGES).map(|k| stage(k as u8)).collect(),
            drives: Vec::new(),
            scores: Some(vec![seed; SCORES_LEN]),
        }
    }

    /// The records of a rally of one drive: one table set and what the best drives crossed.
    fn route(id: &str, fp: u64, seed: u8) -> RallyRecords {
        let mut records = records(id, fp, seed);
        records.stages.truncate(COURSE_STAGES);
        records.drives = vec![
            SectionDrive {
                stage: 0,
                set: 2,
                time: 123_456,
                times: vec![30_000, 61_000, 123_456],
            },
            SectionDrive {
                stage: 0,
                set: 0,
                time: 130_000,
                times: vec![1, 2, 130_000],
            },
        ];
        records
    }

    #[test]
    fn a_rally_of_one_drive_keeps_its_route_and_the_sections_of_its_best_drives() {
        let mut file = RecordsFile::default();
        file.put(records("a:six", 1, 1));
        file.put(route("a:joined", 2, 2));
        let text = file.to_text();
        assert!(text.contains("[rally.route]") && text.contains("[[rally.route.drive]]"));
        assert_eq!(text.matches("[[rally.stage]]").count(), STAGES);
        let back = RecordsFile::parse(&text).unwrap();
        assert_eq!(back, file);
        let joined = back.of("a:joined", Fingerprint(2)).unwrap();
        assert!(joined.is_route() && !back.of("a:six", Fingerprint(1)).unwrap().is_route());
        assert_eq!(joined.drives[0].times, [30_000, 61_000, 123_456]);
    }

    /// The records of a rally of `count` stages of its own.
    fn short(id: &str, count: usize) -> RallyRecords {
        let mut records = records(id, 5, 5);
        records.stages.truncate(count);
        records
    }

    #[test]
    fn a_rally_of_one_to_six_stages_reads_back() {
        for count in LEAST_STAGES..=STAGES {
            let mut file = RecordsFile::default();
            file.put(short("a:short", count));
            let text = file.to_text();
            assert!(text.starts_with("version = 1"), "{count}");
            assert_eq!(RecordsFile::parse(&text).unwrap(), file, "{count}");
        }
        let none = RecordsFile::parse(
            "version = 1\n[[rally]]\nid = \"a:none\"\nfingerprint = \"0000000000000001\"\n",
        );
        assert!(none.unwrap_err().contains("1 to 6 stages"));
    }

    /// A stage's holders in the rally run whole are kept apart from its own, for a route too; a
    /// file written before they were kept reads with none, and the run then shows the stage's own.
    #[test]
    fn a_stages_rally_holders_are_kept_apart_and_absent_ones_follow_its_own() {
        let mut route = route("a:joined", 2, 2);
        route.stages[0].rally_holders = Some([9; HOLDER_WORDS.len()]);
        let mut file = RecordsFile::default();
        file.put(records("a:six", 1, 1));
        file.put(route);
        let text = file.to_text();
        let back = RecordsFile::parse(&text).unwrap();
        assert_eq!(back, file);
        let six = &back.of("a:six", Fingerprint(1)).unwrap().stages;
        assert_eq!(six[0].rally_holders, None);
        assert_eq!(six[0].run_holders(), six[0].holders);
        assert_eq!(six[1].run_holders(), six[1].rally_holders.unwrap());
        assert_ne!(six[1].run_holders(), six[1].holders);
        let joined = &back.of("a:joined", Fingerprint(2)).unwrap().stages[0];
        assert_eq!(joined.run_holders(), [9; HOLDER_WORDS.len()]);
        // An older file has no `rally_holders`: every stage reads with none.
        let older: String = text
            .lines()
            .filter(|l| !l.starts_with("rally_holders"))
            .map(|l| format!("{l}\n"))
            .collect();
        let back = RecordsFile::parse(&older).unwrap();
        for rally in &back.rallies {
            assert!(rally.stages.iter().all(|s| s.rally_holders.is_none()));
        }
        // Words of another count are refused.
        let short = text.replacen("rally_holders = [", "rally_holders = [1, ", 1);
        assert!(
            RecordsFile::parse(&short)
                .unwrap_err()
                .contains("rally record holders")
        );
    }

    #[test]
    fn a_file_of_another_version_is_refused() {
        let mut file = RecordsFile::default();
        file.put(records("a:one", 1, 1));
        for other in [0, 2, 3] {
            let text = file
                .to_text()
                .replacen("version = 1", &format!("version = {other}"), 1);
            assert!(RecordsFile::parse(&text).is_err(), "{other}");
        }
    }

    #[test]
    fn a_rally_of_six_built_stages_keeps_the_drives_of_each_stage() {
        let mut six = records("a:all", 3, 3);
        six.drives = [(0, 2, 90_000), (4, 3, 95_000), (4, 3, 99_000)]
            .into_iter()
            .map(|(stage, set, time)| SectionDrive {
                stage,
                set,
                time,
                times: vec![time / 2, time],
            })
            .collect();
        let mut file = RecordsFile::default();
        file.put(six.clone());
        let text = file.to_text();
        assert_eq!(text.matches("[[rally.stage]]").count(), STAGES);
        assert_eq!(text.matches("[[rally.drive]]").count(), 3);
        assert!(text.contains("stage = 4") && !text.contains("[rally.route]"));
        let back = RecordsFile::parse(&text).unwrap();
        assert_eq!(back, file);
        assert_eq!(back.of("a:all", Fingerprint(3)).unwrap().drives, six.drives);
        // A drive of a stage past the sixth, or in a route past its one stage, is refused.
        let past = text.replacen("stage = 4", "stage = 6", 1);
        assert!(RecordsFile::parse(&past).unwrap_err().contains("drive"));
        let mut route = RecordsFile::default();
        route.put(self::route("a:joined", 2, 2));
        let wrong = route.to_text().replacen(
            "[[rally.route.drive]]",
            "[[rally.route.drive]]\nstage = 1",
            1,
        );
        assert!(RecordsFile::parse(&wrong).unwrap_err().contains("drive"));
    }

    #[test]
    fn a_damaged_route_is_refused_with_the_reason() {
        let mut file = RecordsFile::default();
        file.put(route("a:joined", 2, 2));
        let good = file.to_text();
        for (bad, wanted) in [
            (good.replacen("set = 2", "set = 4", 1), "drive"),
            (
                good.replacen("times = [30000, 61000, 123456]", "times = []", 1),
                "drive",
            ),
            (
                good.replacen(
                    "[rally.route]",
                    "[[rally.stage]]\ntimes = []\nholders = []\n[rally.route]",
                    1,
                ),
                "both stages and a route",
            ),
        ] {
            let why = RecordsFile::parse(&bad).unwrap_err();
            assert!(why.contains(wanted), "{why}");
        }
    }

    #[test]
    fn the_file_round_trips() {
        let mut file = RecordsFile::default();
        file.put(records("a:one", 0xDEAD_BEEF_0123_4567, 1));
        file.put(records("b:two", 5, 2));
        let text = file.to_text();
        assert_eq!(RecordsFile::parse(&text).unwrap(), file);
        assert_eq!(RecordsFile::parse(&file.to_text()).unwrap().to_text(), text);
    }

    fn game(mods: &[(&str, u64)], seed: u8) -> GameRecords {
        GameRecords {
            set: PlaySet::new(
                mods.iter()
                    .map(|(id, f)| (super::super::id::ModId::new(id).unwrap(), Fingerprint(*f)))
                    .collect(),
            ),
            tables: std::array::from_fn(|k| vec![seed.wrapping_add(k as u8); 12 + k]),
            rally_times: vec![seed; RALLY_TIMES_LEN],
            holders: (0..30).map(|n| n * 3 + u32::from(seed)).collect(),
        }
    }

    #[test]
    fn the_games_records_are_kept_by_their_set_of_mods() {
        let mut file = RecordsFile::default();
        file.put_game(game(&[("tune", 1)], 1));
        file.put_game(game(&[("tune", 1), ("cars", 9)], 2));
        file.put(records("a:one", 3, 3));
        assert_eq!(RecordsFile::parse(&file.to_text()).unwrap(), file);
        let set = game(&[("tune", 1)], 0).set;
        assert_eq!(file.game_of(&set).unwrap().tables[0], vec![1; 12]);
        // The same mods with another fingerprint are another set; saving replaces the same set's.
        let other = game(&[("tune", 2)], 0).set;
        assert!(file.game_of(&other).is_none());
        file.put_game(game(&[("tune", 1)], 7));
        assert_eq!(file.games.len(), 2);
        assert_eq!(file.game_of(&set).unwrap().tables[0], vec![7; 12]);
    }

    #[test]
    fn a_damaged_game_record_is_refused_with_the_reason() {
        let mut file = RecordsFile::default();
        file.put_game(game(&[("tune", 1)], 1));
        let good = file.to_text();
        let cut = good.replacen("tune:0000000000000001", "tune:1", 1);
        assert!(
            RecordsFile::parse(&cut)
                .unwrap_err()
                .contains("fingerprint")
        );
        let none = good.replacen("mods = [\"tune:0000000000000001\"]", "mods = []", 1);
        assert!(
            RecordsFile::parse(&none)
                .unwrap_err()
                .contains("not kept here")
        );
        let twice = format!("{good}\n[[game]]{}", good.split("[[game]]").nth(1).unwrap());
        assert!(RecordsFile::parse(&twice).unwrap_err().contains("twice"));
        let short = good.replacen("rally_times = \"", "rally_times = \"00", 1);
        assert!(RecordsFile::parse(&short).unwrap_err().contains("twenty"));
    }

    #[test]
    fn records_of_a_changed_mod_start_fresh() {
        let mut file = RecordsFile::default();
        file.put(records("a:one", 1, 1));
        assert!(file.of("a:one", Fingerprint(1)).is_some());
        assert!(file.of("a:one", Fingerprint(2)).is_none());
        assert!(file.of("a:two", Fingerprint(1)).is_none());
        // The player's log can tell "set with other race files" from "never kept".
        assert!(file.of_other_race("a:one", Fingerprint(2)));
        assert!(!file.of_other_race("a:one", Fingerprint(1)));
        assert!(!file.of_other_race("a:two", Fingerprint(2)));
        // Saving the new ones replaces the old and keeps the others.
        file.put(records("b:two", 9, 3));
        file.put(records("a:one", 2, 4));
        assert_eq!(file.rallies.len(), 2);
        assert!(file.of("a:one", Fingerprint(2)).is_some());
        assert!(file.of("b:two", Fingerprint(9)).is_some());
    }

    #[test]
    fn a_field_that_inflates_to_far_more_than_a_table_is_refused_without_being_inflated() {
        let mut file = RecordsFile::default();
        file.put(records("a:one", 1, 1));
        let good = file.to_text();
        // Sixty-four megabytes of nothing in a field of a few kilobytes.
        let bomb = miniz_oxide::deflate::compress_to_vec(&vec![0; 64 << 20], 9);
        assert!(bomb.len() < 200_000);
        let field = format!("z:{}", base64(&bomb));
        assert_eq!(unpack(&field), None);
        let at = good.find("scores = \"").unwrap() + "scores = \"".len();
        let end = at + good[at..].find('"').unwrap();
        let hostile = format!("{}{field}{}", &good[..at], &good[end..]);
        let started = std::time::Instant::now();
        let why = RecordsFile::parse(&hostile).unwrap_err();
        assert!(why.len() < 300, "{}", why.len());
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        // Fields that are no field: not base 64, not hexadecimal, cut in a digit.
        for field in ["z:!!!!", "b:A", "z:", "zz", "0", "b:\u{e9}\u{e9}"] {
            let hostile = format!("{}{field}{}", &good[..at], &good[end..]);
            assert!(RecordsFile::parse(&hostile).is_err(), "{field}");
        }
    }

    #[test]
    fn a_damaged_file_is_refused_with_the_reason() {
        let mut file = RecordsFile::default();
        file.put(records("a:one", 1, 1));
        let good = file.to_text();
        assert!(RecordsFile::parse("").is_err());
        assert!(
            RecordsFile::parse("version = 5")
                .unwrap_err()
                .contains("version 5")
        );
        let cut = good.replacen(
            "fingerprint = \"0000000000000001\"",
            "fingerprint = \"zz\"",
            1,
        );
        assert!(
            RecordsFile::parse(&cut)
                .unwrap_err()
                .contains("fingerprint")
        );
        let short = good.replacen("times = [\"", "times = [\"00", 1);
        assert!(
            RecordsFile::parse(&short)
                .unwrap_err()
                .contains("four sets")
        );
        let short = good.replacen("scores = \"", "scores = \"00", 1);
        assert!(
            RecordsFile::parse(&short)
                .unwrap_err()
                .contains("arcade scores")
        );
        let twice = format!("{good}\n{}", good.replacen("version = 1\n", "", 1));
        assert!(RecordsFile::parse(&twice).unwrap_err().contains("twice"));
    }

    #[test]
    fn base_64_round_trips_every_length() {
        for len in 0..40usize {
            let bytes: Vec<u8> = (0..len).map(|n| (n * 37 + 11) as u8).collect();
            assert_eq!(
                unbase64(&base64(&bytes)).as_deref(),
                Some(&bytes[..]),
                "{len}"
            );
        }
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE");
        assert!(unbase64("T").is_none() && unbase64("TW!u").is_none());
    }

    #[test]
    fn a_field_is_deflated_when_that_is_shorter_and_read_back_either_way() {
        let big: Vec<u8> = (0..4000usize).map(|n| (n / 40) as u8).collect();
        let text = pack(&big);
        assert!(
            text.starts_with("z:") && text.len() < big.len() / 4,
            "{}",
            text.len()
        );
        assert_eq!(unpack(&text), Some(big));
        // Bytes that deflate does not shrink are kept as they are.
        let noise: Vec<u8> = (0..64u32)
            .map(|n| n.wrapping_mul(2_654_435_761) as u8)
            .collect();
        let text = pack(&noise);
        assert!(text.starts_with("b:"), "{text}");
        assert_eq!(unpack(&text), Some(noise));
        assert_eq!(unpack("00ff10"), None);
        assert_eq!(unpack("z:!!"), None);
        assert_eq!(unpack("zz"), None);
    }

    #[test]
    fn the_games_records_of_a_set_take_a_small_part_of_their_hexadecimal() {
        let mut file = RecordsFile::default();
        let mut records = game(&[("tune", 1)], 1);
        records.tables =
            std::array::from_fn(|k| (0..40_000usize).map(|n| ((n / 50 + k) % 7) as u8).collect());
        file.put_game(records);
        let text = file.to_text();
        assert!(text.len() < 240_000 / 8, "{}", text.len());
        assert_eq!(RecordsFile::parse(&text).unwrap(), file);
    }
}
