//! The course builder of the sample mod `markers`: the course of the mod's rally
//! (`rallies/sample.toml`), with a pole standing at each marker of the mode's document.
//!
//! The game asks for the course in two phases, in the stage editor and in a race alike:
//!
//! - **The first phase** is the course of the rally's first stage, as the stage's files hold it,
//!   with three textures of the builder's own: a plain white picture tinted red, yellow and blue,
//!   one for each colour a marker may have.
//! - **The second phase** is the first phase's course with a pole added at each marker: a square
//!   column as tall as the marker, in the marker's colour. The editor asks for it after each
//!   change of the markers; a race asks for it once, when the drive's document has markers.
//!
//! A race on a drive whose document has no markers asks for the course once, as the first phase
//! without the poles. The game calls [`build_course`] for all of them; the `editor` part of what
//! it is given says which. The marker's kind and colours are in `../kinds`, shared with the
//! mode's program (`../modes`).
//!
//! A course file is a header, then cell records, then faces, then points (the wiki's page
//! "Course files" has the format). The second phase adds the poles' faces and points at the ends
//! of their tables, so every face of the stage keeps its number (for a race the game then files
//! the new ones into the cells of the places they lie at).
#![deny(unsafe_code)]

use markers_kinds::{
    COLOURS, DEFAULT_COLOUR, DEFAULT_HEIGHT, F_AT, F_COLOUR, F_HEIGHT, KIND_MARKER, marker_kind,
};
use rc2k_program::builder::{Bank, BuildIn, Course, Line, LineRole, Section};
use rc2k_program::built::{BYTE_TEXTURES, FRAMES, Origins, TextureEntry, TextureRecord};
use rc2k_program::editor::build_in::EntryIn;
use rc2k_program::editor::entry::{Phase, Value, decode_payload};
use rc2k_program::guest::{self, Failure, Level};

/// The sizes of a course file's header, of a cell record, of a face and of a point, in bytes.
const HEADER_BYTES: usize = 0x100;
const CELL_BYTES: usize = 0x20;
const FACE_BYTES: usize = 0x40;
const POINT_BYTES: usize = 12;
/// Where the header keeps the counts of cell records, faces and points.
const CELLS_AT: usize = 4;
const FACES_AT: usize = 8;
const POINTS_AT: usize = 12;

/// Where a drawn face keeps what it is, its switches, its four corner points, each corner's
/// light, its second texture, the high bits of its textures' numbers and each corner's light on
/// its back.
const FACE_TYPE_AT: usize = 0;
const FACE_TEXTURE_AT: usize = 1;
const FACE_SWITCHES_AT: usize = 2;
const FACE_CORNERS_AT: usize = 4;
const FACE_LIGHTS_AT: usize = 0x14;
const FACE_SECOND_AT: usize = 0x20;
const FACE_HIGH_TEXTURE_AT: usize = 0x26;
const FACE_BACK_LIGHTS_AT: usize = 0x28;
/// A face whose type is below `DRAWN_BELOW` is drawn. The type `TWO_SIDED` is a face drawn from
/// both sides: a pole is seen from all round.
const DRAWN_BELOW: u8 = 0x10;
const TWO_SIDED: u8 = 0x08;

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

/// The size of a stage's preferences file, in bytes, and where it keeps its table of 256
/// textures (each a texture number), how fast each animates, the frames of each animation and
/// each texture's tint.
const PREFERENCES_BYTES: usize = 0x206C;
const PREFS_TEXTURES_AT: usize = 0x100;
const PREFS_FRAMES_AT: usize = 0x06D0;
const PREFS_SPEEDS_AT: usize = 0x0F98;
const PREFS_TINTS_AT: usize = 0x1BCC;
/// The object slot a stage draws its own sky from.
const STAGE_SKY: u32 = 1;

/// The poles' picture: the top of the game's picture 323 (a sky), which is plain white. A
/// texture number is a picture's number times 16 and a place on it; the builder lays the
/// picture its own way (`pole_record`), so the place is 0.
const POLE_PICTURE: u32 = 323;
const POLE_TEXTURE: u32 = POLE_PICTURE * 16;
/// The square of the picture the poles show, in pixels: plain white all over.
const POLE_PICTURE_SQUARE: [u16; 4] = [16, 16, 112, 112];
/// The poles' textures are the course's textures 256, 257 and 258: one for each colour, in the
/// order of `COLOURS`.
const FIRST_POLE_TEXTURE: usize = BYTE_TEXTURES;

/// A metre in the course's units, and how far a pole's sides are from its middle.
const METRE: i32 = 1 << 16;
const POLE_HALF_WIDTH: i32 = METRE / 5;
/// The name of where the poles' faces come from, in the editor's face information.
const POLES_SOURCE: &str = "a marker's pole";

/// Called by the game when it needs the course: the first phase when `job.editor` is `None` (a
/// race with no markers) or its `base` is empty, the second phase when `base` holds the first
/// phase's course.
fn build_course(job: BuildIn) -> Result<Course, Failure> {
    match &job.editor {
        // A race on a drive whose document has no markers.
        None => stage_course(&job),
        Some(editor) => match editor.base {
            // The first phase, of the editor or of a race.
            None => stage_course(&job),
            // The second phase: the first phase's course, with the poles.
            Some(first_phase_course) => with_poles(first_phase_course, &editor.entries),
        },
    }
}

/// The first phase: the course of the job's first stage, as its files hold it, with the poles'
/// three textures in its table. The rally lists a second stage because a rally with a `[course]`
/// has at least two; this builder leaves it alone.
fn stage_course(job: &BuildIn) -> Result<Course, Failure> {
    let stage = job.stages.first().ok_or("the job names no stage")?;

    // The stage's course file (its faces, objects and checkpoints).
    let mut course_file = guest::read_file(&stage.course_file())?;
    let faces = read_number(&course_file, FACES_AT)?;
    // The second stage set and the arcade drive a rally's stages the other way round.
    if stage.backwards {
        turn_round(&mut course_file)?;
    }
    // The checkpoints along the road, and which of them are timed.
    let route = route_of(&course_file)?;

    // The stage's preferences (its light, its fog, its textures), in a block of the size the
    // game wants whatever the file's length.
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

    // The course's texture table: the stage's own 256 textures, then the poles' three. A course
    // with textures past the first 256 names them all in one table.
    let mut textures = stage_textures(&preferences)?;
    for (_, [red, green, blue, _]) in COLOURS {
        // The tint is multiplied into the picture's colour: white becomes the colour itself.
        let tint = u32::from_le_bytes([blue, green, red, 0xFF]);
        textures.push(TextureEntry::new(POLE_TEXTURE, tint, 0, [0; FRAMES]));
    }
    course.parts.textures = Some(textures);
    // How each of the poles' textures lays its picture: the white square of picture 323.
    for colour in 0..COLOURS.len() {
        course.parts.texture_records.push(TextureRecord::new(
            (FIRST_POLE_TEXTURE + colour) as u32,
            pole_record(),
        ));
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

/// The stage's table of 256 textures, as its preferences hold it: each texture's number, tint,
/// animation speed and frames. Entry 0 is the empty one.
fn stage_textures(preferences: &[u8]) -> Result<Vec<TextureEntry>, Failure> {
    let mut textures = vec![TextureEntry::default()];
    for entry in 1..BYTE_TEXTURES {
        let number = read_number(preferences, PREFS_TEXTURES_AT + 4 * entry)? as u32;
        let tint = read_number(preferences, PREFS_TINTS_AT + 4 * entry)? as u32;
        let speed = u16::from(preferences[PREFS_SPEEDS_AT + entry]);
        let mut frames = [0u16; FRAMES];
        for (frame, shown) in frames.iter_mut().enumerate() {
            *shown = u16::from(preferences[PREFS_FRAMES_AT + entry * FRAMES + frame]);
        }
        textures.push(TextureEntry::new(number, tint, speed, frames));
    }
    Ok(textures)
}

/// The info record of a pole's texture: its four corners on the picture, in 256ths of a pixel,
/// in the order of a face's points (the top left, the top right, the bottom left, the bottom
/// right of the square). The rest of the record is zero: no driving surface, drawn plainly.
fn pole_record() -> [u8; rc2k_program::built::INFO_RECORD_BYTES] {
    let [left, top, right, bottom] = POLE_PICTURE_SQUARE.map(|pixel| pixel << 8);
    let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
    let mut record = [0u8; rc2k_program::built::INFO_RECORD_BYTES];
    for (corner, (u, v)) in corners.into_iter().enumerate() {
        record[4 * corner..4 * corner + 2].copy_from_slice(&u.to_le_bytes());
        record[4 * corner + 2..4 * corner + 4].copy_from_slice(&v.to_le_bytes());
    }
    record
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

/// A marker of the document, as the builder needs it.
struct Marker {
    /// Where it stands, in the course's units.
    at: [i32; 3],
    /// How tall its pole is, in thousandths of a metre.
    height: i32,
    /// Its colour's place in `COLOURS`.
    colour: usize,
}

/// The second phase: the first phase's course with a pole at each marker of the entries.
fn with_poles(first_phase_course: &[u8], entries: &[EntryIn<'_>]) -> Result<Course, Failure> {
    // The first phase's course, read back from the block the game kept. Only its course file
    // and its origins change; its banks, textures, section, lines and report stay.
    let mut course = Course::parse(first_phase_course)?;
    let kind = marker_kind();
    let mut poles = 0u32;

    for entry in entries {
        // A marker is applied after the build; an entry of another kind is not this builder's.
        if entry.phase != Phase::AfterBuild || entry.kind != KIND_MARKER {
            continue;
        }
        // The entry's values, one for each field of the kind that it has. A marker saved without
        // a height or a colour has the defaults.
        let values = decode_payload(&kind, entry.payload)
            .map_err(|e| format!("a marker of the document: {e}"))?;
        let mut marker = Marker {
            at: [0; 3],
            height: DEFAULT_HEIGHT,
            colour: DEFAULT_COLOUR,
        };
        for (tag, value) in values {
            match (tag, value) {
                (F_AT, Value::Place(at)) => marker.at = at,
                (F_HEIGHT, Value::Milli(height)) => marker.height = height,
                (F_COLOUR, Value::Choice(colour)) => {
                    marker.colour = usize::from(colour).min(COLOURS.len() - 1);
                }
                _ => {}
            }
        }
        add_pole(&mut course, &marker)?;
        // The pole's four faces come from the source "a marker's pole".
        if let Some(origins) = &mut course.parts.origins {
            let source = match origins.sources.iter().position(|s| s == POLES_SOURCE) {
                Some(source) => source,
                None => {
                    origins.sources.push(POLES_SOURCE.into());
                    origins.sources.len() - 1
                }
            };
            for side in 0..4 {
                origins.faces.push((source as u16, poles * 4 + side));
            }
        }
        poles += 1;
    }
    guest::log(Level::Info, &format!("{poles} marker poles stood"));
    Ok(course)
}

/// Adds a marker's pole to the course file: a square column from the marker's place up to its
/// height, four faces and eight points after the last ones.
fn add_pole(course: &mut Course, marker: &Marker) -> Result<(), Failure> {
    let file = &mut course.course_file;
    let cells = read_number(file, CELLS_AT)?;
    let faces = read_number(file, FACES_AT)?;
    let points = read_number(file, POINTS_AT)?;
    let faces_start = HEADER_BYTES + cells * CELL_BYTES;
    let points_start = faces_start + faces * FACE_BYTES;
    if file.len() < points_start + points * POINT_BYTES {
        return Err("the course file is shorter than its header says".into());
    }

    // The pole's eight points: the four corners of its foot, then the four of its top.
    let top = marker.at[1].saturating_add(
        i32::try_from(i64::from(marker.height) * i64::from(METRE) / 1000)
            .map_err(|_| "a pole too tall")?,
    );
    let mut new_points = Vec::new();
    for height in [marker.at[1], top] {
        for (x_side, z_side) in [(-1, -1), (1, -1), (1, 1), (-1, 1)] {
            let x = marker.at[0].saturating_add(x_side * POLE_HALF_WIDTH);
            let z = marker.at[2].saturating_add(z_side * POLE_HALF_WIDTH);
            new_points.extend_from_slice(&x.to_le_bytes());
            new_points.extend_from_slice(&height.to_le_bytes());
            new_points.extend_from_slice(&z.to_le_bytes());
        }
    }

    // The pole's four sides. Each is a copy of the course's first drawn face (its light), drawn
    // from both sides, with the pole's texture of the marker's colour and its four corners:
    // a foot point and the next, then the top points above them.
    let like = (0..faces)
        .find(|face| file[faces_start + face * FACE_BYTES + FACE_TYPE_AT] < DRAWN_BELOW)
        .ok_or("the course has no drawn face to take the poles' light from")?;
    let texture = FIRST_POLE_TEXTURE + marker.colour;
    let mut new_faces = Vec::new();
    for side in 0..4u32 {
        let mut face = file[faces_start + like * FACE_BYTES..][..FACE_BYTES].to_vec();
        face[FACE_TYPE_AT] = TWO_SIDED;
        // The texture's number: its low eight bits here, its high bits in the low half of the
        // byte the high bits are kept in.
        face[FACE_TEXTURE_AT] = (texture & 0xFF) as u8;
        face[FACE_HIGH_TEXTURE_AT] = (texture >> 8) as u8;
        // No switches (no lamps, nothing hidden) and no second texture.
        face[FACE_SWITCHES_AT..FACE_SWITCHES_AT + 2].fill(0);
        face[FACE_SECOND_AT..FACE_SECOND_AT + 6].fill(0);
        // The back of the face is lit as its front.
        let lights: [u8; 4] = face[FACE_LIGHTS_AT..FACE_LIGHTS_AT + 4]
            .try_into()
            .unwrap_or([0; 4]);
        face[FACE_BACK_LIGHTS_AT..FACE_BACK_LIGHTS_AT + 4].copy_from_slice(&lights);
        // The corners in the order of a texture's: the top left, the top right, the bottom left,
        // the bottom right.
        let foot = points as u32 + side;
        let next_foot = points as u32 + (side + 1) % 4;
        for (corner, point) in [foot + 4, next_foot + 4, foot, next_foot]
            .into_iter()
            .enumerate()
        {
            write_number(&mut face, FACE_CORNERS_AT + 4 * corner, point);
        }
        new_faces.extend_from_slice(&face);
    }

    // The file again: everything up to the end of the faces, the new faces, the points, the new
    // points. Then the header's two counts.
    let mut grown = file[..points_start].to_vec();
    grown.extend_from_slice(&new_faces);
    grown.extend_from_slice(&file[points_start..points_start + points * POINT_BYTES]);
    grown.extend_from_slice(&new_points);
    write_number(&mut grown, FACES_AT, faces as u32 + 4);
    write_number(&mut grown, POINTS_AT, points as u32 + 8);
    *file = grown;
    Ok(())
}

/// The 32-bit number at `at` of a file (the low byte first).
fn read_number(file: &[u8], at: usize) -> Result<usize, Failure> {
    let bytes = file.get(at..at + 4).ok_or("the file is cut short")?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
}

/// Writes the 32-bit number `value` at `at` of a file.
fn write_number(file: &mut [u8], at: usize, value: u32) {
    file[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

// Connects `build_course` to the game.
rc2k_program::course_builder!(build_course);
