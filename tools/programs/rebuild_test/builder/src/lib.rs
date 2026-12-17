//! The course builder of the test mod `rebuild_test`: the course the stage editor shows in the
//! mod's mode, made in two phases.
//!
//! - **First phase**: the course of one stage of the game, as the stage's files hold it. The
//!   editor asks for it when the mode opens.
//! - **Second phase**: the first phase's course with the entries of the mode's document applied
//!   (a face hidden, a face's texture changed, a face lifted, a quad added). The editor asks
//!   for it after each edit, and hands the first phase's course back, so that the stage's
//!   files are not read again.
//!
//! The game calls [`build_course`] for both; the `editor` part of what it is given says which.
//! The entries' kinds and fields are in `../kinds`, shared with the mode's program (`../modes`).
//!
//! A course file is a header, then cell records, then faces, then points (the wiki's page
//! "Course files" has the format). The second phase changes bytes of faces and points in place
//! and adds a face and four points at the ends of their tables, so every face keeps its number.
#![deny(unsafe_code)]

use rc2k_program::builder::{Bank, BuildIn, Course, Line, LineRole, Section};
use rc2k_program::built::Origins;
use rc2k_program::editor::build_in::EntryIn;
use rc2k_program::editor::entry::{Phase, Value, decode_payload};
use rc2k_program::guest::{self, Failure, Level};
use rebuild_kinds::{KIND_HIDE, KIND_LIFT, KIND_QUAD, KIND_TEXTURE};

/// The sizes of a course file's header, of a cell record, of a face and of a point, in bytes.
const HEADER_BYTES: usize = 0x100;
const CELL_BYTES: usize = 0x20;
const FACE_BYTES: usize = 0x40;
const POINT_BYTES: usize = 12;
/// Where the header keeps the counts of cell records, faces and points.
const CELLS_AT: usize = 4;
const FACES_AT: usize = 8;
const POINTS_AT: usize = 12;
/// Where a face keeps its type, its texture and the numbers of its four corner points.
const FACE_TYPE_AT: usize = 0;
const FACE_TEXTURE_AT: usize = 1;
const FACE_CORNERS_AT: usize = 4;
/// Where a point keeps its height.
const POINT_HEIGHT_AT: usize = 4;
/// A face whose type is below `DRAWN_BELOW` is drawn; the type `HIDDEN` is drawn by nothing.
const DRAWN_BELOW: u8 = 0x10;
const HIDDEN: u8 = 0x80;

/// The size of a stage's preferences file, in bytes.
const PREFERENCES_BYTES: usize = 0x206C;
/// The object slot a stage draws its own sky from.
const STAGE_SKY: u32 = 1;

/// A metre in the course's units, and how far a new quad's corners are from its place.
const METRE: i32 = 1 << 16;
const QUAD_HALF_SIDE: i32 = 2 * METRE;
/// The most a face is lifted in all, in thousandths of a metre. More is refused: the way to see
/// an edit the builder turns down.
const MOST_LIFT: i64 = 10_000;
/// The name of where the faces the entries add come from, in the editor's face information.
const ADDED_SOURCE: &str = "added by an entry";

/// Called by the game when the stage editor needs the course: the first phase's when
/// `job.editor.base` is empty, the second phase's when it holds the first phase's course.
fn build_course(job: BuildIn) -> Result<Course, Failure> {
    // The editor's part of the job. A race has none: this builder is for the editor only.
    let Some(editor) = &job.editor else {
        return Err("this builder makes the editor's courses only".into());
    };
    match editor.base {
        None => first_phase(&job),
        Some(first_phase_course) => second_phase(first_phase_course, &editor.entries),
    }
}

/// The first phase: the course of the job's first stage, as its files hold it.
fn first_phase(job: &BuildIn) -> Result<Course, Failure> {
    let stage = job.stages.first().ok_or("the job names no stage")?;

    // The stage's course file (its faces, objects and checkpoints).
    let course_file = guest::read_file(&stage.course_file())?;
    let faces = read_number(&course_file, FACES_AT)?;

    // The stage's preferences (its light, its fog, its sounds), in a block of the size the
    // game wants whatever the file's length.
    let stage_preferences = guest::read_file(&stage.preferences_file())?;
    let mut preferences = vec![0u8; PREFERENCES_BYTES];
    let length = stage_preferences.len().min(PREFERENCES_BYTES);
    preferences[..length].copy_from_slice(&stage_preferences[..length]);

    let mut course = Course::new(course_file);
    // One look for the whole course: the stage's own sky and preferences.
    course.banks.push(Bank::new(STAGE_SKY, &preferences));
    // A course needs a section and a start and finish line. The editor drives no race, so
    // the road's first two checkpoints do for all three.
    course.sections.push(Section::new(0, 1, 0));
    course.lines.push(Line::new(LineRole::Start, 0));
    course.lines.push(Line::new(LineRole::Finish, 1));
    // Where each face comes from: face n of the stage. The editor shows it, and finds a
    // picked face again by it after a rebuild.
    course.parts.origins = Some(Origins::new(
        vec![format!("stage {}", stage.number)],
        (0..faces as u32).map(|face| (0, face)).collect(),
    ));
    // A line for the game's log.
    course.report = format!("the course of stage {}, {faces} faces\n", stage.number);
    guest::log(
        Level::Info,
        &format!("first phase: stage {}, {faces} faces", stage.number),
    );
    Ok(course)
}

/// The second phase: the first phase's course with the document's entries applied, in the
/// document's order.
fn second_phase(first_phase_course: &[u8], entries: &[EntryIn<'_>]) -> Result<Course, Failure> {
    // The first phase's course, read back from the block the game kept. Only its course file
    // and its origins change; its bank, section, lines and report stay.
    let mut course = Course::parse(first_phase_course)?;
    let kinds = rebuild_kinds::kinds();
    // How far each face has been lifted so far, in thousandths of a metre.
    let mut lifted: Vec<(u32, i64)> = Vec::new();
    // How many faces the entries have added.
    let mut added = 0u32;

    for entry in entries {
        // The entries applied after the build: this mod has no others.
        if entry.phase != Phase::AfterBuild {
            continue;
        }
        // An entry of a kind this builder does not know (another mode's) is left alone.
        let Some(kind) = kinds.iter().find(|kind| kind.id == entry.kind) else {
            continue;
        };
        // The entry's values, one for each field of its kind, in the fields' order.
        let values = decode_payload(kind, entry.payload)
            .map_err(|e| format!("an entry of the kind {}: {e}", kind.name))?;

        let file = &mut course.course_file;
        let cells = read_number(file, CELLS_AT)?;
        let faces = read_number(file, FACES_AT)?;
        let points = read_number(file, POINTS_AT)?;
        let faces_start = HEADER_BYTES + cells * CELL_BYTES;
        let points_start = faces_start + faces * FACE_BYTES;
        if file.len() < points_start + points * POINT_BYTES {
            return Err("the course file is shorter than its header says".into());
        }

        match (entry.kind, values.as_slice()) {
            // Hide a face: its type becomes the one nothing draws.
            (KIND_HIDE, [(_, Value::Face(face))]) => {
                let face_start = face_start(*face, faces, faces_start)?;
                if file[face_start + FACE_TYPE_AT] >= DRAWN_BELOW {
                    return Err("only a drawn face is hidden".into());
                }
                file[face_start + FACE_TYPE_AT] = HIDDEN;
            }

            // Change a texture: the face's texture byte.
            (KIND_TEXTURE, [(_, Value::Face(face)), (_, Value::Int(texture))]) => {
                let face_start = face_start(*face, faces, faces_start)?;
                file[face_start + FACE_TEXTURE_AT] =
                    u8::try_from(*texture).map_err(|_| "a texture's number is 1 to 255")?;
            }

            // Lift a face: the height of each of its corner points.
            (KIND_LIFT, [(_, Value::Face(face)), (_, Value::Milli(height))]) => {
                let face_start = face_start(*face, faces, faces_start)?;
                // The sum of this face's lifts, kept under the builder's limit.
                let total = match lifted
                    .iter_mut()
                    .find(|(lifted_face, _)| lifted_face == face)
                {
                    Some((_, total)) => {
                        *total += i64::from(*height);
                        *total
                    }
                    None => {
                        lifted.push((*face, i64::from(*height)));
                        i64::from(*height)
                    }
                };
                if total > MOST_LIFT {
                    return Err(Failure(format!(
                        "face {face} would be lifted {total} mm, past the {MOST_LIFT} mm this test mod allows"
                    )));
                }
                // Thousandths of a metre into the course's units.
                let lift = i32::try_from(i64::from(*height) * i64::from(METRE) / 1000)
                    .map_err(|_| "a lift too high")?;
                // The face's corner points, each once (a triangle names one twice).
                let mut corners = Vec::new();
                for corner in 0..4 {
                    let point = read_number(file, face_start + FACE_CORNERS_AT + 4 * corner)?;
                    if point >= points {
                        return Err("a face names a point that is not there".into());
                    }
                    if !corners.contains(&point) {
                        corners.push(point);
                    }
                }
                for point in corners {
                    let height_at = points_start + point * POINT_BYTES + POINT_HEIGHT_AT;
                    let height = read_number(file, height_at)? as u32;
                    write_number(file, height_at, height.wrapping_add(lift as u32));
                }
            }

            // Add a quad: a new face after the last face, its four points after the last point.
            (KIND_QUAD, [(_, Value::Place(place))]) => {
                // The new face is a copy of the course's first drawn face (its type and
                // texture), with the four new points as its corners.
                let like = (0..faces)
                    .find(|face| file[faces_start + face * FACE_BYTES + FACE_TYPE_AT] < DRAWN_BELOW)
                    .ok_or("the course has no drawn face to take the new one's look from")?;
                let mut new_face = file[faces_start + like * FACE_BYTES..][..FACE_BYTES].to_vec();
                for corner in 0..4 {
                    write_number(
                        &mut new_face,
                        FACE_CORNERS_AT + 4 * corner,
                        (points + corner) as u32,
                    );
                }
                // The four points: a square round the place, at the place's height.
                let mut new_points = Vec::new();
                for (x_side, z_side) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let x = place[0].saturating_add(x_side * QUAD_HALF_SIDE);
                    let z = place[2].saturating_add(z_side * QUAD_HALF_SIDE);
                    new_points.extend_from_slice(&x.to_le_bytes());
                    new_points.extend_from_slice(&place[1].to_le_bytes());
                    new_points.extend_from_slice(&z.to_le_bytes());
                }
                // The file again: everything up to the end of the faces, the new face, the
                // points, the new points. Then the header's two counts.
                let mut grown = file[..points_start].to_vec();
                grown.extend_from_slice(&new_face);
                grown.extend_from_slice(&file[points_start..points_start + points * POINT_BYTES]);
                grown.extend_from_slice(&new_points);
                write_number(&mut grown, FACES_AT, faces as u32 + 1);
                write_number(&mut grown, POINTS_AT, points as u32 + 4);
                *file = grown;

                // The new face's origin: number `added` of the source "added by an entry".
                if let Some(origins) = &mut course.parts.origins {
                    let source = match origins.sources.iter().position(|s| s == ADDED_SOURCE) {
                        Some(source) => source,
                        None => {
                            origins.sources.push(ADDED_SOURCE.into());
                            origins.sources.len() - 1
                        }
                    };
                    origins.faces.push((source as u16, added));
                }
                added += 1;
            }

            _ => {
                return Err(Failure(format!(
                    "an entry of the kind {} does not hold what its kind says",
                    kind.name
                )));
            }
        }
    }
    Ok(course)
}

/// Where the face `face` starts in the course file, or an error if the course has no such face.
fn face_start(face: u32, faces: usize, faces_start: usize) -> Result<usize, Failure> {
    if face as usize >= faces {
        return Err(Failure(format!("face {face} is not in the course")));
    }
    Ok(faces_start + face as usize * FACE_BYTES)
}

/// The 32-bit number at `at` of a course file (the low byte first).
fn read_number(file: &[u8], at: usize) -> Result<usize, Failure> {
    let bytes = file.get(at..at + 4).ok_or("the course file is cut short")?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
}

/// Writes the 32-bit number `value` at `at` of a course file.
fn write_number(file: &mut [u8], at: usize, value: u32) {
    file[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

// Connects `build_course` to the game.
rc2k_program::course_builder!(build_course);
