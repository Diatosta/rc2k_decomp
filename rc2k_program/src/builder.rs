//! What a course builder is given and what it answers: the typed form of
//! [`Event::CourseBuild`](crate::event::Event::CourseBuild).
//!
//! A course builder is a program that builds the course a race is driven on, from stages' files.
//! A rally of a mod names it in its file (`[course] program = "<mod>:course_builder"`), with the
//! stages the course is made from and, if the builder takes any, arguments. When the player picks
//! that rally the game calls the builder's one function with a [`BuildIn`] and takes the
//! [`Course`] it returns. A program may also start a race on a course a builder makes
//! ([`CourseRef::Source`](crate::action::CourseRef::Source)): the program gives the stages and
//! the arguments, and the builder is called the same way. What a builder makes of its stages is its own business: one of them
//! chosen by an argument, several in a row, parts of each, a route decided by a seed.
//!
//! # The smallest course builder, from start to finish
//!
//! A mod `pick_stage` whose builder answers one of the rally's stages as the whole course; the
//! rally says which with an argument.
//!
//! `mod.toml`, in the mod's folder, declares the program:
//!
//! ```toml
//! id = "pick_stage"
//! name = "Pick a stage"
//! version = "1.0.0"
//! author = "Your name"
//!
//! [[programs]]
//! file = "programs/pick_stage.wasm"
//! api = 1
//! kind = "course_builder"
//! ```
//!
//! `rallies/either.toml` is a rally that names the builder, two stages and one argument:
//!
//! ```toml
//! name = "Either stage"
//! description = "One of two Welsh stages: the mod's program says which."
//!
//! [course]
//! program = "pick_stage:course_builder"
//!
//! [course.args]
//! stage = 2          # the builder's argument: which of the stages below is driven
//!
//! [[stage]]
//! course = 41        # the game's stage 41
//!
//! [[stage]]
//! course = 42
//! ```
//!
//! `src/lib.rs` is the builder. It reads its argument and its stages from the [`BuildIn`], reads
//! the chosen stage's two files from the game, and returns them as a [`Course`]:
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::builder::{Bank, BuildIn, Course, Line, LineRole, Section};
//! use rc2k_program::guest::{self, Failure};
//!
//! /// The object slot a stage draws its own sky from.
//! const STAGE_SKY: u32 = 1;
//!
//! /// Called by the game when it needs the course of a rally that names this builder.
//! fn build_course(job: BuildIn) -> Result<Course, Failure> {
//!     // `[course.args] stage = 2` of the rally file: which stage to drive, counted from 1.
//!     let wanted = job.arg("stage").ok_or("the rally gives no `stage` argument")?;
//!     // The rally's `[[stage]]`s, in the file's order.
//!     let stage = usize::try_from(wanted - 1)
//!         .ok()
//!         .and_then(|index| job.stages.get(index))
//!         .ok_or_else(|| format!("the rally has no stage {wanted}"))?;
//!
//!     // The loading bar: none of two steps done.
//!     guest::progress(0, 2)?;
//!     // The stage's course file (its faces, objects and checkpoints)...
//!     let course_file = guest::read_file(&stage.course_file())?;
//!     guest::progress(1, 2)?;
//!     // ...and its preferences (its light, its fog, its sounds).
//!     let preferences = guest::read_file(&stage.preferences_file())?;
//!
//!     // The checkpoints along the road, and which of them are timed (the start line, the
//!     // splits, the finish line).
//!     let route = route_of(&course_file, stage.backwards)?;
//!
//!     let mut course = Course::new(course_file);
//!     // One look for the whole course: the stage's own sky and preferences...
//!     course.banks.push(Bank::new(STAGE_SKY, &preferences));
//!     // ...from the first checkpoint to the last.
//!     course.sections.push(Section::new(0, route.checkpoints - 1, 0));
//!     // The first timed checkpoint is the start line, the last the finish, the others splits.
//!     for (index, checkpoint) in route.timed.iter().enumerate() {
//!         let role = if index == 0 {
//!             LineRole::Start
//!         } else if index + 1 == route.timed.len() {
//!             LineRole::Finish
//!         } else {
//!             LineRole::Split
//!         };
//!         course.lines.push(Line::new(role, *checkpoint));
//!     }
//!     // A line for the game's log.
//!     course.report = format!("stage {} of the rally, {} checkpoints\n", wanted, route.checkpoints);
//!     guest::progress(2, 2)?;
//!     Ok(course)
//! }
//!
//! /// What `build_course` needs to know of a course file's road.
//! struct Route {
//!     /// How many checkpoints the road has.
//!     checkpoints: u32,
//!     /// The timed ones, counted along the road from 0.
//!     timed: Vec<u32>,
//! }
//!
//! /// Walks the chain of checkpoints of a course file (the wiki's page "Course files" has the
//! /// format): each checkpoint is a face that names the next one.
//! fn route_of(course_file: &[u8], backwards: bool) -> Result<Route, Failure> {
//!     const HEADER_BYTES: usize = 0x100;
//!     const CELL_BYTES: usize = 0x20;
//!     const FACE_BYTES: usize = 0x40;
//!     /// A face that is a marker, and the two kinds of marker that are checkpoints.
//!     const MARKER: u8 = 0xFF;
//!     const CHECKPOINT_FORWARDS: u8 = 0x3E;
//!     const CHECKPOINT_BACKWARDS: u8 = 0x3D;
//!     /// Where a checkpoint's face keeps the number of the next one, and what it is.
//!     const NEXT_AT: usize = 0x0C;
//!     const ROLE_AT: usize = 0x26;
//!     const ROLE_FIRST: u8 = 1;
//!     const ROLE_TIMED: u8 = 2;
//!
//!     let number_at = |at: usize| -> Result<usize, Failure> {
//!         let bytes = course_file.get(at..at + 4).ok_or("the course file is cut short")?;
//!         Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
//!     };
//!     let cells = number_at(4)?;
//!     let faces = number_at(8)?;
//!     let faces_at = HEADER_BYTES + cells * CELL_BYTES;
//!     let kind = if backwards { CHECKPOINT_BACKWARDS } else { CHECKPOINT_FORWARDS };
//!     let face = |n: usize| course_file.get(faces_at + n * FACE_BYTES..faces_at + (n + 1) * FACE_BYTES);
//!     let is_checkpoint = |n: usize| face(n).is_some_and(|f| f[0] == MARKER && f[1] == kind);
//!
//!     let mut at = (0..faces)
//!         .find(|&n| is_checkpoint(n) && face(n).is_some_and(|f| f[ROLE_AT] == ROLE_FIRST))
//!         .ok_or("the course has no first checkpoint")?;
//!     let mut route = Route { checkpoints: 0, timed: Vec::new() };
//!     let mut seen = vec![false; faces];
//!     while at < faces && is_checkpoint(at) && !seen[at] {
//!         seen[at] = true;
//!         if face(at).is_some_and(|f| f[ROLE_AT] == ROLE_TIMED) {
//!             route.timed.push(route.checkpoints);
//!         }
//!         route.checkpoints += 1;
//!         at = number_at(faces_at + at * FACE_BYTES + NEXT_AT)?;
//!     }
//!     if route.timed.len() < 2 {
//!         return Err("the stage has no start and finish".into());
//!     }
//!     Ok(route)
//! }
//!
//! // Connects `build_course` to the game.
//! rc2k_program::course_builder!(build_course);
//! # }
//! ```
//!
//! # What the game does with it
//!
//! 1. **The player picks the rally.** On the stage page the game looks for a kept build of this
//!    course (the same program, the same stages and arguments, the same files read). With none
//!    it starts a fresh copy of the program on a worker thread and calls `build_course`; a panel
//!    says the course is being built and shows [`guest::progress`](crate::guest::progress).
//! 2. **The builder returns.** The game checks every part of the [`Course`] ([`Course`] says
//!    what is refused) and keeps the answer on disk with the list of the files the builder read.
//! 3. **The race starts.** The game reads the kept build and loads it as it loads a stage: no
//!    program runs. If a file the builder read has changed since, the course is built again.
//!
//! A mod with a stage editor mode on its built course ([`editor`](crate::editor)) keeps the
//! player's edits of each drive in a document. When that document has entries, a race on the
//! drive is built as the editor builds it: `build_course` is called for a first phase and a
//! second, with [`BuildIn::editor`] holding the entries (the page of
//! [`EditorBuildIn`] says what each phase is), so the course raced is the one edited.
//! 4. **A replay of the race** holds the rally's stages and arguments and a hash of the course,
//!    never the course: playing it reads the kept build or builds the course again, and refuses
//!    to play when the course is not the one that was raced.
//!
//! So a builder must be a function of its [`BuildIn`] and of the files it reads: it has no
//! clock and no random numbers, and nothing stays in its memory from one build to the next.
//!
//! # Limits and failures
//!
//! A build that returns `Err`, runs past its limits, is cancelled by the player or returns a
//! course the game refuses does not start the race: the player reads the reason, which is in
//! the game's log too. Nothing is put in the course's place.

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::built::Parts;
use crate::editor::build_in::EditorBuildIn;
use crate::tags::course_builder as tag;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The bytes of a stage's preferences as a [`Bank`] holds them (`0x206C`). A stage's file is
/// this long or a little shorter; [`Bank::new`] fills a shorter one up with zeros.
pub const PREFERENCES_BYTES: usize = 0x206C;

/// One stage of the rally, as the rally's file lists it under `[[stage]]` (or as the program that
/// started the race lists it, [`CourseRef::Source`](crate::action::CourseRef::Source)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StageIn<'a> {
    /// The stage's number in the game: its course number, as the rally's file names it
    /// (`course = 41`). For a stage of a mod, the number of the game's stage it is driven as.
    pub number: u32,
    /// Whether the race drives the stage from its finish to its start.
    pub backwards: bool,
    /// For a stage of a mod: the name of its folder in the mod (`stages/<name>/`). `None` for a
    /// stage of the game.
    pub mod_stage: Option<&'a str>,
}

impl StageIn<'_> {
    /// The path of the stage's course file (its faces, objects and checkpoints), to read with
    /// [`guest::read_file`](crate::guest::read_file): `srclvls/level41/cdat00c` for the game's
    /// stage 41, `stages/<name>/cdat00c` for a stage of a mod.
    ///
    /// A stage of the game is read as it will be raced: with the edits the mods in force make
    /// to it.
    pub fn course_file(&self) -> String {
        match self.mod_stage {
            Some(name) => format!("stages/{name}/cdat00c"),
            None => format!("srclvls/level{:02}/cdat00c", self.number),
        }
    }

    /// The path of the stage's preferences (its light, fog, sky and sounds), to read with
    /// [`guest::read_file`](crate::guest::read_file): `files/levels/level41/localdat` for the
    /// game's stage 41, `stages/<name>/localdat` for a stage of a mod.
    pub fn preferences_file(&self) -> String {
        match self.mod_stage {
            Some(name) => format!("stages/{name}/localdat"),
            None => format!("files/levels/level{:02}/localdat", self.number),
        }
    }
}

/// One argument of the rally's file (`[course.args]`), or of the race a program started
/// ([`CourseRef::Source`](crate::action::CourseRef::Source)): a name and a whole number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ArgIn<'a> {
    /// The argument's name: lower-case letters, digits and `_`.
    pub name: &'a str,
    /// Its value. A switch (`true` / `false` in the file) is 1 or 0; an argument bound to a
    /// setting of the mod (`"@setting"` in the file) is the setting's value when the rally was
    /// picked (a switch 1 or 0, a choice the number of the choice from 0). A program that starts
    /// a race gives the number itself.
    pub value: i64,
}

/// What the game tells a course builder: the argument of the function given to
/// [`course_builder!`](crate::course_builder).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct BuildIn<'a> {
    /// The revision of the build the game asks for (1 today). A builder written for another
    /// revision returns `Err`.
    pub revision: u32,
    /// The rally's stages, in the order of its file: 2 to 64. For a race a program started
    /// ([`CourseRef::Source`](crate::action::CourseRef::Source)), the program's list: 1 to 64.
    pub stages: Vec<StageIn<'a>>,
    /// The rally's arguments (`[course.args]`), or the race's that a program started, at most
    /// 16. None in the first phase of a stage editor mode's course ([`EditorBuildIn`]).
    pub args: Vec<ArgIn<'a>>,
    /// In a race built in one call: the key of the document the rally keeps this drive's hand
    /// work in, when it has one (see the stage editor's modes, [`editor`](crate::editor)). The
    /// game gives the document's entries in [`editor`](Self::editor), so a builder need not
    /// read it. `None` for a race a program started
    /// ([`CourseRef::Source`](crate::action::CourseRef::Source)), which has no hand work.
    pub document: Option<&'a str>,
    /// When the course is built with the entries of a stage editor mode's document: in the
    /// editor (the target the mode was opened on), and in a race on a drive whose document has
    /// entries (the drive's document). It holds the target, the document's entries, and in the
    /// second phase the first phase's course ([`EditorBuildIn`], whose page says what each phase
    /// is). `None` for a race on a drive with no entries.
    pub editor: Option<EditorBuildIn<'a>>,
}

impl<'a> BuildIn<'a> {
    /// The value of the argument `name` of the rally's `[course.args]`, if the rally gives it.
    pub fn arg(&self, name: &str) -> Option<i64> {
        self.args
            .iter()
            .find(|arg| arg.name == name)
            .map(|arg| arg.value)
    }

    /// Reads a course builder's input block. [`course_builder!`](crate::course_builder) does it
    /// for the program; the error says what in the block could not be read.
    #[doc(hidden)]
    pub fn parse(input: &'a [u8]) -> Result<BuildIn<'a>, String> {
        let block = Block::parse(input).map_err(|e| format!("the input is not a block: {e}"))?;
        let revision = block
            .required(tag::IN_REVISION)
            .ok()
            .and_then(|data| Fields::new(data).u32())
            .ok_or("the input has no revision")?;
        let mut stages = Vec::new();
        for data in block.all(tag::IN_STAGE) {
            stages.push(read_stage(data).ok_or("a stage of the input cannot be read")?);
        }
        let mut args = Vec::new();
        for data in block.all(tag::IN_SETTING) {
            args.push(read_arg(data).ok_or("an argument of the input cannot be read")?);
        }
        let document = block
            .optional(tag::IN_DOCUMENT)
            .map_err(|e| format!("the input's document: {e}"))?
            .map(|name| core::str::from_utf8(name).map_err(|_| "the input's document is not text"))
            .transpose()?;
        Ok(BuildIn {
            revision,
            stages,
            args,
            document,
            editor: EditorBuildIn::parse(input)?,
        })
    }
}

/// A stage's record: its number, its way and, for a stage of a mod, its folder's name.
fn read_stage(data: &[u8]) -> Option<StageIn<'_>> {
    let mut f = Fields::new(data);
    let number = f.u32()?;
    let backwards = match f.u8()? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let mod_stage = match f.u8() {
        None => None,
        Some(len) => Some(core::str::from_utf8(f.bytes(usize::from(len))?).ok()?),
    };
    Some(StageIn {
        number,
        backwards,
        mod_stage,
    })
}

/// An argument's record: its name, its kind (not told apart here: every kind is a number) and
/// its value.
fn read_arg(data: &[u8]) -> Option<ArgIn<'_>> {
    let mut f = Fields::new(data);
    let len = f.u8()?;
    let name = core::str::from_utf8(f.bytes(usize::from(len))?).ok()?;
    let _kind = f.u8()?;
    let value = f.i64()?;
    Some(ArgIn { name, value })
}

/// A look of the course: the sky and the preferences (light, fog, sounds) a stretch of it is
/// driven with. A course made of one stage has one bank; a course made of several has one for
/// each look, and its [`Section`]s say where each holds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Bank {
    /// The object slot the sky is drawn from, 1 to 255: 1 is the sky of the stage whose object
    /// table the course has. Slot 0 is refused.
    pub sky_slot: u32,
    /// The preferences: exactly [`PREFERENCES_BYTES`] bytes.
    pub preferences: Vec<u8>,
}

impl Bank {
    /// The bank with the sky of `sky_slot` and the preferences of a stage's file
    /// ([`StageIn::preferences_file`]). A file shorter than [`PREFERENCES_BYTES`] (a few of the
    /// game's are) is filled up with zeros; a longer one is kept as it is, and the game refuses
    /// it.
    pub fn new(sky_slot: u32, preferences_file: &[u8]) -> Bank {
        let mut preferences = preferences_file.to_vec();
        if preferences.len() < PREFERENCES_BYTES {
            preferences.resize(PREFERENCES_BYTES, 0);
        }
        Bank {
            sky_slot,
            preferences,
        }
    }
}

/// A stretch of the course's road that is driven with one [`Bank`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Section {
    /// The stretch's first checkpoint, counted along the road from 0.
    pub first: u32,
    /// Its last checkpoint.
    pub last: u32,
    /// The bank, as its place in [`Course::banks`] from 0.
    pub bank: u32,
}

impl Section {
    /// The stretch from the checkpoint `first` to the checkpoint `last`, driven with the bank
    /// number `bank`.
    pub fn new(first: u32, last: u32, bank: u32) -> Section {
        Section { first, last, bank }
    }
}

/// What a timed line of the course is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum LineRole {
    /// The start line: the clock starts.
    Start,
    /// A split: the time so far is shown.
    Split,
    /// The finish line: the race ends.
    Finish,
}

impl LineRole {
    const fn code(self) -> u8 {
        match self {
            LineRole::Start => tag::ROLE_START,
            LineRole::Split => tag::ROLE_SPLIT,
            LineRole::Finish => tag::ROLE_FINISH,
        }
    }

    const fn from_code(code: u8) -> Option<LineRole> {
        match code {
            tag::ROLE_START => Some(LineRole::Start),
            tag::ROLE_SPLIT => Some(LineRole::Split),
            tag::ROLE_FINISH => Some(LineRole::Finish),
            _ => None,
        }
    }
}

/// A timed line of the course: the start line, a split or the finish line, at a checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Line {
    /// What the line is.
    pub role: LineRole,
    /// The checkpoint the line is at, counted along the road from 0.
    pub checkpoint: u32,
}

impl Line {
    /// The line of `role` at the checkpoint `checkpoint`.
    pub fn new(role: LineRole, checkpoint: u32) -> Line {
        Line { role, checkpoint }
    }
}

/// The course a builder returns.
///
/// Make one with [`Course::new`] from the course file, then add its [`Bank`]s, [`Section`]s and
/// [`Line`]s. The game checks all of it before any of it is used, and refuses the course (the
/// race does not start, and the player reads why) when:
///
/// - `course_file` is not a course file the game can load;
/// - there is no bank, or a bank's sky slot is 0 or its preferences are not
///   [`PREFERENCES_BYTES`] bytes;
/// - there is no section or more than [`MAX_COURSE_SECTIONS`](crate::limits::MAX_COURSE_SECTIONS),
///   the sections do not follow each other along the road, or one names a checkpoint or a bank
///   that is not there;
/// - the lines are not a start, then any number of splits, then a finish, at rising
///   checkpoints of the road;
/// - `report` is not plain text, or a part of `parts` does not fit the course.
///
/// Checkpoints are counted along the road as it is driven: 0 is the road's first checkpoint, 1
/// the one it names as its next, and so on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Course {
    /// The course file: the faces, the objects and the checkpoints, in the format of a stage's
    /// `cdat00c` (plain or extended). At most 64 MB.
    pub course_file: Vec<u8>,
    /// The looks of the course, at least one.
    pub banks: Vec<Bank>,
    /// Which bank each stretch of the road is driven with, at least one, in the road's order.
    pub sections: Vec<Section>,
    /// The timed lines: a start, splits and a finish, in the road's order.
    pub lines: Vec<Line>,
    /// Text for the game's log about what was built: lines ended by a newline, no other control
    /// character, at most 64 KB. May be empty.
    pub report: String,
    /// What a course of more than one stage may need beyond these: its own texture table,
    /// extra object slots and pictures, the route's map ([`built`](crate::built)). Empty for a
    /// course that is one stage's file.
    pub parts: Parts,
}

impl Course {
    /// A course of the course file `course_file`, with no bank, section or line yet.
    pub fn new(course_file: Vec<u8>) -> Course {
        Course {
            course_file,
            ..Course::default()
        }
    }

    /// The course as a builder's output block. [`course_builder!`](crate::course_builder)
    /// writes it for the program.
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        block.record(tag::OUT_COURSE, &self.course_file)?;
        for bank in &self.banks {
            let mut data = bank.sky_slot.to_le_bytes().to_vec();
            data.extend_from_slice(&bank.preferences);
            block.record(tag::OUT_BANK, &data)?;
        }
        let mut sections = count_of(self.sections.len())?;
        for section in &self.sections {
            for value in [section.first, section.last, section.bank] {
                sections.extend_from_slice(&value.to_le_bytes());
            }
        }
        block.record(tag::OUT_SECTIONS, &sections)?;
        let mut lines = count_of(self.lines.len())?;
        for line in &self.lines {
            lines.push(line.role.code());
            lines.extend_from_slice(&line.checkpoint.to_le_bytes());
        }
        block.record(tag::OUT_PLACES, &lines)?;
        if !self.report.is_empty() {
            block.record(tag::OUT_REPORT, self.report.as_bytes())?;
        }
        self.parts.write(&mut block)?;
        Ok(block.finish())
    }

    /// Reads a course from a builder's output block: what the second phase of an editor's build
    /// is given as the first phase's course ([`EditorBuildIn::base`]). The error says what in
    /// the block could not be read.
    pub fn parse(bytes: &[u8]) -> Result<Course, String> {
        let block = Block::parse(bytes).map_err(|e| format!("the course is not a block: {e}"))?;
        let course_file = block
            .required(tag::OUT_COURSE)
            .map_err(|e| format!("the course file: {e}"))?
            .to_vec();
        let mut banks = Vec::new();
        for data in block.all(tag::OUT_BANK) {
            let mut f = Fields::new(data);
            let sky_slot = f.u32().ok_or("a bank is cut short")?;
            banks.push(Bank {
                sky_slot,
                preferences: f.bytes(f.left()).unwrap_or_default().to_vec(),
            });
        }
        let mut sections = Vec::new();
        let data = block
            .required(tag::OUT_SECTIONS)
            .map_err(|e| format!("the sections: {e}"))?;
        let mut f = Fields::new(data);
        let count = f.u32().ok_or("the sections have no count")?;
        for _ in 0..count {
            let (Some(first), Some(last), Some(bank)) = (f.u32(), f.u32(), f.u32()) else {
                return Err("the sections are cut short".into());
            };
            sections.push(Section { first, last, bank });
        }
        let mut lines = Vec::new();
        let data = block
            .required(tag::OUT_PLACES)
            .map_err(|e| format!("the timed lines: {e}"))?;
        let mut f = Fields::new(data);
        let count = f.u32().ok_or("the timed lines have no count")?;
        for _ in 0..count {
            let (Some(role), Some(checkpoint)) = (f.u8(), f.u32()) else {
                return Err("the timed lines are cut short".into());
            };
            let role = LineRole::from_code(role).ok_or("a timed line of no role")?;
            lines.push(Line { role, checkpoint });
        }
        let report = block
            .optional(tag::OUT_REPORT)
            .map_err(|e| format!("the report: {e}"))?
            .map(|text| core::str::from_utf8(text).map_err(|_| "the report is not text"))
            .transpose()?
            .unwrap_or_default();
        let parts = Parts::read(&block).map_err(|e| format!("the course's parts: {e}"))?;
        Ok(Course {
            course_file,
            banks,
            sections,
            lines,
            report: report.into(),
            parts,
        })
    }
}

/// A table's count as its first four bytes.
fn count_of(n: usize) -> Result<Vec<u8>, BlockError> {
    Ok(u32::try_from(n)
        .map_err(|_| BlockError::TooLong)?
        .to_le_bytes()
        .to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// A race's input as the game writes it: a revision, two stages (one of a mod, driven
    /// backwards), an argument and a document.
    fn input() -> Vec<u8> {
        let mut block = BlockWriter::new();
        block.record_u32(tag::IN_REVISION, 1);
        let mut first = 41u32.to_le_bytes().to_vec();
        first.push(0);
        block.record(tag::IN_STAGE, &first).unwrap();
        let mut second = 42u32.to_le_bytes().to_vec();
        second.extend_from_slice(&[1, 4]);
        second.extend_from_slice(b"flat");
        block.record(tag::IN_STAGE, &second).unwrap();
        let mut arg = vec![5];
        arg.extend_from_slice(b"stage");
        arg.push(tag::SETTING_INT);
        arg.extend_from_slice(&2i64.to_le_bytes());
        block.record(tag::IN_SETTING, &arg).unwrap();
        block.record(tag::IN_DOCUMENT, b"either_fwd").unwrap();
        block.finish()
    }

    #[test]
    fn an_input_is_read_as_its_stages_arguments_and_document() {
        let bytes = input();
        let job = BuildIn::parse(&bytes).unwrap();
        assert_eq!(job.revision, 1);
        assert_eq!(
            job.stages,
            [
                StageIn {
                    number: 41,
                    backwards: false,
                    mod_stage: None
                },
                StageIn {
                    number: 42,
                    backwards: true,
                    mod_stage: Some("flat")
                },
            ]
        );
        assert_eq!(job.arg("stage"), Some(2));
        assert_eq!(job.arg("other"), None);
        assert_eq!(job.document, Some("either_fwd"));
        assert_eq!(job.editor, None);
        assert_eq!(job.stages[0].course_file(), "srclvls/level41/cdat00c");
        assert_eq!(
            job.stages[0].preferences_file(),
            "files/levels/level41/localdat"
        );
        assert_eq!(job.stages[1].course_file(), "stages/flat/cdat00c");
        assert_eq!(job.stages[1].preferences_file(), "stages/flat/localdat");
    }

    #[test]
    fn an_input_that_is_cut_or_odd_is_refused_with_its_reason() {
        assert!(BuildIn::parse(&[1, 2, 3]).unwrap_err().contains("block"));
        let mut no_revision = BlockWriter::new();
        no_revision
            .record(tag::IN_STAGE, &[41, 0, 0, 0, 0])
            .unwrap();
        assert!(
            BuildIn::parse(&no_revision.finish())
                .unwrap_err()
                .contains("revision")
        );
        for stage in [
            &[41u8, 0, 0][..],
            &[41, 0, 0, 0, 2],
            &[41, 0, 0, 0, 0, 9, b'a'],
        ] {
            let mut block = BlockWriter::new();
            block.record_u32(tag::IN_REVISION, 1);
            block.record(tag::IN_STAGE, stage).unwrap();
            assert!(
                BuildIn::parse(&block.finish())
                    .unwrap_err()
                    .contains("stage")
            );
        }
        let mut block = BlockWriter::new();
        block.record_u32(tag::IN_REVISION, 1);
        block.record(tag::IN_SETTING, &[3, b'a']).unwrap();
        assert!(
            BuildIn::parse(&block.finish())
                .unwrap_err()
                .contains("argument")
        );
    }

    #[test]
    fn a_course_round_trips_through_its_block_and_a_short_preferences_file_is_filled_up() {
        let mut course = Course::new(vec![7; 300]);
        course.banks.push(Bank::new(1, &[9; 0x2038]));
        course.sections.push(Section::new(0, 11, 0));
        course.lines.push(Line::new(LineRole::Start, 0));
        course.lines.push(Line::new(LineRole::Split, 5));
        course.lines.push(Line::new(LineRole::Finish, 11));
        course.report = "one stage\n".into();
        assert_eq!(course.banks[0].preferences.len(), PREFERENCES_BYTES);
        assert_eq!(course.banks[0].preferences[0x2038..], [0; 0x34]);
        let bytes = course.block().unwrap();
        assert_eq!(Course::parse(&bytes).unwrap(), course);

        // The records are the ones the game reads, in its layout.
        let block = Block::parse(&bytes).unwrap();
        assert_eq!(block.required(tag::OUT_COURSE).unwrap(), &[7; 300][..]);
        assert_eq!(
            block.required(tag::OUT_SECTIONS).unwrap(),
            &[1, 0, 0, 0, 0, 0, 0, 0, 11, 0, 0, 0, 0, 0, 0, 0][..]
        );
        assert_eq!(
            block.required(tag::OUT_PLACES).unwrap(),
            &[3, 0, 0, 0, 0, 0, 0, 0, 0, 1, 5, 0, 0, 0, 2, 11, 0, 0, 0][..]
        );
        assert_eq!(
            block.required(tag::OUT_BANK).unwrap().len(),
            4 + PREFERENCES_BYTES
        );
    }

    #[test]
    fn a_course_block_that_is_cut_is_refused_with_its_reason() {
        assert!(Course::parse(&[0; 4]).unwrap_err().contains("block"));
        let mut block = BlockWriter::new();
        block.record(tag::OUT_COURSE, &[1]).unwrap();
        assert!(
            Course::parse(&block.finish())
                .unwrap_err()
                .contains("sections")
        );
        let mut block = BlockWriter::new();
        block.record(tag::OUT_COURSE, &[1]).unwrap();
        block.record(tag::OUT_SECTIONS, &[2, 0, 0, 0, 1]).unwrap();
        assert!(
            Course::parse(&block.finish())
                .unwrap_err()
                .contains("cut short")
        );
    }
}
