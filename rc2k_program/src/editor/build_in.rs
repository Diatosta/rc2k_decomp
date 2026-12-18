//! What a course builder is given when the stage editor asks it for the course of a mode
//! ([`BuildIn::editor`](crate::builder::BuildIn::editor)).
//!
//! A mode on a course a builder makes ([`ModeCourse::Built`](super::mode::ModeCourse::Built),
//! [`ModeCourse::BuiltInTwoPhases`](super::mode::ModeCourse::BuiltInTwoPhases)) is opened on a
//! target, the key of a drive's document. The game asks the mod's course builder for the course
//! with the target and the document's entries:
//!
//! - **The first phase** ([`EditorBuildIn::base`] is `None`): the whole course, from the rally's
//!   stages and the entries of [`Phase::BeforeBuild`]. The game
//!   keeps the answer on disk, by what shapes it (the stages, the target, the entries' kinds and
//!   values, the files the builder read), and asks again only when one of them changed. So the
//!   first phase is told no arguments of the rally and no entry ids.
//! - **The second phase** ([`EditorBuildIn::base`] is the first phase's answer), for a mode built
//!   in two phases: the first phase's course with the entries of
//!   [`Phase::AfterBuild`] applied. It runs after each change of
//!   such an entry, and once when the editor opens. It must keep the first phase's numbers: a face
//!   it takes away keeps its place (as a face nothing draws), a face it changes keeps its number,
//!   new faces and points come after the last. The editor then shows the change in place, with
//!   its camera and its selection kept.
//!
//! **A race** on a drive whose document has entries is built the same way, in the two phases: a
//! builder made with [`course_builder!`](crate::course_builder) is given the entries of the
//! drive's document in a race as in the editor, so the course raced is the course edited. The game
//! reads them from the documents of the mod's modes on a built course (the files the editor saves,
//! by [`DocumentSpec::template`](super::mode::DocumentSpec::template)). In a race the second phase
//! is told [`EditorBuildIn::pack`], and the first phase is told no arguments of the rally, as in
//! the editor. The faces and points a second phase adds after the last ones are in no cell of the
//! course file; for a race the game files every face into the cell of its first corner and every
//! point into its own (numbering them anew), so they are drawn and driven on. A drive whose document has no entries (or no file) is built in one call, with
//! [`BuildIn::editor`](crate::builder::BuildIn::editor) `None`.

use super::entry::Phase;
use crate::block::{Block, Fields};
use crate::tags::course_builder as tag;
use alloc::string::String;
use alloc::vec::Vec;

/// An entry of the mode's document, as a build is given it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EntryIn<'a> {
    /// The phase of the entry's kind: the first phase is given the entries of
    /// [`Phase::BeforeBuild`], the second those of [`Phase::AfterBuild`].
    pub phase: Phase,
    /// The entry's kind ([`EntryKind::id`](super::entry::EntryKind::id)).
    pub kind: u16,
    /// In the second phase, the number that names the entry: in the editor its id
    /// ([`EntryRecord::id`](super::query::EntryRecord::id)). A builder that leaves the entry out
    /// names it by this ([`Skipped`](crate::built::Skipped)). 0 in the first phase.
    pub id: u32,
    /// The values of its fields: [`decode_payload`](super::entry::decode_payload) reads them.
    pub payload: &'a [u8],
}

impl<'a> EntryIn<'a> {
    /// An entry of `kind` in `phase`, numbered `id`, with its payload.
    #[doc(hidden)]
    pub fn new(phase: Phase, kind: u16, id: u32, payload: &'a [u8]) -> EntryIn<'a> {
        EntryIn {
            phase,
            kind,
            id,
            payload,
        }
    }
}

/// What a course builder is given beside the rally's stages when the course is a mode's
/// ([`BuildIn::editor`](crate::builder::BuildIn::editor)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EditorBuildIn<'a> {
    /// The target's key: the drive's document the mode was opened on (`wales_fwd`), 1 to
    /// [`MAX_EDITOR_TARGET_BYTES`](crate::limits::MAX_EDITOR_TARGET_BYTES) of `a-z 0-9 _ -`.
    pub target: &'a str,
    /// In the second phase, the first phase's answer as it was given: read it with
    /// [`Course::parse`](crate::builder::Course::parse). `None` in the first phase.
    pub base: Option<&'a [u8]>,
    /// In the second phase of a race's build: the course is for the race, so the first phase's
    /// numbers need not be kept (the faces taken away may go). `false` in the editor, and in the
    /// first phase.
    pub pack: bool,
    /// The document's entries of the phase, in the document's order.
    pub entries: Vec<EntryIn<'a>>,
}

impl<'a> EditorBuildIn<'a> {
    /// The editor's records of `input`: `None` for a build that is not the editor's (a race's).
    /// Refused: records that are not what the format says.
    #[doc(hidden)]
    pub fn parse(input: &'a [u8]) -> Result<Option<Self>, String> {
        let block = Block::parse(input).map_err(|e| alloc::format!("the input: {e}"))?;
        let Some(target) = block
            .optional(tag::IN_TARGET)
            .map_err(|e| alloc::format!("the input's target: {e}"))?
        else {
            return Ok(None);
        };
        let target =
            core::str::from_utf8(target).map_err(|_| String::from("the target is not text"))?;
        let base = block
            .optional(tag::IN_EDIT_BASE)
            .map_err(|e| alloc::format!("the input's base: {e}"))?;
        let mut entries = Vec::new();
        for data in block.all(tag::IN_ENTRY) {
            let mut f = Fields::new(data);
            let (Some(phase), Some(kind), Some(id)) = (f.u8(), f.u16(), f.u32()) else {
                return Err(String::from("an entry of the input is cut short"));
            };
            let phase =
                Phase::from_code(phase).ok_or_else(|| String::from("an entry of no phase"))?;
            let payload = f.bytes(f.left()).unwrap_or_default();
            entries.push(EntryIn {
                phase,
                kind,
                id,
                payload,
            });
        }
        let pack = block
            .optional(tag::IN_EDIT_PACK)
            .map_err(|e| alloc::format!("the input's pack flag: {e}"))?
            .is_some();
        Ok(Some(Self {
            target,
            base,
            pack,
            entries,
        }))
    }
}

/// Whether the game asks, of a race's input, for the plan of its build (`tag::IN_RACE_PLAN`).
#[doc(hidden)]
pub fn plan_asked(input: &[u8]) -> Result<bool, String> {
    let block = Block::parse(input).map_err(|e| alloc::format!("the input: {e}"))?;
    Ok(block
        .optional(tag::IN_RACE_PLAN)
        .map_err(|e| alloc::format!("the input's plan flag: {e}"))?
        .is_some())
}

/// What a builder answers to the plan of a race's build: the document it reads, so that the game
/// builds the course in the editor's two phases.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RacePlan<'a> {
    /// The document's target.
    pub target: &'a str,
    /// Its entries, when the program reads the document itself.
    pub entries: Vec<EntryIn<'a>>,
    /// The entries are those of the target's documents of the mod's modes on a built course,
    /// which the game reads (`entries` is then empty).
    pub mode_documents: bool,
}

impl<'a> RacePlan<'a> {
    /// The plan of a race on `target` with these entries, read by the program.
    pub fn new(target: &'a str, entries: Vec<EntryIn<'a>>) -> RacePlan<'a> {
        RacePlan {
            target,
            entries,
            mode_documents: false,
        }
    }

    /// The plan of a race on `target` whose entries the game reads from the mod's modes'
    /// documents: what [`course_builder!`](crate::course_builder) answers.
    pub fn of_mode_documents(target: &'a str) -> RacePlan<'a> {
        RacePlan {
            target,
            entries: Vec::new(),
            mode_documents: true,
        }
    }
}

impl<'a> RacePlan<'a> {
    /// The answer as a block.
    pub fn write(&self) -> Result<Vec<u8>, crate::block::BlockError> {
        let mut block = crate::block::BlockWriter::new();
        block.record(tag::OUT_PLAN_TARGET, self.target.as_bytes())?;
        if self.mode_documents {
            block.record(tag::OUT_PLAN_MODE_DOCUMENTS, &[])?;
        }
        for entry in &self.entries {
            let mut data = alloc::vec![entry.phase.code()];
            data.extend_from_slice(&entry.kind.to_le_bytes());
            data.extend_from_slice(&entry.id.to_le_bytes());
            data.extend_from_slice(entry.payload);
            block.record(tag::OUT_PLAN_ENTRY, &data)?;
        }
        Ok(block.finish())
    }

    /// The plan an answer holds: `None` when it has no target (a program that does not know the
    /// plan answers with its whole course, and a build with no document with an empty plan).
    /// Refused: records that are not what the format says.
    #[doc(hidden)]
    pub fn read(output: &'a [u8]) -> Result<Option<Self>, String> {
        let block = Block::parse(output).map_err(|e| alloc::format!("the plan: {e}"))?;
        let Some(target) = block
            .optional(tag::OUT_PLAN_TARGET)
            .map_err(|e| alloc::format!("the plan's target: {e}"))?
        else {
            return Ok(None);
        };
        let target = core::str::from_utf8(target)
            .map_err(|_| String::from("the plan's target is not text"))?;
        let mut entries = Vec::new();
        for data in block.all(tag::OUT_PLAN_ENTRY) {
            let mut f = Fields::new(data);
            let (Some(phase), Some(kind), Some(id)) = (f.u8(), f.u16(), f.u32()) else {
                return Err(String::from("an entry of the plan is cut short"));
            };
            let phase = Phase::from_code(phase)
                .ok_or_else(|| String::from("an entry of the plan of no phase"))?;
            let payload = f.bytes(f.left()).unwrap_or_default();
            entries.push(EntryIn {
                phase,
                kind,
                id,
                payload,
            });
        }
        let mode_documents = block
            .optional(tag::OUT_PLAN_MODE_DOCUMENTS)
            .map_err(|e| alloc::format!("the plan's documents flag: {e}"))?
            .is_some();
        if mode_documents && !entries.is_empty() {
            return Err(String::from(
                "the plan both lists entries and leaves them to the modes' documents",
            ));
        }
        Ok(Some(Self {
            target,
            entries,
            mode_documents,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::BlockWriter;

    #[test]
    fn the_editor_records_are_read_and_a_race_has_none() {
        let mut block = BlockWriter::new();
        block.record_u32(tag::IN_REVISION, 1);
        assert_eq!(EditorBuildIn::parse(&block.clone().finish()), Ok(None));
        block.record(tag::IN_TARGET, b"plain").unwrap();
        block.record(tag::IN_EDIT_BASE, &[1, 2, 3]).unwrap();
        block
            .record(tag::IN_ENTRY, &[1, 5, 0, 9, 0, 0, 0, 0xAA, 0xBB])
            .unwrap();
        let bytes = block.finish();
        let read = EditorBuildIn::parse(&bytes).unwrap().unwrap();
        assert_eq!(read.target, "plain");
        assert_eq!(read.base, Some(&[1u8, 2, 3][..]));
        assert!(!read.pack);
        assert_eq!(
            read.entries,
            [EntryIn {
                phase: Phase::AfterBuild,
                kind: 5,
                id: 9,
                payload: &[0xAA, 0xBB]
            }]
        );
    }

    #[test]
    fn a_plan_is_asked_for_and_answered_with_the_documents_entries() {
        let mut block = BlockWriter::new();
        block.record_u32(tag::IN_REVISION, 1);
        assert_eq!(plan_asked(&block.clone().finish()), Ok(false));
        block.record(tag::IN_RACE_PLAN, &[]).unwrap();
        assert_eq!(plan_asked(&block.finish()), Ok(true));
        let plan = RacePlan::new(
            "wales_fwd",
            alloc::vec![EntryIn {
                phase: Phase::BeforeBuild,
                kind: 8,
                id: 3,
                payload: &[1, 2],
            }],
        );
        let bytes = plan.write().unwrap();
        assert_eq!(RacePlan::read(&bytes), Ok(Some(plan)));
        // A plan that leaves the entries to the game's reading of the modes' documents.
        let documents = RacePlan::of_mode_documents("sample_fwd");
        let bytes = documents.write().unwrap();
        assert_eq!(RacePlan::read(&bytes), Ok(Some(documents)));
        // Both at once is refused.
        let mut both = BlockWriter::new();
        both.record(tag::OUT_PLAN_TARGET, b"sample_fwd").unwrap();
        both.record(tag::OUT_PLAN_MODE_DOCUMENTS, &[]).unwrap();
        both.record(tag::OUT_PLAN_ENTRY, &[1, 8, 0, 3, 0, 0, 0])
            .unwrap();
        assert!(RacePlan::read(&both.finish()).is_err());
        // A whole course (a program that does not know the plan) is no plan.
        let mut course = BlockWriter::new();
        course.record(tag::OUT_COURSE, &[1]).unwrap();
        assert_eq!(RacePlan::read(&course.finish()), Ok(None));
    }

    #[test]
    fn records_that_do_not_fit_are_refused() {
        let mut block = BlockWriter::new();
        block.record(tag::IN_TARGET, b"plain").unwrap();
        block.record(tag::IN_ENTRY, &[1, 5]).unwrap();
        assert!(EditorBuildIn::parse(&block.finish()).is_err());
    }
}
