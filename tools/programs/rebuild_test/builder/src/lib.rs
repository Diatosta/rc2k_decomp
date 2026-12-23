//! The course builder of the sample mod `rebuild_test`: the course of the mod's rally
//! (the file mods/rebuild_test/rallies/sample.toml, whose `[course]` names this builder as
//! `program = "rebuild_test:course_builder"`), with the edits of the mode's document, in the stage
//! editor and in a race alike.
//!
//! The game asks for the course in two phases:
//!
//! - **The first phase** is the course of the rally's first stage, as the stage's files hold it,
//!   with its road turned round when the rally is driven the other way. The editor asks for it
//!   when the mod's mode opens.
//! - **The second phase** is the first phase's course with the entries of the mode's document
//!   applied (a face hidden, a face's texture changed, a face lifted, a quad added). The editor
//!   asks for it after each edit, and hands the first phase's course back, so that the stage's
//!   files are not read again.
//!
//! A race on the rally is built the same way when the drive's document has entries, so the course
//! raced is the course edited; with no entries a race asks once, for the first phase alone. The
//! game calls [`build_course`] for all of them; the `editor` part of what it is given says which.
//! The entries' kinds and fields are in `../kinds`, shared with the mode's program (`../modes`).
//!
//! A course file is a header, then cell records, then faces, then points (the wiki's page
//! "Course files" has the format). The second phase changes bytes of faces and points in place
//! and adds a face and four points at the ends of their tables, so every face keeps its number
//! (for a race the game then files the new ones into the cells of the places they lie at).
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
/// A face of the type `MARKER` is a marker, of the kind in its second byte. A forwards checkpoint
/// is one kind of marker; it keeps the number of the next checkpoint's face and its role: the
/// first checkpoint of the road, a timed one (the start line, a split, the finish line), or
/// neither.
const MARKER: u8 = 0xFF;
const MARKER_KIND_AT: usize = 1;
const CHECKPOINT_FORWARDS: u8 = 0x3E;
const CHECKPOINT_BACKWARDS: u8 = 0x3D;
const CHECKPOINT_NEXT_AT: usize = 0x0C;
const CHECKPOINT_ROLE_AT: usize = 0x26;
const ROLE_FIRST: u8 = 1;
const ROLE_TIMED: u8 = 2;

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

/// Called by the game when it needs the course: the first phase when `job.editor` is `None` (a
/// race on a drive whose document has no entries) or its `base` is empty, the second phase when
/// `base` holds the first phase's course.
fn build_course(job: BuildIn) -> Result<Course, Failure> {
    match &job.editor {
        // A race on a drive whose document has no entries.
        None => stage_course(&job),
        Some(editor) => match editor.base {
            // The first phase, of the editor or of a race.
            None => stage_course(&job),
            // The second phase: the first phase's course, with the entries applied.
            Some(first_phase_course) => second_phase(first_phase_course, &editor.entries),
        },
    }
}

/// The first phase: the course of the job's first stage, as its files hold it. The rally lists a second stage because a rally with a `[course]` has at least
/// two; this builder leaves it alone.
fn stage_course(job: &BuildIn) -> Result<Course, Failure> {
    let stage = job.stages.first().ok_or("the job names no stage")?;

    // The stage's course file (its faces, objects and checkpoints): a file of the game's, not
    // of the mod's.
    let mut course_file = guest::read_file(&stage.course_file())?;
    let faces = read_number(&course_file, FACES_AT)?;
    // The second stage set and the arcade drive a rally's stages the other way round.
    if stage.backwards {
        turn_round(&mut course_file)?;
    }
    // The checkpoints along the road, and which of them are timed.
    let route = route_of(&course_file)?;

    // The stage's preferences (its light, its fog, its sounds; a file of the game's), in a
    // block of the size the game wants whatever the file's length.
    let stage_preferences = guest::read_file(&stage.preferences_file())?;
    let mut preferences = vec![0u8; PREFERENCES_BYTES];
    let length = stage_preferences.len().min(PREFERENCES_BYTES);
    preferences[..length].copy_from_slice(&stage_preferences[..length]);

    let mut course = Course::new(course_file);
    // One look for the whole course: the stage's own sky and preferences...
    course.banks.push(Bank::new(STAGE_SKY, &preferences));
    // ...from the first checkpoint to the last.
    course
        .sections
        .push(Section::new(0, route.checkpoints - 1, 0));
    // The first timed checkpoint is the start line, the last the finish, the others splits.
    for (index, checkpoint) in route.timed.iter().enumerate() {
        let role = if index == 0 {
            LineRole::Start
        } else if index + 1 == route.timed.len() {
            LineRole::Finish
        } else {
            LineRole::Split
        };
        course.lines.push(Line::new(role, *checkpoint));
    }
    // Where each face comes from: face n of the stage. The editor shows it, and finds a
    // picked face again by it after a rebuild.
    course.parts.origins = Some(Origins::new(
        vec![format!("stage {}", stage.number)],
        (0..faces as u32).map(|face| (0, face)).collect(),
    ));
    // A line for the game's log.
    course.report = format!(
        "the course of stage {}, {faces} faces, {} checkpoints\n",
        stage.number, route.checkpoints
    );
    guest::log(
        Level::Info,
        &format!(
            "stage {}: {faces} faces, {} checkpoints, {} of them timed",
            stage.number,
            route.checkpoints,
            route.timed.len()
        ),
    );
    Ok(course)
}

/// Turns a course file's road round. A stage has two chains of checkpoints, one for each way
/// it is driven, and a course a builder answers is driven along its forwards chain: every
/// backwards checkpoint becomes a forwards one, and the other way.
fn turn_round(course_file: &mut [u8]) -> Result<(), Failure> {
    let cells = read_number(course_file, CELLS_AT)?;
    let faces = read_number(course_file, FACES_AT)?;
    let faces_start = HEADER_BYTES + cells * CELL_BYTES;
    if course_file.len() < faces_start + faces * FACE_BYTES {
        return Err("the course file is shorter than its header says".into());
    }
    for face in 0..faces {
        let face_start = faces_start + face * FACE_BYTES;
        if course_file[face_start + FACE_TYPE_AT] != MARKER {
            continue;
        }
        let kind = &mut course_file[face_start + MARKER_KIND_AT];
        *kind = match *kind {
            CHECKPOINT_FORWARDS => CHECKPOINT_BACKWARDS,
            CHECKPOINT_BACKWARDS => CHECKPOINT_FORWARDS,
            other => other,
        };
    }
    Ok(())
}

/// What `stage_course` needs to know of a course file's road.
struct Route {
    /// How many checkpoints the road has.
    checkpoints: u32,
    /// The timed ones (the start line, the splits, the finish line), counted along the road
    /// from 0.
    timed: Vec<u32>,
}

/// Walks the chain of a course file's forwards checkpoints: each checkpoint is a marker face
/// that names the next one.
fn route_of(course_file: &[u8]) -> Result<Route, Failure> {
    let cells = read_number(course_file, CELLS_AT)?;
    let faces = read_number(course_file, FACES_AT)?;
    let faces_start = HEADER_BYTES + cells * CELL_BYTES;
    if course_file.len() < faces_start + faces * FACE_BYTES {
        return Err("the course file is shorter than its header says".into());
    }
    // The bytes of face `face`, and whether it is a forwards checkpoint.
    let face_bytes = |face: usize| &course_file[faces_start + face * FACE_BYTES..][..FACE_BYTES];
    let is_checkpoint = |face: usize| {
        face_bytes(face)[FACE_TYPE_AT] == MARKER
            && face_bytes(face)[MARKER_KIND_AT] == CHECKPOINT_FORWARDS
    };

    // The road's first checkpoint is the one whose role says so.
    let mut at = (0..faces)
        .find(|&face| is_checkpoint(face) && face_bytes(face)[CHECKPOINT_ROLE_AT] == ROLE_FIRST)
        .ok_or("the course has no first checkpoint")?;
    let mut route = Route {
        checkpoints: 0,
        timed: Vec::new(),
    };
    // Follow the chain until it ends, or comes back to a checkpoint already passed.
    let mut passed = vec![false; faces];
    while at < faces && is_checkpoint(at) && !passed[at] {
        passed[at] = true;
        if face_bytes(at)[CHECKPOINT_ROLE_AT] == ROLE_TIMED {
            route.timed.push(route.checkpoints);
        }
        route.checkpoints += 1;
        at = read_number(
            course_file,
            faces_start + at * FACE_BYTES + CHECKPOINT_NEXT_AT,
        )?;
    }
    if route.timed.len() < 2 {
        return Err("the stage has no start and finish line".into());
    }
    Ok(route)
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
                        "face {face} would be lifted {total} mm, past the {MOST_LIFT} mm this sample allows"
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
