//! What a replay (and a network game) keeps of a course a program built: which program, with which
//! inputs, and the hash of the course it gave. The course itself is not kept (it is tens of
//! megabytes): whoever plays the replay builds it again, or reads the kept build, and the hash says
//! whether it is the course the race was made on.

use super::key::{Digest, HOST_REVISION};
use super::output::StageInput;
use crate::mods::rally::{Damage, ResolvedRules};

/// The record's version; a record of another is not read.
const VERSION: u16 = 1;

/// The longest text the record holds (a mod id, a rally's id, a setting's name).
const MAX_TEXT: usize = 255;
/// The most stages and arguments a record holds.
const MOST_ITEMS: usize = 4096;

/// The course program a race was built by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramRecord {
    /// The mod whose program built the course.
    pub mod_id: String,
    /// The rally's content id (for what the player is told).
    pub rally: String,
    /// The program's module.
    pub module: Digest,
    /// The API version the program was built for.
    pub api: u32,
    /// The game's host revision the build was made with.
    pub host_revision: u32,
    /// The numbers the rally gave the program.
    pub args: Vec<(String, i64)>,
    /// The stages, in the order driven.
    pub stages: Vec<StageInput>,
    /// The document the drive's hand work was read from (its key, the way included), when the
    /// race was driven on a drive that has one. A record from before documents were named by
    /// drives has none: the program names it from the stages as it did.
    pub document: Option<String>,
    /// The hash of the program's output block: the course the race was made on.
    pub course: Digest,
    /// The rules of play the race was driven under (they change the wear and the tyres).
    pub rules: ResolvedRules,
}

/// A text as the record holds it: its length in one byte, then its bytes. A text longer than
/// `MAX_TEXT` bytes is cut at a character's start, so what is written always reads back.
fn put_text(out: &mut Vec<u8>, text: &str) {
    let mut cut = text.len().min(MAX_TEXT);
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let bytes = &text.as_bytes()[..cut];
    out.push(bytes.len() as u8);
    out.extend(bytes);
}

impl ProgramRecord {
    /// The record as a file keeps it.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = VERSION.to_le_bytes().to_vec();
        put_text(&mut out, &self.mod_id);
        put_text(&mut out, &self.rally);
        out.extend(self.module.0);
        out.extend(self.api.to_le_bytes());
        out.extend(self.host_revision.to_le_bytes());
        out.extend((self.args.len() as u32).to_le_bytes());
        for (name, value) in &self.args {
            put_text(&mut out, name);
            out.extend(value.to_le_bytes());
        }
        out.extend((self.stages.len() as u32).to_le_bytes());
        for stage in &self.stages {
            out.extend(stage.place.to_le_bytes());
            out.push(u8::from(stage.backwards));
            put_text(&mut out, stage.mod_stage.as_deref().unwrap_or(""));
        }
        out.extend(self.course.0);
        out.push(match self.rules.damage {
            Damage::AsStage => 0,
            Damage::Full => 1,
            Damage::Third => 2,
            Damage::Half => 3,
        });
        out.push(u8::from(self.rules.tyres));
        put_text(&mut out, self.document.as_deref().unwrap_or(""));
        out
    }

    /// The record in `bytes`; none when they are not a record this game reads.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Self::read(bytes).map(|(record, _)| record)
    }

    /// The record `bytes` begin with and the bytes after it; none when they do not begin with a
    /// record this game reads.
    pub fn read(bytes: &[u8]) -> Option<(Self, &[u8])> {
        let mut at = Reader(bytes);
        let version = at.u16()?;
        if version != VERSION {
            return None;
        }
        let mod_id = at.text()?;
        let rally = at.text()?;
        let module = at.digest()?;
        let api = at.u32()?;
        let host_revision = at.u32()?;
        let count = at.u32()? as usize;
        if count > MOST_ITEMS {
            return None;
        }
        let mut args = Vec::new();
        for _ in 0..count {
            let name = at.text()?;
            let value = i64::from_le_bytes(at.take(8)?.try_into().ok()?);
            args.push((name, value));
        }
        let count = at.u32()? as usize;
        if count > MOST_ITEMS {
            return None;
        }
        let mut stages = Vec::new();
        for _ in 0..count {
            let place = at.u32()?;
            let backwards = at.take(1)?[0] != 0;
            let mod_stage = Some(at.text()?).filter(|name| !name.is_empty());
            stages.push(StageInput {
                place,
                backwards,
                mod_stage,
            });
        }
        let course = at.digest()?;
        let damage = match at.take(1)?[0] {
            0 => Damage::AsStage,
            1 => Damage::Full,
            2 => Damage::Third,
            3 => Damage::Half,
            _ => return None,
        };
        let tyres = match at.take(1)?[0] {
            0 => false,
            1 => true,
            _ => return None,
        };
        let document = Some(at.text()?).filter(|name| !name.is_empty());
        let record = Self {
            mod_id,
            rally,
            module,
            api,
            host_revision,
            args,
            stages,
            document,
            course,
            rules: ResolvedRules { damage, tyres },
        };
        Some((record, at.0))
    }

    /// Whether the program installed here is the one the record names, and the game builds as it
    /// did: `Err` is a reason for the player, ending "so the course may differ".
    pub fn check_program(&self, installed: &Digest) -> Result<(), String> {
        if self.module != *installed {
            return Err(format!(
                "was made with another version of the program of {} (program {}, this game has {})",
                self.mod_id,
                self.module.prefix(8),
                installed.prefix(8)
            ));
        }
        self.check_host()
    }

    /// Whether the game builds courses as it did when the record was made: `Err` is the reason.
    pub fn check_host(&self) -> Result<(), String> {
        if self.host_revision != HOST_REVISION {
            return Err(format!(
                "was made with another revision of the game's program host ({}, this game has {HOST_REVISION})",
                self.host_revision
            ));
        }
        Ok(())
    }

    /// Whether the course built is the one the record names: `Err` is the reason.
    pub fn check_course(&self, built: &Digest) -> Result<(), String> {
        if self.course == *built {
            Ok(())
        } else {
            Err(format!(
                "was made on a course that the program of {} built from other files (course {}, built now {})",
                self.mod_id,
                self.course.prefix(8),
                built.prefix(8)
            ))
        }
    }
}

/// Whether two machines of a network game race on the same course: the host's record and a
/// guest's, each none for a stage's own files. `Err` is the reason a guest is refused with.
pub fn agree(host: Option<&ProgramRecord>, guest: Option<&ProgramRecord>) -> Result<(), String> {
    match (host, guest) {
        (None, None) => Ok(()),
        (Some(h), None) => Err(format!(
            "the host's course is built by the program of {} and this machine's is not",
            h.mod_id
        )),
        (None, Some(g)) => Err(format!(
            "this machine's course is built by the program of {} and the host's is not",
            g.mod_id
        )),
        (Some(h), Some(g)) => {
            g.check_program(&h.module)
                .map_err(|why| format!("this machine's course {why} (the host's program)"))?;
            g.check_course(&h.course)
                .map_err(|why| format!("this machine's course {why}"))
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn text(&mut self) -> Option<String> {
        let len = usize::from(self.take(1)?[0]);
        String::from_utf8(self.take(len)?.to_vec()).ok()
    }

    fn digest(&mut self) -> Option<Digest> {
        Some(Digest(self.take(32)?.try_into().ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> ProgramRecord {
        ProgramRecord {
            mod_id: "connected".into(),
            rally: "connected:wales".into(),
            module: Digest::of(b"module"),
            api: 1,
            host_revision: HOST_REVISION,
            args: vec![("gates".into(), -3), ("seed".into(), 1 << 40)],
            stages: vec![StageInput::game(41, false), StageInput::game(42, true)],
            document: None,
            course: Digest::of(b"course"),
            rules: ResolvedRules {
                damage: Damage::Full,
                tyres: true,
            },
        }
    }

    #[test]
    fn a_record_round_trips() {
        assert_eq!(
            ProgramRecord::from_bytes(&record().to_bytes()),
            Some(record())
        );
    }

    /// A text past the record's room is cut where a character starts: the record still reads.
    #[test]
    fn a_text_too_long_is_cut_at_a_character_and_reads_back() {
        let mut long = record();
        // 254 bytes, then a two-byte character across the limit.
        long.document = Some(format!("{}\u{e9}tail", "d".repeat(MAX_TEXT - 1)));
        let back = ProgramRecord::from_bytes(&long.to_bytes()).expect("read back");
        assert_eq!(back.document, Some("d".repeat(MAX_TEXT - 1)));
    }

    /// Stages of mods and the document are kept.
    #[test]
    fn stages_of_mods_and_the_document_are_kept() {
        let mut mixed = record();
        mixed.stages.push(StageInput {
            place: 44,
            backwards: false,
            mod_stage: Some("flat".into()),
        });
        let bytes = mixed.to_bytes();
        assert_eq!(&bytes[..2], &VERSION.to_le_bytes());
        assert_eq!(ProgramRecord::from_bytes(&bytes), Some(mixed));
        let mut documented = record();
        documented.document = Some("wales_fwd".into());
        let bytes = documented.to_bytes();
        assert_eq!(&bytes[..2], &VERSION.to_le_bytes());
        assert_eq!(ProgramRecord::from_bytes(&bytes), Some(documented));
    }

    #[test]
    fn every_damage_rule_round_trips_and_the_first_two_keep_their_codes() {
        for damage in [Damage::AsStage, Damage::Third, Damage::Half, Damage::Full] {
            let mut kept = record();
            kept.rules.damage = damage;
            assert_eq!(ProgramRecord::from_bytes(&kept.to_bytes()), Some(kept));
        }
        let code = |damage| {
            let mut kept = record();
            kept.rules.damage = damage;
            kept.to_bytes()[kept.to_bytes().len() - 3]
        };
        assert_eq!((code(Damage::AsStage), code(Damage::Full)), (0, 1));
    }

    #[test]
    fn a_short_or_other_version_record_is_none() {
        let bytes = record().to_bytes();
        for cut in 0..bytes.len() {
            assert_eq!(ProgramRecord::from_bytes(&bytes[..cut]), None, "cut {cut}");
        }
        let mut other = bytes.clone();
        other[0] = VERSION as u8 + 2;
        assert_eq!(ProgramRecord::from_bytes(&other), None);
    }

    #[test]
    fn two_machines_agree_only_on_the_same_program_and_course() {
        let host = record();
        assert!(agree(None, None).is_ok());
        assert!(agree(Some(&host), Some(&record())).is_ok());
        assert!(
            agree(Some(&host), None)
                .unwrap_err()
                .contains("host's course is built")
        );
        assert!(
            agree(None, Some(&host))
                .unwrap_err()
                .contains("this machine's course is built")
        );
        let mut other = record();
        other.module = Digest::of(b"other module");
        assert!(
            agree(Some(&host), Some(&other))
                .unwrap_err()
                .contains("another version")
        );
        let mut other = record();
        other.course = Digest::of(b"other course");
        assert!(
            agree(Some(&host), Some(&other))
                .unwrap_err()
                .contains("built from other files")
        );
    }

    #[test]
    fn another_module_or_course_is_refused_with_its_reason() {
        let r = record();
        assert!(r.check_program(&r.module).is_ok());
        let why = r.check_program(&Digest::of(b"other")).unwrap_err();
        assert!(
            why.contains("another version of the program of connected"),
            "{why}"
        );
        assert!(r.check_course(&r.course).is_ok());
        let why = r.check_course(&Digest::of(b"other")).unwrap_err();
        assert!(why.contains("built from other files"), "{why}");
        let mut old = record();
        old.host_revision = HOST_REVISION + 1;
        assert!(old.check_program(&old.module).unwrap_err().contains("host"));
    }
}
