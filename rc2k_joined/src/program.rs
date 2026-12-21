//! The builder as a course builder's job (`rc2k_program::kind::Kind::CourseBuilder`): the input
//! block says which stages and which way, the files come from a source (the game's `read`, for the
//! program built from this crate), and the answer is the output block of the records
//! `rc2k_program::tags::course_builder` names.
//!
//! The same job runs natively (a source over the disk) and inside the program (a source over the
//! game's `read`); the two give the same bytes, which the game's tests compare.

use crate::course::{CourseImage, MADE_STAGE, Origin, RECORD, UNIT};
use crate::course_joins;
use crate::doc_entries::{self, DocEntry};
use crate::game::{self, PREFS_SIZE};
use crate::join_edit::{self, Hiding};
use crate::join_frame::{RouteFrame, StageSpan};
use crate::land_pictures::KindRecords;
use crate::{BuildError, Built, Direction, ModelReaches, Role, StageFiles, joins, put_objects};
use rc2k_program::block::{Block, BlockWriter, Fields};
use rc2k_program::built::{
    self, ExtraPicture, Map, MapPlace, Origins, Parts, TextureEntry, TimedPlace,
};
use rc2k_program::editor::build_in::{EditorBuildIn, EntryIn, RacePlan, plan_asked};
use rc2k_program::editor::entry::Phase;
use rc2k_program::limits::MAX_COURSE_REPORT_BYTES;
use rc2k_program::tags::course_builder as tag;

/// The build revision this builder answers: the game asks for one, and a builder of another
/// refuses.
pub const REVISION: u32 = 1;

/// The mod's own file that holds the joins text (the hand corrections of the roads).
pub const JOINS_FILE: &str = "programs/joins.toml";

/// Why a file could not be given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// No file answers to the key.
    NotFound,
    /// Anything else (not allowed, too large, a failed read), with the reason.
    Failed(String),
}

/// Where the job's files come from, by the game's file keys (lower case, `/`).
pub trait Source {
    /// The whole file.
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError>;

    /// How far the job is. `Err` when the player cancelled: the job ends with that reason.
    fn progress(&mut self, done: u32, total: u32) -> Result<(), String>;
}

pub use crate::stage_names::MOD_STAGE_NUMBER_FROM;

/// What an extended course file (the mods' format with room for more textures) starts with.
const EXTENDED_COURSE_MAGIC: &[u8] = b"RC2X";

/// The most stages a course is built from.
pub const MOST_STAGES: usize = 64;

/// The most bytes of the stages' courses a build reads in all: each is read whole and then held
/// with its shape, profile and plan, so the sum is what the program's memory must hold several
/// times over. A course over it is refused with the reason, not run out of memory.
pub const MOST_COURSE_BYTES: usize = 96 << 20;

/// Where a stage's files are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StageSource {
    /// A stage of the game, by its course number.
    Game(u32),
    /// A stage of a mod: the folder (`stages/<name>/`) and the game's stage it is driven as.
    Mod { name: String, base: u32 },
}

/// The stages asked for and the way each is driven.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The stages' tags (`course_joins::tags_of`), in the order driven: the stage's own number
    /// (a stage of the game its course number, a stage of a mod `MOD_STAGE_NUMBER_FROM` and the
    /// place of its first occurrence: the numbers the documents' joins name) the first time the
    /// stage occurs, and `course_joins::REPEAT_STEP` more for each time after.
    pub places: Vec<u32>,
    /// Where each stage's files are.
    pub sources: Vec<StageSource>,
    /// The way each stage is driven.
    pub ways: Vec<Direction>,
    /// The document of the drive's hand work the race reads (the input's `IN_DOCUMENT`).
    pub document: Option<String>,
}

impl Request {
    /// A request for stages of the game alone, all driven `direction`, with no document named.
    pub fn game(places: Vec<u32>, direction: Direction) -> Request {
        Request {
            sources: places.iter().map(|&p| StageSource::Game(p)).collect(),
            ways: vec![direction; places.len()],
            places: course_joins::tags_of(&places),
            document: None,
        }
    }

    /// The stages' own numbers, in the order driven (what the documents name them by).
    pub fn ids(&self) -> Vec<u32> {
        self.places
            .iter()
            .map(|&tag| course_joins::identity_of(tag))
            .collect()
    }

    /// The way all the stages are driven, when it is one.
    pub fn direction(&self) -> Option<Direction> {
        let first = *self.ways.first()?;
        self.ways.iter().all(|&w| w == first).then_some(first)
    }

    /// The way the document is of (its ending: `_fwd`, `_back`), which says what a join named by
    /// its first stage alone is (`course_joins::plain_ends`); a request that names no document
    /// has the way its stages go, forwards when they go both.
    pub fn document_way(&self) -> Direction {
        if let Some(way) = self.direction() {
            return way;
        }
        match &self.document {
            Some(name) if name.ends_with("_back") => Direction::Backward,
            _ => Direction::Forward,
        }
    }

    /// The mod stages of the course, by the numbers they have in this run and their ids: what a
    /// document names them by (`stage_names`).
    pub fn stage_names(&self) -> Result<crate::stage_names::StageNames, String> {
        let mut mods: Vec<(u32, String)> = Vec::new();
        for (id, source) in self.ids().into_iter().zip(&self.sources) {
            if let StageSource::Mod { name, .. } = source
                && !mods.iter().any(|(n, _)| *n == id)
            {
                mods.push((id, name.clone()));
            }
        }
        crate::stage_names::StageNames::new(mods)
    }

    /// The game's stage each tag is driven as (a stage of a mod: its base stage).
    fn base_of(&self, tag: u32) -> Option<u32> {
        let at = self.places.iter().position(|&n| n == tag)?;
        Some(match &self.sources[at] {
            StageSource::Game(base) | StageSource::Mod { base, .. } => *base,
        })
    }

    /// The request an input block makes. Refused: a block that is not one, another revision, fewer
    /// than two stages or more than `MOST_STAGES`, a place that is no course number, or a stage that
    /// follows itself. `places` of the request holds the stages' tags (a stage that comes again is
    /// told from its first time by its tag).
    pub fn parse(input: &[u8]) -> Result<Request, String> {
        let block = Block::parse(input).map_err(|e| format!("the input is not a block: {e}"))?;
        let revision = block
            .required(tag::IN_REVISION)
            .map_err(|e| format!("the input's revision: {e}"))?;
        let revision = Fields::new(revision)
            .u32()
            .ok_or("the input's revision is cut short")?;
        if revision != REVISION {
            return Err(format!(
                "the game asks for build revision {revision}; this builder makes revision {REVISION}"
            ));
        }
        let mut ids: Vec<u32> = Vec::new();
        let mut sources = Vec::new();
        let mut ways = Vec::new();
        for data in block.all(tag::IN_STAGE) {
            let mut f = Fields::new(data);
            let (Some(place), Some(way)) = (f.u32(), f.u8()) else {
                return Err("a stage of the input is cut short".into());
            };
            if !(1..=99).contains(&place) {
                return Err(format!(
                    "stage {place}: this builder builds stages of the game's own (courses 1 to 99)"
                ));
            }
            if way > 1 {
                return Err(format!("stage {place}: a direction of {way}"));
            }
            let name = match f.u8() {
                None => None,
                Some(len) => {
                    let bytes = f
                        .bytes(usize::from(len))
                        .ok_or("the name of a stage of the input is cut short")?;
                    Some(
                        String::from_utf8(bytes.to_vec())
                            .map_err(|_| "the name of a stage of the input is not text")?,
                    )
                }
            };
            match name {
                None => {
                    ids.push(place);
                    sources.push(StageSource::Game(place));
                }
                Some(name) => {
                    // A stage of a mod is the number of the place it first has in the course.
                    let first = sources
                        .iter()
                        .position(|s| matches!(s, StageSource::Mod { name: n, .. } if *n == name));
                    ids.push(MOD_STAGE_NUMBER_FROM + first.unwrap_or(ids.len()) as u32 + 1);
                    sources.push(StageSource::Mod { name, base: place });
                }
            }
            ways.push(if way == 1 {
                Direction::Backward
            } else {
                Direction::Forward
            });
        }
        if ids.len() < 2 {
            return Err("a course of fewer than two stages".into());
        }
        if ids.len() > MOST_STAGES {
            return Err(format!(
                "a course of {} stages, more than the {MOST_STAGES} this builder joins",
                ids.len()
            ));
        }
        course_joins::check_neighbours(&ids)?;
        let places = course_joins::tags_of(&ids);
        let document = block
            .optional(tag::IN_DOCUMENT)
            .map_err(|e| format!("the input's document: {e}"))?
            .map(|name| {
                String::from_utf8(name.to_vec()).map_err(|_| "the input's document is not text")
            })
            .transpose()?;
        Ok(Request {
            places,
            sources,
            ways,
            document,
        })
    }
}

/// A file that has to be there.
fn must(source: &mut dyn Source, key: &str) -> Result<Vec<u8>, String> {
    source.read(key).map_err(|e| match e {
        ReadError::NotFound => format!("the file {key} is not there"),
        ReadError::Failed(why) => format!("the file {key} could not be read: {why}"),
    })
}

/// A file that may be missing.
fn may(source: &mut dyn Source, key: &str) -> Result<Option<Vec<u8>>, String> {
    match source.read(key) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(ReadError::NotFound) => Ok(None),
        Err(ReadError::Failed(why)) => Err(format!("the file {key} could not be read: {why}")),
    }
}

/// The stage's files: its course, its preferences (the stage's own file, then the source folder's
/// laid over it; a stage of a mod has the base stage's, then its own over them) and its map when
/// the player has one.
fn stage_files(
    source: &mut dyn Source,
    number: u32,
    from: &StageSource,
) -> Result<StageFiles, String> {
    let (base, course, own) = match from {
        StageSource::Game(base) => (
            *base,
            must(source, &format!("srclvls/level{base:02}/cdat00c"))?,
            None,
        ),
        StageSource::Mod { name, base } => {
            let course = must(source, &format!("stages/{name}/cdat00c"))?;
            if course.starts_with(EXTENDED_COURSE_MAGIC) {
                return Err(format!(
                    "the stage `{name}` is a course in the extended format, which this builder does not join (only courses in the game's own format)"
                ));
            }
            (*base, course, Some(name))
        }
    };
    let mut prefs = vec![0u8; PREFS_SIZE];
    let mut keys = vec![
        (format!("files/levels/level{base:02}/localdat"), true),
        (format!("srclvls/level{base:02}/localdat"), false),
    ];
    if let Some(name) = own {
        keys.push((format!("stages/{name}/localdat"), false));
    }
    for (key, required) in keys {
        let file = if required {
            Some(must(source, &key)?)
        } else {
            may(source, &key)?
        };
        if let Some(file) = file {
            let n = file.len().min(PREFS_SIZE);
            prefs[..n].copy_from_slice(&file[..n]);
        }
    }
    game::with_headlights_fixed(base, &mut prefs);
    let own_map = match own {
        Some(name) => may(source, &format!("stages/{name}/map.sq"))?,
        None => None,
    };
    let pace_notes = match own {
        Some(name) => {
            let key = format!("stages/{name}/{}", rc2k_roadkit::pace_file::FILE);
            may(source, &key)?
                .map(|bytes| {
                    String::from_utf8(bytes)
                        .map(|text| crate::calls::PaceText {
                            stage: name.clone(),
                            text,
                        })
                        .map_err(|_| format!("the file {key} is not UTF-8 text"))
                })
                .transpose()?
        }
        None => None,
    };
    let map = match own_map {
        Some(map) => map,
        None => may(source, &format!("files/maps/map{base:02}.sq"))?.unwrap_or_default(),
    };
    Ok(StageFiles {
        number,
        course,
        prefs,
        map,
        pace_notes,
    })
}

/// How far each model the stages name reaches. A kind whose model is not there or is no model is
/// left out: the builder refuses a rally whose roads need it.
fn reaches(source: &mut dyn Source, files: &[StageFiles]) -> Result<ModelReaches, String> {
    let mut reaches = ModelReaches::new();
    for kind in crate::prefs::object_kinds(files) {
        let key = game::model_file(kind);
        if let Some(Ok(reach)) = may(source, &key)?.map(|file| crate::roadside::model_reach(&file))
        {
            reaches.insert(kind, reach);
        }
    }
    Ok(reaches)
}

/// The game's records of the texture kinds, from its three info files.
fn kind_records(source: &mut dyn Source) -> Result<KindRecords, String> {
    let a = must(source, "files/a/textinfo")?;
    let marks = must(source, "files/m/markinfo")?;
    let b = must(source, "files/b/textinfo")?;
    Ok(KindRecords::of_files(&a, &marks, &b))
}

/// Builds the rally `request` asks for from the source's files. `entries` is the text of the
/// entries of the rally's document that shape the build (`doc_entries::joins_text`), laid after the
/// mod's own joins text.
pub fn build(source: &mut dyn Source, request: &Request, entries: &str) -> Result<Built, String> {
    let total = request.places.len() as u32 + 3;
    source.progress(0, total)?;
    let mut course_bytes = 0usize;
    let files = request
        .places
        .iter()
        .zip(&request.sources)
        .enumerate()
        .map(|(n, (&number, from))| {
            source.progress(n as u32, total)?;
            let files = stage_files(source, number, from)?;
            course_bytes = course_bytes.saturating_add(files.course.len());
            if course_bytes > MOST_COURSE_BYTES {
                return Err(format!(
                    "the stages' courses are {course_bytes} bytes by the {} stage, more than the {MOST_COURSE_BYTES} the builder takes in all",
                    n + 1
                ));
            }
            Ok(files)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut joins = String::from_utf8(must(source, JOINS_FILE)?)
        .map_err(|_| format!("the file {JOINS_FILE} is not UTF-8 text"))?;
    if !entries.is_empty() {
        if !joins.ends_with('\n') {
            joins.push('\n');
        }
        joins.push_str(entries);
    }
    source.progress(total - 2, total)?;
    let model_reaches = reaches(source, &files)?;
    let kinds = kind_records(source)?;
    source.progress(total - 1, total)?;
    let mut built = crate::build_course(&files, &request.ways, &joins, &model_reaches, &kinds)
        .map_err(|BuildError(why)| why)?;
    // The game times a stage of a mod as the stage it is driven as, and a stage that occurs
    // again as the stage it is: its car times, rally and difficulty are the base stage's.
    for place in &mut built.report.timed {
        if let Some(base) = request.base_of(place.stage) {
            place.stage = base;
        }
    }
    Ok(built)
}

/// The timed places as the result's start, splits and finish: the first place is the start, the
/// last the finish, the rest splits. Refused: a count or a place too large for a record's number.
fn places_of(timed: &[crate::TimedPlace]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(timed.len() * 5);
    out.extend_from_slice(&word(timed.len())?.to_le_bytes());
    for (n, place) in timed.iter().enumerate() {
        out.push(match n {
            0 => tag::ROLE_START,
            n if n + 1 == timed.len() => tag::ROLE_FINISH,
            _ => tag::ROLE_SPLIT,
        });
        out.extend_from_slice(&word(place.checkpoint)?.to_le_bytes());
    }
    Ok(out)
}

/// A count or a place of the course as the record's number.
fn word(v: usize) -> Result<u32, String> {
    u32::try_from(v).map_err(|_| "a number of the course is too large".to_owned())
}

/// Where each face of the course came from: the stage's own file (its number there) or the builder
/// (its number in the course).
///
/// The stages are listed in the order driven, whether a face of theirs is left or not: an editor
/// reads the course's order from them.
fn origins_of(
    origins: &[Option<Origin>],
    tags: &[u32],
    ways: &[Direction],
) -> Result<built::Origins, String> {
    let mut sources = vec!["made by the builder".to_owned()];
    let mut stages: Vec<u32> = Vec::new();
    let ids: Vec<u32> = tags.iter().map(|&t| course_joins::identity_of(t)).collect();
    let extended = course_joins::is_extended(&ids, ways);
    for (&number, &way) in tags.iter().zip(ways) {
        if sources.len() >= built::MOST_ORIGIN_SOURCES {
            return Err("the course has more sources of faces than the game lists".into());
        }
        stages.push(number);
        let id = crate::stage_names::id_in_force(course_joins::identity_of(number));
        sources.push(course_joins::stage_label(
            number,
            id.as_deref(),
            way,
            extended,
        ));
    }
    let mut faces = Vec::with_capacity(origins.len());
    for (n, origin) in origins.iter().enumerate() {
        faces.push(match origin.filter(|o| o.stage != MADE_STAGE) {
            None => (0, word(n)?),
            Some(o) => {
                let at = match stages.iter().position(|&s| s == o.stage) {
                    Some(at) => at,
                    None => {
                        if sources.len() >= built::MOST_ORIGIN_SOURCES {
                            return Err(
                                "the course has more sources of faces than the game lists".into()
                            );
                        }
                        stages.push(o.stage);
                        sources.push(course_joins::outside_label(o.stage));
                        stages.len() - 1
                    }
                };
                (
                    u16::try_from(at + 1).map_err(|_| "too many sources of faces")?,
                    o.face,
                )
            }
        });
    }
    Ok(built::Origins::new(sources, faces))
}

/// The records beyond the course file, banks, sections and places.
fn parts_of(built: &Built) -> Result<built::Parts, String> {
    let textures = built
        .textures
        .iter()
        .map(|t| TextureEntry::new(t.number, t.tint, t.speed, t.frames))
        .collect();
    let map = built
        .map
        .as_ref()
        .map(|map| {
            let table = &map.table;
            let places = map
                .places
                .iter()
                .map(|&(checkpoint, at)| Ok(MapPlace::new(word(checkpoint)?, at[0], at[1])))
                .collect::<Result<_, String>>()?;
            Ok::<_, String>(Map::new(
                word(table.width)?,
                word(table.height)?,
                table.words.clone(),
                table.pixels.iter().flatten().copied().collect(),
                places,
            ))
        })
        .transpose()?;
    let timed = built
        .report
        .timed
        .iter()
        .map(|t| {
            Ok(TimedPlace::new(
                t.stage,
                match t.role {
                    Role::Mark => built::TIMED_MARK,
                    Role::Start => built::TIMED_START,
                    Role::Split => built::TIMED_SPLIT,
                    Role::Finish => built::TIMED_FINISH,
                },
                word(t.checkpoint)?,
            ))
        })
        .collect::<Result<_, String>>()?;
    let mut parts = built::Parts::new();
    parts.prefs = Some(built.prefs.clone());
    parts.textures = Some(textures);
    parts.slots = built.extra_slots.clone();
    parts.pictures = built
        .extra_pictures
        .iter()
        .map(|p| {
            ExtraPicture::new(
                p.picture,
                match p.list {
                    crate::prefs::PictureList::Objects => 0,
                    crate::prefs::PictureList::Faces => 1,
                    crate::prefs::PictureList::Sky => 2,
                },
            )
        })
        .collect();
    // The builder fades textures with second pictures, not with sheets of its own: no sheets.
    parts.origins = Some(origins_of(
        &built.course.origins,
        &built
            .report
            .stages
            .iter()
            .map(|s| s.number)
            .collect::<Vec<_>>(),
        &built.report.ways,
    )?);
    parts.texture_records = built
        .texture_records
        .iter()
        .map(|(entry, record)| built::TextureRecord::new(*entry, **record))
        .collect();
    parts.face_pictures = built
        .course
        .pictures
        .iter()
        .map(|&(face, corners)| built::FacePicture::new(face, corners))
        .collect();
    parts.map = map;
    parts.no_map = built.report.map_refused.as_deref().map(no_map_reason);
    parts.timed = timed;
    Ok(parts)
}

/// Why the rally has no map, as the game takes it: one line, cut to the most it takes.
fn no_map_reason(why: &str) -> String {
    let line: String = why
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mut end = line.len().min(built::MOST_NO_MAP_REASON_BYTES);
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    let reason = line[..end].trim();
    if reason.is_empty() {
        "the stages' maps cannot be joined".to_owned()
    } else {
        reason.to_owned()
    }
}

/// The report as text the game takes: its lines, only printable characters, no more than the
/// game takes (the lines that do not fit are left out, the log has them all).
fn report_text(built: &Built) -> String {
    let mut text = String::new();
    for line in built.report.lines() {
        let line: String = line
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        if text.len() + line.len() + 1 > MAX_COURSE_REPORT_BYTES {
            break;
        }
        text.push_str(&line);
        text.push('\n');
    }
    text
}

/// The output block of a built rally.
pub fn output(built: &Built) -> Result<Vec<u8>, String> {
    if built.sections.len() != built.stage_ranges.len() {
        return Err("the build has stages and looks that do not match".into());
    }
    let too_long = |e: rc2k_program::block::BlockError| format!("the result does not fit: {e}");
    let mut block = BlockWriter::new();
    block
        .record(tag::OUT_COURSE, &built.course.file())
        .map_err(too_long)?;
    let mut sections = (built.sections.len() as u32).to_le_bytes().to_vec();
    for (n, (section, &(first, last))) in built.sections.iter().zip(&built.stage_ranges).enumerate()
    {
        if section.prefs.len() != PREFS_SIZE {
            return Err(format!("the look of stage {n} is not a preferences file"));
        }
        let mut bank = section.sky_slot.to_le_bytes().to_vec();
        bank.extend_from_slice(&section.prefs);
        block.record(tag::OUT_BANK, &bank).map_err(too_long)?;
        for v in [first, last, n as u32] {
            sections.extend_from_slice(&v.to_le_bytes());
        }
    }
    block
        .record(tag::OUT_SECTIONS, &sections)
        .map_err(too_long)?;
    block
        .record(tag::OUT_PLACES, &places_of(&built.report.timed)?)
        .map_err(too_long)?;
    block
        .record(tag::OUT_REPORT, report_text(built).as_bytes())
        .map_err(too_long)?;
    parts_of(built)?.write(&mut block).map_err(too_long)?;
    Ok(block.finish())
}

/// How the second phase leaves the course.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    /// Made for the loader, as a build with the edits in it would be: hidden faces taken away, the
    /// faces and points grouped by cell. A race's course.
    Pack,
    /// The first phase's numbers kept: a hidden face is given a type byte nothing draws, new faces
    /// and points stand after the last, the cell records are the first phase's. The editor's course.
    Keep,
}

/// The type byte of a face `Finish::Keep` hides: nothing draws it.
const HIDDEN: u8 = 0x80;

/// The source of the faces an entry adds, in a course that keeps the first phase's numbers.
const ADDED: &str = "added by an entry";

/// The document of a target, from the mod's own files (the game's text). A target with no file
/// has no entries.
fn read_document(source: &mut dyn Source, target: &str) -> Result<Vec<DocEntry>, String> {
    let key = doc_entries::TEMPLATE.replace("{target}", target);
    match may(source, &key)? {
        None => Ok(Vec::new()),
        Some(bytes) => {
            let text = String::from_utf8(bytes)
                .map_err(|_| format!("the file {key} is not UTF-8 text"))?;
            doc_entries::parse_document(&text).map_err(|e| format!("the file {key}: {e}"))
        }
    }
}

/// The whole job: the input block in, the output block out. A race's input gives the stages, and
/// the rally's document (when it is one of the game's rallies) the entries; the editor's input
/// gives the target and, in the first phase, the entries that shape the build and, in the second,
/// the first phase's output with the entries applied after it.
pub fn run(source: &mut dyn Source, input: &[u8]) -> Result<Vec<u8>, String> {
    // The documents name a mod's stages by their ids; the course in hand says which numbers they
    // have in this run.
    let names = Request::parse(input)?.stage_names()?;
    names.in_force(|| run_in_force(source, input))
}

fn run_in_force(source: &mut dyn Source, input: &[u8]) -> Result<Vec<u8>, String> {
    match EditorBuildIn::parse(input)? {
        None => {
            let request = Request::parse(input)?;
            let backward = request.document_way() == Direction::Backward;
            let ids = request.ids();
            // A build told no document (a replay made before the rally files named them) reads the
            // one the old joins file's rally of its stages had.
            let target = request
                .document
                .clone()
                .or_else(|| doc_entries::legacy_target_of(&request.places, request.direction()?));
            let entries = match &target {
                Some(target) => read_document(source, target)?,
                None => Vec::new(),
            };
            if plan_asked(input)? {
                return plan_of(target.as_deref(), &entries);
            }
            let before = doc_entries::joins_text(&entries, &ids, backward, |k| {
                !doc_entries::is_after_build(k)
            });
            let first = output(&build(source, &request, &before)?)?;
            let numbers: Vec<u32> = (0..entries.len() as u32).collect();
            let after = doc_entries::joins_text_numbered(
                &entries,
                &numbers,
                &ids,
                backward,
                doc_entries::is_after_build,
            );
            if after.text.is_empty() {
                return Ok(first);
            }
            second_numbered(source, &first, &request, &after, Finish::Pack)
        }
        Some(editor) => {
            let request = Request::parse(input)?;
            let backward = request.document_way() == Direction::Backward;
            let ids = request.ids();
            let phase = if editor.base.is_some() {
                Phase::AfterBuild
            } else {
                Phase::BeforeBuild
            };
            let mut entries = Vec::new();
            let mut numbers = Vec::new();
            for e in editor.entries.iter().filter(|e| e.phase == phase) {
                entries.push(doc_entries::decode(e.kind, e.payload)?);
                numbers.push(e.id);
            }
            match editor.base {
                None => {
                    let before = doc_entries::joins_text(&entries, &ids, backward, |_| true);
                    output(&build(source, &request, &before)?)
                }
                Some(base) => {
                    let after = doc_entries::joins_text_numbered(
                        &entries,
                        &numbers,
                        &ids,
                        backward,
                        |_| true,
                    );
                    if after.text.is_empty() {
                        return Ok(base.to_vec());
                    }
                    let finish = if editor.pack {
                        Finish::Pack
                    } else {
                        Finish::Keep
                    };
                    second_numbered(source, base, &request, &after, finish)
                }
            }
        }
    }
}

/// The answer to a race's plan: the document the build reads, as the editor's entries numbered as
/// the build numbers them (an input with these entries builds the course the same way, in the
/// editor's two phases). A build with no document answers with an empty plan.
fn plan_of(target: Option<&str>, entries: &[DocEntry]) -> Result<Vec<u8>, String> {
    let Some(target) = target else {
        return RacePlan::new("", Vec::new())
            .write()
            .map_err(|e| format!("the plan: {e}"));
    };
    let mut encoded = Vec::with_capacity(entries.len());
    for entry in entries {
        encoded.push(doc_entries::encode(entry)?);
    }
    let list = encoded
        .iter()
        .enumerate()
        .map(|(n, (kind, payload))| {
            EntryIn::new(
                if doc_entries::is_after_build(*kind) {
                    Phase::AfterBuild
                } else {
                    Phase::BeforeBuild
                },
                *kind,
                n as u32,
                payload,
            )
        })
        .collect();
    RacePlan::new(target, list)
        .write()
        .map_err(|e| format!("the plan: {e}"))
}

/// The picture byte each face of a stage's own course file has.
fn picture_bytes(
    source: &mut dyn Source,
    request: &Request,
    stage: u32,
) -> Result<Vec<u8>, String> {
    let at = request
        .places
        .iter()
        .position(|&n| n == stage)
        .ok_or_else(|| format!("stage {stage} is not in the course"))?;
    let key = match &request.sources[at] {
        StageSource::Game(base) => format!("srclvls/level{base:02}/cdat00c"),
        StageSource::Mod { name, .. } => format!("stages/{name}/cdat00c"),
    };
    let file = must(source, &key)?;
    let image =
        CourseImage::parse(&file).map_err(|BuildError(why)| format!("stage {stage}: {why}"))?;
    Ok(image.faces.iter().map(|f| f[1]).collect())
}

/// The stretch of the route each stage has, from the first phase's sections.
fn spans_of(block: &Block<'_>, places: &[u32]) -> Result<Vec<StageSpan>, String> {
    let data = block
        .required(tag::OUT_SECTIONS)
        .map_err(|e| format!("the first phase's sections: {e}"))?;
    let mut f = Fields::new(data);
    let count = f.u32().ok_or("the sections are cut short")? as usize;
    if count != places.len() {
        return Err(format!(
            "the first phase made {count} sections for a rally of {} stages",
            places.len()
        ));
    }
    places
        .iter()
        .map(|&number| {
            let (Some(first), Some(last), Some(_)) = (f.u32(), f.u32(), f.u32()) else {
                return Err("the sections are cut short".to_owned());
            };
            Ok(StageSpan {
                number,
                first: first as usize,
                last: last as usize,
            })
        })
        .collect()
}

/// How far each join of the course lies from the first place that is the same join, in metres
/// (x, up, z), read from the first phase's course (a stage's faces are where the first phase put
/// them, and the join copies the first's, so every face of one stage lies the same shift from the
/// same face of the other): what the second phase moves the places an entry names by
/// (`layout::shifts_of`). All zero where no join occurs twice.
fn copy_shifts(block: &Block<'_>, request: &Request) -> Result<Vec<[f64; 3]>, String> {
    let joins = course_joins::joins_of(&request.ids(), &request.ways);
    let first = course_joins::first_of_each(&joins);
    let mut shifts = vec![[0.0; 3]; joins.len()];
    if first.iter().enumerate().all(|(n, &f)| n == f) {
        return Ok(shifts);
    }
    let course = block
        .required(tag::OUT_COURSE)
        .map_err(|e| format!("the first phase's course: {e}"))?;
    let parts = Parts::read(block).map_err(|e| format!("the first phase's parts: {e}"))?;
    let origins = parts
        .origins
        .ok_or("the first phase's output has no record of where its faces came from")?;
    let image = CourseImage::parse(course).map_err(|BuildError(why)| why)?;
    // Each stage's faces by their number in its own file: the point of its first corner.
    let corner_of = |tag: u32| -> Vec<(u32, [i32; 3])> {
        let Some(source) = origins
            .sources
            .iter()
            .position(|s| course_joins::parse_label(s).map(|(t, _)| t) == Some(tag))
        else {
            return Vec::new();
        };
        origins
            .faces
            .iter()
            .enumerate()
            .filter(|(_, (index, _))| usize::from(*index) == source)
            .filter(|(n, _)| crate::course::is_geometry(&image.faces[*n]))
            .map(|(n, (_, number))| (*number, image.corner(&image.faces[n], 0)))
            .collect()
    };
    for (n, &f) in first.iter().enumerate().filter(|(n, f)| n != *f) {
        let (here, was) = (corner_of(request.places[n]), corner_of(request.places[f]));
        let was: std::collections::HashMap<u32, [i32; 3]> = was.into_iter().collect();
        let mut votes: Vec<([i64; 3], usize)> = Vec::new();
        for (number, p) in here.iter().step_by((here.len() / 9).max(1)) {
            let Some(q) = was.get(number) else {
                continue;
            };
            let metres = |k: usize| {
                (i64::from(p[k]) - i64::from(q[k]) + i64::from(UNIT) / 2)
                    .div_euclid(i64::from(UNIT))
            };
            let d = [metres(0), metres(1), metres(2)];
            match votes.iter_mut().find(|(v, _)| *v == d) {
                Some((_, count)) => *count += 1,
                None => votes.push((d, 1)),
            }
        }
        let best = votes
            .iter()
            .max_by_key(|(_, count)| *count)
            .ok_or_else(|| {
                format!(
                    "the join between stages {} and {} is a copy of an earlier one, but the course has no face of its stages by which to measure how far",
                    request.places[n],
                    request.places[n + 1]
                )
            })?;
        shifts[n] = best.0.map(|v| v as f64);
    }
    Ok(shifts)
}

/// The first phase's course as the second phase works on it, with where each face came from and the
/// route's frame that the made faces are named against (`join_edit::key_of`).
pub fn course_of(
    source: &mut dyn Source,
    base: &[u8],
    request: &Request,
) -> Result<(CourseImage, RouteFrame), String> {
    let block = Block::parse(base).map_err(|e| format!("the first phase's output: {e}"))?;
    let opened = open(source, &block, request, &Pictures::All)?;
    Ok((opened.image, opened.frame))
}

/// The stages whose faces' own pictures the faces' origins are given.
enum Pictures<'a> {
    /// Every stage's: the file of each is read.
    All,
    /// These stages' only (the edits name faces by their pictures in no others); a face of
    /// another stage has picture 0 in its origin.
    Of(&'a [u32]),
}

impl Pictures<'_> {
    fn wants(&self, stage: u32) -> bool {
        match self {
            Pictures::All => true,
            Pictures::Of(stages) => stages.contains(&stage),
        }
    }
}

/// The tables of a course objects were put on changed: its preferences (the slots of the stage table
/// and the pictures of the first stage's lists), the slots beyond them and the pictures loaded
/// beyond the lists.
struct Tables {
    prefs: Vec<u8>,
    slots: Vec<(u32, u32)>,
    pictures: Vec<ExtraPicture>,
}

/// The first phase's course opened for the second phase.
struct Opened {
    image: CourseImage,
    origins: Origins,
    frame: RouteFrame,
    /// The kinds of the course's texture table, whose entries the entries of faces' textures name.
    kinds: Vec<u32>,
}

fn open(
    source: &mut dyn Source,
    block: &Block<'_>,
    request: &Request,
    wanted: &Pictures<'_>,
) -> Result<Opened, String> {
    let course = block
        .required(tag::OUT_COURSE)
        .map_err(|e| format!("the first phase's course: {e}"))?;
    let parts = Parts::read(block).map_err(|e| format!("the first phase's parts: {e}"))?;
    let origins = parts
        .origins
        .ok_or("the first phase's output has no record of where its faces came from")?;
    let kinds: Vec<u32> = parts
        .textures
        .unwrap_or_default()
        .iter()
        .map(|t| t.kind)
        .collect();
    let mut image = CourseImage::parse(course).map_err(|BuildError(why)| why)?;
    if origins.faces.len() != image.faces.len() {
        return Err("the first phase's origins and faces do not match".into());
    }
    // What each face is named by: its stage's face and that face's own picture byte.
    let mut pictures: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut named = Vec::with_capacity(image.faces.len());
    // The stage each source is, when it is one (a course has more than a hundred thousand faces:
    // the sources' labels are read once).
    let stage_of_source: Vec<Option<u32>> = origins
        .sources
        .iter()
        .map(|label| course_joins::parse_label(label).map(|(tag, _)| tag))
        .collect();
    for &(index, number) in &origins.faces {
        let stage = stage_of_source
            .get(usize::from(index))
            .ok_or("a face of a source that is not listed")?;
        let Some(stage) = *stage else {
            named.push(None);
            continue;
        };
        if !wanted.wants(stage) {
            named.push(Some(Origin {
                stage,
                face: number,
                kind: 0,
            }));
            continue;
        }
        let at = match pictures.iter().position(|(s, _)| *s == stage) {
            Some(at) => at,
            None => {
                pictures.push((stage, picture_bytes(source, request, stage)?));
                pictures.len() - 1
            }
        };
        let kind = pictures[at]
            .1
            .get(number as usize)
            .copied()
            .ok_or_else(|| format!("stage {stage} has no face {number}"))?;
        named.push(Some(Origin {
            stage,
            face: number,
            kind,
        }));
    }
    image.origin = named;
    let chain = image.chain().map_err(|BuildError(why)| why)?;
    let route = chain
        .iter()
        .map(|&c| {
            let p = image.marker_place(c);
            (
                f64::from(p[0]) / f64::from(UNIT),
                f64::from(p[2]) / f64::from(UNIT),
            )
        })
        .collect();
    let frame = RouteFrame::new(route, spans_of(block, &request.places)?)?;
    Ok(Opened {
        image,
        origins,
        frame,
        kinds,
    })
}

/// The report's text with what the second phase changed: the counts of its first line and a line
/// for the edits applied.
fn report_after(
    text: &str,
    faces: usize,
    points: usize,
    cells: usize,
    edits: usize,
    notes: &[String],
) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    const AFTER: &str = " checkpoints, ";
    if let Some(first) = lines.first_mut()
        && let Some(at) = first.rfind(AFTER)
    {
        first.truncate(at + AFTER.len());
        first.push_str(&format!("{faces} faces, {points} points, {cells} cells"));
    }
    if edits > 0 || !notes.is_empty() {
        // The line the first phase wrote for the objects it put takes the second phase's edits in
        // its count, as one build's report counts them all; the notes follow the line, before the
        // first phase's own.
        const EDITS: &str = " edits of faces from the joins file applied to the finished course";
        let counted = lines.iter().position(|l| l.ends_with(EDITS));
        let before = counted
            .and_then(|at| lines[at].trim().strip_suffix(EDITS)?.parse::<usize>().ok())
            .unwrap_or(0);
        let mut added = vec![format!("  {}{EDITS}", edits + before)];
        added.extend(notes.iter().map(|n| format!("    {n}")));
        let at = match counted {
            Some(at) => {
                lines.remove(at);
                at
            }
            None => 2.min(lines.len()),
        };
        for (n, line) in added.into_iter().enumerate() {
            lines.insert(at + n, line);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// The entries of the document the edits that were left out are, by number, for the result: at most
/// `MOST_SKIPPED`, each with a reason that is one printable line of at most
/// `MOST_SKIPPED_REASON_BYTES` bytes. An edit that no entry's table holds (the text was not made from
/// entries) is only in the report. `left_out` are the lines of the entries that were left out and
/// the reasons.
fn skipped_of<'a>(
    left_out: impl Iterator<Item = (usize, &'a str)>,
    after: &doc_entries::NumberedText,
) -> Vec<built::Skipped> {
    let mut out: Vec<built::Skipped> = Vec::new();
    for (line, why) in left_out {
        let Some(entry) = after.entry_at(line) else {
            continue;
        };
        if out.len() >= built::MOST_SKIPPED || out.iter().any(|o| o.entry == entry) {
            continue;
        }
        let mut reason: String = why
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        while reason.len() > built::MOST_SKIPPED_REASON_BYTES {
            reason.pop();
        }
        out.push(built::Skipped::new(entry, reason));
    }
    out
}

/// The second phase: the entries (`after`, a joins file's tables) applied to the first phase's output
/// `base`, the way the build applies them to the finished course.
pub fn second(
    source: &mut dyn Source,
    base: &[u8],
    request: &Request,
    after: &str,
    finish: Finish,
) -> Result<Vec<u8>, String> {
    let text = doc_entries::NumberedText {
        text: after.to_owned(),
        lines: Vec::new(),
    };
    second_numbered(source, base, request, &text, finish)
}

/// `second`, the entries' tables numbered: an entry that does not apply is left out and listed
/// (`built::Skipped`) by its number.
pub fn second_numbered(
    source: &mut dyn Source,
    base: &[u8],
    request: &Request,
    after: &doc_entries::NumberedText,
    finish: Finish,
) -> Result<Vec<u8>, String> {
    let too_long = |e: rc2k_program::block::BlockError| format!("the result does not fit: {e}");
    let block = Block::parse(base).map_err(|e| format!("the first phase's output: {e}"))?;
    let shifts = copy_shifts(&block, request)?;
    let plan = joins::plan(
        &after.text,
        &[],
        &joins::Course {
            tags: request.places.clone(),
            ways: request.ways.clone(),
            shifts,
        },
    )
    .map_err(|BuildError(why)| why)?;
    // The faces' own pictures are read for the stages the edits name faces by them of.
    let by_picture: Vec<u32> = plan
        .edits
        .iter()
        .flat_map(|e| e.edit.stages_by_picture())
        .collect();
    let Opened {
        mut image,
        mut origins,
        frame,
        kinds,
    } = open(source, &block, request, &Pictures::Of(&by_picture))?;
    let course = block
        .required(tag::OUT_COURSE)
        .map_err(|e| format!("the first phase's course: {e}"))?;
    let first_faces = image.faces.len();
    let hiding = match finish {
        Finish::Pack => Hiding::Remove,
        Finish::Keep => Hiding::Mark(HIDDEN),
    };
    // The objects put on the course come first (an entry that follows may name one). They take
    // slots, pictures and places of the picture lists as the first phase left them: the tables
    // they end with are the course's.
    let parts = Parts::read(&block).map_err(|e| format!("the first phase's parts: {e}"))?;
    let mut put = put_objects::Put::default();
    let mut tables: Option<Tables> = None;
    if !plan.objects.is_empty() {
        let prefs = parts
            .prefs
            .clone()
            .ok_or("the first phase's output has no preferences to put objects by")?;
        let pictures = parts
            .pictures
            .iter()
            .map(|p| crate::prefs::ExtraPicture {
                picture: p.picture,
                list: match p.list {
                    0 => crate::prefs::PictureList::Objects,
                    1 => crate::prefs::PictureList::Faces,
                    _ => crate::prefs::PictureList::Sky,
                },
            })
            .collect();
        let mut objects = crate::prefs::Plan::reopened(prefs, parts.slots.clone(), pictures);
        put = put_objects::put(&mut image, &mut objects, &plan.objects);
        tables = Some(Tables {
            prefs: objects.base,
            slots: objects.extra_slots,
            pictures: objects
                .extra_pictures
                .iter()
                .map(|p| {
                    ExtraPicture::new(
                        p.picture,
                        match p.list {
                            crate::prefs::PictureList::Objects => 0,
                            crate::prefs::PictureList::Faces => 1,
                            crate::prefs::PictureList::Sky => 2,
                        },
                    )
                })
                .collect(),
        });
    }
    // The textures the entries add are put in the table after the stage's own 256.
    let mut table = join_edit::TextureTable::of(&kinds);
    table.owned = parts
        .texture_records
        .iter()
        .map(|r| (r.entry as usize, Box::new(r.record)))
        .collect();
    // A knife's cut lays its pieces' pictures by the textures' records: the game's are read only
    // for it.
    if plan
        .edits
        .iter()
        .any(|e| matches!(e.edit, join_edit::Edit::Cut { .. }))
    {
        table.game = crate::game_records(&table.kinds, &kind_records(source)?);
    }
    let table_before = table.clone();
    table.grow_for(&plan.edits);
    let done = join_edit::apply_hiding_with(&mut image, &plan.edits, &frame, &table, hiding);
    let edits = done.applied + put.placed;
    let skipped = skipped_of(
        done.skipped
            .iter()
            .map(|s| (s.line, s.reason.as_str()))
            .chain(
                put.failed
                    .iter()
                    .filter_map(|(n, why)| Some((*plan.object_lines.get(*n)?, why.as_str()))),
            ),
        after,
    );
    let mut notes = done.notes_lines();
    notes.extend(put.notes.iter().cloned());
    let records = {
        let at = crate::course::HEADER;
        let count = crate::course::dword(course, 4) as usize;
        course[at..at + count * RECORD].to_vec()
    };
    // The faces' own picture corners, by the numbers the course file gives them.
    let mut face_pictures: Vec<(u32, crate::course::PictureCorners)> =
        image.pictures.iter().map(|(&k, &c)| (k, c)).collect();
    let (file, cells) = match finish {
        Finish::Pack => {
            let packed = image.pack();
            origins = origins_of(&packed.origins, &request.places, &request.ways)?;
            let cells = packed.records.len() / RECORD;
            face_pictures.clone_from(&packed.pictures);
            (packed.file(), cells)
        }
        Finish::Keep => {
            let source = match origins.sources.iter().position(|s| s == ADDED) {
                Some(at) => at,
                None => {
                    origins.sources.push(ADDED.into());
                    origins.sources.len() - 1
                }
            };
            for n in first_faces..image.faces.len() {
                origins.faces.push((
                    u16::try_from(source).map_err(|_| "too many sources")?,
                    word(n - first_faces)?,
                ));
            }
            (image.file_keeping(&records), records.len() / RECORD)
        }
    };
    let mut origin_block = BlockWriter::new();
    let mut origin_parts = Parts::new();
    origin_parts.origins = Some(origins);
    origin_parts.skipped = skipped.clone();
    origin_parts.write(&mut origin_block).map_err(too_long)?;
    let origin_block = origin_block.finish();
    let origin_block = Block::parse(&origin_block).map_err(|e| format!("the origins: {e}"))?;
    let origin_record = origin_block
        .required(tag::OUT_ORIGINS)
        .map_err(|e| format!("the origins: {e}"))?;
    let (faces, points) = (image.faces.len(), image.points.len());
    // The tables the objects put changed: their records (the slots beyond the stage table's and the
    // pictures beyond the lists, when there are any) go where a block has them, in the order of the
    // tags.
    let mut changed: Vec<(u16, Vec<u8>)> = Vec::new();
    let table_grew = table != table_before;
    if tables.is_some() || table_grew {
        let mut written = BlockWriter::new();
        let (slots, pictures) = tables
            .as_ref()
            .map(|t| (t.slots.clone(), t.pictures.clone()))
            .unwrap_or_default();
        let (textures, texture_records) = if table_grew {
            let mut entries: Vec<TextureEntry> = parts.textures.clone().unwrap_or_default();
            for (n, &kind) in table.kinds.iter().enumerate().skip(entries.len()) {
                debug_assert_eq!(entries.len(), n);
                // A new entry: its kind, no tint, no animation.
                entries.push(TextureEntry::new(kind, 0, 0, [0; built::FRAMES]));
            }
            let records = table
                .owned
                .iter()
                .map(|(at, record)| built::TextureRecord::new(*at as u32, **record))
                .collect();
            (Some(entries), records)
        } else {
            (None, Vec::new())
        };
        let mut table_parts = Parts::new();
        table_parts.slots = slots;
        table_parts.pictures = pictures;
        table_parts.textures = textures;
        table_parts.texture_records = texture_records;
        table_parts.write(&mut written).map_err(too_long)?;
        let written = written.finish();
        let written = Block::parse(&written).map_err(|e| format!("the object tables: {e}"))?;
        changed = written
            .records()
            .map(|r| (r.tag, r.data.to_vec()))
            .collect();
        changed.reverse();
    }
    let mut out = BlockWriter::new();
    for record in block.records() {
        while let Some((tag, data)) = changed.pop_if(|(tag, _)| *tag < record.tag) {
            out.record(tag, &data).map_err(too_long)?;
        }
        let data: Vec<u8> = match record.tag {
            tag::OUT_COURSE => file.clone(),
            tag::OUT_ORIGINS => origin_record.to_vec(),
            tag::OUT_REPORT => report_after(
                &String::from_utf8_lossy(record.data),
                faces,
                points,
                cells,
                edits,
                &notes,
            )
            .into_bytes(),
            // The base's own list (a base the editor gave back) is not this phase's.
            tag::OUT_SKIPPED | tag::OUT_FACE_PICTURES => continue,
            // The lists the objects put changed are written in their place, from the tables.
            tag::OUT_SLOTS | tag::OUT_PICTURES if tables.is_some() => continue,
            tag::OUT_TEXTURES | tag::OUT_TEXTURE_RECORDS if table_grew => continue,
            tag::OUT_PREFS if tables.is_some() => {
                tables.as_ref().map_or_else(Vec::new, |t| t.prefs.clone())
            }
            _ => record.data.to_vec(),
        };
        out.record(record.tag, &data).map_err(too_long)?;
    }
    while let Some((tag, data)) = changed.pop() {
        out.record(tag, &data).map_err(too_long)?;
    }
    if let Some(list) = origin_block
        .optional(tag::OUT_SKIPPED)
        .map_err(|e| format!("the skipped entries: {e}"))?
    {
        out.record(tag::OUT_SKIPPED, list).map_err(too_long)?;
    }
    if !face_pictures.is_empty() {
        let mut pictures = BlockWriter::new();
        let mut picture_parts = Parts::new();
        picture_parts.face_pictures = face_pictures
            .iter()
            .map(|&(face, corners)| built::FacePicture::new(face, corners))
            .collect();
        picture_parts.write(&mut pictures).map_err(too_long)?;
        let pictures = pictures.finish();
        let pictures = Block::parse(&pictures).map_err(|e| format!("the face pictures: {e}"))?;
        let record = pictures
            .required(tag::OUT_FACE_PICTURES)
            .map_err(|e| format!("the face pictures: {e}"))?;
        out.record(tag::OUT_FACE_PICTURES, record)
            .map_err(too_long)?;
    }
    Ok(out.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A source whose every file is `size` bytes of zeros.
    struct Zeros(usize);

    impl Source for Zeros {
        fn read(&mut self, _key: &str) -> Result<Vec<u8>, ReadError> {
            Ok(vec![0; self.0])
        }

        fn progress(&mut self, _done: u32, _total: u32) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn courses_past_the_byte_limit_are_refused_with_the_reason_before_they_are_built() {
        let request = Request::game(vec![1, 2, 3], Direction::Forward);
        let why = build(&mut Zeros(MOST_COURSE_BYTES / 2 + 1), &request, "").unwrap_err();
        assert!(
            why.contains("more than the") && why.contains("2 stage"),
            "{why}"
        );
    }

    #[test]
    fn the_second_phases_edits_are_counted_with_the_first_phases_in_one_line() {
        let first = "rally: 10 checkpoints, 5 faces, 6 points, 7 cells\n  1 finish calls\n  \
                     1 edits of faces from the joins file applied to the finished course\n    \
                     object 1: not put\n  2 more\n";
        let text = report_after(first, 8, 9, 10, 4, &["an edit: left out".to_owned()]);
        assert_eq!(
            text,
            "rally: 10 checkpoints, 8 faces, 9 points, 10 cells\n  1 finish calls\n  \
             5 edits of faces from the joins file applied to the finished course\n    \
             an edit: left out\n    object 1: not put\n  2 more\n"
        );
        let plain = report_after("a\nb\nc\n", 1, 2, 3, 4, &[]);
        assert_eq!(
            plain,
            "a\nb\n  4 edits of faces from the joins file applied to the finished course\nc\n"
        );
    }

    fn input(stages: &[(u32, u8)], revision: u32) -> Vec<u8> {
        let mut block = BlockWriter::new();
        block.record_u32(tag::IN_REVISION, revision);
        for &(place, way) in stages {
            let mut data = place.to_le_bytes().to_vec();
            data.push(way);
            block.record(tag::IN_STAGE, &data).unwrap();
        }
        block.finish()
    }

    /// Stages of any countries, a stage of a mod in the middle and a document: the numbers of the
    /// documents' joins are the courses' and, for a mod's stage, 100 and its place.
    #[test]
    fn a_request_may_mix_stages_of_the_game_and_of_mods_and_names_its_document() {
        let mut block = BlockWriter::new();
        block.record_u32(tag::IN_REVISION, REVISION);
        for (place, name) in [(41, None), (63, None), (21, Some("flat")), (22, None)] {
            let mut data = (place as u32).to_le_bytes().to_vec();
            data.push(0);
            if let Some(name) = name {
                data.push(name.len() as u8);
                data.extend_from_slice(name.as_bytes());
            }
            block.record(tag::IN_STAGE, &data).unwrap();
        }
        block.record(tag::IN_DOCUMENT, b"tours__three_fwd").unwrap();
        let request = Request::parse(&block.finish()).unwrap();
        assert_eq!(request.places, [41, 63, 103, 22]);
        assert_eq!(
            request.sources[2],
            StageSource::Mod {
                name: "flat".into(),
                base: 21
            }
        );
        assert_eq!(request.document.as_deref(), Some("tours__three_fwd"));
        assert_eq!(request.direction(), Some(Direction::Forward));
        // The documents name the mod's stage by its id, whatever number the run gives it.
        let names = request.stage_names().unwrap();
        assert_eq!(names.text_of(103).unwrap(), "flat");
        assert_eq!(names.tag_of("flat").unwrap(), 103);
        // A stage of the game twice, one stage, and more than 64 are refused.
        assert!(Request::parse(&input(&[(41, 0), (41, 0)], REVISION)).is_err());
        assert!(Request::parse(&input(&[(41, 0)], REVISION)).is_err());
        let many: Vec<(u32, u8)> = (0..=MOST_STAGES as u32).map(|n| (1 + n % 99, 0)).collect();
        assert!(
            Request::parse(&input(&many, REVISION))
                .unwrap_err()
                .contains("more than the 64")
        );
    }

    /// A course of a dozen stages of mods, one of them driven twice, among the game's: each has its
    /// own number, the documents name each by its id and read the repeat back as the repeat.
    #[test]
    fn a_course_of_twelve_mod_stages_names_each_by_its_id_and_a_repeat_as_a_repeat() {
        let mut block = BlockWriter::new();
        block.record_u32(tag::IN_REVISION, REVISION);
        let mut places: Vec<(u32, Option<String>)> = vec![(41, None)];
        for n in 1..=12u32 {
            places.push((20 + n % 5 + 1, Some(format!("stage-{n}"))));
            if n % 4 == 0 {
                places.push((42 + n / 4, None));
            }
        }
        places.push((22, Some("stage-3".to_owned())));
        for (place, name) in &places {
            let mut data = place.to_le_bytes().to_vec();
            data.push(0);
            if let Some(name) = name {
                data.push(name.len() as u8);
                data.extend_from_slice(name.as_bytes());
            }
            block.record(tag::IN_STAGE, &data).unwrap();
        }
        let request = Request::parse(&block.finish()).unwrap();
        let names = request.stage_names().unwrap();
        let mut seen = Vec::new();
        for (at, (_, name)) in places.iter().enumerate() {
            let Some(name) = name else { continue };
            let tag = request.places[at];
            let text = names.text_of(tag).unwrap();
            assert_eq!(names.tag_of(&text).unwrap(), tag, "{name} at {at}");
            if seen.contains(name) {
                assert_eq!(text, format!("{name}#1"), "the repeat");
            } else {
                assert_eq!(&text, name);
                seen.push(name.clone());
            }
        }
        assert_eq!(seen.len(), 12);
        let mut numbers: Vec<u32> = request
            .ids()
            .into_iter()
            .filter(|&n| n > MOD_STAGE_NUMBER_FROM)
            .collect();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), 12, "twelve stages, twelve numbers");
    }

    #[test]
    fn a_request_is_the_stages_and_the_way() {
        let six: Vec<(u32, u8)> = (41..=46).map(|n| (n, 1)).collect();
        let request = Request::parse(&input(&six, REVISION)).unwrap();
        assert_eq!(request.places, [41, 42, 43, 44, 45, 46]);
        assert_eq!(request.direction(), Some(Direction::Backward));
        let two = Request::parse(&input(&[(41, 0), (42, 0)], REVISION)).unwrap();
        assert_eq!(two.direction(), Some(Direction::Forward));
    }

    #[test]
    fn a_course_may_take_a_stage_again_and_each_stage_goes_its_own_way() {
        let request =
            Request::parse(&input(&[(41, 0), (42, 0), (41, 1), (42, 0)], REVISION)).unwrap();
        assert_eq!(request.places, [41, 42, 1041, 1042]);
        assert_eq!(request.ids(), [41, 42, 41, 42]);
        assert_eq!(
            request.ways,
            [
                Direction::Forward,
                Direction::Forward,
                Direction::Backward,
                Direction::Forward
            ]
        );
        assert_eq!(request.direction(), None);
        assert_eq!(request.base_of(1041), Some(41));
        assert_eq!(request.document_way(), Direction::Forward);
        let back = Request {
            document: Some("tour_back".into()),
            ..request
        };
        assert_eq!(back.document_way(), Direction::Backward);
    }

    #[test]
    fn a_request_that_is_not_one_this_builder_makes_is_refused() {
        for (bytes, what) in [
            (b"not a block".to_vec(), "not a block"),
            (input(&[(41, 0), (42, 0)], REVISION + 1), "revision"),
            (input(&[(41, 0)], REVISION), "fewer than two"),
            (input(&[(41, 0), (0, 0)], REVISION), "courses 1 to 99"),
            (input(&[(41, 0), (100, 0)], REVISION), "courses 1 to 99"),
            (input(&[(41, 0), (42, 2)], REVISION), "direction"),
            (
                input(&[(41, 0), (41, 1), (42, 0)], REVISION),
                "follows itself",
            ),
            (BlockWriter::new().finish(), "revision"),
        ] {
            let why = Request::parse(&bytes).unwrap_err();
            assert!(why.contains(what), "{why}");
        }
    }

    #[test]
    fn the_places_are_a_start_splits_and_a_finish() {
        let at = |checkpoint| crate::TimedPlace {
            stage: 41,
            role: Role::Split,
            checkpoint,
        };
        let bytes = places_of(&[at(0), at(5), at(9), at(12)]).unwrap();
        assert_eq!(&bytes[..4], 4u32.to_le_bytes());
        let roles: Vec<u8> = bytes[4..].chunks(5).map(|c| c[0]).collect();
        assert_eq!(
            roles,
            [
                tag::ROLE_START,
                tag::ROLE_SPLIT,
                tag::ROLE_SPLIT,
                tag::ROLE_FINISH
            ]
        );
    }

    #[test]
    fn the_stages_the_game_fixes_light_their_cars_ground_as_it_does() {
        let light = |prefs: &[u8], k: usize| {
            u32::from_le_bytes(prefs[0x18B0 + 4 * k..0x18B4 + 4 * k].try_into().unwrap())
        };
        for (number, own) in [(21, 0), (62, 0), (54, 0xAB), (41, 0), (22, 0x37)] {
            let mut prefs = vec![0u8; PREFS_SIZE];
            for k in 0..3 {
                prefs[0x18B0 + 4 * k] = own;
            }
            prefs[0x18B0 + 12] = 0x5A;
            game::with_headlights_fixed(number, &mut prefs);
            let fixed = [21, 62, 54].contains(&number);
            for k in 0..3 {
                assert_eq!(light(&prefs, k), if fixed { 0xFF } else { u32::from(own) });
            }
            // The word after the three is the stage's own.
            assert_eq!(light(&prefs, 3), 0x5A);
        }
    }

    #[test]
    fn the_models_are_found_by_their_kinds_folders() {
        assert_eq!(game::model_file(1), "files/a/obj0001.ro3");
        assert_eq!(game::model_file(0x18F), "files/a/obj0399.ro3");
        assert_eq!(game::model_file(0x190), "files/b/obj0400.ro3");
        assert_eq!(game::model_file(0x258), "files/g/frnt/obj0600.ro3");
        assert_eq!(game::model_file(0x320), "files/s/extr/obj0800.ro3");
    }
}
