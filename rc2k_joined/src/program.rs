//! The builder as a course builder's job (`rc2k_program::kind::Kind::CourseBuilder`): the input
//! block says which stages and which way, the files come from a source (the game's `read`, for the
//! program built from this crate), and the answer is the output block of the records
//! `rc2k_program::tags::course_builder` names.
//!
//! The same job runs natively (a source over the disk) and inside the program (a source over the
//! game's `read`); the two give the same bytes, which the game's tests compare.

use crate::game::{self, PREFS_SIZE};
use crate::{BuildError, Built, Direction, ModelReaches, Role, StageFiles};
use rc2k_program::block::{Block, BlockWriter, Fields};
use rc2k_program::built::{
    self, ExtraPicture, InfoRecord, Map, MapPlace, Sheet, SheetPart, SheetTexture, TextureEntry,
    TimedPlace,
};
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

/// The stages asked for and the way they are driven.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The game's course numbers, in the order driven.
    pub places: Vec<u32>,
    pub direction: Direction,
}

impl Request {
    /// The request an input block makes. Refused: a block that is not one, another revision, fewer
    /// than two stages, a place that is no course number, or stages that do not all go one way.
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
        let mut places = Vec::new();
        let mut backwards = Vec::new();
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
            places.push(place);
            backwards.push(way == 1);
        }
        if places.len() < 2 {
            return Err("a rally of fewer than two stages".into());
        }
        if backwards.iter().any(|&b| b != backwards[0]) {
            return Err("the stages do not all go the same way".into());
        }
        let direction = if backwards[0] {
            Direction::Backward
        } else {
            Direction::Forward
        };
        Ok(Request { places, direction })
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
/// laid over it) and its map when the player has one.
fn stage_files(source: &mut dyn Source, number: u32) -> Result<StageFiles, String> {
    let course = must(source, &format!("srclvls/level{number:02}/cdat00c"))?;
    let mut prefs = vec![0u8; PREFS_SIZE];
    for (key, required) in [
        (format!("files/levels/level{number:02}/localdat"), true),
        (format!("srclvls/level{number:02}/localdat"), false),
    ] {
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
    let map = may(source, &format!("files/maps/map{number:02}.sq"))?.unwrap_or_default();
    Ok(StageFiles {
        number,
        course,
        prefs,
        map,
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

/// Builds the rally `request` asks for from the source's files.
pub fn build(source: &mut dyn Source, request: &Request) -> Result<Built, String> {
    let total = request.places.len() as u32 + 3;
    source.progress(0, total)?;
    let files = request
        .places
        .iter()
        .enumerate()
        .map(|(n, &place)| {
            source.progress(n as u32, total)?;
            stage_files(source, place)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let info = game::course_info(
        &must(source, "files/a/textinfo")?,
        &must(source, "files/m/markinfo")?,
        &must(source, "files/b/textinfo")?,
    );
    let joins = String::from_utf8(must(source, JOINS_FILE)?)
        .map_err(|_| format!("the file {JOINS_FILE} is not UTF-8 text"))?;
    source.progress(total - 2, total)?;
    let model_reaches = reaches(source, &files)?;
    source.progress(total - 1, total)?;
    crate::build_rally(&files, &info, request.direction, &joins, &model_reaches)
        .map_err(|BuildError(why)| why)
}

/// The timed places as the result's start, splits and finish: the first place is the start, the
/// last the finish, the rest splits.
fn places_of(timed: &[crate::TimedPlace]) -> Vec<u8> {
    let mut out = Vec::with_capacity(timed.len() * 5);
    out.extend_from_slice(&(timed.len() as u32).to_le_bytes());
    for (n, place) in timed.iter().enumerate() {
        out.push(match n {
            0 => tag::ROLE_START,
            n if n + 1 == timed.len() => tag::ROLE_FINISH,
            _ => tag::ROLE_SPLIT,
        });
        out.extend_from_slice(&(place.checkpoint as u32).to_le_bytes());
    }
    out
}

fn texture_of(t: &crate::blend::Texture) -> SheetTexture {
    SheetTexture {
        picture: t.picture,
        u0: t.frame.u0,
        v0: t.frame.v0,
        du: t.frame.du,
        dv: t.frame.dv,
        swap: t.frame.swap,
    }
}

/// A count or a place of the course as the record's number.
fn word(v: usize) -> Result<u32, String> {
    u32::try_from(v).map_err(|_| "a number of the course is too large".to_owned())
}

/// Where each face of the course came from: the stage's own file (its number there) or the builder.
fn origins_of(built: &Built) -> Result<built::Origins, String> {
    let mut sources = vec!["made by the builder".to_owned()];
    let mut stages: Vec<u32> = Vec::new();
    let mut faces = Vec::with_capacity(built.course.origins.len());
    for (n, origin) in built.course.origins.iter().enumerate() {
        faces.push(match origin {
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
                        sources.push(format!("stage {}", o.stage));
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
    Ok(built::Origins { sources, faces })
}

/// The records beyond the course file, banks, sections and places.
fn parts_of(built: &Built) -> Result<built::Parts, String> {
    let textures = built
        .textures
        .iter()
        .map(|t| TextureEntry {
            kind: t.number,
            tint: t.tint,
            speed: t.speed,
            frames: t.frames,
        })
        .collect();
    let sheets = built
        .sheets
        .iter()
        .map(|sheet| {
            Ok(Sheet {
                picture: sheet.picture,
                weight: sheet.weight,
                parts: sheet
                    .parts
                    .iter()
                    .map(|p| {
                        Ok(SheetPart {
                            first: texture_of(&p.first),
                            second: texture_of(&p.second),
                            turn: p.turn,
                            at: [word(p.at.0)?, word(p.at.1)?],
                        })
                    })
                    .collect::<Result<_, String>>()?,
            })
        })
        .collect::<Result<_, String>>()?;
    let map = built
        .map
        .as_ref()
        .map(|map| {
            let table = &map.table;
            Ok::<_, String>(Map {
                width: word(table.width)?,
                height: word(table.height)?,
                words: table.words.clone(),
                pixels: table.pixels.iter().flatten().copied().collect(),
                places: map
                    .places
                    .iter()
                    .map(|&(checkpoint, at)| {
                        Ok(MapPlace {
                            checkpoint: word(checkpoint)?,
                            x: at[0],
                            y: at[1],
                        })
                    })
                    .collect::<Result<_, String>>()?,
            })
        })
        .transpose()?;
    let timed = built
        .report
        .timed
        .iter()
        .map(|t| {
            Ok(TimedPlace {
                stage: t.stage,
                role: match t.role {
                    Role::Mark => built::TIMED_MARK,
                    Role::Start => built::TIMED_START,
                    Role::Split => built::TIMED_SPLIT,
                    Role::Finish => built::TIMED_FINISH,
                },
                checkpoint: word(t.checkpoint)?,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(built::Parts {
        prefs: Some(built.prefs.clone()),
        textures: Some(textures),
        slots: built.extra_slots.clone(),
        pictures: built
            .extra_pictures
            .iter()
            .map(|p| ExtraPicture {
                picture: p.picture,
                list: match p.list {
                    crate::prefs::PictureList::Objects => 0,
                    crate::prefs::PictureList::Faces => 1,
                    crate::prefs::PictureList::Sky => 2,
                },
            })
            .collect(),
        sheets,
        origins: Some(origins_of(built)?),
        info_records: built
            .info_records
            .iter()
            .map(|&(texture, record)| InfoRecord { texture, record })
            .collect(),
        map,
        timed,
    })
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
        .record(tag::OUT_PLACES, &places_of(&built.report.timed))
        .map_err(too_long)?;
    block
        .record(tag::OUT_REPORT, report_text(built).as_bytes())
        .map_err(too_long)?;
    parts_of(built)?.write(&mut block).map_err(too_long)?;
    Ok(block.finish())
}

/// The whole job: the input block in, the output block out.
pub fn run(source: &mut dyn Source, input: &[u8]) -> Result<Vec<u8>, String> {
    let request = Request::parse(input)?;
    let built = build(source, &request)?;
    output(&built)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_request_is_the_stages_and_the_way() {
        let six: Vec<(u32, u8)> = (41..=46).map(|n| (n, 1)).collect();
        let request = Request::parse(&input(&six, REVISION)).unwrap();
        assert_eq!(request.places, [41, 42, 43, 44, 45, 46]);
        assert_eq!(request.direction, Direction::Backward);
        let two = Request::parse(&input(&[(41, 0), (42, 0)], REVISION)).unwrap();
        assert_eq!(two.direction, Direction::Forward);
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
            (input(&[(41, 0), (42, 1)], REVISION), "same way"),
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
        let bytes = places_of(&[at(0), at(5), at(9), at(12)]);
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
    fn the_models_are_found_by_their_kinds_folders() {
        assert_eq!(game::model_file(1), "files/a/obj0001.ro3");
        assert_eq!(game::model_file(0x18F), "files/a/obj0399.ro3");
        assert_eq!(game::model_file(0x190), "files/b/obj0400.ro3");
        assert_eq!(game::model_file(0x258), "files/g/frnt/obj0600.ro3");
        assert_eq!(game::model_file(0x320), "files/s/extr/obj0800.ro3");
    }
}
