//! The lines of a stage of a mod saved whole. A stage of a mod is saved as its course file with every
//! edit in it, and what a line made (its faces, the faces of the course it cut) is then plain
//! faces. So that the lines can still be edited when the stage is opened again, they are saved
//! beside the course as a pair: the course as it was without what the lines made (the faces
//! they cut put back, their own faces left out), and an edit list over that course that adds what
//! the lines made, takes away what they cut and holds the lines. Opening the stage applies the list to
//! that course, which is the state the editor was in. The pair says which course file it goes
//! with by a check number, and is not used when the stage's course is another.

use super::EditError;
use super::edits::{Base, EditList, removal_key};
use super::image::{CourseImage, dword, set_dword};
use super::look::AddedFace;
use crate::race::extended_course::Extras;
use std::collections::BTreeSet;

/// The lines of a stage as they are saved beside its course.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sidecar {
    /// The course without what the lines made, as a course file.
    pub base: Vec<u8>,
    /// The edit list over it (`EditList::to_text`).
    pub list: String,
    /// The check number of the stage's course file the pair goes with.
    pub check: u32,
    /// What the road lines laid at their last Apply, as a course file, before any hand work was
    /// put on it: what the player's hand work is told from at the next Apply. None for a stage
    /// whose roads were not laid by an editor that kept it.
    pub laid: Option<Vec<u8>>,
}

impl Sidecar {
    /// This sidecar with `laid` kept in it.
    pub fn with_laid(mut self, laid: Option<Vec<u8>>) -> Self {
        self.laid = laid;
        self
    }
}

/// The check number of a course file.
pub fn check_number(file: &[u8]) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for &b in file {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    h
}

/// The sidecar of the course `image` (the editor's, with `list`'s edits in it, `baked` the course
/// file made of it), or none when the stage has no lines.
pub fn make(
    image: &CourseImage,
    list: &EditList,
    extras: &Extras,
    baked: &[u8],
) -> Result<Option<Sidecar>, EditError> {
    if list.lines.is_empty() {
        return Ok(None);
    }
    let owned: BTreeSet<u32> = list
        .lines
        .iter()
        .flat_map(|l| l.owned.iter().map(|o| o.face))
        .collect();
    let cut: BTreeSet<u32> = list
        .lines
        .iter()
        .flat_map(|l| l.replaced.iter().copied())
        .collect();
    let packed = image.pack_keeping_file_named(
        |n, _| {
            let n = n as u32;
            !owned.contains(&n) && (!list.removed.contains_key(&n) || cut.contains(&n))
        },
        extras,
        false,
        0,
        list.textures_named_by_lines(),
    )?;
    let kept = packed.faces.iter().flatten().count() as u32;
    let mut side = EditList::new(list.stage);
    side.base = Some(Base {
        faces: kept,
        points: image.points.len() as u32,
    });
    let face_in_file = |n: u32| packed.faces.get(n as usize).copied().flatten();
    let point_in_file = |p: u32| packed.points.get(p as usize).copied().unwrap_or(p);
    let number: std::collections::BTreeMap<u32, u32> = owned
        .iter()
        .enumerate()
        .map(|(rank, &n)| (n, kept + rank as u32))
        .collect();
    for &n in &owned {
        let Some(mut record) = image.faces.get(n as usize).copied() else {
            return Err(EditError::new(format!(
                "a line owns face {n}, which is not there"
            )));
        };
        if super::look::is_object(&record) {
            let at = dword(&record, 4);
            set_dword(&mut record, 4, point_in_file(at));
            let ground = dword(&record, 0x3C);
            set_dword(&mut record, 0x3C, face_in_file(ground).unwrap_or(0));
        } else {
            for k in 0..4 {
                let at = dword(&record, 4 + 4 * k);
                set_dword(&mut record, 4 + 4 * k, point_in_file(at));
            }
        }
        side.added_faces.push(AddedFace::of(&record));
    }
    for &n in &cut {
        let Some(at) = face_in_file(n) else {
            return Err(EditError::new(format!(
                "a line cut face {n}, which is not there"
            )));
        };
        side.removed
            .insert(at, removal_key(&image.faces[n as usize]));
    }
    for line in &list.lines {
        let mut line = line.clone();
        for o in &mut line.owned {
            o.face = number[&o.face];
            o.of = o.of.and_then(face_in_file);
        }
        line.replaced = line
            .replaced
            .iter()
            .filter_map(|&n| face_in_file(n))
            .collect();
        side.lines.push(line);
    }
    side.junctions.clone_from(&list.junctions);
    Ok(Some(Sidecar {
        base: packed.file,
        list: side.to_text(),
        check: check_number(baked),
        laid: None,
    }))
}

/// The course and the edit list a sidecar holds, for the stage whose course file is `baked`: the
/// course is to have the list applied (`EditList::apply_keeping_removed`). Refused: a sidecar of
/// another course file, one that cannot be read.
pub fn open(side: &Sidecar, baked: &[u8]) -> Result<(CourseImage, Extras, EditList), EditError> {
    if side.check != check_number(baked) {
        return Err(EditError::new(
            "the stage's course was changed since its lines were saved",
        ));
    }
    let (image, extras) = CourseImage::parse_file(&side.base)?;
    let list = EditList::parse(&side.list)?;
    Ok((image, extras, list))
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::super::lines::{Ground, Line, LinePoint, Spec, Wall, build_wall};
    use super::super::session::Session;
    use super::*;

    #[test]
    fn a_stage_with_a_line_is_saved_and_opened_as_it_was() {
        let mut image = straight(8, 0, 0);
        let base = Base::of(&image);
        let mut session = Session::new(EditList::new(3), base);
        let mut line = Line::new(
            1,
            Spec::Wall(Wall {
                texture: 3,
                // Not snapped: the wall cuts the ground, so the line has faces taken away.
                snap: false,
                ..Wall::default()
            }),
        );
        line.points = vec![LinePoint::new(5_000, 100), LinePoint::new(30_000, 100)];
        session.set_lines(&mut image, vec![line.clone()]).unwrap();
        let ground = Ground::new(&image, |_| true);
        let Spec::Wall(f) = line.spec else {
            unreachable!()
        };
        let made = build_wall(
            &line,
            &f,
            &ground,
            &image,
            &|_| true,
            &std::collections::HashSet::new(),
        )
        .unwrap();
        session
            .apply_line(&mut image, 1, &made, &Extras::default())
            .unwrap();
        let removed = session.list().removed.len();
        assert!(removed > 0 && !session.list().lines[0].owned.is_empty());
        // The stage as the game would have it.
        let baked = image
            .pack_keeping_file(
                |n, _| !session.list().removed.contains_key(&(n as u32)),
                &Extras::default(),
                false,
            )
            .unwrap()
            .file;
        let side = make(&image, session.list(), &Extras::default(), &baked)
            .unwrap()
            .unwrap();
        // Opened: the course without the lines' faces, the list over it.
        let (mut opened, _, list) = open(&side, &baked).unwrap();
        let before = opened.faces.len();
        assert!(before > image.faces.len() - session.list().added_faces.len() - 1);
        list.apply_keeping_removed(&mut opened).unwrap();
        assert_eq!(
            list.removed.len(),
            removed,
            "the faces the line cut are taken away again"
        );
        assert_eq!(
            list.lines[0].owned.len(),
            session.list().lines[0].owned.len()
        );
        // The same faces drawn as before the save: as many, and the lines' faces are the owned ones.
        let drawn = |i: &CourseImage, skip: &std::collections::BTreeSet<u32>| {
            i.faces
                .iter()
                .enumerate()
                .filter(|(n, f)| super::super::image::is_drawn(f) && !skip.contains(&(*n as u32)))
                .count()
        };
        let gone: std::collections::BTreeSet<u32> = list.removed.keys().copied().collect();
        let was: std::collections::BTreeSet<u32> = session.list().removed.keys().copied().collect();
        assert_eq!(drawn(&opened, &gone), drawn(&image, &was));
        // The owned faces are as they were made (the same check numbers).
        let at = |n: u32| opened.points.get(n as usize).copied();
        for o in &list.lines[0].owned {
            let now = super::super::lines::face_hash(&opened.faces[o.face as usize], &at);
            assert_eq!(now, o.hash);
        }
        // Another course file does not take the sidecar.
        assert!(open(&side, &baked[1..]).is_err());
        // A line applied again over the opened stage builds on the faces it cut.
        let again = Session::new(list, Base::of(&parse_base(&side)));
        let line = again.lines()[0].clone();
        let ground = Ground::new(&opened, |f| !again.is_removed(f));
        let made = build_wall(
            &line,
            &f,
            &ground,
            &opened,
            &|f| !again.is_removed(f) || line.replaced.contains(&f),
            &std::collections::HashSet::new(),
        );
        assert!(made.is_ok(), "{made:?}");
    }

    fn parse_base(side: &Sidecar) -> CourseImage {
        CourseImage::parse_file(&side.base).unwrap().0
    }
}
