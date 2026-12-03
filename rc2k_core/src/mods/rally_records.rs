//! The records the mods keep apart from the game's own: `var/rc2k_mods.toml`.
//!
//! The game's own record files hold the 36 stages and nothing more, so the best times of a
//! rally a mod adds are kept here, by the rally's content id (`mod:rally`) and the fingerprint
//! it was set with (the mod's, mixed with the other mods that change play, `play_set`). A rally
//! whose mod has other behaviour files now starts with fresh records (the old ones are replaced
//! when the new are saved, never read).
//!
//! While mods that change the game's own play are in force (`play_set::PlaySet`), the game's own
//! records (its best times, scores, rally times and record holders) are not touched either: the
//! set's own are kept here, under its mods and their fingerprints, one `[[game]]` for each set
//! (`GameRecords`).
//!
//! ```toml
//! version = 1
//!
//! [[rally]]
//! id = "tours:grand"
//! fingerprint = "0123456789abcdef"
//!
//! scores = "<hex>"              # the rally's ten best arcade scores (absent: not kept yet)
//!
//! [[rally.stage]]               # six, in the rally's order
//! times = ["<hex>", ...]       # four times ten best times, one per table of times
//! holders = [ ... ]             # the record holders' words (`HOLDER_WORDS` of the stage's record)
//!
//! [[game]]
//! mods = ["tuning:0123456789abcdef"]   # the mods in force that change play, in order
//! tables = ["<hex>", ...]       # the best times file's six tables, as the file holds them
//! rally_times = "<hex>"         # the six championship rallies' best times (`RALLY_TIMES_LEN` bytes)
//! holders = [ ... ]             # every stage record's holder words, table by table
//! ```

use super::fingerprint::Fingerprint;
use super::play_set::PlaySet;
use super::rally::STAGES;
use crate::saves::entries::{ENTRY_LEN, PER_LIST, STAGE_LEN, TIME_LEN};
use serde::{Deserialize, Serialize};

/// The file's version.
pub const VERSION: u32 = 1;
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
    pub holders: [u32; HOLDER_WORDS.len()],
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
    pub stages: [StageRecords; STAGES],
    /// The ten best arcade scores (`SCORES_LEN` bytes); none when the rally was never put in the
    /// arcade's records (a file of an earlier version).
    pub scores: Option<Vec<u8>>,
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
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRally {
    id: String,
    fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scores: Option<String>,
    stage: Vec<RawStage>,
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

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len() / 2)
        .map(|k| u8::from_str_radix(&text[2 * k..2 * k + 2], 16).ok())
        .collect()
}

impl RecordsFile {
    /// The file `text` holds; the reason when it is not a records file of this version.
    pub fn parse(text: &str) -> Result<RecordsFile, String> {
        let raw: Raw = toml::from_str(text).map_err(|e| {
            let message = e.message();
            message.lines().next().unwrap_or(message).to_owned()
        })?;
        if raw.version != VERSION {
            return Err(format!(
                "version {} is not one this program reads ({VERSION})",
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
            let mut stages = Vec::with_capacity(STAGES);
            for s in &r.stage {
                let times = s
                    .times
                    .iter()
                    .map(|t| unhex(t).filter(|b| b.len() == STAGE_LEN))
                    .collect::<Option<Vec<_>>>()
                    .and_then(|t| <[Vec<u8>; SETS]>::try_from(t).ok())
                    .ok_or_else(|| bad("a stage's times are not four sets of ten"))?;
                let holders = <[u32; HOLDER_WORDS.len()]>::try_from(s.holders.as_slice())
                    .map_err(|_| bad("a stage's record holders are not 22 words"))?;
                stages.push(StageRecords { times, holders });
            }
            let stages = <[StageRecords; STAGES]>::try_from(stages)
                .map_err(|_| bad("it does not have six stages"))?;
            let scores = match &r.scores {
                None => None,
                Some(text) => Some(
                    unhex(text)
                        .filter(|b| b.len() == SCORES_LEN)
                        .ok_or_else(|| bad("the arcade scores are not ten entries"))?,
                ),
            };
            rallies.push(RallyRecords {
                id: r.id.clone(),
                fingerprint,
                stages,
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
                .map(|t| unhex(t).filter(|b| !b.is_empty()))
                .collect::<Option<Vec<_>>>()
                .and_then(|t| <[Vec<u8>; GAME_TABLES]>::try_from(t).ok())
                .ok_or_else(|| bad("the tables are not six"))?;
            let rally_times = unhex(&g.rally_times)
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
                .map(|r| RawRally {
                    id: r.id.clone(),
                    fingerprint: format!("{}", r.fingerprint),
                    scores: r.scores.as_deref().map(hex),
                    stage: r
                        .stages
                        .iter()
                        .map(|s| RawStage {
                            times: s.times.iter().map(|t| hex(t)).collect(),
                            holders: s.holders.to_vec(),
                        })
                        .collect(),
                })
                .collect(),
            game: self
                .games
                .iter()
                .map(|g| RawGame {
                    mods: g.set.to_names(),
                    tables: g.tables.iter().map(|t| hex(t)).collect(),
                    rally_times: hex(&g.rally_times),
                    holders: g.holders.clone(),
                })
                .collect(),
        };
        toml::to_string(&raw).expect("plain values serialise")
    }

    /// The records of rally `id` as set with a mod of this `fingerprint`: none when there are
    /// none or they were set with other behaviour files.
    pub fn of(&self, id: &str, fingerprint: Fingerprint) -> Option<&RallyRecords> {
        self.rallies
            .iter()
            .find(|r| r.id == id && r.fingerprint == fingerprint)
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
        };
        RallyRecords {
            id: id.to_owned(),
            fingerprint: Fingerprint(fp),
            stages: std::array::from_fn(|k| stage(k as u8)),
            scores: Some(vec![seed; SCORES_LEN]),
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
        // Saving the new ones replaces the old and keeps the others.
        file.put(records("b:two", 9, 3));
        file.put(records("a:one", 2, 4));
        assert_eq!(file.rallies.len(), 2);
        assert!(file.of("a:one", Fingerprint(2)).is_some());
        assert!(file.of("b:two", Fingerprint(9)).is_some());
    }

    #[test]
    fn a_damaged_file_is_refused_with_the_reason() {
        let mut file = RecordsFile::default();
        file.put(records("a:one", 1, 1));
        let good = file.to_text();
        assert!(RecordsFile::parse("").is_err());
        assert!(
            RecordsFile::parse("version = 2")
                .unwrap_err()
                .contains("version 2")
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
}
