//! The edit list a mod keeps for one stage: what is taken away from the stage's own course file.
//! It holds no game data, only face numbers of the stage's file, each with the face's type byte
//! (its first byte), which is how the list refuses a file it was not written for.
//!
//! The file is TOML:
//!
//! ```toml
//! format = 1
//! stage = 41
//!
//! [[remove]]
//! face = 1234
//! kind = 3
//! ```
//!
//! It lives in the mod at `srclvls/levelNN/cdat00c.edit.toml` (`file_name`), beside where the
//! stage's own course file would be, and is applied when the stage loads. Face numbers are those
//! of the course file as the mod or the game holds it.

use super::EditError;
use super::image::{CourseImage, is_drawn};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The file's format number.
pub const FORMAT: u32 = 1;

/// The most faces a list may name (a stage's own faces are under 0x100000).
pub const MOST_REMOVALS: usize = 0x10_0000;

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
    #[serde(default)]
    remove: Vec<RemoveText>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct RemoveText {
    face: u32,
    kind: u8,
}

/// The edits of one stage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditList {
    pub stage: u32,
    /// The faces taken away, each with its type byte, by face number.
    pub removed: BTreeMap<u32, u8>,
}

impl EditList {
    pub fn new(stage: u32) -> Self {
        Self {
            stage,
            removed: BTreeMap::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.removed.is_empty()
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
        if file.remove.len() > MOST_REMOVALS {
            return Err(EditError::new("the edit list names too many faces"));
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
        Ok(list)
    }

    /// The list as its file's text (faces in order).
    pub fn to_text(&self) -> String {
        let file = FileText {
            format: FORMAT,
            stage: self.stage,
            remove: self
                .removed
                .iter()
                .map(|(&face, &kind)| RemoveText { face, kind })
                .collect(),
        };
        let mut text = String::from(
            "# A stage edit list (the stage editor writes it): faces of the stage's own course\n\
             # file taken away, each checked by its type byte.\n",
        );
        // Serialising plain numbers cannot fail.
        text.push_str(&toml::to_string(&file).unwrap_or_default());
        text
    }

    /// Takes the named faces out of `image`. Refused, with nothing changed: a face that is not in
    /// the course, or whose type byte is not the one the list names (the list is for another
    /// course file), or a face that is not a drawn one.
    pub fn apply(&self, image: &mut CourseImage) -> Result<(), EditError> {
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

    #[test]
    fn an_empty_list_leaves_the_file_as_it_is() {
        let file = straight(3, 0, 0).pack();
        assert_eq!(EditList::new(1).apply_to_file(&file).unwrap(), file);
    }
}
