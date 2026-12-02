//! What a replay (or a saved game) remembers of the mods a race was made with, and the check of
//! it against the mods installed.
//!
//! Each mod in force is kept as a `ModRecord`: its id, version, the fingerprint of its behaviour
//! files and which areas of the game its files are in. A race made with no mod keeps none, so
//! its files are as they always were. A replay or saved game is played with exactly its own mods
//! (switched in for it, whatever the player has switched on): a mod that changes how the game
//! plays (any area for which `Area::changes_play`) must be installed with the same behaviour
//! files, by fingerprint; one that changes only looks may differ or be missing.

use super::fingerprint::{Area, Fingerprint};
use super::id::{ContentId, ModId};
use super::manifest::Version;

/// The most mods one file keeps.
pub const MOST_RECORDS: usize = 64;
/// The bytes of one record in a file: the id padded with zeros to `MOST_ID_LEN`, the three
/// numbers of the version, the fingerprint and the set of areas.
pub const RECORD_LEN: usize = 32 + 12 + 8 + 4;

/// A mod as a race kept it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModRecord {
    pub id: ModId,
    pub version: Version,
    /// Of the files that change play (nothing's, for a mod of looks only).
    pub fingerprint: Fingerprint,
    /// The bits (`Area::bit`) of the areas the mod has files in.
    pub areas: u32,
}

impl ModRecord {
    /// The areas the mod has files in.
    pub fn areas(&self) -> Vec<Area> {
        Area::ALL
            .into_iter()
            .filter(|a| self.areas & a.bit() != 0)
            .collect()
    }

    /// The set of `areas`, as a record keeps it.
    pub fn area_bits(areas: impl IntoIterator<Item = Area>) -> u32 {
        areas.into_iter().fold(0, |bits, a| bits | a.bit())
    }

    /// The areas whose files change how the game plays.
    pub fn behaviour_areas(&self) -> Vec<Area> {
        self.areas()
            .into_iter()
            .filter(|a| a.changes_play())
            .collect()
    }

    /// Whether the mod changes how the game plays.
    pub fn changes_play(&self) -> bool {
        !self.behaviour_areas().is_empty()
    }
}

/// The records as a file keeps them: a count, then each record.
pub fn to_bytes(records: &[ModRecord]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + RECORD_LEN * records.len());
    out.extend((records.len() as u32).to_le_bytes());
    for r in records {
        let mut id = r.id.as_str().as_bytes().to_vec();
        id.resize(32, 0);
        out.extend(id);
        for n in [r.version.major, r.version.minor, r.version.patch] {
            out.extend(n.to_le_bytes());
        }
        out.extend(r.fingerprint.0.to_le_bytes());
        out.extend(r.areas.to_le_bytes());
    }
    out
}

/// The records of `bytes` (`to_bytes`'s); none when they are not whole and well made.
pub fn from_bytes(bytes: &[u8]) -> Option<Vec<ModRecord>> {
    let count = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    if count > MOST_RECORDS || bytes.len() != 4 + RECORD_LEN * count {
        return None;
    }
    let all_areas = Area::ALL.iter().fold(0, |bits, a| bits | a.bit());
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
    (0..count)
        .map(|k| {
            let at = 4 + RECORD_LEN * k;
            let id = &bytes[at..at + 32];
            let end = id.iter().position(|&b| b == 0).unwrap_or(32);
            // Nothing but zeros after the id's end.
            if id[end..].iter().any(|&b| b != 0) {
                return None;
            }
            let areas = word(at + 52);
            (areas & !all_areas == 0).then_some(())?;
            Some(ModRecord {
                id: ModId::new(std::str::from_utf8(&id[..end]).ok()?).ok()?,
                version: Version {
                    major: word(at + 32),
                    minor: word(at + 36),
                    patch: word(at + 40),
                },
                fingerprint: Fingerprint(u64::from_le_bytes(
                    bytes[at + 44..at + 52].try_into().expect("8 bytes"),
                )),
                areas,
            })
        })
        .collect()
}

/// How one mod of a replay stands against the mods installed here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The same mod, version and fingerprint.
    Same,
    /// Not installed here (or refused by its checks).
    Missing,
    /// Installed, but with other behaviour files (its version `here`).
    Changed { here: Version },
    /// Installed with another version but the same behaviour files, or with other files that
    /// only change looks: the race plays the same.
    Differs { here: Version },
}

impl Standing {
    /// Whether the race plays as it was made.
    pub fn plays_the_same(&self, record: &ModRecord) -> bool {
        match self {
            Standing::Same | Standing::Differs { .. } => true,
            Standing::Missing | Standing::Changed { .. } => !record.changes_play(),
        }
    }

    /// Whether the mod is there to be switched in for the replay.
    pub fn switchable(&self) -> bool {
        matches!(self, Standing::Same | Standing::Differs { .. })
    }
}

/// A mod of the replay and how it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub record: ModRecord,
    pub standing: Standing,
}

/// What the check of a replay (or a saved game) against the mods installed here found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The replay's mods, in its order.
    pub lines: Vec<Line>,
}

impl Report {
    /// The replay was made with no mod at all.
    pub fn unmodified(&self) -> bool {
        self.lines.is_empty()
    }
}

/// `replay`'s mods against `installed`, the mods this install can switch in (every one that
/// passed its checks, on or off). The mods switched on now do not matter: a replay is played
/// with exactly its own set.
pub fn check(replay: &[ModRecord], installed: &[ModRecord]) -> Report {
    let lines = replay
        .iter()
        .map(|record| {
            let standing = match installed.iter().find(|h| h.id == record.id) {
                None => Standing::Missing,
                Some(h) => {
                    let behaviour = record.changes_play() || h.changes_play();
                    if behaviour && h.fingerprint != record.fingerprint {
                        Standing::Changed { here: h.version }
                    } else if h.version != record.version {
                        Standing::Differs { here: h.version }
                    } else {
                        Standing::Same
                    }
                }
            };
            Line {
                record: record.clone(),
                standing,
            }
        })
        .collect();
    Report { lines }
}

impl Report {
    /// Why the replay cannot be played with the mods installed, in words; none when it can: a
    /// mod that changes how the game plays must be installed with the same behaviour files (a
    /// mod of looks only may be missing).
    pub fn refusal(&self) -> Option<String> {
        self.lines.iter().find_map(|line| {
            let record = &line.record;
            if line.standing.plays_the_same(record) {
                return None;
            }
            Some(match &line.standing {
                Standing::Changed { here } => format!(
                    "the replay was made with the mod `{}` {}, but its files here (version {here}) play differently",
                    record.id, record.version
                ),
                _ => format!(
                    "the replay was made with the mod `{}` {}, which is not installed here",
                    record.id, record.version
                ),
            })
        })
    }

    /// Whether the replay plays as it was made.
    pub fn playable(&self) -> bool {
        self.refusal().is_none()
    }

    /// The mods to have in force for the replay, in the replay's order: those of its mods that are
    /// installed (a mod of looks only that is not is left out). The player's own list is set
    /// aside meanwhile. Nothing for a replay made with no mod.
    pub fn switch_in(&self) -> Vec<ModId> {
        self.lines
            .iter()
            .filter(|line| line.standing.switchable())
            .map(|line| line.record.id.clone())
            .collect()
    }
}

/// The areas as words, `cars, stages`.
pub fn areas_text(areas: &[Area]) -> String {
    areas
        .iter()
        .map(|a| a.plural())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The rally a race was made in, when it is a mod's, as a file keeps it: the content id's text.
pub fn rally_to_bytes(rally: &ContentId) -> Vec<u8> {
    rally.to_string().into_bytes()
}

/// The rally of `bytes` (`rally_to_bytes`'s); none when they are not a content id.
pub fn rally_from_bytes(bytes: &[u8]) -> Option<ContentId> {
    std::str::from_utf8(bytes).ok()?.parse().ok()
}

/// The window's text for a replay: one line for each fact, in English like the mods page's
/// reasons. `rally` is the mod's rally the race was made in and whether it is installed here.
pub fn describe(report: &Report, rally: Option<(&ContentId, bool)>) -> Vec<String> {
    if report.unmodified() && rally.is_none() {
        return vec!["Unmodified: this replay was made with the game's own files.".into()];
    }
    let mut out = Vec::new();
    if report.unmodified() {
        out.push("Made without mods.".to_string());
    } else {
        out.push(format!("Made with {} mod(s):", report.lines.len()));
    }
    for Line { record, standing } in &report.lines {
        let kind = if record.changes_play() {
            format!("changes play ({})", areas_text(&record.behaviour_areas()))
        } else {
            "looks only".to_string()
        };
        let here = match standing {
            Standing::Same => "installed here, the same".to_string(),
            Standing::Missing => "not installed here".to_string(),
            Standing::Changed { here } => format!("version {here} here, with other files"),
            Standing::Differs { here } => format!("version {here} here (plays the same)"),
        };
        out.push(format!(
            "- {} {}: {kind}; {here}",
            record.id, record.version
        ));
    }
    if let Some((id, installed)) = rally {
        out.push(format!(
            "Rally: {id} ({}).",
            if installed {
                "installed here"
            } else {
                "not installed here"
            }
        ));
    }
    match report.refusal() {
        None => out.push("It is played with exactly these mods, whatever is switched on.".into()),
        Some(why) => out.push(format!("It cannot be played here: {why}.")),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, minor: u32, fingerprint: u64, areas: &[Area]) -> ModRecord {
        ModRecord {
            id: ModId::new(id).unwrap(),
            version: Version {
                major: 1,
                minor,
                patch: 0,
            },
            fingerprint: Fingerprint(fingerprint),
            areas: ModRecord::area_bits(areas.iter().copied()),
        }
    }

    fn cars(id: &str, fingerprint: u64) -> ModRecord {
        record(id, 0, fingerprint, &[Area::CarModels, Area::Pictures])
    }

    fn looks(id: &str, minor: u32) -> ModRecord {
        record(
            id,
            minor,
            0xCBF2_9CE4_8422_2325,
            &[Area::Pictures, Area::Sounds],
        )
    }

    #[test]
    fn every_area_has_a_bit_of_its_own() {
        let mut seen = 0u32;
        for a in Area::ALL {
            assert_eq!(a.bit().count_ones(), 1);
            assert_eq!(seen & a.bit(), 0, "{a:?}");
            seen |= a.bit();
        }
    }

    #[test]
    fn records_round_trip_and_the_bytes_are_pinned() {
        let list = vec![cars("wales", 0x1122_3344_5566_7788), looks("skins", 2)];
        let bytes = to_bytes(&list);
        assert_eq!(bytes.len(), 4 + 2 * RECORD_LEN);
        assert_eq!(from_bytes(&bytes), Some(list));
        assert_eq!(&bytes[..4], &[2, 0, 0, 0]);
        assert_eq!(&bytes[4..9], b"wales");
        assert_eq!(&bytes[9..36], &[0; 27]);
        assert_eq!(&bytes[36..48], &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&bytes[48..56], &0x1122_3344_5566_7788u64.to_le_bytes());
        // CarModels is area 1, Pictures area 5.
        assert_eq!(&bytes[56..60], &[0b10_0010, 0, 0, 0]);
        assert_eq!(from_bytes(&to_bytes(&[])), Some(vec![]));
    }

    #[test]
    fn damaged_records_are_not_read() {
        let good = to_bytes(&[cars("wales", 1)]);
        assert!(from_bytes(&good[..good.len() - 1]).is_none());
        let mut longer = good.clone();
        longer.push(0);
        assert!(from_bytes(&longer).is_none());
        let mut bad_id = good.clone();
        bad_id[4] = b'W';
        assert!(from_bytes(&bad_id).is_none());
        let mut stray = good.clone();
        stray[4 + 31] = 1;
        assert!(from_bytes(&stray).is_none());
        let mut area = good.clone();
        area[56 + 3] = 0x80;
        assert!(from_bytes(&area).is_none());
        let mut count = good;
        count[0] = 65;
        assert!(from_bytes(&count).is_none());
    }

    #[test]
    fn a_replay_without_mods_plays_with_none() {
        let report = check(&[], &[]);
        assert!(report.unmodified() && report.playable());
        assert_eq!(describe(&report, None).len(), 1);
        assert!(describe(&report, None)[0].starts_with("Unmodified"));
    }

    #[test]
    fn the_same_mod_plays() {
        let m = cars("wales", 7);
        let report = check(std::slice::from_ref(&m), std::slice::from_ref(&m));
        assert_eq!(report.lines[0].standing, Standing::Same);
        assert!(report.playable());
    }

    #[test]
    fn a_missing_mod_that_changes_play_refuses_and_a_missing_looks_mod_does_not() {
        let report = check(&[cars("wales", 7)], &[]);
        assert_eq!(report.lines[0].standing, Standing::Missing);
        assert!(report.refusal().unwrap().contains("`wales`"));
        let report = check(&[looks("skins", 1)], &[]);
        assert!(report.playable());
    }

    #[test]
    fn other_behaviour_files_refuse_other_looks_do_not() {
        let report = check(&[cars("wales", 7)], &[cars("wales", 8)]);
        assert!(matches!(report.lines[0].standing, Standing::Changed { .. }));
        assert!(!report.playable());
        let report = check(&[looks("skins", 1)], &[looks("skins", 3)]);
        assert!(matches!(report.lines[0].standing, Standing::Differs { .. }));
        assert!(report.playable());
    }

    #[test]
    fn another_version_with_the_same_behaviour_plays() {
        let mut newer = cars("wales", 7);
        newer.version.minor = 5;
        let report = check(&[cars("wales", 7)], &[newer]);
        assert!(matches!(report.lines[0].standing, Standing::Differs { .. }));
        assert!(report.playable());
    }

    #[test]
    fn the_mods_switched_on_here_do_not_matter_only_those_installed() {
        // A vanilla replay plays whatever is installed: it is played with none of them.
        let report = check(&[], &[cars("wales", 7)]);
        assert!(report.playable() && report.switch_in().is_empty());
    }

    #[test]
    fn the_replays_set_is_its_mods_that_are_installed_in_its_order() {
        let installed = [cars("b", 2), looks("skins", 2), cars("a", 1)];
        let report = check(
            &[
                cars("a", 1),
                looks("skins", 1),
                looks("gone", 1),
                cars("b", 2),
            ],
            &installed,
        );
        assert!(report.playable());
        let ids: Vec<_> = report.switch_in().iter().map(ToString::to_string).collect();
        assert_eq!(ids, ["a", "skins", "b"]);
        // A mod that changes play and is missing or changed refuses the replay.
        let report = check(&[cars("a", 1), cars("b", 9)], &installed);
        assert!(!report.playable());
        assert_eq!(report.switch_in().len(), 1);
    }

    #[test]
    fn a_rally_is_kept_as_its_content_id_text() {
        let id: ContentId = "wales:grand_tour".parse().unwrap();
        assert_eq!(rally_to_bytes(&id), b"wales:grand_tour");
        assert_eq!(rally_from_bytes(b"wales:grand_tour"), Some(id));
        assert_eq!(rally_from_bytes(b"wales"), None);
        assert_eq!(rally_from_bytes(&[0xFF, 0xFE]), None);
    }

    #[test]
    fn the_window_says_what_each_mod_is() {
        let rally: ContentId = "wales:tour".parse().unwrap();
        let text = describe(
            &check(
                &[cars("wales", 7), looks("skins", 1), cars("gone", 3)],
                &[cars("wales", 7), looks("skins", 2)],
            ),
            Some((&rally, true)),
        )
        .join("\n");
        assert!(text.contains("wales 1.0.0: changes play (car models); installed here, the same"));
        assert!(text.contains("skins 1.1.0: looks only; version 1.2.0 here (plays the same)"));
        assert!(text.contains("gone 1.0.0: changes play (car models); not installed here"));
        assert!(text.contains("Rally: wales:tour (installed here)."));
        assert!(text.contains("It cannot be played here"));
    }
}
