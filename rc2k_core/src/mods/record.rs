//! What a replay (or a saved game) remembers of the mods a race was made with, and the check of
//! it against the mods installed.
//!
//! Each mod in force is kept as a `ModRecord`: its id, version, the fingerprint of its behaviour
//! files and which areas of the game its files are in. A race made with no mod keeps none, so
//! its files are as they always were. A replay or saved game is played with exactly its own mods
//! (switched in for it, whatever the player has switched on): a mod that changes how the game
//! plays (any area for which `Area::changes_play`) must be installed with the same behaviour
//! files, by fingerprint; one that changes only looks may differ or be missing.
//!
//! A replay keeps only the mods its race needed (`race_uses`): a mod that only adds what the race
//! did not use (another stage, a car nobody drove) is not kept, so its being changed or missing
//! does not stop the replay. An older replay kept every mod in force: at viewing, a kept mod that
//! is installed and by its present files decides nothing the replay names is passed over
//! (`Standing::Unused`); one that is missing cannot be weighed, so the player is asked
//! (`Report::unchecked`). A saved game keeps every mod in force (its later races are not known),
//! and each must be there as now.
//!
//! A mod's settings that change play (`setting_def::Def::changes_play`) are kept with it, as
//! text, and the replay or saved game is played with those values: they are set for it, whatever
//! the player has chosen, as its mods are switched in.

use super::fingerprint::{Area, Fingerprint};
use super::id::{ContentId, ModId};
use super::manifest::Version;
use super::race_uses::{Piece, Uses, Weighed, needed};
use std::collections::BTreeSet;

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
    /// The values of the mod's settings that change play, by the setting's id and the value as
    /// text (`Value`'s `Display`), in the order the mod declares them: none for a mod with no
    /// such setting.
    pub settings: Vec<(String, String)>,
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

    /// Whether the mod changes how the game plays: it has files that do, or settings that do.
    pub fn changes_play(&self) -> bool {
        !self.behaviour_areas().is_empty() || !self.settings.is_empty()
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
    // The settings follow as text, a line for each: `<mod id> <setting id>=<value>`. Nothing
    // follows for records with none, so a file without settings is as it always was.
    for r in records {
        for (id, value) in &r.settings {
            out.extend(format!("{} {id}={value}\n", r.id).bytes());
        }
    }
    out
}

/// The most bytes of settings a file keeps after the records.
const MOST_SETTINGS_TEXT: usize = 16 * 1024;

/// The settings lines `text` holds, put into `records`; `None` when a line is not well made, names
/// a mod the records do not have or repeats a setting.
fn put_settings(records: &mut [ModRecord], text: &[u8]) -> Option<()> {
    if text.len() > MOST_SETTINGS_TEXT {
        return None;
    }
    let text = std::str::from_utf8(text).ok()?;
    for line in text.strip_suffix('\n')?.split('\n') {
        let (id, rest) = line.split_once(' ')?;
        let (setting, value) = rest.split_once('=')?;
        crate::mods::id::check_name(setting).ok()?;
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
        if value.is_empty() || !value.chars().all(plain) {
            return None;
        }
        let record = records.iter_mut().find(|r| r.id.as_str() == id)?;
        if record.settings.iter().any(|(s, _)| s == setting) {
            return None;
        }
        record.settings.push((setting.to_owned(), value.to_owned()));
    }
    Some(())
}

/// The records of `bytes` (`to_bytes`'s); none when they are not whole and well made.
pub fn from_bytes(bytes: &[u8]) -> Option<Vec<ModRecord>> {
    let count = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    if count > MOST_RECORDS {
        return None;
    }
    let end = 4 + RECORD_LEN * count;
    if bytes.len() < end {
        return None;
    }
    let all_areas = Area::ALL.iter().fold(0, |bits, a| bits | a.bit());
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
    let mut records = (0..count)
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
                settings: Vec::new(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    if bytes.len() > end {
        put_settings(&mut records, &bytes[end..])?;
    }
    Some(records)
}

/// How one mod of a replay stands against the mods installed here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The same mod, version and fingerprint.
    Same,
    /// Not installed here (or refused by its checks).
    Missing,
    /// Installed, but with other behaviour files (its version `here`); `gone`: what of it the
    /// race cannot be played without that its files here lack (`Uses::gone`).
    Changed { here: Version, gone: Option<String> },
    /// Installed with other behaviour files (its version `here`), but all the race used of it is
    /// the course its program built, whose hash the replay keeps: a kept build of that very course
    /// is here (`kept`), or the course is built again and the hash decides whether the race plays
    /// the same (`ProgramRecord::check_course`; a course built otherwise is asked about then).
    ByCourse { here: Version, kept: bool },
    /// Installed with another version but the same behaviour files, or with other files that
    /// only change looks: the race plays the same.
    Differs { here: Version },
    /// Installed (its version `here`), and by its files here it decides nothing the replay's
    /// race used: an older replay kept it only because it was in force. Not switched in.
    Unused { here: Version },
}

impl Standing {
    /// Whether the race plays as it was made.
    pub fn plays_the_same(&self, record: &ModRecord) -> bool {
        match self {
            Standing::Same
            | Standing::Differs { .. }
            | Standing::Unused { .. }
            | Standing::ByCourse { .. } => true,
            Standing::Missing | Standing::Changed { .. } => !record.changes_play(),
        }
    }

    /// Whether the mod is there to be switched in for the replay.
    pub fn switchable(&self) -> bool {
        matches!(
            self,
            Standing::Same | Standing::Differs { .. } | Standing::ByCourse { .. }
        )
    }
}

/// A mod of the replay and how it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub record: ModRecord,
    pub standing: Standing,
}

/// A mod a replay's race had that is not here as it was, which the player is asked about: its
/// id, the version the replay names and the version installed with other files (none: not here).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub id: ModId,
    pub version: String,
    pub here: Option<String>,
}

impl Question {
    /// What is not known of the mod, in the log's words.
    pub fn log_text(&self) -> String {
        match &self.here {
            Some(here) => format!(
                "`{}` {} (version {here} here, with other files)",
                self.id, self.version
            ),
            None => format!("`{}` {} (not here)", self.id, self.version),
        }
    }
}

/// What the check of a replay (or a saved game) against the mods installed here found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The replay's mods, in its order.
    pub lines: Vec<Line>,
    /// Whether a missing mod can only be guessed at: an older replay keeps every mod that was in
    /// force, so one that is not here may be one its race never used. The player is asked
    /// (`unchecked`) instead of the replay being refused.
    pub may_ask: bool,
    /// Whether a mod the race used whose files changed is asked about (a replay: the cars'
    /// states it keeps every second put them right) instead of refusing, unless the race cannot
    /// be played without what it lost.
    pub ask_changed: bool,
}

/// What a refusal calls a replay, and a saved game.
pub const REPLAY: &str = "replay";
pub const SAVED_GAME: &str = "saved game";

/// What a file's mods are weighed against.
#[derive(Clone, Copy, Debug)]
pub enum Weigh<'a> {
    /// Every mod it keeps counts (a saved game, whose later races are not known yet).
    Every,
    /// What its race used (`race_uses::Uses::of`), whether the file keeps only the mods the
    /// race needed (`Extension::needed_only`), and what it keeps of the course a program built.
    Race {
        uses: &'a Uses,
        needed_only: bool,
        course: BuiltCourse,
    },
}

/// What a replay keeps of the course its race was driven on, when a program built it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BuiltCourse {
    /// No hash of a built course (a game stage, or a replay older than the records of courses).
    #[default]
    Unrecorded,
    /// The course's hash, and no kept build of it is here.
    Recorded,
    /// The course's hash, and a kept build of that very course is here.
    Kept,
}

/// A mod installed here as a replay's are weighed against it: its record, the pieces of its files
/// now (`race_uses::pieces_of`) and the mods it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub record: ModRecord,
    pub pieces: Vec<Piece>,
    pub depends: Vec<ModId>,
}

impl Report {
    /// The replay was made with no mod at all.
    pub fn unmodified(&self) -> bool {
        self.lines.is_empty()
    }
}

/// `replay`'s mods against `installed`, the mods this install can switch in (every one that
/// passed its checks, on or off), each of them counting. The mods switched on now do not matter: a
/// replay is played with exactly its own set.
pub fn check(replay: &[ModRecord], installed: &[ModRecord]) -> Report {
    let installed: Vec<Installed> = installed
        .iter()
        .map(|record| Installed {
            record: record.clone(),
            pieces: Vec::new(),
            depends: Vec::new(),
        })
        .collect();
    check_with(replay, &installed, Weigh::Every)
}

/// The mods of an older replay's `replay` that its race of `uses` needs, by the files installed
/// here: each it names that decides something the race used, and every mod those need.
fn needed_here(replay: &[ModRecord], installed: &[Installed], uses: &Uses) -> BTreeSet<ModId> {
    let named = |h: &&Installed| replay.iter().any(|r| r.id == h.record.id);
    let weighed: Vec<Weighed<'_>> = installed
        .iter()
        .map(|h| Weighed {
            id: &h.record.id,
            // A mod the replay does not name is there only as another's need.
            pieces: if named(&h) { &h.pieces } else { &[] },
            depends: &h.depends,
        })
        .collect();
    needed(&weighed, uses).into_iter().cloned().collect()
}

/// `replay`'s mods against `installed`, weighed as `weigh` says.
pub fn check_with(replay: &[ModRecord], installed: &[Installed], weigh: Weigh<'_>) -> Report {
    let (needed, may_ask) = match weigh {
        Weigh::Race {
            uses,
            needed_only: false,
            ..
        } => (Some(needed_here(replay, installed, uses)), true),
        Weigh::Race {
            needed_only: true, ..
        }
        | Weigh::Every => (None, false),
    };
    let race = match weigh {
        Weigh::Race { uses, course, .. } => Some((uses, course)),
        Weigh::Every => None,
    };
    let lines = replay
        .iter()
        .map(|record| {
            let standing = match installed.iter().find(|h| h.record.id == record.id) {
                None => Standing::Missing,
                Some(h) if needed.as_ref().is_some_and(|n| !n.contains(&record.id)) => {
                    Standing::Unused {
                        here: h.record.version,
                    }
                }
                Some(Installed {
                    record: h, pieces, ..
                }) => {
                    let behaviour = record.changes_play() || h.changes_play();
                    if behaviour && h.fingerprint != record.fingerprint {
                        match race {
                            Some((uses, course))
                                if course != BuiltCourse::Unrecorded
                                    && uses.only_for_course(&h.id, pieces) =>
                            {
                                Standing::ByCourse {
                                    here: h.version,
                                    kept: course == BuiltCourse::Kept,
                                }
                            }
                            _ => Standing::Changed {
                                here: h.version,
                                gone: race.and_then(|(uses, _)| uses.gone(&h.id, pieces)),
                            },
                        }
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
    Report {
        lines,
        may_ask,
        ask_changed: race.is_some(),
    }
}

impl Report {
    /// Why the replay cannot be played with the mods installed, in words; none when it can: a
    /// mod that changes how the game plays must be installed with the same behaviour files (a
    /// mod of looks only may be missing).
    pub fn refusal(&self) -> Option<String> {
        self.refusal_of(REPLAY)
    }

    /// `refusal` for a file called `what` (`REPLAY`, `SAVED_GAME`): the words name it.
    pub fn refusal_of(&self, what: &str) -> Option<String> {
        self.lines.iter().find_map(|line| {
            let record = &line.record;
            if line.standing.plays_the_same(record) || self.asked(line) {
                return None;
            }
            Some(match &line.standing {
                Standing::Changed {
                    here,
                    gone: Some(gone),
                } => format!(
                    "the {what} was made with the mod `{}` {}, and in its files here (version {here}) {gone}",
                    record.id, record.version
                ),
                Standing::Changed { here, gone: None } => format!(
                    "the {what} was made with the mod `{}` {}, but its files here (version {here}) play differently",
                    record.id, record.version
                ),
                _ => format!(
                    "the {what} was made with the mod `{}` {}, which is not installed here",
                    record.id, record.version
                ),
            })
        })
    }

    /// Whether `line` is a mod the player is asked about instead of the replay being refused.
    fn asked(&self, line: &Line) -> bool {
        match &line.standing {
            Standing::Missing => self.may_ask,
            Standing::Changed { gone: None, .. } => self.ask_changed,
            _ => false,
        }
    }

    /// The mods that change play the replay keeps and that cannot be checked here: missing
    /// (not installed, or refused by their checks) from an older replay, which may not have been
    /// used by its race, or used by the race and with other files here. The player is asked
    /// whether to watch it anyway; it may play differently, which its own checks then tell.
    pub fn unchecked(&self) -> Vec<&ModRecord> {
        self.lines
            .iter()
            .filter(|line| !line.standing.plays_the_same(&line.record) && self.asked(line))
            .map(|line| &line.record)
            .collect()
    }

    /// The mods `unchecked` names, each with what is not known of it, for the question.
    pub fn questions(&self) -> Vec<Question> {
        self.lines
            .iter()
            .filter(|line| !line.standing.plays_the_same(&line.record) && self.asked(line))
            .map(|line| Question {
                id: line.record.id.clone(),
                version: line.record.version.to_string(),
                here: match &line.standing {
                    Standing::Changed { here, .. } => Some(here.to_string()),
                    _ => None,
                },
            })
            .collect()
    }

    /// Whether the replay plays as it was made.
    pub fn playable(&self) -> bool {
        self.refusal().is_none() && self.unchecked().is_empty()
    }

    /// The mods to have in force for the replay, in the replay's order: those of its mods that are
    /// installed (a mod of looks only that is not is left out), those with other files here
    /// included when the player is asked about them. The player's own list is set aside
    /// meanwhile. Nothing for a replay made with no mod.
    pub fn switch_in(&self) -> Vec<ModId> {
        self.lines
            .iter()
            .filter(|line| {
                line.standing.switchable()
                    || (matches!(line.standing, Standing::Changed { .. }) && self.asked(line))
            })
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
            let mut what = areas_text(&record.behaviour_areas());
            if !record.settings.is_empty() {
                if !what.is_empty() {
                    what.push_str(", ");
                }
                what.push_str("settings");
            }
            format!("changes play ({what})")
        } else {
            "looks only".to_string()
        };
        let here = match standing {
            Standing::Same => "installed here, the same".to_string(),
            Standing::Missing => "not installed here".to_string(),
            Standing::Changed { here, .. } => format!("version {here} here, with other files"),
            Standing::ByCourse { here, kept: true } => format!(
                "version {here} here, with other files; the course the race was built on is kept here"
            ),
            Standing::ByCourse { here, kept: false } => format!(
                "version {here} here, with other files of which the race used only its course: built again, its hash decides"
            ),
            Standing::Differs { here } => format!("version {here} here (plays the same)"),
            Standing::Unused { here } => {
                format!("version {here} here, which decides nothing this race used: left out")
            }
        };
        out.push(format!(
            "- {} {}: {kind}; {here}",
            record.id, record.version
        ));
        if !record.settings.is_empty() {
            let values: Vec<String> = record
                .settings
                .iter()
                .map(|(id, value)| format!("{id} = {value}"))
                .collect();
            out.push(format!("  set to {} for the replay", values.join(", ")));
        }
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
    let unchecked = report.unchecked();
    match report.refusal() {
        Some(why) => out.push(format!("It cannot be played here: {why}.")),
        None if !unchecked.is_empty() => out.push(format!(
            "Not here as the race had them: {}. It can be watched anyway, and may then play differently.",
            report
                .questions()
                .iter()
                .map(Question::log_text)
                .collect::<Vec<_>>()
                .join(", ")
        )),
        None => out.push(
            "It is played with exactly the mods it needs, whatever is switched on.".into(),
        ),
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
            settings: Vec::new(),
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

    fn with_settings(mut r: ModRecord, settings: &[(&str, &str)]) -> ModRecord {
        r.settings = settings
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect();
        r
    }

    #[test]
    fn settings_follow_the_records_as_text_and_a_file_without_them_is_unchanged() {
        let plain = vec![cars("wales", 7), looks("skins", 2)];
        assert_eq!(to_bytes(&plain).len(), 4 + 2 * RECORD_LEN);
        let list = vec![
            with_settings(looks("skins", 2), &[("grip", "6"), ("sky", "wet")]),
            cars("wales", 7),
            with_settings(cars("other", 1), &[("night", "true")]),
        ];
        let bytes = to_bytes(&list);
        assert_eq!(
            &bytes[4 + 3 * RECORD_LEN..],
            b"skins grip=6\nskins sky=wet\nother night=true\n"
        );
        assert_eq!(from_bytes(&bytes), Some(list));
    }

    #[test]
    fn damaged_settings_are_not_read() {
        let base = to_bytes(&[cars("wales", 7)]);
        let with = |tail: &[u8]| [base.clone(), tail.to_vec()].concat();
        assert!(from_bytes(&with(b"wales grip=6\n")).is_some());
        for bad in [
            &b"wales grip=6"[..],
            b"gone grip=6\n",
            b"wales grip=6\nwales grip=7\n",
            b"wales grip\n",
            b"wales =6\n",
            b"wales Grip=6\n",
            b"wales grip=\n",
            b"wales grip=6 7\n",
            b"wales grip=\xFF\n",
            b"\n",
        ] {
            assert!(from_bytes(&with(bad)).is_none(), "{bad:?}");
        }
        assert!(from_bytes(&with(&vec![b'a'; MOST_SETTINGS_TEXT + 1])).is_none());
    }

    #[test]
    fn a_setting_that_changes_play_makes_the_mod_one_that_changes_play() {
        let looks_only = looks("skins", 1);
        assert!(!looks_only.changes_play());
        let set = with_settings(looks("skins", 1), &[("grip", "6")]);
        assert!(set.changes_play());
        // So a replay made with one is refused where the mod is missing or its files differ.
        assert!(!check(std::slice::from_ref(&set), &[]).playable());
        let mut other = set.clone();
        other.fingerprint = Fingerprint(5);
        assert!(!check(std::slice::from_ref(&set), &[other]).playable());
        // The same mod with other values is the same mod: the values are set for the replay.
        let here = with_settings(looks("skins", 1), &[("grip", "2")]);
        let report = check(std::slice::from_ref(&set), &[here]);
        assert_eq!(report.lines[0].standing, Standing::Same);
        assert_eq!(report.switch_in().len(), 1);
    }

    #[test]
    fn the_window_says_which_values_a_replay_is_played_with() {
        let set = with_settings(looks("skins", 1), &[("grip", "6"), ("sky", "wet")]);
        let text = describe(
            &check(std::slice::from_ref(&set), std::slice::from_ref(&set)),
            None,
        )
        .join("\n");
        assert!(text.contains("skins 1.1.0: changes play (settings); installed here, the same"));
        assert!(text.contains("set to grip = 6, sky = wet for the replay"));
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

    fn installed(record: ModRecord, pieces: &[Piece], depends: &[&str]) -> Installed {
        Installed {
            record,
            pieces: pieces.to_vec(),
            depends: depends.iter().map(|d| ModId::new(d).unwrap()).collect(),
        }
    }

    fn connected_race() -> Uses {
        let mut uses = Uses::default();
        uses.game_stages.insert(41);
        uses.builder = Some("connected".into());
        uses.rally = Some("connected:jim_clark".parse().unwrap());
        uses
    }

    #[test]
    fn an_older_replay_passes_over_a_mod_its_race_did_not_use() {
        // The owner's case: a connected rally's replay that kept a stage mod in force beside it,
        // since edited.
        let replay = [cars("connected", 1), cars("track_mod", 2), cars("pack", 3)];
        let here = [
            installed(cars("connected", 1), &[Piece::Builder], &["pack"]),
            installed(
                cars("track_mod", 99),
                &[
                    Piece::Stage("mod-track".into()),
                    Piece::Rally("mod_rally".into()),
                ],
                &[],
            ),
            installed(cars("pack", 3), &[], &[]),
        ];
        let uses = connected_race();
        let old = Weigh::Race {
            uses: &uses,
            needed_only: false,
            course: BuiltCourse::Unrecorded,
        };
        let report = check_with(&replay, &here, old);
        assert_eq!(
            report.lines[1].standing,
            Standing::Unused {
                here: cars("x", 0).version
            }
        );
        assert!(report.playable(), "{:?}", report.refusal());
        // What the race needs is switched in: the builder and what it depends on.
        let ids: Vec<String> = report.switch_in().iter().map(ToString::to_string).collect();
        assert_eq!(ids, ["connected", "pack"]);
        // The same mod used by the race and changed is asked about, and switched in when the
        // player watches anyway; with a kept build of the race's course it plays the same.
        let mut built = here.clone();
        built[0].record.fingerprint = Fingerprint(7);
        let report = check_with(&replay, &built, old);
        assert_eq!(report.refusal(), None);
        let asked: Vec<&str> = report.unchecked().iter().map(|r| r.id.as_str()).collect();
        assert_eq!(asked, ["connected"]);
        let question = &report.questions()[0];
        assert!(question.here.is_some());
        assert!(question.log_text().contains("with other files"));
        let ids: Vec<String> = report.switch_in().iter().map(ToString::to_string).collect();
        assert_eq!(ids, ["connected", "pack"]);
        let kept = Weigh::Race {
            uses: &uses,
            needed_only: false,
            course: BuiltCourse::Kept,
        };
        let report = check_with(&replay, &built, kept);
        assert_eq!(
            report.lines[0].standing,
            Standing::ByCourse {
                here: cars("x", 0).version,
                kept: true
            }
        );
        assert!(report.playable());
        // With the course's hash and no kept build, the course is built again and the hash
        // decides: no question now, whatever else of the mod changed.
        let recorded = Weigh::Race {
            uses: &uses,
            needed_only: false,
            course: BuiltCourse::Recorded,
        };
        let report = check_with(&replay, &built, recorded);
        assert_eq!(
            report.lines[0].standing,
            Standing::ByCourse {
                here: cars("x", 0).version,
                kept: false
            }
        );
        assert!(report.playable());
        assert!(report.unchecked().is_empty());
        let ids: Vec<String> = report.switch_in().iter().map(ToString::to_string).collect();
        assert_eq!(ids, ["connected", "pack"]);
        // A newer replay keeps only what its race needed: each of those changed is asked about.
        let new = Weigh::Race {
            uses: &uses,
            needed_only: true,
            course: BuiltCourse::Unrecorded,
        };
        let report = check_with(&replay, &here, new);
        assert_eq!(report.refusal(), None);
        let asked: Vec<&str> = report.unchecked().iter().map(|r| r.id.as_str()).collect();
        assert_eq!(asked, ["track_mod"]);
        // A mod whose stage the race was driven on is gone refuses, naming it.
        let mut on_stage = Uses::default();
        on_stage
            .mod_stages
            .insert("track_mod:mod-track".parse().unwrap());
        let stage_race = Weigh::Race {
            uses: &on_stage,
            needed_only: true,
            course: BuiltCourse::Unrecorded,
        };
        let mut no_stage = here.clone();
        no_stage[1].pieces = vec![Piece::Rally("mod_rally".into())];
        let why = check_with(&replay, &no_stage, stage_race)
            .refusal()
            .unwrap();
        assert!(why.contains("its stage `mod-track`"), "{why}");
        // A saved game weighs every mod.
        let saved = check_with(&replay, &here, Weigh::Every);
        assert!(saved.refusal().is_some());
        // Its refusal names it as what it is.
        let why = saved.refusal_of(SAVED_GAME).unwrap();
        assert!(
            why.starts_with("the saved game was made with the mod"),
            "{why}"
        );
        assert!(saved.refusal().unwrap().starts_with("the replay was made"));
    }

    #[test]
    fn a_setting_reaches_a_race_only_through_the_files_that_bind_it() {
        // A game stage raced with the connected mod's damage setting in force: the setting is
        // bound only in the mod's own rally, which the race was not in.
        let mut played = cars("connected", 1);
        played.settings = vec![("damage".to_owned(), "third".to_owned())];
        let replay = [played];
        let mut uses = Uses::default();
        uses.game_stages.insert(41);
        let old = Weigh::Race {
            uses: &uses,
            needed_only: false,
            course: BuiltCourse::Unrecorded,
        };
        let pieces = [Piece::Builder, Piece::Rally("connected".into())];
        let changed = [installed(cars("connected", 7), &pieces, &[])];
        let report = check_with(&replay, &changed, old);
        assert!(report.playable(), "{:?}", report.refusal());
        assert!(report.switch_in().is_empty());
        // In the rally that binds it, the mod changed is asked about.
        uses.rally = Some("connected:connected".parse().unwrap());
        let in_rally = Weigh::Race {
            uses: &uses,
            needed_only: false,
            course: BuiltCourse::Unrecorded,
        };
        let report = check_with(&replay, &changed, in_rally);
        assert_eq!(report.refusal(), None);
        assert_eq!(report.unchecked().len(), 1);
    }

    #[test]
    fn an_older_replay_asks_about_a_missing_mod_and_a_newer_one_refuses() {
        let replay = [cars("connected", 1), cars("gone", 2), looks("skins", 0)];
        let here = [installed(cars("connected", 1), &[Piece::Builder], &[])];
        let uses = connected_race();
        let old = check_with(
            &replay,
            &here,
            Weigh::Race {
                uses: &uses,
                needed_only: false,
                course: BuiltCourse::Unrecorded,
            },
        );
        assert_eq!(old.refusal(), None);
        // A looks mod missing is left out without a question.
        let asked: Vec<&str> = old.unchecked().iter().map(|r| r.id.as_str()).collect();
        assert_eq!(asked, ["gone"]);
        assert!(!old.playable());
        assert!(describe(&old, None).last().unwrap().contains("gone"));
        let new = check_with(
            &replay,
            &here,
            Weigh::Race {
                uses: &uses,
                needed_only: true,
                course: BuiltCourse::Unrecorded,
            },
        );
        assert!(new.refusal().unwrap().contains("gone"));
        assert!(new.unchecked().is_empty());
    }
}
