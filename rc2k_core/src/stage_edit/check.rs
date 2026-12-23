//! Whether a course file is one the game can run as a stage: what a mod's whole stage is checked
//! for when the mods are read (`mods::assess`), and the route's chain as the game follows it.

use super::image::{CHAIN, CHAIN_BACK, CourseImage, FaceBytes, MARKER, dword};
use crate::race::checkpoints::MOST_CHECKS;
use crate::race::faces::{BYTE_TEXTURES, second_texture_of, set_textures, texture_of};
use crate::race::loading::MOD_COURSE_ROOM;

/// The most faces a course has (the header's count must be below the room faces are held in).
pub const MOST_FACES: usize = crate::race::faces::ROOM_FACES - 1;

/// The marker byte of a route's first checkpoint (offset `CHECK`).
pub const FIRST: u8 = 1;
/// The marker byte of a timed place: the start line, a split or the finish.
pub const TIMED: u8 = 2;
/// Where a route marker keeps its kind (0 an ordinary checkpoint, 1 the first, 2 a timed place).
pub const CHECK: usize = 0x26;
/// Where a route marker keeps the face number of the next in its chain.
pub const NEXT: usize = 0x0C;

/// The faces of the route of marker kind `kind` (`CHAIN` or `CHAIN_BACK`) in the order the game
/// follows them: from the one marked first, each the next the last names, until a link names no
/// marker of the kind or one already met.
pub fn route(image: &CourseImage, kind: u8) -> Vec<u32> {
    let is_route = |n: usize| {
        image
            .faces
            .get(n)
            .is_some_and(|f: &FaceBytes| f[0] == MARKER && f[1] == kind)
    };
    let Some(first) = image
        .faces
        .iter()
        .position(|f| f[0] == MARKER && f[1] == kind && f[CHECK] == FIRST)
    else {
        return Vec::new();
    };
    let mut chain = vec![first as u32];
    let mut seen = std::collections::HashSet::from([first as u32]);
    loop {
        let last = *chain.last().expect("the chain starts with one");
        let next = dword(&image.faces[last as usize], NEXT);
        if !is_route(next as usize) || !seen.insert(next) {
            return chain;
        }
        chain.push(next);
    }
}

/// How many textures a stage's own table lists (`localdat`): the numbers that fit a face's byte. A
/// stage in the extended format lists more after them (`extended_course`).
pub const TEXTURES: usize = BYTE_TEXTURES;

/// The reason texture `texture` of a face is not one the stage has, if it is not: a face names a
/// texture of the stage's table (`localdat`, then the extended format's kinds), whose entry for it
/// must not be 0 (none). Texture 0 is no texture at all.
pub fn texture_problem_of(table: &[u32], texture: u16) -> Option<String> {
    (texture != 0
        && table
            .get(usize::from(texture))
            .is_none_or(|&kind| kind == 0))
    .then(|| format!("texture {texture}, which the stage's texture table has no entry for"))
}

/// The first drawn face of `image` that uses a texture the stage's table has no entry for.
pub fn texture_problem(image: &CourseImage, table: &[u32]) -> Option<String> {
    texture_faults(image, table)
        .into_iter()
        .next()
        .map(|fault| fault.why)
}

/// Each texture the drawn faces of `image` use that the stage's table has no entry for, in the
/// order of the first face with it.
fn texture_faults(image: &CourseImage, table: &[u32]) -> Vec<CourseFault> {
    let mut found: Vec<(u16, Vec<u32>)> = Vec::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !super::image::is_drawn(face) {
            continue;
        }
        for texture in [texture_of(face), second_texture_of(face)] {
            if texture_problem_of(table, texture).is_none() {
                continue;
            }
            match found.iter_mut().find(|(t, _)| *t == texture) {
                Some((_, faces)) if faces.last() == Some(&(n as u32)) => {}
                Some((_, faces)) => faces.push(n as u32),
                None => found.push((texture, vec![n as u32])),
            }
        }
    }
    found
        .into_iter()
        .filter_map(|(texture, faces)| {
            let why = texture_problem_of(table, texture)?;
            Some(CourseFault {
                why: format!("face {} uses {why}", faces.first()?),
                faces,
            })
        })
        .collect()
}

/// The faces of `faces` that use a texture `table` has no entry for made to use none in its place:
/// how the scene draws a course that is to be put right. Whether any was.
pub fn drop_unknown_textures(faces: &mut [FaceBytes], table: &[u32]) -> bool {
    let mut any = false;
    for face in faces.iter_mut().filter(|f| super::image::is_drawn(f)) {
        let kept = |texture: u16| match texture_problem_of(table, texture) {
            Some(_) => 0,
            None => texture,
        };
        let (first, second) = (texture_of(face), second_texture_of(face));
        let now = (kept(first), kept(second));
        // Numbers the face has already, or none: they fit.
        if now != (first, second) && set_textures(face, now.0, now.1).is_ok() {
            any = true;
        }
    }
    any
}

/// The course file `file` with the textures its faces use that it has no entry for taken out, for a
/// load of the scene; none when it has no such face.
pub fn without_unknown_textures(file: &[u8]) -> Result<Option<Vec<u8>>, String> {
    use crate::race::extended_course::{join, split};
    let parts = split(file).map_err(|e| e.0.to_string())?;
    let table: Vec<u32> = std::iter::repeat_n(1, BYTE_TEXTURES)
        .chain(parts.extras.kinds())
        .collect();
    let mut course = parts.course.to_vec();
    let faces = CourseImage::faces_in(&mut course).map_err(|e| e.0)?;
    if !parts.extended || !drop_unknown_textures(faces, &table) {
        return Ok(None);
    }
    join(&course, &parts.extras)
        .map(Some)
        .map_err(|e| e.0.to_string())
}

/// Something a course the game cannot run as a stage has wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourseFault {
    /// The reason, as a refusal gives it.
    pub why: String,
    /// The faces to change to put it right; none: no change of a face does, the course as a whole
    /// is not one the game can load.
    pub faces: Vec<u32>,
}

impl CourseFault {
    fn whole(why: String) -> Self {
        CourseFault {
            why,
            faces: Vec::new(),
        }
    }
}

/// The first reason `file` is not a course the game can run as a stage, or `None`. The game's own
/// files are all right; the reasons are what a made file can get wrong.
pub fn course_problem(file: &[u8]) -> Option<String> {
    course_faults(file)
        .into_iter()
        .next()
        .map(|fault| fault.why)
}

/// Everything that keeps `file` from being a course the game can run as a stage.
pub fn course_faults(file: &[u8]) -> Vec<CourseFault> {
    if file.len() > MOD_COURSE_ROOM {
        return vec![CourseFault::whole(format!(
            "the course is {} bytes, more than the {MOD_COURSE_ROOM} the game has room for",
            file.len()
        ))];
    }
    let (image, extras) = match CourseImage::parse_file(file) {
        Ok(parsed) => parsed,
        Err(e) => return vec![CourseFault::whole(format!("not a course file: {e}"))],
    };
    // The first 256 textures' kinds are the base stage's (`localdat`), not known here: the extra
    // ones must be listed, each with a kind.
    let table: Vec<u32> = std::iter::repeat_n(1, BYTE_TEXTURES)
        .chain(extras.kinds())
        .collect();
    let mut faults = texture_faults(&image, &table);
    faults.extend(shape_problem(&image).map(CourseFault::whole));
    faults
}

/// The first reason the faces and the routes of `image` are not those of a stage.
fn shape_problem(image: &CourseImage) -> Option<String> {
    if image.faces.is_empty() || image.faces.len() > MOST_FACES {
        return Some(format!(
            "the course has {} faces, the game takes 1 to {MOST_FACES}",
            image.faces.len()
        ));
    }
    if !image.faces.iter().any(super::image::is_drawn) {
        return Some(
            "the course has only markers, no drawn face (a triangle or quad): there is no ground to race on"
                .to_owned(),
        );
    }
    for (kind, name) in [(CHAIN, "forwards"), (CHAIN_BACK, "backwards")] {
        let chain = route(image, kind);
        if chain.len() < 2 {
            return Some(format!(
                "the route {name} has {} checkpoint(s); it needs a first one (marked 1) and a \
                 chain of at least two",
                chain.len()
            ));
        }
        if chain.len() > MOST_CHECKS as usize {
            return Some(format!(
                "the route {name} has {} checkpoints, more than the game's {MOST_CHECKS}",
                chain.len()
            ));
        }
        if !chain
            .iter()
            .any(|&n| image.faces[n as usize][CHECK] == TIMED)
        {
            return Some(format!(
                "the route {name} has no timed place (start or finish)"
            ));
        }
    }
    None
}

/// Where the timed places of the forward route are (the start line, the splits and the finish, in
/// the order driven).
pub fn timed_points(image: &CourseImage) -> Vec<super::image::Point> {
    route(image, CHAIN)
        .into_iter()
        .map(|n| &image.faces[n as usize])
        .filter(|face| face[CHECK] == TIMED)
        .filter_map(|face| image.points.get(dword(face, 4) as usize).copied())
        .collect()
}

/// The marker to make an ordinary checkpoint when two timed places of the forward route are at one
/// point: the split that ends the first leg of no length, or the one that begins it when the finish
/// line ends it. None: there is no such leg, or it is the whole way from the start to the finish.
pub fn split_to_take_off(image: &CourseImage) -> Option<u32> {
    let timed: Vec<u32> = route(image, CHAIN)
        .into_iter()
        .filter(|&n| image.faces[n as usize][CHECK] == TIMED)
        .collect();
    let leg = crate::mods::stage_timing::leg_of_no_length(&timing(image)?)?;
    let finish = timed.len() - 1;
    match leg + 1 {
        end if end < finish => timed.get(end).copied(),
        _ if leg > 0 => timed.get(leg).copied(),
        _ => None,
    }
}

/// What the course's route says of its timing: the timed places after the start (the splits and
/// the finish, in the order driven) with their way along the route in metres, and the route's
/// length from the start line to the finish. None for a course with no forward route.
pub fn timing(image: &CourseImage) -> Option<Vec<f64>> {
    let chain = route(image, CHAIN);
    let place = |n: u32| -> Option<[f64; 2]> {
        let at = dword(&image.faces[n as usize], 4) as usize;
        let p = image.points.get(at)?;
        let unit = f64::from(super::image::UNIT);
        Some([f64::from(p[0]) / unit, f64::from(p[2]) / unit])
    };
    let mut way = 0.0;
    let mut before: Option<[f64; 2]> = None;
    let mut started = false;
    let mut at = Vec::new();
    for &n in &chain {
        let here = place(n)?;
        if let Some(b) = before.filter(|_| started) {
            let (dx, dz) = (here[0] - b[0], here[1] - b[1]);
            way += (dx * dx + dz * dz).sqrt();
        }
        before = Some(here);
        if image.faces[n as usize][CHECK] == TIMED {
            if started {
                at.push(way);
            } else {
                started = true;
            }
        }
    }
    (started && !at.is_empty()).then_some(at)
}

/// Whether the game's pace notes can be made for the course (its route's checkpoints, whose marker
/// faces hold the codes): the walk the game makes when a stage loads, over the course as the editor
/// made it.
#[cfg(test)]
pub(crate) fn pace_notes_work(image: &CourseImage) -> Result<(), String> {
    use crate::race::pace_notes::{Course, IMAGE_LEN, Notes, Stage};
    struct OnCourse<'a> {
        image: &'a CourseImage,
        faces: Vec<u32>,
    }
    impl Stage for OnCourse<'_> {
        fn checkpoint_face(&self, k: u32) -> u32 {
            self.faces.get(k as usize).copied().unwrap_or(0)
        }
        fn distance(&self, k: u32) -> u32 {
            k << 20
        }
        fn angle(&self, _: u32) -> u32 {
            0
        }
        fn slot_offset(&self, slot: u32) -> u32 {
            crate::race::pace::SLOT_PLACES[slot as usize] as u32
        }
        fn word(&self, _: u32) -> u8 {
            0
        }
        fn face_byte(&self, at: u32) -> u8 {
            self.image.faces[(at / 0x40) as usize][(at % 0x40) as usize]
        }
    }
    let faces = route(image, CHAIN);
    let course = Course {
        faces: 0,
        window: (0, image.faces.len() as u32 * 0x40),
        count: faces.len() as u32,
    };
    let stage = OnCourse { image, faces };
    Notes::new(0, vec![0; IMAGE_LEN], course, &stage)
        .init()
        .map_err(|e| e.0.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::extended_course::{ExtraTexture, Extras};
    use crate::race::faces::HIGH_TEXTURES_AT;
    use crate::stage_edit::image::tests::straight;
    use crate::stage_edit::image::{HEADER, RECORD};

    #[test]
    fn the_split_to_take_off_is_neither_the_start_nor_the_finish() {
        let mut image = with_both_routes(12);
        let chain = route(&image, CHAIN);
        for n in [4, 8] {
            image.faces[chain[n] as usize][CHECK] = TIMED;
        }
        assert_eq!(split_to_take_off(&image), None, "every leg has a length");
        let at = |image: &mut CourseImage, n: usize, of: usize| {
            let point: [u8; 4] = image.faces[chain[of] as usize][4..8].try_into().unwrap();
            image.faces[chain[n] as usize][4..8].copy_from_slice(&point);
        };
        // The places between are at the point too, so that the way there and back has no length.
        let mut wrong = image.clone();
        for n in 2..=4 {
            at(&mut wrong, n, 1);
        }
        assert_eq!(split_to_take_off(&wrong), Some(chain[4]));
        wrong.faces[chain[4] as usize][CHECK] = 0;
        assert_eq!(
            split_to_take_off(&wrong),
            None,
            "the stage is right without it"
        );
        // The finish line stays: the split before it goes.
        let mut wrong = image.clone();
        for n in 5..=8 {
            at(&mut wrong, n, 4);
        }
        assert_eq!(split_to_take_off(&wrong), Some(chain[4]));
        // Nothing between the start and the finish to take off.
        wrong.faces[chain[4] as usize][CHECK] = 0;
        for n in 2..=8 {
            at(&mut wrong, n, 1);
        }
        assert_eq!(split_to_take_off(&wrong), None);
    }

    #[test]
    fn a_drawn_copy_has_none_of_the_textures_the_stage_lacks() {
        let mut image = straight(4, 0, 0);
        let drawn: Vec<usize> = (0..image.faces.len())
            .filter(|&k| crate::stage_edit::image::is_drawn(&image.faces[k]))
            .collect();
        let table = [1, 1, 1];
        for &k in &drawn {
            set_textures(&mut image.faces[k], 1, 2).unwrap();
        }
        let sound = image.faces.clone();
        assert!(!drop_unknown_textures(&mut image.faces, &table));
        assert_eq!(image.faces, sound, "nothing to take out changes nothing");
        set_textures(&mut image.faces[drawn[0]], 9, 2).unwrap();
        assert!(drop_unknown_textures(&mut image.faces, &table));
        let face = &image.faces[drawn[0]];
        assert_eq!((texture_of(face), second_texture_of(face)), (0, 2));
        assert_eq!(image.faces[drawn[1]], sound[drawn[1]]);
    }

    /// A course whose forward chain starts at the first marker and runs to the last, with a timed
    /// place, and the same chain backwards.
    fn with_both_routes(n: usize) -> CourseImage {
        let mut image = straight(n, 0, 0);
        let markers: Vec<usize> = (0..image.faces.len())
            .filter(|&k| image.faces[k][0] == MARKER && image.faces[k][1] == CHAIN)
            .collect();
        image.faces[markers[0]][CHECK] = FIRST;
        image.faces[markers[1]][CHECK] = TIMED;
        // The last marker links to itself in `straight`: it ends the chain by being seen.
        let back: Vec<_> = markers
            .iter()
            .map(|&k| {
                let mut f = image.faces[k];
                f[1] = CHAIN_BACK;
                f
            })
            .collect();
        let base = image.faces.len();
        for (k, mut f) in back.into_iter().enumerate() {
            let next = if k + 1 < markers.len() {
                base + k + 1
            } else {
                base + k
            };
            f[NEXT..NEXT + 4].copy_from_slice(&(next as u32).to_le_bytes());
            image.faces.push(f);
        }
        image
    }

    #[test]
    fn a_course_with_both_routes_passes() {
        let image = with_both_routes(6);
        assert_eq!(route(&image, CHAIN).len(), 6);
        assert_eq!(route(&image, CHAIN_BACK).len(), 6);
        assert_eq!(course_problem(&image.pack()), None);
    }

    #[test]
    fn a_face_must_use_a_texture_the_stage_lists() {
        let image = with_both_routes(3);
        let mut table = [0u32; TEXTURES];
        // `straight`'s quads use texture 3.
        let why = texture_problem(&image, &table).unwrap();
        assert!(
            why.contains("uses texture 3") && why.contains("face 0"),
            "{why}"
        );
        table[3] = 0x30;
        assert_eq!(texture_problem(&image, &table), None);
        assert_eq!(texture_problem_of(&table, 0), None);
        assert!(texture_problem_of(&table, 9).is_some());
    }

    #[test]
    fn a_course_that_is_not_a_stage_says_why() {
        let image = with_both_routes(6);
        let cut = |f: &dyn Fn(&mut CourseImage)| {
            let mut image = image.clone();
            f(&mut image);
            course_problem(&image.pack()).unwrap()
        };
        assert!(course_problem(&[0; 10]).unwrap().contains("not a course"));
        assert!(
            cut(&|i| i.faces.retain(|f| !(f[0] == MARKER && f[1] == CHAIN_BACK)))
                .contains("backwards")
        );
        assert!(
            cut(&|i| {
                for f in &mut i.faces {
                    if f[0] == MARKER && f[1] == CHAIN {
                        f[CHECK] = 0;
                    }
                }
            })
            .contains("forwards")
        );
        assert!(
            cut(&|i| {
                for f in &mut i.faces {
                    f[CHECK] = if f[CHECK] == TIMED { 0 } else { f[CHECK] };
                }
            })
            .contains("no timed place")
        );
        let big = vec![0u8; MOD_COURSE_ROOM + 1];
        assert!(course_problem(&big).unwrap().contains("room"));
    }

    fn extras_of(kinds: &[u32]) -> Extras {
        Extras {
            textures: kinds
                .iter()
                .map(|&kind| ExtraTexture {
                    kind,
                    ..ExtraTexture::default()
                })
                .collect(),
            ..Extras::default()
        }
    }

    /// `with_both_routes(6)` with its first quad on texture `texture`.
    fn on_texture(texture: u16) -> CourseImage {
        let mut image = with_both_routes(6);
        let mut look = crate::stage_edit::look::Look::of(&image.faces[0]);
        look.texture = texture;
        look.put(&mut image.faces[0]);
        image
    }

    #[test]
    fn a_course_that_fits_a_byte_is_kept_in_the_plain_format() {
        let image = on_texture(255);
        assert_eq!(image.textures_used(), 256);
        let file = image.to_file(&Extras::default()).unwrap();
        assert!(!crate::race::extended_course::is_extended(&file));
        assert_eq!(file, image.pack());
        assert_eq!(course_problem(&file), None);
    }

    #[test]
    fn a_course_of_more_textures_is_kept_in_the_container() {
        let image = on_texture(300);
        assert_eq!(image.textures_used(), 301);
        // The kinds of the textures 256 to 300 must be given.
        assert!(image.to_file(&extras_of(&[7; 10])).is_err());
        let kinds: Vec<u32> = (0..45).map(|n| 0x100 + n).collect();
        let file = image.to_file(&extras_of(&kinds)).unwrap();
        assert!(crate::race::extended_course::is_extended(&file));
        assert_eq!(course_problem(&file), None);
        let (back, extra) = CourseImage::parse_file(&file).unwrap();
        assert_eq!(back.pack(), image.pack());
        assert_eq!(extra.kinds(), kinds);
        assert_eq!(
            crate::stage_edit::look::Look::of(&back.faces[0]).texture,
            300
        );
        // A kind of 0 is no texture; a texture past the kinds is refused.
        let mut gap = kinds.clone();
        gap[44] = 0;
        assert!(
            course_problem(&image.to_file(&extras_of(&gap)).unwrap())
                .unwrap()
                .contains("texture 300")
        );
        let short =
            crate::race::extended_course::join(&image.pack(), &extras_of(&kinds[..44])).unwrap();
        assert!(course_problem(&short).unwrap().contains("texture 300"));
    }

    #[test]
    fn a_plain_file_has_no_high_texture_bits() {
        let mut plain = on_texture(3).pack();
        // A byte of a drawn face a tool may have left something in.
        let faces_at = HEADER + dword(&plain, 4) as usize * RECORD;
        plain[faces_at + HIGH_TEXTURES_AT] = 0x21;
        let (image, extra) = CourseImage::parse_file(&plain).unwrap();
        assert_eq!(image.textures_used(), 4);
        assert!(extra.is_empty());
        assert_eq!(course_problem(&plain), None);
    }
}
