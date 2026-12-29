//! Whether a course file is one the game can run as a stage: what a mod's whole stage is checked
//! for when the mods are read (`mods::assess`), and the route's chain as the game follows it.

use super::image::{CHAIN, CHAIN_BACK, CourseImage, FaceBytes, MARKER, dword};
use crate::race::checkpoints::MOST_CHECKS;
use crate::race::faces::{BYTE_TEXTURES, second_texture_of, texture_of};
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

#[cfg(test)]
mod tests {
    use super::*;

    use crate::stage_edit::image::tests::straight;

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
}
