//! The editor's state apart from the screen: which faces are taken away now and the steps to undo
//! and redo. Face numbers are those of the stage's course file as it was loaded.

use super::edits::EditList;
use super::image::{CourseImage, FaceBytes, is_drawn};

/// One step the editor took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Remove(u32),
    Restore(u32),
}

impl Step {
    fn inverse(self) -> Step {
        match self {
            Step::Remove(face) => Step::Restore(face),
            Step::Restore(face) => Step::Remove(face),
        }
    }
}

/// What a step did, for the screen to show: the face and whether it is taken away now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Changed {
    pub face: u32,
    pub removed: bool,
}

/// Whether a face can be taken away: a drawn face (the markers, objects among them, are shown
/// and described but not edited in this version).
pub fn can_remove(face: &FaceBytes) -> bool {
    is_drawn(face)
}

/// The editing of one stage.
#[derive(Clone, Debug)]
pub struct Session {
    list: EditList,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// How many steps were done when the edits were last saved (or the session began).
    saved_at: usize,
}

impl Session {
    /// A session over `stage` that starts from the edits it already has (the mod folder's list).
    pub fn new(list: EditList) -> Self {
        Self {
            list,
            undo: Vec::new(),
            redo: Vec::new(),
            saved_at: 0,
        }
    }

    /// The edits as they stand.
    pub fn list(&self) -> &EditList {
        &self.list
    }

    pub fn is_removed(&self, face: u32) -> bool {
        self.list.removed.contains_key(&face)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Whether the edits differ from the last save (or the start): undoing back to it is not a change.
    pub fn changed(&self) -> bool {
        self.undo.len() != self.saved_at
    }

    /// Takes a face away (a new step: what could be redone is forgotten). `None` where it is
    /// not a drawn face of the course, or is taken away already.
    pub fn remove(&mut self, image: &CourseImage, face: u32) -> Option<Changed> {
        let bytes = image.faces.get(face as usize)?;
        if !can_remove(bytes) || self.is_removed(face) {
            return None;
        }
        self.redo.clear();
        let step = Step::Remove(face);
        self.undo.push(step);
        Some(self.take(image, step))
    }

    /// Puts a face back (a new step). `None` where it is not taken away.
    pub fn restore(&mut self, image: &CourseImage, face: u32) -> Option<Changed> {
        if !self.is_removed(face) {
            return None;
        }
        self.redo.clear();
        let step = Step::Restore(face);
        self.undo.push(step);
        Some(self.take(image, step))
    }

    pub fn undo(&mut self, image: &CourseImage) -> Option<Changed> {
        let step = self.undo.pop()?;
        self.redo.push(step);
        Some(self.take(image, step.inverse()))
    }

    pub fn redo(&mut self, image: &CourseImage) -> Option<Changed> {
        let step = self.redo.pop()?;
        self.undo.push(step);
        Some(self.take(image, step))
    }

    /// Does a step to the list.
    fn take(&mut self, image: &CourseImage, step: Step) -> Changed {
        match step {
            Step::Remove(face) => {
                let kind = image.faces.get(face as usize).map_or(0, |f| f[0]);
                self.list.removed.insert(face, kind);
                Changed {
                    face,
                    removed: true,
                }
            }
            Step::Restore(face) => {
                self.list.removed.remove(&face);
                Changed {
                    face,
                    removed: false,
                }
            }
        }
    }

    /// The edits are saved: nothing is unsaved now (the steps stay for undo).
    pub fn saved(&mut self) {
        self.saved_at = self.undo.len();
    }
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::*;

    fn session() -> (CourseImage, Session) {
        (straight(6, 0, 0), Session::new(EditList::new(3)))
    }

    #[test]
    fn remove_undo_and_redo() {
        let (image, mut s) = session();
        assert_eq!(
            s.remove(&image, 2),
            Some(Changed {
                face: 2,
                removed: true
            })
        );
        assert!(s.is_removed(2));
        assert!(s.remove(&image, 2).is_none(), "already away");
        s.remove(&image, 4).unwrap();
        assert_eq!(s.list().removed.len(), 2);
        assert_eq!(
            s.undo(&image),
            Some(Changed {
                face: 4,
                removed: false
            })
        );
        assert!(!s.is_removed(4));
        assert!(s.redo(&image).is_some());
        assert!(s.is_removed(4));
        assert!(s.redo(&image).is_none());
        s.restore(&image, 2).unwrap();
        assert!(!s.is_removed(2));
        assert!(s.undo(&image).is_some());
        assert!(s.is_removed(2));
    }

    #[test]
    fn a_new_step_forgets_what_could_be_redone() {
        let (image, mut s) = session();
        s.remove(&image, 1).unwrap();
        s.undo(&image).unwrap();
        assert!(s.can_redo());
        s.remove(&image, 3).unwrap();
        assert!(!s.can_redo());
    }

    #[test]
    fn markers_and_faces_past_the_course_are_not_removed() {
        let (image, mut s) = session();
        let marker = image.faces.iter().position(|f| f[0] == 0xFF).unwrap() as u32;
        assert!(s.remove(&image, marker).is_none());
        assert!(s.remove(&image, 9999).is_none());
        assert!(s.restore(&image, 0).is_none());
        assert!(!s.changed());
    }

    #[test]
    fn a_session_starts_from_the_list_it_is_given() {
        let image = straight(6, 0, 0);
        let mut list = EditList::new(3);
        list.removed.insert(1, 0);
        let mut s = Session::new(list);
        assert!(s.is_removed(1));
        assert!(!s.changed());
        s.restore(&image, 1).unwrap();
        assert!(s.list().is_empty());
        assert!(s.undo(&image).is_some());
        assert!(s.is_removed(1));
    }
}
