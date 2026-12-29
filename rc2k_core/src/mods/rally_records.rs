//! The records the mods keep apart from the game's own: `var/mods/records.toml`.
//!
//! The game's own record files hold the 36 stages and nothing more, so the best times of a
//! rally a mod adds are kept here, by the rally's content id (`mod:rally`) and, in it, each stage's
//! by the key it was set with (`record_keys`): a hash of the files and rules that decide a time on
//! that stage. So changing a picture, sound, text or menu keeps the records, and so does a new version
//! of the mod for every stage it leaves as it was, wherever the rally now lists it. A stage whose
//! course or rules changed starts with fresh records, and those a player had set on it are put aside
//! (`[[rally.old]]`): a version, a setting or a set of mods with which its key is the old one again
//! has them back. The arcade scores have a key of their own, of all the stages and the level's rules.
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
//! fingerprint = "0123456789abcdef"   # of the whole rally: what the records of a file without
//!                               # the stages' own were kept under
//! scores_fingerprint = "..."    # the arcade scores' key
//! scores = "<bytes>"            # the rally's ten best arcade scores (absent: not kept yet)
//!
//! [[rally.stage]]               # six, in the rally's order (a rally of a mod's own stages has one to
//!                               # six, `rally::stage_count_problem`;
//!                               # one stage is kept as a route)
//! fingerprint = "..."           # the stage's key (absent in an old file: one made of the whole
//!                               # rally's and the stage's place)
//! times = ["<bytes>", ...]     # four times ten best times, one per table of times
//! holders = [ ... ]             # the record holders' words (`HOLDER_WORDS` of the stage's record)
//! rally_holders = [ ... ]       # the same words of the stage's row of the rally run whole (absent:
//!                               # none kept yet, the stage's own are shown)
//!
//! [[rally.old]]                 # a stage's records under a key it no longer has, newest first,
//! fingerprint = "..."           # `MOST_OLD_STAGES` at most, each with a player's time in it
//! times = ["<bytes>", ...]
//! holders = [ ... ]             # (`rally_holders` and `[[rally.old.drive]]` as a route's)
//!
//! [[rally.old_scores]]          # the same for the arcade scores, `MOST_OLD_SCORES` at most
//! fingerprint = "..."
//! scores = "<bytes>"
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
use super::record_keys::{RecordKeys, stage_of_whole};
use crate::saves::entries::{ENTRY_LEN, Entry, PER_LIST, STAGE_LEN, TIME_LEN};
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

/// The most stages' records kept of a rally under keys its stages no longer have (six of six stages).
pub const MOST_OLD_STAGES: usize = 36;
/// The most arcade scores kept of a rally under keys it no longer has.
pub const MOST_OLD_SCORES: usize = 6;

/// One stage's records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageRecords {
    /// What they were set with (`RecordKeys::stages`).
    pub key: Fingerprint,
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

    /// Whether one of the best times is a player's, not a made-up one.
    fn has_a_players_time(&self) -> bool {
        self.times.iter().any(|ten| has_a_player(ten, TIME_LEN))
    }
}

/// Whether one of the entries of `list`, each `len` bytes, is a player's.
fn has_a_player(list: &[u8], len: usize) -> bool {
    list.chunks_exact(len)
        .any(|entry| Entry::read(entry).player != 0)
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

/// A stage's records put aside: its key is one no stage of the rally has now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldStage {
    pub records: StageRecords,
    /// The drives of the stage (their `stage` is 0).
    pub drives: Vec<SectionDrive>,
}

/// Arcade scores with the key they were set with (`RecordKeys::scores`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scores {
    pub key: Fingerprint,
    /// The ten best (`SCORES_LEN` bytes).
    pub ten: Vec<u8>,
}

/// The records a file has for a rally as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// For each stage, its records; none for a stage that has none under its key.
    pub stages: Vec<Option<StageRecords>>,
    /// The drives of those stages.
    pub drives: Vec<SectionDrive>,
    pub scores: Option<Vec<u8>>,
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
    /// The whole rally's key (`RecordKeys::rally`).
    pub fingerprint: Fingerprint,
    /// The records of the rally's stages: `STAGES` of them, or the one of a rally whose course a
    /// program builds (`rally::COURSE_STAGES`).
    pub stages: Vec<StageRecords>,
    /// What the best drives of a course of sections crossed (only a rally with a course program
    /// has any).
    pub drives: Vec<SectionDrive>,
    /// The arcade scores; none when the rally was never put in the arcade's records.
    pub scores: Option<Scores>,
    /// The records of stages under keys the rally's stages no longer have, newest first.
    pub old: Vec<OldStage>,
    /// The arcade scores under other keys, newest first.
    pub old_scores: Vec<Scores>,
}

impl RallyRecords {
    /// Whether these are the records of a rally of one drive (`rally::COURSE_STAGES`), kept as a
    /// route.
    pub fn is_route(&self) -> bool {
        self.stages.len() == COURSE_STAGES
    }

    /// Every stage's records there are, those of the stages now first.
    fn every_stage(&self) -> Vec<OldStage> {
        let now = self.stages.iter().enumerate().map(|(n, records)| OldStage {
            records: records.clone(),
            drives: drives_moved(&self.drives, n, 0),
        });
        now.chain(self.old.iter().cloned()).collect()
    }

    /// Every arcade scores there are, those in use first.
    fn every_scores(&self) -> impl Iterator<Item = &Scores> {
        self.scores.iter().chain(&self.old_scores)
    }
}

/// The drives of `drives` that are of the stage `from`, as drives of the stage `to`.
fn drives_moved(drives: &[SectionDrive], from: usize, to: usize) -> Vec<SectionDrive> {
    drives
        .iter()
        .filter(|d| d.stage == from)
        .map(|d| SectionDrive {
            stage: to,
            ..d.clone()
        })
        .collect()
}

/// Which of the records with the keys `there` each stage of `keys` has: the first with its key that
/// no stage before it took (a rally may list a stage twice), else those kept by the whole rally's.
fn picked(there: &[Fingerprint], keys: &RecordKeys) -> Vec<Option<usize>> {
    let mut taken = vec![false; there.len()];
    keys.stages
        .iter()
        .enumerate()
        .map(|(n, key)| {
            let mut free = |key: Fingerprint| {
                let at = (0..there.len()).find(|&at| !taken[at] && there[at] == key)?;
                taken[at] = true;
                Some(at)
            };
            free(*key).or_else(|| free(stage_of_whole(keys.rally, n)))
        })
        .collect()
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fingerprint: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fingerprint: Option<String>,
    times: Vec<String>,
    holders: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rally_holders: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    drive: Vec<RawDrive>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawScores {
    fingerprint: String,
    scores: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRally {
    id: String,
    fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scores_fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scores: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stage: Vec<RawStage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    route: Option<RawRoute>,
    /// The best drives of a rally of six stages that are courses a program builds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    drive: Vec<RawDrive>,
    /// Records put aside, each as a route's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    old: Vec<RawRoute>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    old_scores: Vec<RawScores>,
}

impl RawDrive {
    fn of(d: &SectionDrive) -> RawDrive {
        RawDrive {
            stage: d.stage,
            set: d.set,
            time: d.time,
            times: d.times.clone(),
        }
    }
}

/// The words of a stage's row in the rally run whole; empty when none were kept.
fn raw_rally_holders(s: &StageRecords) -> Vec<u32> {
    s.rally_holders.map(|w| w.to_vec()).unwrap_or_default()
}

impl RawStage {
    fn of(s: &StageRecords) -> RawStage {
        RawStage {
            fingerprint: Some(s.key.to_string()),
            times: s.times.iter().map(|t| pack(t)).collect(),
            holders: s.holders.to_vec(),
            rally_holders: raw_rally_holders(s),
        }
    }
}

impl RawRoute {
    fn of(s: &StageRecords, drives: &[SectionDrive]) -> RawRoute {
        RawRoute {
            fingerprint: Some(s.key.to_string()),
            times: s.times.iter().map(|t| pack(t)).collect(),
            holders: s.holders.to_vec(),
            rally_holders: raw_rally_holders(s),
            drive: drives.iter().map(RawDrive::of).collect(),
        }
    }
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
            let print = |text: &str| {
                u64::from_str_radix(text, 16)
                    .map(Fingerprint)
                    .map_err(|_| bad("the fingerprint is not 16 hex digits"))
            };
            let fingerprint = print(&r.fingerprint)?;
            // A file from before the stages had their own keys has them by the rally's.
            let key_of = |own: &Option<String>, n: usize| match own {
                Some(text) => print(text),
                None => Ok(stage_of_whole(fingerprint, n)),
            };
            let ten_scores = |text: &str| {
                unpack(text)
                    .filter(|b| b.len() == SCORES_LEN)
                    .ok_or_else(|| bad("the arcade scores are not ten entries"))
            };
            let stage_records =
                |key: Fingerprint, times: &[String], holders: &[u32], rally_holders: &[u32]| {
                    let times = times
                        .iter()
                        .map(|t| unpack(t).filter(|b| b.len() == STAGE_LEN))
                        .collect::<Option<Vec<_>>>()
                        .and_then(|t| <[Vec<u8>; SETS]>::try_from(t).ok())
                        .ok_or_else(|| bad("a stage's times are not four sets of ten"))?;
                    let holders = <[u32; HOLDER_WORDS.len()]>::try_from(holders)
                        .map_err(|_| bad("a stage's record holders are not 22 words"))?;
                    let rally_holders =
                        match rally_holders {
                            [] => None,
                            words => Some(<[u32; HOLDER_WORDS.len()]>::try_from(words).map_err(
                                |_| bad("a stage's rally record holders are not 22 words"),
                            )?),
                        };
                    Ok::<_, String>(StageRecords {
                        key,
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
            // What a route holds, a stage's records put aside too.
            let of_route = |key: Fingerprint, route: &RawRoute| {
                let drives = route
                    .drive
                    .iter()
                    .map(|d| drive_of(d, COURSE_STAGES))
                    .collect::<Result<Vec<_>, String>>()?;
                let records =
                    stage_records(key, &route.times, &route.holders, &route.rally_holders)?;
                Ok::<_, String>(OldStage { records, drives })
            };
            let (stages, drives) = match &r.route {
                None => {
                    let stages = r
                        .stage
                        .iter()
                        .enumerate()
                        .map(|(n, s)| {
                            let key = key_of(&s.fingerprint, n)?;
                            stage_records(key, &s.times, &s.holders, &s.rally_holders)
                        })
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
                    let one = of_route(key_of(&route.fingerprint, 0)?, route)?;
                    (vec![one.records], one.drives)
                }
            };
            let scores = match &r.scores {
                None => None,
                Some(text) => Some(Scores {
                    key: match &r.scores_fingerprint {
                        Some(own) => print(own)?,
                        None => fingerprint,
                    },
                    ten: ten_scores(text)?,
                }),
            };
            let old = r
                .old
                .iter()
                .map(|o| {
                    let key = o.fingerprint.as_deref().ok_or_else(|| {
                        bad("records put aside do not say what they were set with")
                    })?;
                    of_route(print(key)?, o)
                })
                .collect::<Result<Vec<_>, String>>()?;
            let old_scores = r
                .old_scores
                .iter()
                .map(|o| {
                    Ok(Scores {
                        key: print(&o.fingerprint)?,
                        ten: ten_scores(&o.scores)?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            rallies.push(RallyRecords {
                id: r.id.clone(),
                fingerprint,
                stages,
                drives,
                scores,
                old,
                old_scores,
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
                    // A rally of one drive keeps its one record as the route.
                    let route = r
                        .stages
                        .first()
                        .filter(|_| r.is_route())
                        .map(|s| RawRoute::of(s, &r.drives));
                    let (stage, drive) = if route.is_some() {
                        (Vec::new(), Vec::new())
                    } else {
                        (
                            r.stages.iter().map(RawStage::of).collect(),
                            r.drives.iter().map(RawDrive::of).collect(),
                        )
                    };
                    RawRally {
                        id: r.id.clone(),
                        fingerprint: r.fingerprint.to_string(),
                        scores_fingerprint: r.scores.as_ref().map(|s| s.key.to_string()),
                        scores: r.scores.as_ref().map(|s| pack(&s.ten)),
                        stage,
                        route,
                        drive,
                        old: r
                            .old
                            .iter()
                            .map(|o| RawRoute::of(&o.records, &o.drives))
                            .collect(),
                        old_scores: r
                            .old_scores
                            .iter()
                            .map(|s| RawScores {
                                fingerprint: s.key.to_string(),
                                scores: pack(&s.ten),
                            })
                            .collect(),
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

    /// The records there are for rally `id` as it is now, each stage's by its key; none when the file
    /// has nothing of the rally at all.
    pub fn kept(&self, id: &str, keys: &RecordKeys) -> Option<Kept> {
        let rally = self.rallies.iter().find(|r| r.id == id)?;
        let there = rally.every_stage();
        let picked = picked(&stage_keys(&there), keys);
        let mut drives = Vec::new();
        for (n, at) in picked.iter().enumerate() {
            if let Some(at) = *at {
                drives.extend(drives_moved(&there[at].drives, 0, n));
            }
        }
        Some(Kept {
            stages: picked
                .into_iter()
                .map(|at| at.map(|at| there[at].records.clone()))
                .collect(),
            drives,
            scores: [keys.scores, keys.rally]
                .into_iter()
                .find_map(|key| rally.every_scores().find(|s| s.key == key))
                .map(|s| s.ten.clone()),
        })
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

    /// `records` kept as those of their rally now. What the file had of the same stages (`kept`) is
    /// replaced; what it had under other keys and a player set is put aside with them. The records
    /// of other rallies are left as they are.
    pub fn put(&mut self, mut records: RallyRecords) {
        let Some(before) = self.rallies.iter_mut().find(|r| r.id == records.id) else {
            self.rallies.push(records);
            return;
        };
        let keys = RecordKeys {
            rally: records.fingerprint,
            stages: records.stages.iter().map(|s| s.key).collect(),
            scores: records
                .scores
                .as_ref()
                .map_or(records.fingerprint, |s| s.key),
        };
        let there = before.every_stage();
        let replaced = picked(&stage_keys(&there), &keys);
        records.old = there
            .into_iter()
            .enumerate()
            .filter(|(at, o)| !replaced.contains(&Some(*at)) && o.records.has_a_players_time())
            .map(|(_, o)| o)
            .take(MOST_OLD_STAGES)
            .collect();
        records.old_scores = before
            .every_scores()
            .filter(|s| s.key != keys.scores && s.key != keys.rally)
            .filter(|s| has_a_player(&s.ten, ENTRY_LEN))
            .take(MOST_OLD_SCORES)
            .cloned()
            .collect();
        *before = records;
    }
}

fn stage_keys(stages: &[OldStage]) -> Vec<Fingerprint> {
    stages.iter().map(|s| s.records.key).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of<'a>(
        file: &'a RecordsFile,
        id: &str,
        fingerprint: Fingerprint,
    ) -> Option<&'a RallyRecords> {
        file.rallies
            .iter()
            .find(|r| r.id == id && r.fingerprint == fingerprint)
    }

    /// Records whose first best time of each stage is a player's (`time`), under `keys`.
    fn driven(keys: &RecordKeys, time: u32) -> RallyRecords {
        let entry = Entry {
            player: 1,
            key: time,
            ..Entry::default()
        };
        let mut ten = vec![0; STAGE_LEN];
        entry.write(&mut ten);
        let mut scores = vec![0; SCORES_LEN];
        entry.write(&mut scores);
        RallyRecords {
            id: "a:tour".into(),
            fingerprint: keys.rally,
            stages: keys
                .stages
                .iter()
                .map(|key| StageRecords {
                    key: *key,
                    times: std::array::from_fn(|_| ten.clone()),
                    holders: [time; HOLDER_WORDS.len()],
                    rally_holders: None,
                })
                .collect(),
            drives: vec![SectionDrive {
                stage: keys.stages.len() - 1,
                set: 2,
                time,
                times: vec![time],
            }],
            scores: Some(Scores {
                key: keys.scores,
                ten: scores,
            }),
            old: Vec::new(),
            old_scores: Vec::new(),
        }
    }

    fn keys(rally: u64, stages: &[u64]) -> RecordKeys {
        RecordKeys {
            rally: Fingerprint(rally),
            stages: stages.iter().map(|k| Fingerprint(*k)).collect(),
            scores: Fingerprint(rally + 1000),
        }
    }

    /// What each stage has: the time of its holders, none for a stage without records.
    fn times(kept: &Kept) -> Vec<Option<u32>> {
        kept.stages
            .iter()
            .map(|s| s.as_ref().map(|s| s.holders[0]))
            .collect()
    }

    fn read_back(file: &RecordsFile) -> RecordsFile {
        let back = RecordsFile::parse(&file.to_text()).unwrap();
        assert_eq!(back, *file);
        back
    }

    #[test]
    fn a_new_version_keeps_the_stages_it_leaves_and_the_old_one_has_the_rest_back() {
        let (one, two) = (keys(1, &[11, 12, 13]), keys(2, &[11, 99, 13]));
        let mut file = RecordsFile::default();
        assert_eq!(file.kept("a:tour", &one), None);
        file.put(driven(&one, 500));
        // The second stage changed: it alone has none, and the scores of the whole start anew.
        let kept = read_back(&file).kept("a:tour", &two).unwrap();
        assert_eq!(times(&kept), [Some(500), None, Some(500)]);
        assert_eq!(kept.scores, None);
        assert_eq!(kept.drives[0].stage, 2);
        // The new version saves: the times of the changed stage are put aside.
        file.put(driven(&two, 600));
        let file = read_back(&file);
        assert_eq!(times(&file.kept("a:tour", &two).unwrap()), [Some(600); 3]);
        let back = file.kept("a:tour", &one).unwrap();
        assert_eq!(times(&back), [Some(600), Some(500), Some(600)]);
        assert!(back.scores.is_some());
        // The old version in use again: its stage is no old one now, the other's is.
        let mut file = file;
        file.put(driven(&one, 700));
        let rally = &read_back(&file).rallies[0];
        assert_eq!(rally.old.len(), 1);
        assert_eq!(rally.old[0].records.key, Fingerprint(99));
        assert_eq!(rally.old_scores.len(), 1);
    }

    #[test]
    fn a_stages_records_go_where_the_rally_lists_it_now() {
        let mut file = RecordsFile::default();
        file.put(driven(&keys(1, &[11, 12]), 500));
        let mut moved = driven(&keys(1, &[11, 12]), 500);
        moved.stages[1].holders = [501; HOLDER_WORDS.len()];
        file.put(moved);
        let kept = file.kept("a:tour", &keys(2, &[12, 30, 11])).unwrap();
        assert_eq!(times(&kept), [Some(501), None, Some(500)]);
        // Its drives go with it.
        assert_eq!((kept.drives.len(), kept.drives[0].stage), (1, 0));
        // A stage listed twice takes the records once.
        let kept = file.kept("a:tour", &keys(2, &[11, 11])).unwrap();
        assert_eq!(times(&kept), [Some(500), None]);
    }

    /// A file from before the stages had keys of their own has the whole rally's only.
    #[test]
    fn an_old_file_is_read_by_the_whole_rallys_key() {
        let text = {
            let mut file = RecordsFile::default();
            file.put(records("a:tour", 1, 1));
            file.put(route("a:joined", 2, 2));
            let text = file.to_text();
            let mut old = String::new();
            let mut head = false;
            for line in text.lines() {
                head = line == "[[rally]]" || head && !line.starts_with('[');
                let own = line.starts_with("scores_fingerprint")
                    || (line.starts_with("fingerprint") && !head);
                if !own {
                    old.push_str(line);
                    old.push('\n');
                }
            }
            old
        };
        assert_eq!(text.matches("fingerprint").count(), 2);
        let file = RecordsFile::parse(&text).unwrap();
        let now = keys(1, &[21, 22, 23, 24, 25, 26]);
        let kept = file.kept("a:tour", &now).unwrap();
        assert!(kept.stages.iter().all(Option::is_some) && kept.scores.is_some());
        assert!(file.kept("a:joined", &keys(2, &[30])).unwrap().stages[0].is_some());
        // Another version of the mod has none of them.
        let kept = file.kept("a:tour", &keys(3, &[21, 22])).unwrap();
        assert_eq!(times(&kept), [None, None]);
        assert_eq!(kept.scores, None);
    }

    #[test]
    fn only_records_a_player_set_are_put_aside_and_not_without_end() {
        let mut file = RecordsFile::default();
        let mut made_up = driven(&keys(1, &[1]), 500);
        for ten in &mut made_up.stages[0].times {
            ten.fill(0);
        }
        made_up.scores.as_mut().unwrap().ten.fill(0);
        file.put(made_up);
        file.put(driven(&keys(2, &[2]), 500));
        assert!(file.rallies[0].old.is_empty() && file.rallies[0].old_scores.is_empty());
        let versions = MOST_OLD_STAGES as u64 + 10;
        for version in 3..versions {
            file.put(driven(&keys(version, &[version]), 500));
        }
        let rally = &file.rallies[0];
        assert_eq!(rally.old.len(), MOST_OLD_STAGES);
        assert_eq!(rally.old_scores.len(), MOST_OLD_SCORES);
        // The newest first: the oldest are the ones that went.
        assert_eq!(rally.old[0].records.key, Fingerprint(versions - 2));
    }

    fn records(id: &str, fp: u64, seed: u8) -> RallyRecords {
        let stage = |k: u8| StageRecords {
            key: stage_of_whole(Fingerprint(fp), usize::from(k)),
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
            scores: Some(Scores {
                key: Fingerprint(fp),
                ten: vec![seed; SCORES_LEN],
            }),
            old: Vec::new(),
            old_scores: Vec::new(),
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
        let joined = of(&back, "a:joined", Fingerprint(2)).unwrap();
        assert!(joined.is_route() && !of(&back, "a:six", Fingerprint(1)).unwrap().is_route());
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
    /// stage whose rally was never run whole has none, and the run then shows the stage's own.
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
        let six = &of(&back, "a:six", Fingerprint(1)).unwrap().stages;
        assert_eq!(six[0].rally_holders, None);
        assert_eq!(six[0].run_holders(), six[0].holders);
        assert_eq!(six[1].run_holders(), six[1].rally_holders.unwrap());
        assert_ne!(six[1].run_holders(), six[1].holders);
        let joined = &of(&back, "a:joined", Fingerprint(2)).unwrap().stages[0];
        assert_eq!(joined.run_holders(), [9; HOLDER_WORDS.len()]);
        // A file with no `rally_holders` at all: every stage reads with none.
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
        assert_eq!(
            of(&back, "a:all", Fingerprint(3)).unwrap().drives,
            six.drives
        );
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
    fn a_rallys_records_are_replaced_and_the_others_left() {
        let mut file = RecordsFile::default();
        file.put(records("a:one", 1, 1));
        assert!(of(&file, "a:one", Fingerprint(1)).is_some());
        assert!(of(&file, "a:one", Fingerprint(2)).is_none());
        assert!(of(&file, "a:two", Fingerprint(1)).is_none());
        // Saving the new ones replaces the old and keeps the others.
        file.put(records("b:two", 9, 3));
        file.put(records("a:one", 2, 4));
        assert_eq!(file.rallies.len(), 2);
        assert!(of(&file, "a:one", Fingerprint(2)).is_some());
        assert!(of(&file, "b:two", Fingerprint(9)).is_some());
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
