//! A course a program returned, checked before the game's loaders see a byte of it.
//!
//! The same strict reading the editor gives a made stage (`stage_edit::check`), and more: every
//! count against the bytes, every index against what it indexes, the cells' ranges, the
//! coordinates against the world, the floats finite, the route's chains acyclic and bounded.
//! Anything outside is refused with its reason, never clamped.

use super::Refusal;
use super::limits::MAX_COURSE_BYTES;
use crate::race::checkpoints::MOST_CHECKS;
use crate::race::extended_course;
use crate::race::faces::{BYTE_TEXTURES, NORMAL_TRIANGLES};
use crate::stage_edit::check::{CHECK, FIRST, MOST_FACES, NEXT, TIMED, texture_problem};
use crate::stage_edit::image::{
    CHAIN, CHAIN_BACK, CourseImage, FIRST_OBJECT, HEADER, LAST_OBJECT, MARKER, RECORD, dword,
    is_drawn,
};
use std::collections::HashSet;

/// A cell record's number that has none of a kind of thing.
const NONE: u32 = u32::MAX;
/// Where a marker names its ground face.
const NAMED_AT: usize = 0x3C;
/// The coordinate a scene point may reach, either way, in the points' 16.16 fixed point: the world
/// the cells' keys (eleven bits a side of 32 m) can address is the whole of a 32-bit number, and a
/// joined rally of six stages is longer than half of it.
pub const WORLD_LIMIT: i32 = i32::MAX;

/// What the caller knows of the course the program was asked for.
#[derive(Clone, Copy, Debug)]
pub struct CourseContext<'a> {
    /// The most bytes the image may be.
    pub most_bytes: usize,
    /// The most checkpoints a route may have.
    pub most_checks: usize,
    /// The kinds of the textures a face may use among the first 256, 0 for one the course has no
    /// entry for (`localdat`); the textures past them are listed in the image's own container.
    pub base_textures: &'a [u32],
    /// The object markers' kind bytes must be below `FIRST_OBJECT + object_kinds`.
    pub object_kinds: usize,
}

/// Every one of the first 256 textures present: for a caller that does not know the table.
pub const ALL_BASE_TEXTURES: [u32; BYTE_TEXTURES] = [1; BYTE_TEXTURES];

impl CourseContext<'static> {
    /// The limits of the game as it is, no texture table known.
    pub const GAME: CourseContext<'static> = CourseContext {
        most_bytes: MAX_COURSE_BYTES,
        most_checks: MOST_CHECKS as usize,
        base_textures: &ALL_BASE_TEXTURES,
        object_kinds: (LAST_OBJECT - FIRST_OBJECT) as usize + 1,
    };
}

/// What a checked course holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourseSummary {
    pub faces: usize,
    pub points: usize,
    pub records: usize,
    /// The checkpoints of the route forwards and of the route backwards.
    pub checks_forward: usize,
    pub checks_backward: usize,
    /// The largest coordinate of any point, either way, in 16.16 fixed point: how far from the
    /// world's centre the course reaches.
    pub farthest: u32,
}

/// Whether a record's range of faces or points is outside the list: its ends are both none, or the
/// first is at most the last and the last is inside.
fn range_is_bad(first: u32, last: u32, count: usize) -> bool {
    match (first == NONE, last == NONE) {
        (true, true) => false,
        (false, false) => first > last || last as usize >= count,
        _ => true,
    }
}

/// Follows the route of marker kind `kind`: the faces from the first, each the next the last names.
/// A link to a face that is no marker of the kind, or to one already met, ends the chain. Refused: a
/// chain that is not there, is too short or too long, has no timed place or has a checkpoint of no kind.
fn follow(image: &CourseImage, kind: u8, most: usize, name: &str) -> Result<usize, Refusal> {
    let faces = &image.faces;
    let is_route = |n: u32| {
        faces
            .get(n as usize)
            .is_some_and(|f| f[0] == MARKER && f[1] == kind)
    };
    let first = faces
        .iter()
        .position(|f| f[0] == MARKER && f[1] == kind && f[CHECK] == FIRST)
        .ok_or_else(|| Refusal::new(format!("has no first checkpoint on the route {name}")))?;
    let mut seen = HashSet::from([first as u32]);
    let mut at = first as u32;
    let mut timed = false;
    loop {
        let face = &faces[at as usize];
        if !matches!(face[CHECK], 0..=TIMED) {
            return Err(Refusal::new(format!(
                "has checkpoint {} of the route {name} marked {}, which is no kind",
                seen.len() - 1,
                face[CHECK]
            )));
        }
        timed |= face[CHECK] == TIMED;
        let next = dword(face, NEXT);
        // A link to a marker already met ends the chain, as the game follows it.
        if is_route(next) && seen.insert(next) {
            if seen.len() > most {
                return Err(Refusal::new(format!(
                    "has a route {name} of more than {most} checkpoints"
                )));
            }
            at = next;
        } else {
            break;
        }
    }
    if seen.len() < 2 {
        return Err(Refusal::new(format!(
            "has a route {name} of {} checkpoint(s), the game needs two",
            seen.len()
        )));
    }
    if !timed {
        return Err(Refusal::new(format!(
            "has no timed place (start or finish) on the route {name}"
        )));
    }
    Ok(seen.len())
}

/// Checks `file` as a course a program returned. The reasons begin with a verb, to follow "a
/// course that".
pub fn validate_course(file: &[u8], context: &CourseContext<'_>) -> Result<CourseSummary, Refusal> {
    validate_course_with(file, context, &[])
}

/// `validate_course` for a course whose textures past the first 256 are the result's own table
/// (`kinds`, in order) and not its container's. Refused: kinds given for a container, which has its
/// own.
pub fn validate_course_with(
    file: &[u8],
    context: &CourseContext<'_>,
    kinds: &[u32],
) -> Result<CourseSummary, Refusal> {
    if file.len() > context.most_bytes {
        return Err(Refusal::new(format!(
            "is {} bytes, more than the {} allowed",
            file.len(),
            context.most_bytes
        )));
    }
    let parts = extended_course::split(file).map_err(|e| Refusal::new(format!("is {}", e.0)))?;
    let (image, extras) = CourseImage::parse_file(file)
        .map_err(|e| Refusal::new(format!("is not a course file: {e}")))?;
    if parts.extended && !kinds.is_empty() {
        return Err(Refusal::new(
            "is a container with textures of its own and a table of textures beside it",
        ));
    }
    if image.faces.is_empty() || image.faces.len() > MOST_FACES {
        return Err(Refusal::new(format!(
            "has {} faces, the game takes 1 to {MOST_FACES}",
            image.faces.len()
        )));
    }
    // The cell records: their ranges name faces and points that are there.
    let records = dword(parts.course, 4) as usize;
    for (n, record) in parts.course[HEADER..HEADER + records * RECORD]
        .as_chunks::<RECORD>()
        .0
        .iter()
        .enumerate()
    {
        if range_is_bad(dword(record, 8), dword(record, 12), image.faces.len())
            || range_is_bad(dword(record, 16), dword(record, 20), image.points.len())
        {
            return Err(Refusal::new(format!(
                "has cell record {n}, whose range of faces or points is not inside the list"
            )));
        }
    }
    if let Some(n) = image.points.iter().position(|p| {
        p.iter()
            .any(|c| c.unsigned_abs() >= WORLD_LIMIT.unsigned_abs())
    }) {
        return Err(Refusal::new(format!(
            "has point {n} outside the world (a coordinate of {WORLD_LIMIT} or more either way)"
        )));
    }
    for (n, face) in image.faces.iter().enumerate() {
        if is_drawn(face) {
            // The normals' slots hold floats: none may be infinite or not a number.
            for (_, slots) in NORMAL_TRIANGLES {
                for at in slots {
                    if !f32::from_bits(dword(face, at as usize)).is_finite() {
                        return Err(Refusal::new(format!(
                            "has face {n} with a normal that is not a finite number"
                        )));
                    }
                }
            }
        } else if face[0] == MARKER {
            let named = dword(face, NAMED_AT) as usize;
            if named != NONE as usize && named >= image.faces.len() {
                return Err(Refusal::new(format!(
                    "has marker {n} naming ground face {named}, which is not there"
                )));
            }
            if (FIRST_OBJECT..=LAST_OBJECT).contains(&face[1])
                && usize::from(face[1] - FIRST_OBJECT) >= context.object_kinds
            {
                return Err(Refusal::new(format!(
                    "has object marker {n} of kind {}, past the {} the game has",
                    face[1], context.object_kinds
                )));
            }
        }
    }
    let table: Vec<u32> = context
        .base_textures
        .iter()
        .copied()
        .chain(std::iter::repeat(0))
        .take(BYTE_TEXTURES)
        .chain(extras.kinds())
        .chain(kinds.iter().copied())
        .collect();
    if let Some(why) = texture_problem(&image, &table) {
        return Err(Refusal::new(format!("has {why}")));
    }
    let checks_forward = follow(&image, CHAIN, context.most_checks, "forwards")?;
    let checks_backward = follow(&image, CHAIN_BACK, context.most_checks, "backwards")?;
    Ok(CourseSummary {
        faces: image.faces.len(),
        points: image.points.len(),
        records,
        checks_forward,
        checks_backward,
        farthest: image
            .points
            .iter()
            .flatten()
            .map(|c| c.unsigned_abs())
            .max()
            .unwrap_or(0),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::files::packed;
    use crate::race::extended_course::{ExtraTexture, Extras};
    use crate::race::faces::HIGH_TEXTURES_AT;
    use crate::race::loading::FIRST_PART;
    use crate::stage_edit::image::tests::straight;

    /// A course of `n` quads with a route forwards and the same backwards, the first checkpoint
    /// marked first, the second timed.
    pub(crate) fn good_image(n: usize) -> CourseImage {
        let mut image = straight(n, 0, 0);
        let markers: Vec<usize> = (0..image.faces.len())
            .filter(|&k| image.faces[k][0] == MARKER && image.faces[k][1] == CHAIN)
            .collect();
        image.faces[markers[0]][CHECK] = FIRST;
        image.faces[markers[1]][CHECK] = TIMED;
        let base = image.faces.len();
        let back: Vec<_> = markers
            .iter()
            .enumerate()
            .map(|(k, &m)| {
                let mut f = image.faces[m];
                f[1] = CHAIN_BACK;
                let next = base + (k + 1).min(markers.len() - 1);
                f[NEXT..NEXT + 4].copy_from_slice(&(next as u32).to_le_bytes());
                f
            })
            .collect();
        image.faces.extend(back);
        image
    }

    pub(crate) fn good_course(n: usize) -> Vec<u8> {
        good_image(n).pack()
    }

    fn refused(file: &[u8]) -> String {
        validate_course(file, &CourseContext::GAME).unwrap_err().0
    }

    fn refused_image(change: impl Fn(&mut CourseImage)) -> String {
        let mut image = good_image(6);
        change(&mut image);
        refused(&image.pack())
    }

    #[test]
    fn a_good_course_passes_with_its_counts() {
        let file = good_course(6);
        let summary = validate_course(&file, &CourseContext::GAME).unwrap();
        assert_eq!(summary.checks_forward, 6);
        assert_eq!(summary.checks_backward, 6);
        assert_eq!(summary.faces, 6 + 6 + 6 + 1);
        assert!(summary.records > 0);
        let mut image = good_image(6);
        image.points[0] = [-0x7000_0000, 3, 0x10_0000];
        let summary = validate_course(&image.pack(), &CourseContext::GAME).unwrap();
        assert_eq!(summary.farthest, 0x7000_0000);
    }

    #[test]
    fn a_course_too_large_or_cut_short_is_refused() {
        let file = good_course(6);
        let small = CourseContext {
            most_bytes: file.len() - 1,
            ..CourseContext::GAME
        };
        assert!(
            validate_course(&file, &small)
                .unwrap_err()
                .0
                .contains("more than")
        );
        assert!(refused(&file[..file.len() - 1]).contains("fewer than its counts"));
        assert!(refused(&file[..HEADER - 1]).contains("shorter than its header"));
        let mut huge = file.clone();
        huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(refused(&huge).contains("too large") || refused(&huge).contains("fewer"));
        assert!(refused(&[]).contains("not a course file"));
    }

    #[test]
    fn a_cell_record_naming_what_is_not_there_is_refused() {
        let file = good_course(6);
        for (at, value) in [(12, 9999u32), (8, 9999), (20, 9999), (16, 9999)] {
            let mut bad = file.clone();
            bad[HEADER + at..HEADER + at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(refused(&bad).contains("cell record 0"), "{at}");
        }
        // The first past the last.
        let mut bad = file.clone();
        bad[HEADER + 8..HEADER + 12].copy_from_slice(&2u32.to_le_bytes());
        bad[HEADER + 12..HEADER + 16].copy_from_slice(&1u32.to_le_bytes());
        assert!(refused(&bad).contains("cell record 0"));
        // One end none and the other not.
        let mut bad = file;
        bad[HEADER + 12..HEADER + 16].copy_from_slice(&NONE.to_le_bytes());
        bad[HEADER + 8..HEADER + 12].copy_from_slice(&0u32.to_le_bytes());
        assert!(refused(&bad).contains("cell record 0"));
    }

    #[test]
    fn a_face_naming_a_point_that_is_not_there_is_refused() {
        let why = refused_image(|i| i.faces[0][4..8].copy_from_slice(&99_999u32.to_le_bytes()));
        assert!(why.contains("face 0 names a point"), "{why}");
    }

    #[test]
    fn a_point_outside_the_world_is_refused() {
        for p in [[WORLD_LIMIT, 0, 0], [0, i32::MIN, 0], [0, 0, -WORLD_LIMIT]] {
            let why = refused_image(|i| i.points[3] = p);
            assert!(why.contains("outside the world"), "{p:?}: {why}");
        }
        let mut image = good_image(6);
        image.points[3] = [WORLD_LIMIT - 1, -(WORLD_LIMIT - 1), 0];
        assert!(validate_course(&image.pack(), &CourseContext::GAME).is_ok());
    }

    #[test]
    fn a_normal_that_is_not_finite_is_refused() {
        for bits in [
            f32::NAN.to_bits(),
            f32::INFINITY.to_bits(),
            f32::NEG_INFINITY.to_bits(),
        ] {
            for at in [0x18usize, 0x30, 0x38, 0x1C, 0x34, 0x3C] {
                let why = refused_image(|i| {
                    i.faces[0][at..at + 4].copy_from_slice(&bits.to_le_bytes());
                });
                assert!(why.contains("normal"), "{at:#x}: {why}");
            }
        }
        let mut image = good_image(6);
        image.faces[0][0x18..0x1C].copy_from_slice(&1.5f32.to_bits().to_le_bytes());
        assert!(validate_course(&image.pack(), &CourseContext::GAME).is_ok());
    }

    #[test]
    fn a_marker_naming_a_ground_face_that_is_not_there_is_refused() {
        let why = refused_image(|i| {
            let m = i
                .faces
                .iter()
                .position(|f| f[0] == MARKER && f[1] == CHAIN)
                .unwrap();
            i.faces[m][NAMED_AT..NAMED_AT + 4].copy_from_slice(&50_000u32.to_le_bytes());
        });
        assert!(why.contains("ground face 50000"), "{why}");
        // None is what the game's own markers have when their ground is gone.
        let mut image = good_image(6);
        let m = image
            .faces
            .iter()
            .position(|f| f[0] == MARKER && f[1] == CHAIN)
            .unwrap();
        image.faces[m][NAMED_AT..NAMED_AT + 4].copy_from_slice(&NONE.to_le_bytes());
        assert!(validate_course(&image.pack(), &CourseContext::GAME).is_ok());
    }

    #[test]
    fn an_object_of_a_kind_the_game_lacks_is_refused() {
        let context = CourseContext {
            object_kinds: 3,
            ..CourseContext::GAME
        };
        // `straight`'s tree is kind 5.
        let why = validate_course(&good_course(6), &context).unwrap_err().0;
        assert!(
            why.contains("object marker") && why.contains("kind 5"),
            "{why}"
        );
        let context = CourseContext {
            object_kinds: 4,
            ..CourseContext::GAME
        };
        assert!(validate_course(&good_course(6), &context).is_ok());
    }

    #[test]
    fn textures_must_be_in_the_table() {
        let mut none = [1u32; BYTE_TEXTURES];
        none[3] = 0;
        let context = CourseContext {
            base_textures: &none,
            ..CourseContext::GAME
        };
        let why = validate_course(&good_course(6), &context).unwrap_err().0;
        assert!(why.contains("texture 3"), "{why}");
        // A texture past 255 needs the container's list of kinds.
        let mut image = good_image(6);
        image.faces[0][1] = 0;
        image.faces[0][HIGH_TEXTURES_AT] = 1;
        let extras = Extras {
            textures: vec![ExtraTexture::default(); 1],
            ..Extras::default()
        };
        let file = image.to_file(&extras).unwrap();
        // The extra texture's kind is 0: the stage has no entry for it.
        let why = validate_course(&file, &CourseContext::GAME).unwrap_err().0;
        assert!(why.contains("texture 256"), "{why}");
        let extras = Extras {
            textures: vec![
                ExtraTexture {
                    kind: 0x30,
                    ..ExtraTexture::default()
                };
                1
            ],
            pictures: vec![3],
            ..Extras::default()
        };
        let file = image.to_file(&extras).unwrap();
        assert!(validate_course(&file, &CourseContext::GAME).is_ok());
    }

    #[test]
    fn the_routes_are_checked() {
        let why = refused_image(|i| i.faces.retain(|f| !(f[0] == MARKER && f[1] == CHAIN_BACK)));
        assert!(
            why.contains("first checkpoint on the route backwards"),
            "{why}"
        );
        let why = refused_image(|i| {
            for f in &mut i.faces {
                if f[0] == MARKER && f[1] == CHAIN {
                    f[CHECK] = 0;
                }
            }
        });
        assert!(
            why.contains("first checkpoint on the route forwards"),
            "{why}"
        );
        let why = refused_image(|i| {
            for f in &mut i.faces {
                if f[0] == MARKER && f[1] == CHAIN && f[CHECK] == TIMED {
                    f[CHECK] = 0;
                }
            }
        });
        assert!(why.contains("no timed place"), "{why}");
        let why = refused_image(|i| {
            for f in &mut i.faces {
                if f[0] == MARKER && f[1] == CHAIN && f[CHECK] == FIRST {
                    f[CHECK] = 9;
                }
            }
        });
        assert!(why.contains("first checkpoint"), "{why}");
        let why = refused_image(|i| {
            let last = i
                .faces
                .iter()
                .rposition(|f| f[0] == MARKER && f[1] == CHAIN)
                .unwrap();
            i.faces[last][CHECK] = 7;
        });
        assert!(why.contains("no kind"), "{why}");
    }

    #[test]
    fn a_chain_that_loops_ends_where_it_meets_itself() {
        let mut image = good_image(6);
        let markers: Vec<usize> = (0..image.faces.len())
            .filter(|&k| image.faces[k][0] == MARKER && image.faces[k][1] == CHAIN)
            .collect();
        // The last links back to the second.
        image.faces[markers[5]][NEXT..NEXT + 4].copy_from_slice(&(markers[1] as u32).to_le_bytes());
        let summary = validate_course(&image.pack(), &CourseContext::GAME).unwrap();
        assert_eq!(summary.checks_forward, 6);
    }

    #[test]
    fn a_route_longer_than_the_limit_is_refused() {
        let context = CourseContext {
            most_checks: 5,
            ..CourseContext::GAME
        };
        let why = validate_course(&good_course(6), &context).unwrap_err().0;
        assert!(why.contains("more than 5 checkpoints"), "{why}");
        let context = CourseContext {
            most_checks: 6,
            ..CourseContext::GAME
        };
        assert!(validate_course(&good_course(6), &context).is_ok());
    }

    #[test]
    fn a_route_of_one_checkpoint_is_refused() {
        let why = refused_image(|i| {
            let first = i
                .faces
                .iter()
                .position(|f| f[0] == MARKER && f[1] == CHAIN)
                .unwrap();
            i.faces[first][NEXT..NEXT + 4].copy_from_slice(&NONE.to_le_bytes());
        });
        assert!(why.contains("1 checkpoint"), "{why}");
    }

    #[test]
    fn a_course_without_faces_is_refused() {
        let mut image = good_image(6);
        image.faces.clear();
        image.points.clear();
        assert!(refused(&image.pack()).contains("0 faces"));
    }

    /// Any bytes at all either pass or are refused: none panics (the fuzz target's property).
    #[test]
    fn corrupted_courses_never_panic() {
        let file = good_course(6);
        let mut state = 0x1234_5678u32;
        for _ in 0..4000 {
            let mut bad = file.clone();
            for _ in 0..1 + state % 4 {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let at = (state >> 8) as usize % bad.len();
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                bad[at] = (state >> 24) as u8;
            }
            let _ = validate_course(&bad, &CourseContext::GAME);
        }
    }

    /// The game's own stages' courses, from the files of an installation (`RC2K_GAME_FILES`, the folder
    /// that holds `levels`): all must pass. Run with `--ignored`.
    #[test]
    #[ignore = "needs the game's files"]
    fn the_games_own_courses_pass() {
        let root = std::env::var("RC2K_GAME_FILES").expect("RC2K_GAME_FILES");
        let mut checked = 0;
        for entry in std::fs::read_dir(format!("{root}/levels")).unwrap() {
            let dir = entry.unwrap().path();
            // The rally stages (levels 21 to 76); the others are scenes.
            let name = dir.file_name().unwrap().to_string_lossy().into_owned();
            let is_stage = name.len() == 7 && matches!(name.as_bytes()[5], b'2'..=b'7');
            let Ok(raw) = std::fs::read(dir.join("CDAT00C.SQ")) else {
                continue;
            };
            if !is_stage {
                continue;
            }
            let mut buffer = vec![0u8; FIRST_PART + 0x1000];
            buffer[..raw.len()].copy_from_slice(&raw);
            let n = packed::unpack(&mut buffer, raw.len()).unwrap();
            let course = &buffer[..n];
            let summary = validate_course(course, &CourseContext::GAME);
            println!("{name}: {n} bytes {summary:?}");
            summary.unwrap();
            checked += 1;
        }
        assert!(checked > 0);
    }
}
