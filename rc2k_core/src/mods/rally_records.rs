//! The records of the rallies mods add: `var/rc2k_mods.toml`.
//!
//! The game's own record files hold the 36 stages and nothing more, so the best times of a
//! rally a mod adds are kept here, by the rally's content id (`mod:rally`) and the fingerprint
//! of the mod it was set with. A rally whose mod has other behaviour files now starts with
//! fresh records (the old ones are replaced when the new are saved, never read).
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
//! ```

use super::fingerprint::Fingerprint;
use super::rally::STAGES;
use crate::saves::entries::{ENTRY_LEN, PER_LIST, STAGE_LEN};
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
struct Raw {
    version: u32,
    #[serde(default)]
    rally: Vec<RawRally>,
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
        Ok(RecordsFile { rallies })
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
