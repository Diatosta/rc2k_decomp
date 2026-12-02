//! The edit list a mod keeps for one stage: what is taken away from the stage's own course file
//! and which of its points are moved. It holds no game data, only numbers of the stage's file:
//! each face with its type byte (its first byte), each point with the place it has in the file,
//! which is how the list refuses a file it was not written for.
//!
//! The file is TOML (places are whole numbers of 16.16 fixed point: 65536 is one unit of length;
//! y is up):
//!
//! ```toml
//! format = 1
//! stage = 41
//!
//! [[remove]]
//! face = 1234
//! kind = 3
//!
//! [[move]]
//! point = 5678
//! from = [2097152, 3276800, 4194304]
//! to = [2097152, 3342336, 4194304]
//! ```
//!
//! It lives in the mod at `srclvls/levelNN/cdat00c.edit.toml` (`file_name`), beside where the
//! stage's own course file would be, and is applied when the stage loads. Face and point numbers
//! are those of the course file as the mod or the game holds it. The course's points are shared by
//! the faces that meet at them, so a moved point moves every face that uses it.

use super::EditError;
use super::image::{CourseImage, Point, is_drawn};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The file's format number.
pub const FORMAT: u32 = 1;

/// The most faces a list may name (a stage's own faces are under 0x100000).
pub const MOST_REMOVALS: usize = 0x10_0000;

/// The most points a list may move.
pub const MOST_MOVES: usize = 0x10_0000;

/// The most bytes a list's file may have.
pub const MOST_BYTES: usize = 1 << 24;

/// The path of a stage's edit list under a mod's folder, with the stage's number in two digits.
pub fn file_name(stage: u32) -> String {
    format!("srclvls/level{stage:02}/cdat00c.edit.toml")
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    stage: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    remove: Vec<RemoveText>,
    #[serde(default, rename = "move", skip_serializing_if = "Vec::is_empty")]
    moves: Vec<MoveText>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct MoveText {
    point: u32,
    from: Point,
    to: Point,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct RemoveText {
    face: u32,
    kind: u8,
}

/// A point moved: where the stage's file has it and where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointMove {
    pub from: Point,
    pub to: Point,
}

/// A thing two edit lists both change, so that they cannot both apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlap {
    Face(u32),
    Point(u32),
}

impl std::fmt::Display for Overlap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Overlap::Face(n) => write!(f, "both take away face {n}"),
            Overlap::Point(n) => write!(f, "both move point {n}"),
        }
    }
}

/// The edits of one stage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditList {
    pub stage: u32,
    /// The faces taken away, each with its type byte, by face number.
    pub removed: BTreeMap<u32, u8>,
    /// The points moved, by point number.
    pub moved: BTreeMap<u32, PointMove>,
}

impl EditList {
    pub fn new(stage: u32) -> Self {
        Self {
            stage,
            removed: BTreeMap::new(),
            moved: BTreeMap::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.removed.is_empty() && self.moved.is_empty()
    }

    /// The first thing this list and `other` both change, if there is one: a face both take away
    /// or a point both move. Lists that overlap in nothing apply in either order to the same
    /// result (every number is the stage's file's own).
    pub fn overlap(&self, other: &EditList) -> Option<Overlap> {
        let face = self
            .removed
            .keys()
            .find(|f| other.removed.contains_key(f))
            .map(|&f| Overlap::Face(f));
        face.or_else(|| {
            self.moved
                .keys()
                .find(|p| other.moved.contains_key(p))
                .map(|&p| Overlap::Point(p))
        })
    }

    /// `other`'s edits added to this list's (they must not overlap: the first of an overlap stays).
    pub fn absorb(&mut self, other: &EditList) {
        for (&face, &kind) in &other.removed {
            self.removed.entry(face).or_insert(kind);
        }
        for (&point, &moved) in &other.moved {
            self.moved.entry(point).or_insert(moved);
        }
    }

    /// The list read from a file's text. Refused: text that is not the format, another format
    /// number, a face named twice.
    pub fn parse(text: &str) -> Result<Self, EditError> {
        let file: FileText =
            toml::from_str(text).map_err(|e| EditError::new(format!("the edit list: {e}")))?;
        if file.format != FORMAT {
            return Err(EditError::new(format!(
                "the edit list is of format {}, this program reads format {FORMAT}",
                file.format
            )));
        }
        if file.remove.len() > MOST_REMOVALS || file.moves.len() > MOST_MOVES {
            return Err(EditError::new(
                "the edit list names too many faces or points",
            ));
        }
        let mut list = Self::new(file.stage);
        for r in file.remove {
            if list.removed.insert(r.face, r.kind).is_some() {
                return Err(EditError::new(format!(
                    "the edit list removes face {} twice",
                    r.face
                )));
            }
        }
        for m in file.moves {
            if m.from == m.to {
                return Err(EditError::new(format!(
                    "the edit list moves point {} to the place it has",
                    m.point
                )));
            }
            let moved = PointMove {
                from: m.from,
                to: m.to,
            };
            if list.moved.insert(m.point, moved).is_some() {
                return Err(EditError::new(format!(
                    "the edit list moves point {} twice",
                    m.point
                )));
            }
        }
        Ok(list)
    }

    /// The list as its file's text (faces and points in order).
    pub fn to_text(&self) -> String {
        let file = FileText {
            format: FORMAT,
            stage: self.stage,
            remove: self
                .removed
                .iter()
                .map(|(&face, &kind)| RemoveText { face, kind })
                .collect(),
            moves: self
                .moved
                .iter()
                .map(|(&point, m)| MoveText {
                    point,
                    from: m.from,
                    to: m.to,
                })
                .collect(),
        };
        let mut text = String::from(
            "# A stage edit list (the stage editor writes it): faces of the stage's own course\n\
             # file taken away, each checked by its type byte, and points moved, each checked by\n\
             # the place it has in the file (16.16 fixed point: 65536 is one unit; y is up).\n",
        );
        // Serialising plain numbers cannot fail.
        text.push_str(&toml::to_string(&file).unwrap_or_default());
        text
    }

    /// Moves the named points and takes the named faces out of `image`. Refused, with nothing
    /// changed: a face that is not in the course, or whose type byte is not the one the list names
    /// (the list is for another course file), or a face that is not a drawn one; a point that is not
    /// there or is not where the list says it is.
    pub fn apply(&self, image: &mut CourseImage) -> Result<(), EditError> {
        for (&point, m) in &self.moved {
            let Some(found) = image.points.get(point as usize) else {
                return Err(EditError::new(format!(
                    "the edit list for stage {} moves point {point}, but the course has only {} points",
                    self.stage,
                    image.points.len()
                )));
            };
            if *found != m.from {
                return Err(EditError::new(format!(
                    "the edit list for stage {} moves point {point} from {:?}, but the course has it at {found:?}",
                    self.stage, m.from
                )));
            }
        }
        for (&face, &kind) in &self.removed {
            let Some(found) = image.faces.get(face as usize) else {
                return Err(EditError::new(format!(
                    "the edit list for stage {} removes face {face}, but the course has only {} faces",
                    self.stage,
                    image.faces.len()
                )));
            };
            if found[0] != kind {
                return Err(EditError::new(format!(
                    "the edit list for stage {} removes face {face} as type {kind}, but the course's face is type {}",
                    self.stage, found[0]
                )));
            }
            if !is_drawn(found) {
                return Err(EditError::new(format!(
                    "the edit list for stage {} removes face {face}, which is not a drawn face",
                    self.stage
                )));
            }
        }
        for (&point, m) in &self.moved {
            image.points[point as usize] = m.to;
        }
        image.retain_faces(|n, _| !self.removed.contains_key(&(n as u32)));
        Ok(())
    }

    /// A course file with the list applied: the file as it is when the list is empty.
    pub fn apply_to_file(&self, file: &[u8]) -> Result<Vec<u8>, EditError> {
        if self.is_empty() {
            return Ok(file.to_vec());
        }
        let mut image = CourseImage::parse(file)?;
        self.apply(&mut image)?;
        Ok(image.pack())
    }
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::super::image::{UNIT, dword};
    use super::*;

    #[test]
    fn a_list_round_trips_through_its_text() {
        let mut list = EditList::new(41);
        list.removed.insert(1234, 3);
        list.removed.insert(7, 0);
        let again = EditList::parse(&list.to_text()).unwrap();
        assert_eq!(again, list);
        assert!(list.to_text().contains("stage = 41"));
    }

    #[test]
    fn the_file_is_named_by_the_stage() {
        assert_eq!(file_name(7), "srclvls/level07/cdat00c.edit.toml");
        assert_eq!(file_name(41), "srclvls/level41/cdat00c.edit.toml");
    }

    #[test]
    fn a_wrong_file_is_refused() {
        for text in [
            "format = 2\nstage = 1\n",
            "format = 1\n",
            "format = 1\nstage = 1\nodd = 2\n",
            "format = 1\nstage = 1\n[[remove]]\nface = 3\nkind = 0\n[[remove]]\nface = 3\nkind = 0\n",
            "format = 1\nstage = 1\n[[remove]]\nface = 3\n",
            "not toml at all =",
        ] {
            assert!(EditList::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn faces_are_taken_out_and_checked_by_their_type() {
        let image = straight(10, 0, 0);
        let file = image.pack();
        let packed = CourseImage::parse(&file).unwrap();
        // Face numbers are the file's: find a quad and the marker beyond.
        let quad = packed.faces.iter().position(|f| f[0] == 0).unwrap() as u32;
        let mut list = EditList::new(1);
        list.removed.insert(quad, 0);
        let edited = CourseImage::parse(&list.apply_to_file(&file).unwrap()).unwrap();
        assert_eq!(edited.faces.len(), packed.faces.len() - 1);
        // The wrong type byte, a face past the end and a marker are refused.
        for (face, kind) in [(quad, 5), (9999, 0)] {
            let mut bad = EditList::new(1);
            bad.removed.insert(face, kind);
            assert!(bad.apply_to_file(&file).is_err());
        }
        let marker = packed.faces.iter().position(|f| f[0] == 0xFF).unwrap() as u32;
        let mut bad = EditList::new(1);
        bad.removed.insert(marker, 0xFF);
        assert!(bad.apply_to_file(&file).is_err());
    }

    fn moved(from: Point, to: Point) -> PointMove {
        PointMove { from, to }
    }

    #[test]
    fn moves_round_trip_through_the_text() {
        let mut list = EditList::new(41);
        list.removed.insert(3, 0);
        list.moved.insert(9, moved([1, 2, 3], [1, 2 * UNIT, 3]));
        list.moved.insert(2, moved([0, 0, 0], [-5, 1, 6]));
        let text = list.to_text();
        assert!(text.contains("[[move]]"), "{text}");
        assert_eq!(EditList::parse(&text).unwrap(), list);
        assert!(!list.is_empty());
        // A list with only moves, or only faces taken away, writes only that.
        let mut only = EditList::new(2);
        only.moved.insert(1, moved([1, 1, 1], [2, 2, 2]));
        assert!(!only.to_text().contains("[[remove]]"));
        let mut only = EditList::new(2);
        only.removed.insert(1, 0);
        assert!(!only.to_text().contains("[[move]]"));
        assert!(
            !EditList::parse(
                "format = 1\nstage = 2\n[[move]]\npoint = 1\nfrom = [1,2,3]\nto = [1,2,4]\n"
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn a_wrong_move_is_refused() {
        for text in [
            // To where it is.
            "format = 1\nstage = 1\n[[move]]\npoint = 1\nfrom = [1,2,3]\nto = [1,2,3]\n",
            // Twice.
            "format = 1\nstage = 1\n[[move]]\npoint = 1\nfrom = [1,2,3]\nto = [1,2,4]\n[[move]]\npoint = 1\nfrom = [1,2,3]\nto = [1,2,5]\n",
            // Missing a place.
            "format = 1\nstage = 1\n[[move]]\npoint = 1\nfrom = [1,2]\nto = [1,2,4]\n",
            "format = 1\nstage = 1\n[[move]]\npoint = 1\nfrom = [1,2,3]\n",
        ] {
            assert!(EditList::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn points_are_moved_and_checked_by_their_place() {
        let image = straight(4, 0, 0);
        let file = image.pack();
        let packed = CourseImage::parse(&file).unwrap();
        let from = packed.points[1];
        let to = [from[0], from[1] + 3 * UNIT, from[2]];
        let mut list = EditList::new(1);
        list.moved.insert(1, moved(from, to));
        let edited = CourseImage::parse(&list.apply_to_file(&file).unwrap()).unwrap();
        // Packing may renumber points: the moved place is there once and the faces keep their corners.
        assert_eq!(edited.points.len(), packed.points.len());
        assert_eq!(edited.points.iter().filter(|p| **p == to).count(), 1);
        // (Other points of the course may stand at the old place too.)
        let at = |image: &CourseImage, p: Point| image.points.iter().filter(|q| **q == p).count();
        assert_eq!(at(&edited, from) + 1, at(&packed, from));
        assert_eq!(edited.faces.len(), packed.faces.len());
        // A place the file does not have it at, a point past the end: refused, nothing changed.
        let mut elsewhere = EditList::new(1);
        elsewhere.moved.insert(1, moved([7, 7, 7], [8, 8, 8]));
        assert!(elsewhere.apply_to_file(&file).is_err());
        let mut past = EditList::new(1);
        past.moved.insert(99_999, moved(from, to));
        assert!(past.apply_to_file(&file).is_err());
        let mut before = packed.clone();
        assert!(elsewhere.apply(&mut before).is_err());
        assert_eq!(before, packed);
    }

    #[test]
    fn a_point_moved_into_another_cell_is_regrouped() {
        let image = straight(2, 0, 0);
        let file = image.pack();
        let packed = CourseImage::parse(&file).unwrap();
        // The first corner of the first quad, sent a whole cell (32 units) along x.
        let face = packed.faces.iter().find(|f| f[0] == 0).unwrap();
        let corner = dword(face, 4);
        let from = packed.points[corner as usize];
        let to = [from[0] + 40 * UNIT, from[1], from[2]];
        let mut list = EditList::new(1);
        list.moved.insert(corner, moved(from, to));
        let edited = CourseImage::parse(&list.apply_to_file(&file).unwrap()).unwrap();
        assert_eq!(edited.points.iter().filter(|p| **p == to).count(), 1);
        assert_eq!(edited.faces.len(), packed.faces.len());
        // Every face still names points that are there, and the moved place is one of a face's corners.
        let uses = edited
            .faces
            .iter()
            .filter(|f| f[0] == 0)
            .any(|f| edited.corners(f).contains(&to));
        assert!(uses);
    }

    #[test]
    fn lists_overlap_where_they_change_the_same_thing() {
        let mut a = EditList::new(1);
        a.removed.insert(5, 0);
        a.moved.insert(7, moved([1, 1, 1], [2, 2, 2]));
        let mut b = EditList::new(1);
        b.removed.insert(6, 0);
        b.moved.insert(8, moved([1, 1, 1], [3, 3, 3]));
        assert_eq!(a.overlap(&b), None);
        let mut both = a.clone();
        both.absorb(&b);
        assert_eq!(both.removed.len(), 2);
        assert_eq!(both.moved.len(), 2);
        let mut c = EditList::new(1);
        c.removed.insert(5, 0);
        assert_eq!(a.overlap(&c), Some(Overlap::Face(5)));
        let mut d = EditList::new(1);
        d.moved.insert(7, moved([1, 1, 1], [9, 9, 9]));
        assert_eq!(both.overlap(&d), Some(Overlap::Point(7)));
        assert!(Overlap::Point(7).to_string().contains("point 7"));
    }

    #[test]
    fn an_empty_list_leaves_the_file_as_it_is() {
        let file = straight(3, 0, 0).pack();
        assert_eq!(EditList::new(1).apply_to_file(&file).unwrap(), file);
    }
}
