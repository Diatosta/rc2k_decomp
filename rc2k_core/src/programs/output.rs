//! The input a course builder is given and the result it returns, as blocks (`rc2k_program`).
//!
//! The result is decoded into plain typed values; no raw bytes pass on but the course image, which
//! has been through `validate_course`. Every length is exact, every index is checked against what
//! it indexes, and anything outside is refused rather than clamped.

use super::Refusal;
use super::course::{CourseContext, CourseSummary, validate_course_with};
use super::limits::{
    MAX_EDITOR_INPUT_BYTES, MAX_INPUT_BYTES, MAX_OUTPUT_BYTES, MAX_REPORT_BYTES, MOST_BANKS,
    MOST_PLACES, MOST_SECTIONS,
};
use crate::race::extended_course;
use crate::race::faces::BYTE_TEXTURES;
use crate::race::stage_files::PREFS_SIZE;
use rc2k_program::block::{Block, BlockError, BlockWriter, Fields};
use rc2k_program::built;
use rc2k_program::kind::Kind;
use rc2k_program::tags::course_builder as tag;
use rc2k_program::tags::general::OUT_HANDLER;

/// The object slots a bank's sky may name: any slot of a stage's table of objects but 0 (no object:
/// the menu's backdrop). A builder may put another stage's sky in a slot of its own, past the
/// stage's first 63 (a long rally of joined stages does).
const BANK_SKY_SLOTS: std::ops::RangeInclusive<u32> = 1..=0xFF;

/// The most pictures a course loads beyond the stage's lists (the game's extra picture kinds).
const MOST_EXTRA_PICTURES: usize = built::MOST_PICTURES;
/// The pictures the game makes fade sheets in, the texture kinds a picture holds, and the pixels
/// along a sheet's side.
const SHEET_PICTURES: std::ops::Range<u32> = built::SHEET_PICTURES;
const KINDS_PER_PICTURE: u32 = built::KINDS_PER_PICTURE;
const SHEET_SIDE: usize = built::SHEET_SIDE;

/// The pixels a sheet row takes along one side for a texture's step `d` (65536ths of the picture
/// space): the extent in pixels rounded up to an even number, at least 2 and at most the sheet.
fn sheet_extent(d: i32) -> usize {
    let pixels = ((d.unsigned_abs() as usize) + 128) >> 8;
    ((pixels + 1) & !1).clamp(2, SHEET_SIDE)
}

/// The object slots a course may name: the stage table's 256.
const MOST_OBJECT_SLOTS: u32 = built::MOST_SLOTS as u32;
/// The highest object kind a model file's name can hold (four digits).
const MOST_OBJECT_KIND: u32 = rc2k_program::editor::entry::MOST_MODEL_KIND as u32;

// The course container's own numbers are the ones the crate tells programs.
const _: () = {
    assert!(extended_course::LAST_PICTURE == built::LAST_PICTURE);
    assert!(extended_course::MOST_SPEED == built::MOST_TEXTURE_SPEED);
    assert!(BYTE_TEXTURES == built::BYTE_TEXTURES);
};

/// A stage of the rally the program is asked to build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageInput {
    /// The game's course number; for a stage of a mod, the game's stage it is driven as.
    pub place: u32,
    pub backwards: bool,
    /// The folder name of the stage, for a stage of a mod (`stages/<name>/`).
    pub mod_stage: Option<String>,
}

impl StageInput {
    /// A stage of the game.
    pub fn game(place: u32, backwards: bool) -> Self {
        Self {
            place,
            backwards,
            mod_stage: None,
        }
    }

    /// The record `IN_STAGE` holds for it (also what a replay's record keeps).
    pub fn write(&self, into: &mut Vec<u8>) -> Result<(), Refusal> {
        into.extend_from_slice(&self.place.to_le_bytes());
        into.push(u8::from(self.backwards));
        if let Some(name) = &self.mod_stage {
            let len = u8::try_from(name.len()).map_err(|_| {
                Refusal::new(format!("has a stage named {name:?}, which is too long"))
            })?;
            into.push(len);
            into.extend_from_slice(name.as_bytes());
        }
        Ok(())
    }
}

/// A setting's value as the program is given it (only those it declared).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingInput {
    pub name: String,
    pub kind: u8,
    pub value: i64,
}

/// The longest setting name a program is given.
pub const MAX_SETTING_NAME: usize = 255;

/// What the editor adds to a build's input: the target the mode was opened on and, for the second
/// phase, the first phase's output and the entries of the document that phase takes.
#[derive(Clone, Copy, Debug)]
pub struct EditorInput<'a> {
    /// The target's key (`a-z 0-9 _ -`, up to `MAX_TARGET_BYTES`).
    pub target: &'a str,
    /// The first phase's output block: asks for the second phase.
    pub base: Option<&'a [u8]>,
    /// The second phase is a race's: the course is made for the loader (`base` is given).
    pub pack: bool,
    pub entries: &'a [EntryInput],
}

/// An entry of the mode's document as a build is given it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryInput {
    /// 0 an entry that takes part before the build, 1 after it.
    pub phase: u8,
    pub kind: u16,
    pub id: u32,
    pub payload: Vec<u8>,
}

/// The longest target key.
pub const MAX_TARGET_BYTES: usize = rc2k_program::limits::MAX_EDITOR_TARGET_BYTES;

/// The jobs a program's `rc2k_init` registers, one `u32` record of `OUT_HANDLER` for each, by
/// its kind's code. No bytes at all are a block with no records. Refused, with words that
/// follow "registered handlers": an answer that is not a block, a record that is not one
/// number, a code no kind has, or a kind twice.
pub fn decode_jobs(bytes: &[u8]) -> Result<Vec<Kind>, String> {
    let block = if bytes.is_empty() {
        Block::empty()
    } else {
        Block::parse(bytes).map_err(|_| "in something that is not a block".to_owned())?
    };
    let mut jobs = Vec::new();
    for record in block.all(OUT_HANDLER) {
        let mut fields = Fields::new(record);
        let code = fields
            .u32()
            .filter(|_| fields.is_done())
            .ok_or_else(|| "with a record that is not one number".to_owned())?;
        let kind = Kind::from_code(code)
            .ok_or_else(|| format!("including {code}, which the game has not"))?;
        if jobs.contains(&kind) {
            return Err(format!("twice for {}", kind.name()));
        }
        jobs.push(kind);
    }
    Ok(jobs)
}

/// Why the jobs a course builder registered are not its one job, the course builder's: words
/// that follow "registered handlers". A course builder is called for that job only, so any other
/// is refused rather than kept and never called.
pub fn builder_jobs_problem(jobs: &[Kind]) -> Option<String> {
    if let Some(other) = jobs.iter().find(|&&kind| kind != Kind::CourseBuilder) {
        return Some(format!(
            "including {}, which is not the job of a course builder",
            other.name()
        ));
    }
    (!jobs.contains(&Kind::CourseBuilder)).then(|| {
        format!(
            "without the job {} a course builder has",
            Kind::CourseBuilder.name()
        )
    })
}

/// The input block of a build: the revision asked for, the stages in order, the settings.
pub fn course_builder_input(
    revision: u32,
    stages: &[StageInput],
    settings: &[SettingInput],
) -> Result<Vec<u8>, Refusal> {
    course_builder_input_for(revision, stages, settings, None)
}

/// The input block of a build the editor asks for (`course_builder_input` with the editor's
/// records). A second phase's input holds the whole first output, so it may be larger.
pub fn course_builder_input_for(
    revision: u32,
    stages: &[StageInput],
    settings: &[SettingInput],
    editor: Option<&EditorInput<'_>>,
) -> Result<Vec<u8>, Refusal> {
    input_block(revision, stages, settings, None, editor, false)
}

/// `course_builder_input_for` for a race on a drive that keeps its hand work in the document
/// `document` (`tags::course_builder::IN_DOCUMENT`).
pub fn course_builder_input_documented(
    revision: u32,
    stages: &[StageInput],
    settings: &[SettingInput],
    document: Option<&str>,
    editor: Option<&EditorInput<'_>>,
) -> Result<Vec<u8>, Refusal> {
    input_block(revision, stages, settings, document, editor, false)
}

/// A race's input block that asks the program for the plan of its build instead of the course (the
/// document it reads and what it holds).
pub fn course_builder_plan_input(
    revision: u32,
    stages: &[StageInput],
    settings: &[SettingInput],
    document: Option<&str>,
) -> Result<Vec<u8>, Refusal> {
    input_block(revision, stages, settings, document, None, true)
}

fn input_block(
    revision: u32,
    stages: &[StageInput],
    settings: &[SettingInput],
    document: Option<&str>,
    editor: Option<&EditorInput<'_>>,
    plan: bool,
) -> Result<Vec<u8>, Refusal> {
    let mut block = BlockWriter::new();
    block.record_u32(tag::IN_REVISION, revision);
    for stage in stages {
        let mut data = Vec::new();
        stage.write(&mut data)?;
        block.record(tag::IN_STAGE, &data).map_err(too_long)?;
    }
    if let Some(document) = document {
        super::editor::registration::check_target(document)?;
        block
            .record(tag::IN_DOCUMENT, document.as_bytes())
            .map_err(too_long)?;
    }
    for setting in settings {
        if setting.name.len() > MAX_SETTING_NAME || !setting.name.is_ascii() {
            return Err(Refusal::new(format!(
                "has a setting named {:?}, which is not a short plain name",
                setting.name
            )));
        }
        if setting.kind > tag::SETTING_CHOICE {
            return Err(Refusal::new(format!(
                "has setting {} of kind {}, which is none",
                setting.name, setting.kind
            )));
        }
        let mut data = vec![setting.name.len() as u8];
        data.extend_from_slice(setting.name.as_bytes());
        data.push(setting.kind);
        data.extend_from_slice(&setting.value.to_le_bytes());
        block.record(tag::IN_SETTING, &data).map_err(too_long)?;
    }
    if plan {
        block.record(tag::IN_RACE_PLAN, &[]).map_err(too_long)?;
    }
    let most = match editor {
        Some(editor) => {
            write_editor_records(&mut block, editor)?;
            MAX_EDITOR_INPUT_BYTES
        }
        None => MAX_INPUT_BYTES,
    };
    let bytes = block.finish();
    if bytes.len() > most {
        return Err(Refusal::new(format!(
            "is an input of {} bytes, more than the {most} allowed",
            bytes.len()
        )));
    }
    Ok(bytes)
}

fn write_editor_records(block: &mut BlockWriter, editor: &EditorInput<'_>) -> Result<(), Refusal> {
    let key = editor.target;
    if key.is_empty()
        || key.len() > MAX_TARGET_BYTES
        || !key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return Err(Refusal::new(format!(
            "has a target {key:?}, which is not a key of lower-case letters, digits, _ and -"
        )));
    }
    block
        .record(tag::IN_TARGET, key.as_bytes())
        .map_err(too_long)?;
    if let Some(base) = editor.base {
        block.record(tag::IN_EDIT_BASE, base).map_err(too_long)?;
        if editor.pack {
            block.record(tag::IN_EDIT_PACK, &[]).map_err(too_long)?;
        }
    }
    for entry in editor.entries {
        let mut data = vec![entry.phase];
        data.extend_from_slice(&entry.kind.to_le_bytes());
        data.extend_from_slice(&entry.id.to_le_bytes());
        data.extend_from_slice(&entry.payload);
        block.record(tag::IN_ENTRY, &data).map_err(too_long)?;
    }
    Ok(())
}

fn too_long(e: BlockError) -> Refusal {
    Refusal::new(format!("is an input block that {e}"))
}

/// A bank: a texture table's preferences and the sky it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bank {
    pub sky_slot: u32,
    /// `PREFS_SIZE` bytes.
    pub prefs: Vec<u8>,
}

/// A stretch of the route, by checkpoints, that uses one bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub first: u32,
    pub last: u32,
    pub bank: u32,
}

/// What a timed place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Start,
    Split,
    Finish,
}

/// A timed place: a role at a checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub role: Role,
    pub checkpoint: u32,
}

/// What the game knows when it checks a result.
#[derive(Clone, Copy, Debug)]
pub struct ResultContext<'a> {
    pub course: CourseContext<'a>,
}

/// A course builder's result, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourseResult {
    /// The course file (plain or extended), which `validate_course` passed.
    pub course: Vec<u8>,
    pub summary: CourseSummary,
    pub banks: Vec<Bank>,
    pub sections: Vec<Section>,
    pub places: Vec<Place>,
    pub report: String,
    /// The parts beyond these (the texture table, the fade sheets, the map, the stages of the
    /// timed places), each checked; empty where the program wrote none.
    pub parts: built::Parts,
}

fn bad(why: impl std::fmt::Display) -> Refusal {
    Refusal::new(format!("is a result that {why}"))
}

/// Reads the `u32` count that heads a table and checks the rest of the record is exactly that
/// many entries of `entry` bytes.
fn table<'a>(
    data: &'a [u8],
    entry: usize,
    most: usize,
    name: &str,
) -> Result<(Fields<'a>, usize), Refusal> {
    let mut fields = Fields::new(data);
    let count = fields
        .u32()
        .ok_or_else(|| bad(format!("has a {name} table without its count")))?
        as usize;
    if count > most {
        return Err(bad(format!(
            "has {count} {name} entries, the game takes at most {most}"
        )));
    }
    if count.checked_mul(entry) != Some(fields.left()) {
        return Err(bad(format!(
            "has a {name} table whose size is not {count} entries"
        )));
    }
    Ok((fields, count))
}

/// A report: UTF-8 text of printable characters and newlines.
fn report_text(data: &[u8]) -> Result<String, Refusal> {
    if data.len() > MAX_REPORT_BYTES {
        return Err(bad(format!(
            "has a report of {} bytes, more than the {MAX_REPORT_BYTES} allowed",
            data.len()
        )));
    }
    let text = std::str::from_utf8(data).map_err(|_| bad("has a report that is not UTF-8"))?;
    if text.chars().any(|c| c.is_control() && c != '\n') {
        return Err(bad("has a report with control characters"));
    }
    Ok(text.to_owned())
}

/// Checks the bytes a course builder returned and takes them into typed values. Refused: anything
/// that is not exactly what the format says; the reasons begin so as to follow "returned".
pub fn decode_course_result(
    bytes: &[u8],
    context: &ResultContext<'_>,
) -> Result<CourseResult, Refusal> {
    if bytes.len() > MAX_OUTPUT_BYTES {
        return Err(bad(format!(
            "is {} bytes, more than the {MAX_OUTPUT_BYTES} allowed",
            bytes.len()
        )));
    }
    let block = Block::parse(bytes).map_err(|e| bad(format!("is not a block: it {e}")))?;
    let one = |tag: u16, name: &str| {
        block
            .required(tag)
            .map_err(|e| bad(format!("has a {name} record that {e}")))
    };
    let course_bytes = one(tag::OUT_COURSE, "course")?;
    let parts =
        built::Parts::read(&block).map_err(|e| bad(format!("has a part that is wrong: {e}")))?;
    let (base, extra) = texture_table(&parts, &context.course)?;
    let course = CourseContext {
        base_textures: &base,
        ..context.course
    };
    let summary = validate_course_with(course_bytes, &course, &extra)?;
    // The tables name checkpoints of the route that is driven, the forwards one (a course built to be
    // driven backwards has that route turned: the other is only what the stages kept).
    let routes = summary.checks_forward;

    let banks: Vec<Bank> = block
        .all(tag::OUT_BANK)
        .map(|data| {
            let mut fields = Fields::new(data);
            let sky_slot = fields
                .u32()
                .ok_or_else(|| bad("has a bank without its sky"))?;
            let prefs = fields
                .bytes(PREFS_SIZE)
                .ok_or_else(|| bad("has a bank without its preferences"))?;
            if !fields.is_done() {
                return Err(bad(format!(
                    "has a bank of more than its {PREFS_SIZE} bytes of preferences"
                )));
            }
            if !BANK_SKY_SLOTS.contains(&sky_slot) {
                return Err(bad(format!(
                    "has a bank with sky {sky_slot}: an object slot from {} to {}",
                    BANK_SKY_SLOTS.start(),
                    BANK_SKY_SLOTS.end()
                )));
            }
            Ok(Bank {
                sky_slot,
                prefs: prefs.to_vec(),
            })
        })
        .collect::<Result<_, _>>()?;
    if banks.is_empty() || banks.len() > MOST_BANKS {
        return Err(bad(format!(
            "has {} banks, the game takes 1 to {MOST_BANKS}",
            banks.len()
        )));
    }

    let (mut fields, count) = table(
        one(tag::OUT_SECTIONS, "sections")?,
        12,
        MOST_SECTIONS,
        "section",
    )?;
    let mut sections: Vec<Section> = Vec::with_capacity(count);
    for n in 0..count {
        let (Some(first), Some(last), Some(bank)) = (fields.u32(), fields.u32(), fields.u32())
        else {
            unreachable!("the table's size was checked");
        };
        if first > last || last as usize >= routes {
            return Err(bad(format!(
                "has section {n} from checkpoint {first} to {last}, not inside the route of {routes}"
            )));
        }
        if sections.last().is_some_and(|s| first <= s.last) {
            return Err(bad(format!(
                "has section {n} that does not follow the one before"
            )));
        }
        if bank as usize >= banks.len() {
            return Err(bad(format!(
                "has section {n} of bank {bank}, which is not there"
            )));
        }
        sections.push(Section { first, last, bank });
    }
    if sections.is_empty() {
        return Err(bad("has no sections"));
    }

    let (mut fields, count) = table(one(tag::OUT_PLACES, "places")?, 5, MOST_PLACES, "place")?;
    let mut places: Vec<Place> = Vec::with_capacity(count);
    for n in 0..count {
        let (Some(role), Some(checkpoint)) = (fields.u8(), fields.u32()) else {
            unreachable!("the table's size was checked");
        };
        let role = match role {
            tag::ROLE_START => Role::Start,
            tag::ROLE_SPLIT => Role::Split,
            tag::ROLE_FINISH => Role::Finish,
            _ => return Err(bad(format!("has place {n} of role {role}, which is none"))),
        };
        if checkpoint as usize >= routes {
            return Err(bad(format!(
                "has place {n} at checkpoint {checkpoint}, past the route"
            )));
        }
        if places.last().is_some_and(|p| checkpoint <= p.checkpoint) {
            return Err(bad(format!(
                "has place {n} that does not follow the one before"
            )));
        }
        places.push(Place { role, checkpoint });
    }
    let shaped = places.len() >= 2
        && places.first().is_some_and(|p| p.role == Role::Start)
        && places.last().is_some_and(|p| p.role == Role::Finish)
        && places[1..places.len() - 1]
            .iter()
            .all(|p| p.role == Role::Split);
    if !shaped {
        return Err(bad("has places that are not a start, splits and a finish"));
    }

    let report = report_text(block.optional(tag::OUT_REPORT).map_err(bad)?.unwrap_or(&[]))?;
    check_parts(&parts, routes, summary.faces, &places)?;
    Ok(CourseResult {
        course: course_bytes.to_vec(),
        summary,
        banks,
        sections,
        places,
        report,
        parts,
    })
}

/// The kinds of the textures the course's faces may use: the first 256 and the ones past them.
/// Without a table of its own in the result the course has the caller's first 256 and, in a
/// container, its own.
fn texture_table(
    parts: &built::Parts,
    context: &CourseContext<'_>,
) -> Result<(Vec<u32>, Vec<u32>), Refusal> {
    let Some(table) = &parts.textures else {
        return Ok((context.base_textures.to_vec(), Vec::new()));
    };
    let first = table
        .first()
        .ok_or_else(|| bad("has a table of no textures"))?;
    if *first != built::TextureEntry::default() {
        return Err(bad(
            "has a texture table whose first entry is not the empty one",
        ));
    }
    // A face may name any slot the table has, even one whose kind is 0: the game's own stages
    // have faces on such slots, and the table is the program's to fill.
    let kinds: Vec<u32> = table.iter().map(|t| t.kind.max(1)).collect();
    let wide = kinds.len().max(BYTE_TEXTURES);
    let mut base = kinds[..kinds.len().min(BYTE_TEXTURES)].to_vec();
    base.resize(BYTE_TEXTURES, 0);
    debug_assert!(wide <= built::MOST_TEXTURES);
    let extra = kinds.get(BYTE_TEXTURES..).unwrap_or(&[]).to_vec();
    for (n, t) in table.iter().enumerate() {
        if t.speed > extended_course::MOST_SPEED {
            return Err(bad(format!(
                "has texture {n} with an animation speed past the game's table of speeds"
            )));
        }
        if t.speed != 0 && t.frames.iter().any(|&f| usize::from(f) >= table.len()) {
            return Err(bad(format!(
                "has texture {n} with an animation frame that is not a texture of the table"
            )));
        }
    }
    Ok((base, extra))
}

/// Whether a picture number is one the game has a texture place for.
fn is_picture(picture: u32) -> bool {
    (1..=extended_course::LAST_PICTURE).contains(&picture)
}

/// The number the game's own picture lists hold for an entry that has no picture.
const NO_PICTURE: u32 = u32::MAX;

/// Checks the parts beyond the course: every number against what it numbers. `routes` is how many
/// checkpoints the route has; `places` the places the result named.
fn check_parts(
    parts: &built::Parts,
    routes: usize,
    faces: usize,
    places: &[Place],
) -> Result<(), Refusal> {
    if let Some(prefs) = parts.prefs.as_ref().filter(|p| p.len() != PREFS_SIZE) {
        return Err(bad(format!(
            "has preferences of {} bytes, not the {PREFS_SIZE} they are",
            prefs.len()
        )));
    }
    let mut slots_seen = Vec::new();
    for &(slot, kind) in &parts.slots {
        if slot >= MOST_OBJECT_SLOTS || !(1..=MOST_OBJECT_KIND).contains(&kind) {
            return Err(bad(format!(
                "has an object slot {slot} of kind {kind}, which the game has none of"
            )));
        }
        if slots_seen.contains(&slot) {
            return Err(bad(format!("has object slot {slot} twice")));
        }
        slots_seen.push(slot);
    }
    if parts.pictures.len() > MOST_EXTRA_PICTURES {
        return Err(bad(format!(
            "has {} extra pictures, the game has room for {}",
            parts.pictures.len(),
            MOST_EXTRA_PICTURES
        )));
    }
    for (n, picture) in parts.pictures.iter().enumerate() {
        if !(is_picture(picture.picture) || picture.picture == NO_PICTURE) || picture.list > 2 {
            return Err(bad(format!(
                "has extra picture {n} ({}, list {}), which is none the game has",
                picture.picture, picture.list
            )));
        }
        if parts.pictures[..n]
            .iter()
            .any(|p| p.picture == picture.picture)
        {
            return Err(bad(format!("has picture {} twice", picture.picture)));
        }
    }
    check_sheets(parts)?;
    let table_len = parts.textures.as_ref().map_or(0, Vec::len);
    for (n, r) in parts.texture_records.iter().enumerate() {
        let at = r.entry as usize;
        if at < BYTE_TEXTURES
            || at >= table_len
            || parts.texture_records[..n]
                .iter()
                .any(|o| o.entry == r.entry)
        {
            return Err(bad(format!(
                "has a record for table entry {at}, which is not one past the first {BYTE_TEXTURES} or is given twice"
            )));
        }
    }
    let mut seen = Vec::new();
    for record in &parts.info_records {
        // A record is a texture kind's: of the pictures the roads' fade sheets are.
        if !SHEET_PICTURES.contains(&(record.texture / KINDS_PER_PICTURE))
            || seen.contains(&record.texture)
        {
            return Err(bad(format!(
                "has an info record for texture kind {}, which is not one of a sheet's or is given twice",
                record.texture
            )));
        }
        seen.push(record.texture);
    }
    if let Some(map) = &parts.map {
        let tiles = map.pixels.len() / (built::TILE_PIXELS * built::PIXEL_BYTES);
        if let Some(word) = map.words.iter().find(|&&w| w as usize > tiles) {
            return Err(bad(format!(
                "has a map with a tile word {word}, past its {tiles} kept tiles"
            )));
        }
        let mut last = None;
        for place in &map.places {
            if place.checkpoint as usize >= routes || last.is_some_and(|l| place.checkpoint <= l) {
                return Err(bad(format!(
                    "has a map place at checkpoint {}, past the route or out of order",
                    place.checkpoint
                )));
            }
            last = Some(place.checkpoint);
        }
    }
    if let Some(origins) = &parts.origins
        && origins.faces.len() != faces
    {
        return Err(bad(format!(
            "has origins for {} faces, the course has {faces}",
            origins.faces.len()
        )));
    }
    if !parts.timed.is_empty() {
        let same = parts.timed.len() == places.len()
            && parts
                .timed
                .iter()
                .zip(places)
                .all(|(t, p)| t.checkpoint == p.checkpoint);
        if !same {
            return Err(bad("has timed places that are not the places it named"));
        }
        if let Some(t) = parts.timed.iter().find(|t| t.role > built::TIMED_FINISH) {
            return Err(bad(format!(
                "has a timed place of role {}, which is none",
                t.role
            )));
        }
    }
    Ok(())
}

/// The sheets: pictures in the range the game makes sheets in, listed among the extra pictures,
/// rows that lie inside the sheet and name textures of pictures the game has.
fn check_sheets(parts: &built::Parts) -> Result<(), Refusal> {
    for (n, sheet) in parts.sheets.iter().enumerate() {
        if !SHEET_PICTURES.contains(&sheet.picture)
            || !parts.pictures.iter().any(|p| p.picture == sheet.picture)
        {
            return Err(bad(format!(
                "has sheet {n} of picture {}, which is not a sheet picture among its extra pictures",
                sheet.picture
            )));
        }
        if parts.sheets[..n].iter().any(|s| s.picture == sheet.picture) {
            return Err(bad(format!("has sheet picture {} twice", sheet.picture)));
        }
        if sheet.weight > 256 || sheet.parts.is_empty() {
            return Err(bad(format!(
                "has sheet {n} of weight {} and {} rows",
                sheet.weight,
                sheet.parts.len()
            )));
        }
        for row in &sheet.parts {
            for t in [&row.first, &row.second] {
                let corners = [t.u0, t.v0, t.du, t.dv];
                if !is_picture(t.picture)
                    || t.du == 0
                    || t.dv == 0
                    || corners.iter().any(|v| v.unsigned_abs() > 0xFFFF)
                {
                    return Err(bad(format!(
                        "has a row of sheet {n} with a texture of picture {} that is not one",
                        t.picture
                    )));
                }
            }
            let mut turn = row.turn;
            turn.sort_unstable();
            let (w, h) = (sheet_extent(row.first.du), sheet_extent(row.first.dv));
            // In 64 bits: a place near the top of 32 bits must not wrap round into the sheet.
            let outside = |at: u32, len: usize| u64::from(at) + len as u64 > SHEET_SIDE as u64;
            if turn != [0, 1, 2, 3] || outside(row.at[0], w) || outside(row.at[1], h) {
                return Err(bad(format!(
                    "has a row of sheet {n} that is turned wrong or outside the sheet"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::course::tests::good_course;

    /// A program's `rc2k_init` answer of the jobs given.
    fn jobs_block(codes: &[u32]) -> Vec<u8> {
        let mut block = BlockWriter::new();
        for code in codes {
            block.record_u32(OUT_HANDLER, *code);
        }
        block.finish()
    }

    #[test]
    fn a_course_builder_registers_its_one_job_and_nothing_else() {
        let builder = Kind::CourseBuilder.code();
        let interface = Kind::Interface.code();
        let jobs = decode_jobs(&jobs_block(&[builder])).unwrap();
        assert_eq!(jobs, [Kind::CourseBuilder]);
        assert_eq!(builder_jobs_problem(&jobs), None);
        // An interface program's job in a course builder is refused, before or after its own.
        for codes in [[builder, interface], [interface, builder]] {
            let jobs = decode_jobs(&jobs_block(&codes)).unwrap();
            let why = builder_jobs_problem(&jobs).unwrap();
            assert!(why.contains("interface"), "{why}");
        }
        // No bytes at all are an empty block: the answer then lacks the job, by name.
        assert_eq!(decode_jobs(&[]), Ok(Vec::new()));
        assert_eq!(decode_jobs(&jobs_block(&[])), Ok(Vec::new()));
        let why = builder_jobs_problem(&[]).unwrap();
        assert!(why.contains("without the job course_builder"), "{why}");
        // What is not a list of jobs is refused as it is read.
        assert!(decode_jobs(b"not a block").is_err());
        assert!(decode_jobs(&jobs_block(&[builder, builder])).is_err());
        assert!(decode_jobs(&jobs_block(&[99])).is_err());
        let mut odd = BlockWriter::new();
        odd.record(OUT_HANDLER, &[1, 0]).unwrap();
        assert!(decode_jobs(&odd.finish()).is_err());
    }

    const CONTEXT: ResultContext<'static> = ResultContext {
        course: CourseContext::GAME,
    };

    /// What a result is made of, each part replaceable.
    struct Parts {
        course: Option<Vec<u8>>,
        banks: Vec<Vec<u8>>,
        sections: Option<Vec<u8>>,
        places: Option<Vec<u8>>,
        report: Option<Vec<u8>>,
    }

    fn bank(sky: u32, prefs: usize) -> Vec<u8> {
        let mut data = sky.to_le_bytes().to_vec();
        data.resize(4 + prefs, 7);
        data
    }

    fn sections(list: &[[u32; 3]]) -> Vec<u8> {
        let mut data = (list.len() as u32).to_le_bytes().to_vec();
        data.extend(list.iter().flatten().flat_map(|v| v.to_le_bytes()));
        data
    }

    fn places(list: &[(u8, u32)]) -> Vec<u8> {
        let mut data = (list.len() as u32).to_le_bytes().to_vec();
        for (role, at) in list {
            data.push(*role);
            data.extend_from_slice(&at.to_le_bytes());
        }
        data
    }

    fn good() -> Parts {
        Parts {
            course: Some(good_course(6)),
            banks: vec![bank(1, PREFS_SIZE), bank(3, PREFS_SIZE)],
            sections: Some(sections(&[[0, 2, 0], [3, 5, 1]])),
            places: Some(places(&[(0, 0), (1, 2), (2, 5)])),
            report: Some(b"built\nfine\n".to_vec()),
        }
    }

    fn block(parts: &Parts) -> Vec<u8> {
        let mut w = BlockWriter::new();
        if let Some(c) = &parts.course {
            w.record(tag::OUT_COURSE, c).unwrap();
        }
        for b in &parts.banks {
            w.record(tag::OUT_BANK, b).unwrap();
        }
        if let Some(s) = &parts.sections {
            w.record(tag::OUT_SECTIONS, s).unwrap();
        }
        if let Some(p) = &parts.places {
            w.record(tag::OUT_PLACES, p).unwrap();
        }
        if let Some(r) = &parts.report {
            w.record(tag::OUT_REPORT, r).unwrap();
        }
        w.finish()
    }

    fn refused(change: impl FnOnce(&mut Parts)) -> String {
        let mut parts = good();
        change(&mut parts);
        decode_course_result(&block(&parts), &CONTEXT)
            .unwrap_err()
            .0
    }

    #[test]
    fn a_good_result_decodes() {
        let result = decode_course_result(&block(&good()), &CONTEXT).unwrap();
        assert_eq!(result.banks.len(), 2);
        assert_eq!(result.banks[1].sky_slot, 3);
        assert_eq!(result.banks[0].prefs.len(), PREFS_SIZE);
        assert_eq!(
            result.sections,
            [
                Section {
                    first: 0,
                    last: 2,
                    bank: 0
                },
                Section {
                    first: 3,
                    last: 5,
                    bank: 1
                }
            ]
        );
        assert_eq!(
            result.places[1],
            Place {
                role: Role::Split,
                checkpoint: 2
            }
        );
        assert_eq!(result.report, "built\nfine\n");
        assert_eq!(result.summary.checks_forward, 6);
        assert_eq!(result.course, good_course(6));
    }

    #[test]
    fn a_report_is_optional() {
        let mut parts = good();
        parts.report = None;
        assert_eq!(
            decode_course_result(&block(&parts), &CONTEXT)
                .unwrap()
                .report,
            ""
        );
    }

    #[test]
    fn what_is_not_a_block_is_refused() {
        assert!(decode_course_result(&[], &CONTEXT).is_err());
        assert!(decode_course_result(b"RC2P\x01\0\0\0\x81\x01\xFF\xFF\xFF\xFF", &CONTEXT).is_err());
        let too_many = vec![0u8; MAX_OUTPUT_BYTES + 1];
        assert!(
            decode_course_result(&too_many, &CONTEXT)
                .unwrap_err()
                .0
                .contains("more than")
        );
    }

    #[test]
    fn a_missing_or_doubled_record_is_refused() {
        assert!(refused(|p| p.course = None).contains("course"));
        assert!(refused(|p| p.sections = None).contains("sections"));
        assert!(refused(|p| p.places = None).contains("places"));
        assert!(refused(|p| p.banks.clear()).contains("0 banks"));
        assert!(refused(|p| p.banks = vec![bank(1, PREFS_SIZE); MOST_BANKS + 1]).contains("banks"));
        let mut bytes = block(&good());
        let mut w = BlockWriter::new();
        w.record(tag::OUT_REPORT, b"x").unwrap();
        bytes.extend_from_slice(&w.finish()[8..]);
        assert!(
            decode_course_result(&bytes, &CONTEXT)
                .unwrap_err()
                .0
                .contains("twice")
        );
    }

    #[test]
    fn a_bad_course_is_refused_with_its_reason() {
        let why = refused(|p| p.course.as_mut().unwrap().truncate(300));
        assert!(why.contains("not a course file"), "{why}");
    }

    #[test]
    fn a_bank_must_be_exact_and_use_a_sky_the_game_has() {
        assert!(refused(|p| p.banks[0] = bank(1, PREFS_SIZE - 1)).contains("bank"));
        assert!(refused(|p| p.banks[0] = bank(1, PREFS_SIZE + 1)).contains("more than"));
        assert!(refused(|p| p.banks[0] = vec![1, 2]).contains("sky"));
        assert!(refused(|p| p.banks[0] = bank(256, PREFS_SIZE)).contains("sky 256"));
        let mut far_sky = good();
        far_sky.banks[0] = bank(77, PREFS_SIZE);
        assert!(decode_course_result(&block(&far_sky), &CONTEXT).is_ok());
        assert!(refused(|p| p.banks[0] = bank(0, PREFS_SIZE)).contains("sky 0"));
    }

    #[test]
    fn sections_must_be_exact_in_range_and_in_order() {
        assert!(refused(|p| p.sections = Some(vec![1])).contains("count"));
        let mut cut = sections(&[[0, 2, 0]]);
        cut.pop();
        assert!(refused(|p| p.sections = Some(cut)).contains("size"));
        let mut long = sections(&[[0, 2, 0]]);
        long.push(0);
        assert!(refused(|p| p.sections = Some(long)).contains("size"));
        let mut huge = u32::MAX.to_le_bytes().to_vec();
        huge.extend([0; 12]);
        assert!(refused(|p| p.sections = Some(huge)).contains("at most"));
        // One more than a race takes, each a checkpoint long: refused for the count.
        let many: Vec<[u32; 3]> = (0..=MOST_SECTIONS as u32).map(|n| [n, n, 0]).collect();
        assert!(
            refused(|p| p.sections = Some(sections(&many)))
                .contains("65 section entries, the game takes at most 64")
        );
        assert!(refused(|p| p.sections = Some(sections(&[]))).contains("no sections"));
        assert!(refused(|p| p.sections = Some(sections(&[[3, 2, 0]]))).contains("section 0"));
        assert!(refused(|p| p.sections = Some(sections(&[[0, 6, 0]]))).contains("section 0"));
        assert!(
            refused(|p| p.sections = Some(sections(&[[0, 2, 0], [2, 4, 0]]))).contains("section 1")
        );
        assert!(refused(|p| p.sections = Some(sections(&[[0, 2, 2]]))).contains("bank 2"));
    }

    #[test]
    fn the_editors_records_are_written_and_read_back_by_the_programs_side() {
        use rc2k_program::editor::build_in::{EditorBuildIn, EntryIn};
        let stages = [StageInput::game(41, false)];
        let entries = [EntryInput {
            phase: 1,
            kind: 3,
            id: 12,
            payload: vec![9, 8, 7],
        }];
        let base = vec![5u8; 2 << 20];
        let editor = EditorInput {
            target: "plain-1",
            base: Some(&base),
            pack: true,
            entries: &entries,
        };
        // A second phase carries the first phase's whole output: more than a race's input may be.
        let bytes = course_builder_input_for(1, &stages, &[], Some(&editor)).unwrap();
        assert!(bytes.len() > MAX_INPUT_BYTES);
        let read = EditorBuildIn::parse(&bytes).unwrap().unwrap();
        assert_eq!(read.target, "plain-1");
        assert_eq!(read.base.map(<[u8]>::len), Some(base.len()));
        assert!(read.pack);
        assert_eq!(
            read.entries,
            [EntryIn {
                phase: rc2k_program::editor::entry::Phase::AfterBuild,
                kind: 3,
                id: 12,
                payload: &[9, 8, 7]
            }]
        );
        let plain = course_builder_input(1, &stages, &[]).unwrap();
        assert_eq!(EditorBuildIn::parse(&plain), Ok(None));
        for target in ["", "Plain", "a b", "é", &"a".repeat(MAX_TARGET_BYTES + 1)] {
            let bad = EditorInput { target, ..editor };
            assert!(
                course_builder_input_for(1, &stages, &[], Some(&bad)).is_err(),
                "{target:?}"
            );
        }
    }

    #[test]
    fn places_must_be_a_start_splits_and_a_finish() {
        assert!(refused(|p| p.places = Some(places(&[(0, 0)]))).contains("start, splits"));
        assert!(refused(|p| p.places = Some(places(&[(2, 0), (0, 5)]))).contains("start, splits"));
        assert!(
            refused(|p| p.places = Some(places(&[(0, 0), (0, 2), (2, 5)])))
                .contains("start, splits")
        );
        assert!(refused(|p| p.places = Some(places(&[(0, 0), (3, 2), (2, 5)]))).contains("role 3"));
        assert!(refused(|p| p.places = Some(places(&[(0, 0), (2, 6)]))).contains("past the route"));
        assert!(refused(|p| p.places = Some(places(&[(0, 3), (2, 3)]))).contains("follow"));
        assert!(refused(|p| p.places = Some(places(&[(0, 4), (2, 3)]))).contains("follow"));
        let mut cut = places(&[(0, 0), (2, 5)]);
        cut.pop();
        assert!(refused(|p| p.places = Some(cut)).contains("size"));
        let many: Vec<(u8, u32)> = (0..=MOST_PLACES as u32).map(|n| (1, n)).collect();
        assert!(refused(|p| p.places = Some(places(&many))).contains("at most"));
    }

    #[test]
    fn a_report_is_text_without_control_characters() {
        assert!(refused(|p| p.report = Some(vec![0xFF, 0xFE])).contains("UTF-8"));
        assert!(refused(|p| p.report = Some(b"a\x1b[31m".to_vec())).contains("control"));
        assert!(refused(|p| p.report = Some(b"a\0b".to_vec())).contains("control"));
        assert!(refused(|p| p.report = Some(b"a\tb".to_vec())).contains("control"));
        assert!(refused(|p| p.report = Some(vec![b'x'; MAX_REPORT_BYTES + 1])).contains("report"));
        let mut parts = good();
        parts.report = Some("é ü\n".as_bytes().to_vec());
        assert!(decode_course_result(&block(&parts), &CONTEXT).is_ok());
    }

    #[test]
    fn unknown_records_are_skipped() {
        let mut bytes = block(&good());
        let mut w = BlockWriter::new();
        w.record(0x01F0, &[1, 2, 3]).unwrap();
        bytes.extend_from_slice(&w.finish()[8..]);
        assert!(decode_course_result(&bytes, &CONTEXT).is_ok());
    }

    /// Any bytes at all either decode or are refused: none panics (the fuzz target's property).
    #[test]
    fn corrupted_results_never_panic() {
        let file = block(&good());
        let mut state = 0x9E37_79B9u32;
        for _ in 0..3000 {
            let mut bad = file.clone();
            for _ in 0..1 + state % 4 {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let at = (state >> 8) as usize % bad.len();
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                bad[at] = (state >> 24) as u8;
            }
            let cut = (state >> 5) as usize % (bad.len() + 1);
            let _ = decode_course_result(&bad, &CONTEXT);
            let _ = decode_course_result(&bad[..cut], &CONTEXT);
        }
    }

    #[test]
    fn the_input_block_holds_the_stages_and_settings() {
        let stages = [StageInput::game(41, false), StageInput::game(7, true)];
        let settings = [SettingInput {
            name: "tyres".into(),
            kind: tag::SETTING_CHOICE,
            value: 2,
        }];
        let bytes = course_builder_input(3, &stages, &settings).unwrap();
        let block = Block::parse(&bytes).unwrap();
        assert_eq!(
            block.required(tag::IN_REVISION).unwrap(),
            &3u32.to_le_bytes()
        );
        let listed: Vec<&[u8]> = block.all(tag::IN_STAGE).collect();
        assert_eq!(listed, [&[41, 0, 0, 0, 0][..], &[7, 0, 0, 0, 1][..]]);
        let mut f = Fields::new(block.required(tag::IN_SETTING).unwrap());
        assert_eq!(f.u8(), Some(5));
        assert_eq!(f.bytes(5), Some(&b"tyres"[..]));
        assert_eq!(f.u8(), Some(tag::SETTING_CHOICE));
        assert_eq!(f.i64(), Some(2));
        assert!(f.is_done());
        assert_eq!(bytes, course_builder_input(3, &stages, &settings).unwrap());
    }

    #[test]
    fn a_setting_that_cannot_be_passed_is_refused() {
        let setting = |name: &str, kind| SettingInput {
            name: name.into(),
            kind,
            value: 0,
        };
        assert!(course_builder_input(1, &[], &[setting(&"n".repeat(256), 0)]).is_err());
        assert!(course_builder_input(1, &[], &[setting("é", 0)]).is_err());
        assert!(course_builder_input(1, &[], &[setting("a", 3)]).is_err());
        assert!(course_builder_input(1, &[], &[setting(&"n".repeat(255), 1)]).is_ok());
        let many = vec![StageInput::game(1, false); MAX_INPUT_BYTES / 11 + 1];
        assert!(
            course_builder_input(1, &many, &[])
                .unwrap_err()
                .0
                .contains("more than")
        );
    }

    /// The number of extra pictures kept here agrees with the builder's own (`rc2k_joined`, a
    /// dev-dependency).
    #[test]
    fn the_extra_pictures_limit_agrees_with_the_builder() {
        assert_eq!(MOST_EXTRA_PICTURES, rc2k_joined::prefs::EXTRA_KINDS);
    }

    /// A result's extra parts that fit the good result (a route of 6 checkpoints, places at 0, 2
    /// and 5).
    /// How many faces the good course has.
    fn good_faces() -> usize {
        decode_course_result(&block(&good()), &CONTEXT)
            .unwrap()
            .summary
            .faces
    }

    fn good_parts() -> built::Parts {
        let texture = built::SheetTexture {
            picture: 5,
            u0: 0,
            v0: 0,
            du: 0x8000,
            dv: 0x8000,
            swap: false,
        };
        built::Parts {
            prefs: Some(vec![0; PREFS_SIZE]),
            textures: Some(
                (0..300)
                    .map(|n| built::TextureEntry {
                        kind: n,
                        ..built::TextureEntry::default()
                    })
                    .collect(),
            ),
            slots: vec![(40, 0x123)],
            skipped: Vec::new(),
            no_map: None,
            pictures: vec![
                built::ExtraPicture {
                    picture: 2000,
                    list: 1,
                },
                built::ExtraPicture {
                    picture: 2001,
                    list: 1,
                },
            ],
            sheets: vec![built::Sheet {
                picture: 2000,
                weight: 128,
                parts: vec![built::SheetPart {
                    first: texture,
                    second: texture,
                    turn: [0, 1, 2, 3],
                    at: [0, 0],
                }],
            }],
            texture_records: Vec::new(),
            face_pictures: Vec::new(),
            info_records: vec![built::InfoRecord {
                texture: 32_000,
                record: [1; built::INFO_RECORD_BYTES],
            }],
            map: Some(built::Map {
                width: 1,
                height: 1,
                words: vec![1],
                pixels: vec![7; built::TILE_PIXELS * built::PIXEL_BYTES],
                places: vec![built::MapPlace {
                    checkpoint: 3,
                    x: 10,
                    y: 20,
                }],
            }),
            origins: Some(built::Origins {
                sources: vec!["stage 41".to_owned(), "made".to_owned()],
                faces: (0..good_faces())
                    .map(|n| ((n % 2) as u16, n as u32))
                    .collect(),
            }),
            timed: [
                (0, built::TIMED_MARK),
                (2, built::TIMED_SPLIT),
                (5, built::TIMED_FINISH),
            ]
            .into_iter()
            .map(|(checkpoint, role)| built::TimedPlace {
                stage: 41,
                role,
                checkpoint,
            })
            .collect(),
        }
    }

    /// The good result with `extra` parts after its records.
    fn with_parts(extra: &built::Parts) -> Result<CourseResult, String> {
        let mut bytes = block(&good());
        let mut more = BlockWriter::new();
        extra.write(&mut more).unwrap();
        bytes.extend_from_slice(&more.finish()[8..]);
        decode_course_result(&bytes, &CONTEXT).map_err(|e| e.0)
    }

    #[test]
    fn a_result_with_its_parts_decodes_to_them() {
        let extra = good_parts();
        assert_eq!(with_parts(&extra).unwrap().parts, extra);
        assert_eq!(
            with_parts(&built::Parts::default()).unwrap().parts,
            built::Parts::default()
        );
    }

    #[test]
    fn a_part_that_does_not_fit_the_course_is_refused_with_its_reason() {
        type Change = fn(&mut built::Parts);
        let cases: [(&str, Change); 25] = [
            ("preferences of 5 bytes", |p| p.prefs = Some(vec![0; 5])),
            ("table of no textures", |p| p.textures = Some(Vec::new())),
            ("not the empty one", |p| {
                p.textures.as_mut().unwrap()[0].kind = 1;
            }),
            ("animation speed", |p| {
                p.textures.as_mut().unwrap()[1].speed = 256;
            }),
            ("animation frame", |p| {
                let t = &mut p.textures.as_mut().unwrap()[1];
                (t.speed, t.frames[3]) = (4, 300);
            }),
            ("object slot 256", |p| p.slots = vec![(256, 5)]),
            ("of kind 0", |p| p.slots = vec![(3, 0)]),
            ("of kind 10000", |p| p.slots = vec![(3, 10_000)]),
            ("slot 4 twice", |p| p.slots = vec![(4, 5), (4, 6)]),
            ("extra picture 0", |p| p.pictures[0].picture = 0),
            ("list 3", |p| p.pictures[1].list = 3),
            ("picture 2001 twice", |p| p.pictures[0].picture = 2001),
            ("not a sheet picture", |p| p.sheets[0].picture = 5),
            ("sheet 0 of weight 257", |p| p.sheets[0].weight = 257),
            ("sheet 0 of weight 128 and 0 rows", |p| {
                p.sheets[0].parts.clear();
            }),
            ("a texture of picture 0", |p| {
                p.sheets[0].parts[0].second.picture = 0;
            }),
            ("texture of picture 5 that is not one", |p| {
                p.sheets[0].parts[0].first.du = 0;
            }),
            ("turned wrong or outside", |p| {
                p.sheets[0].parts[0].turn = [0, 0, 2, 3];
            }),
            ("turned wrong or outside", |p| {
                p.sheets[0].parts[0].at = [200, 0];
            }),
            // A place that would wrap round into the sheet where a size has 32 bits.
            ("turned wrong or outside", |p| {
                p.sheets[0].parts[0].at = [u32::MAX, 0];
            }),
            ("turned wrong or outside", |p| {
                p.sheets[0].parts[0].at = [0, u32::MAX - 1];
            }),
            ("info record for texture kind 299", |p| {
                p.info_records[0].texture = 299;
            }),
            ("tile word 2", |p| p.map.as_mut().unwrap().words[0] = 2),
            ("not the places it named", |p| p.timed[1].checkpoint = 3),
            ("origins for 1 faces", |p| {
                p.origins.as_mut().unwrap().faces.truncate(1);
            }),
        ];
        for (what, change) in cases {
            let mut extra = good_parts();
            change(&mut extra);
            let why = with_parts(&extra).unwrap_err();
            assert!(why.contains(what), "{what}: {why}");
        }
        for (what, change) in [
            (
                "map place at checkpoint 6",
                (|p: &mut built::Parts| p.map.as_mut().unwrap().places[0].checkpoint = 6) as Change,
            ),
            ("role 4", |p| p.timed[0].role = 4),
        ] {
            let mut extra = good_parts();
            change(&mut extra);
            let why = with_parts(&extra).unwrap_err();
            assert!(why.contains(what), "{what}: {why}");
        }
    }

    #[test]
    fn a_table_of_its_own_and_a_container_are_not_both_taken() {
        // A texture table past 256 entries beside a plain course carries the extra kinds; beside a
        // container of its own it is refused.
        let file = {
            let plain = good_course(6);
            extended_course::join(
                &plain,
                &extended_course::Extras {
                    textures: vec![extended_course::ExtraTexture {
                        kind: 9,
                        ..extended_course::ExtraTexture::default()
                    }],
                    ..extended_course::Extras::default()
                },
            )
            .unwrap()
        };
        let mut bytes = Vec::new();
        let mut w = BlockWriter::new();
        w.record(tag::OUT_COURSE, &file).unwrap();
        for b in &good().banks {
            w.record(tag::OUT_BANK, b).unwrap();
        }
        w.record(tag::OUT_SECTIONS, good().sections.as_ref().unwrap())
            .unwrap();
        w.record(tag::OUT_PLACES, good().places.as_ref().unwrap())
            .unwrap();
        good_parts().write(&mut w).unwrap();
        bytes.extend_from_slice(&w.finish());
        let why = decode_course_result(&bytes, &CONTEXT).unwrap_err().0;
        assert!(why.contains("container with textures of its own"), "{why}");
    }

    #[test]
    fn corrupted_parts_never_panic() {
        let mut bytes = block(&good());
        let mut more = BlockWriter::new();
        good_parts().write(&mut more).unwrap();
        bytes.extend_from_slice(&more.finish()[8..]);
        let step = (bytes.len() / 700).max(1);
        for at in (8..bytes.len()).step_by(step) {
            for value in [0u8, 0x7F, 0xFF] {
                let mut bad = bytes.clone();
                bad[at] = value;
                let _ = decode_course_result(&bad, &CONTEXT);
            }
        }
    }

    /// Writes the good course and the good result as seeds for the fuzz targets, into the folder
    /// `RC2K_FUZZ_SEEDS` names. Run with `--ignored`.
    #[test]
    #[ignore = "writes files for the fuzz corpus"]
    fn write_fuzz_seeds() {
        let dir = std::env::var("RC2K_FUZZ_SEEDS").expect("RC2K_FUZZ_SEEDS");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(format!("{dir}/course"), good_course(6)).unwrap();
        std::fs::write(format!("{dir}/result"), block(&good())).unwrap();
        let input = course_builder_input(
            1,
            &[StageInput::game(41, false)],
            &[SettingInput {
                name: "tyres".into(),
                kind: 2,
                value: 1,
            }],
        )
        .unwrap();
        std::fs::write(format!("{dir}/input"), input).unwrap();
    }
}
