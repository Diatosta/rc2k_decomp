//! The course builder: the first phase makes the course of one stage of the game as its files hold
//! it (its faces numbered as they are in the file, each face's origin the stage's), the second
//! applies the document's entries to the first phase's output and keeps its numbers: a face hidden is
//! given the type byte nothing draws, a texture or a lift changes the face in place, a quad is added
//! after the last face and its points after the last point. Entries of kinds it does not know
//! (another mode's) are left alone.

use crate::{
    F_AT, F_FACE, F_HEIGHT, F_TEXTURE, KIND_HIDE, KIND_LIFT, KIND_QUAD, KIND_TEXTURE, kinds,
};
use rc2k_program::block::{Block, BlockWriter, Fields};
use rc2k_program::built::{Origins, Parts};
use rc2k_program::editor::build_in::{EditorBuildIn, EntryIn};
use rc2k_program::editor::entry::{Value, decode_payload};
use rc2k_program::guest::{Failure, Level, log, read_file};
use rc2k_program::kind::Kind;
use rc2k_program::tags::course_builder as tag;

/// The layout of a course file (a header, cell records, faces, points).
const HEADER: usize = 0x100;
const RECORD: usize = 0x20;
const FACE: usize = 0x40;
const POINT: usize = 12;
/// The bytes of a stage's preferences file.
const PREFS_SIZE: usize = 0x206C;
/// The sky the first look of a rally has.
const SKY_SLOT: u32 = 1;
/// The most a face is lifted in all, in thousandths of a metre (more is refused: the way to see an
/// edit the game turns down).
const MOST_LIFT: i64 = 10_000;
/// The type byte nothing draws, and the bytes a type below it is drawn.
const HIDDEN: u8 = 0x80;
const DRAWN_BELOW: u8 = 0x10;
/// A length unit of the course in 65536ths, and how far a quad's corners are from its place.
const UNIT: i32 = 1 << 16;
const QUAD_HALF: i32 = 2 * UNIT;

pub fn init() -> Result<Vec<Kind>, Failure> {
    Ok(vec![Kind::CourseBuilder])
}

pub fn call(_handler: Kind, input: &[u8]) -> Result<Vec<u8>, Failure> {
    let editor = EditorBuildIn::parse(input)
        .map_err(Failure)?
        .ok_or_else(|| Failure("this builder makes the editor's courses only".into()))?;
    let output = match editor.base {
        Some(base) => second(base, &editor.entries),
        None => first(input),
    };
    output.map_err(Failure)
}

fn dword(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn set_dword(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// A course file's counts and where its faces and points are.
struct Layout {
    faces: usize,
    points: usize,
    faces_at: usize,
    points_at: usize,
}

fn layout(course: &[u8]) -> Result<Layout, String> {
    if course.len() < HEADER {
        return Err("the course is shorter than its header".into());
    }
    let (records, faces, points) = (
        dword(course, 4) as usize,
        dword(course, 8) as usize,
        dword(course, 12) as usize,
    );
    let faces_at = HEADER + records * RECORD;
    let points_at = faces_at + faces * FACE;
    if course.len() < points_at + points * POINT {
        return Err("the course holds fewer faces and points than its header says".into());
    }
    Ok(Layout {
        faces,
        points,
        faces_at,
        points_at,
    })
}

/// A file of the game, or why it could not be read.
fn game_file(key: &str) -> Result<Vec<u8>, String> {
    read_file(key).map_err(|e| format!("the file {key}: {e}"))
}

/// The first phase: the course of the first stage of the input, as its file holds it.
fn first(input: &[u8]) -> Result<Vec<u8>, String> {
    let block = Block::parse(input).map_err(|e| format!("the input: {e}"))?;
    let stage = block
        .all(tag::IN_STAGE)
        .next()
        .and_then(|data| Fields::new(data).u32())
        .ok_or("the input names no stage")?;
    let course = game_file(&format!("srclvls/level{stage:02}/cdat00c"))?;
    let faces = layout(&course)?.faces;
    let mut prefs = vec![0u8; PREFS_SIZE];
    let own = game_file(&format!("files/levels/level{stage:02}/localdat"))?;
    let n = own.len().min(PREFS_SIZE);
    prefs[..n].copy_from_slice(&own[..n]);
    if let Ok(over) = read_file(&format!("srclvls/level{stage:02}/localdat")) {
        let n = over.len().min(PREFS_SIZE);
        prefs[..n].copy_from_slice(&over[..n]);
    }
    let origins = Origins::new(
        vec![format!("stage {stage}")],
        (0..faces as u32).map(|n| (0, n)).collect(),
    );
    let too_long = |e| format!("the result does not fit: {e:?}");
    let mut out = BlockWriter::new();
    out.record(tag::OUT_COURSE, &course).map_err(too_long)?;
    let mut bank = SKY_SLOT.to_le_bytes().to_vec();
    bank.extend_from_slice(&prefs);
    out.record(tag::OUT_BANK, &bank).map_err(too_long)?;
    // One look over the first two checkpoints: the build is for the editor, not for a race.
    let mut sections = 1u32.to_le_bytes().to_vec();
    for v in [0u32, 1, 0] {
        sections.extend_from_slice(&v.to_le_bytes());
    }
    out.record(tag::OUT_SECTIONS, &sections).map_err(too_long)?;
    let mut places = 2u32.to_le_bytes().to_vec();
    for (role, checkpoint) in [(tag::ROLE_START, 0u32), (tag::ROLE_FINISH, 1)] {
        places.push(role);
        places.extend_from_slice(&checkpoint.to_le_bytes());
    }
    out.record(tag::OUT_PLACES, &places).map_err(too_long)?;
    out.record(
        tag::OUT_REPORT,
        format!("the course of stage {stage}, {faces} faces\n").as_bytes(),
    )
    .map_err(too_long)?;
    Parts {
        origins: Some(origins),
        ..Parts::default()
    }
    .write(&mut out)
    .map_err(too_long)?;
    log(
        Level::Info,
        &format!("first phase: stage {stage}, {faces} faces"),
    );
    Ok(out.finish())
}

/// A face's own bytes, if it is there.
fn face_at(lay: &Layout, face: u32) -> Result<usize, String> {
    let n = face as usize;
    if n >= lay.faces {
        return Err(format!("face {face} is not in the course"));
    }
    Ok(lay.faces_at + n * FACE)
}

fn face_of(values: &[(u16, Value)], tag: u16) -> Result<u32, String> {
    values
        .iter()
        .find_map(|(t, v)| match (t, v) {
            (t, Value::Face(f)) if *t == tag => Some(*f),
            _ => None,
        })
        .ok_or_else(|| "an entry without its face".to_owned())
}

/// The second phase: the entries applied to the first phase's output.
fn second(base: &[u8], entries: &[EntryIn<'_>]) -> Result<Vec<u8>, String> {
    let block = Block::parse(base).map_err(|e| format!("the first phase's output: {e}"))?;
    let mut course = block
        .required(tag::OUT_COURSE)
        .map_err(|e| format!("the first phase's course: {e}"))?
        .to_vec();
    let mut origins = Parts::read(&block)
        .map_err(|e| format!("the first phase's parts: {e}"))?
        .origins;
    let known = kinds();
    let mut added = 0u32;
    // How far each face has been lifted, in thousandths of a metre: a face is lifted only so far.
    let mut lifted: Vec<(u32, i64)> = Vec::new();
    for entry in entries.iter().filter(|e| e.phase == 1) {
        let Some(kind) = known.iter().find(|k| k.id == entry.kind) else {
            continue;
        };
        let values = decode_payload(kind, entry.payload)
            .map_err(|e| format!("an entry of {}: {e:?}", kind.name))?;
        let lay = layout(&course)?;
        match entry.kind {
            KIND_HIDE => {
                let at = face_at(&lay, face_of(&values, F_FACE)?)?;
                if course[at] >= DRAWN_BELOW {
                    return Err("only a drawn face is hidden".into());
                }
                course[at] = HIDDEN;
            }
            KIND_TEXTURE => {
                let at = face_at(&lay, face_of(&values, F_FACE)?)?;
                let texture = values
                    .iter()
                    .find_map(|(t, v)| match v {
                        Value::Int(n) if *t == F_TEXTURE => Some(*n),
                        _ => None,
                    })
                    .ok_or("a texture entry without its texture")?;
                course[at + 1] = u8::try_from(texture).map_err(|_| "a texture past a byte")?;
            }
            KIND_LIFT => {
                let at = face_at(&lay, face_of(&values, F_FACE)?)?;
                let milli = values
                    .iter()
                    .find_map(|(t, v)| match v {
                        Value::Milli(n) if *t == F_HEIGHT => Some(*n),
                        _ => None,
                    })
                    .ok_or("a lift entry without its height")?;
                let face = face_of(&values, F_FACE)?;
                let total = match lifted.iter_mut().find(|(f, _)| *f == face) {
                    Some((_, total)) => {
                        *total += i64::from(milli);
                        *total
                    }
                    None => {
                        lifted.push((face, i64::from(milli)));
                        i64::from(milli)
                    }
                };
                if total > MOST_LIFT {
                    return Err(format!(
                        "face {face} would be lifted {} mm, past the {MOST_LIFT} mm this test mod allows",
                        total
                    ));
                }
                let delta = i32::try_from(i64::from(milli) * i64::from(UNIT) / 1000)
                    .map_err(|_| "a lift too high")?;
                let mut corners: Vec<u32> =
                    (0..4).map(|k| dword(&course, at + 4 + 4 * k)).collect();
                corners.sort_unstable();
                corners.dedup();
                for p in corners {
                    let p = p as usize;
                    if p >= lay.points {
                        return Err("a face names a point that is not there".into());
                    }
                    let y = lay.points_at + p * POINT + 4;
                    let lifted = dword(&course, y).wrapping_add(delta as u32);
                    set_dword(&mut course, y, lifted);
                }
            }
            KIND_QUAD => {
                let place = values
                    .iter()
                    .find_map(|(t, v)| match v {
                        Value::Place(p) if *t == F_AT => Some(*p),
                        _ => None,
                    })
                    .ok_or("a quad entry without its place")?;
                let like = (0..lay.faces)
                    .find(|&n| course[lay.faces_at + n * FACE] < DRAWN_BELOW)
                    .ok_or("the course has no drawn face to take the new one's look from")?;
                let mut face = [0u8; FACE];
                face.copy_from_slice(&course[lay.faces_at + like * FACE..][..FACE]);
                for k in 0..4 {
                    set_dword(&mut face, 4 + 4 * k, (lay.points + k) as u32);
                }
                let corner = |dx: i32, dz: i32| {
                    [
                        place[0].saturating_add(dx),
                        place[1],
                        place[2].saturating_add(dz),
                    ]
                };
                let mut file = Vec::with_capacity(course.len() + FACE + 4 * POINT);
                file.extend_from_slice(&course[..lay.points_at]);
                file.extend_from_slice(&face);
                file.extend_from_slice(&course[lay.points_at..lay.points_at + lay.points * POINT]);
                for p in [
                    corner(-QUAD_HALF, -QUAD_HALF),
                    corner(QUAD_HALF, -QUAD_HALF),
                    corner(-QUAD_HALF, QUAD_HALF),
                    corner(QUAD_HALF, QUAD_HALF),
                ] {
                    for v in p {
                        file.extend_from_slice(&v.to_le_bytes());
                    }
                }
                set_dword(&mut file, 8, lay.faces as u32 + 1);
                set_dword(&mut file, 12, lay.points as u32 + 4);
                course = file;
                if let Some(origins) = origins.as_mut() {
                    let source = match origins.sources.iter().position(|s| s == ADDED) {
                        Some(at) => at,
                        None => {
                            origins.sources.push(ADDED.into());
                            origins.sources.len() - 1
                        }
                    };
                    origins.faces.push((source as u16, added));
                }
                added += 1;
            }
            _ => {}
        }
    }
    let too_long = |e| format!("the result does not fit: {e:?}");
    let mut made_origins = BlockWriter::new();
    Parts {
        origins,
        ..Parts::default()
    }
    .write(&mut made_origins)
    .map_err(too_long)?;
    let made_origins = made_origins.finish();
    let made_origins = Block::parse(&made_origins).map_err(|e| format!("origins: {e}"))?;
    let mut out = BlockWriter::new();
    for record in block.records() {
        let data = match record.tag {
            tag::OUT_COURSE => &course[..],
            tag::OUT_ORIGINS => made_origins
                .optional(tag::OUT_ORIGINS)
                .map_err(|e| format!("origins: {e}"))?
                .unwrap_or(record.data),
            _ => record.data,
        };
        out.record(record.tag, data).map_err(too_long)?;
    }
    Ok(out.finish())
}

/// The source of the faces an entry adds.
const ADDED: &str = "added by an entry";
