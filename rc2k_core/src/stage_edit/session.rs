//! The editor's state apart from the screen: which faces are taken away and which points moved now,
//! and the steps to undo and redo. Face and point numbers are those of the stage's course file as
//! it was loaded; the image the session works on holds the points where the edits put them.

use super::EditError;
use super::edits::{EditList, PointMove};
use super::image::{CourseImage, FaceBytes, Point, is_drawn};

/// One point a step moved: where it was and where it went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PointStep {
    point: u32,
    before: Point,
    after: Point,
}

/// One step the editor took.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Remove(u32),
    Restore(u32),
    /// Some points moved together (a drag, a nudge).
    Move(Vec<PointStep>),
}

impl Step {
    fn inverse(&self) -> Step {
        match self {
            Step::Remove(face) => Step::Restore(*face),
            Step::Restore(face) => Step::Remove(*face),
            Step::Move(points) => Step::Move(
                points
                    .iter()
                    .map(|p| PointStep {
                        point: p.point,
                        before: p.after,
                        after: p.before,
                    })
                    .collect(),
            ),
        }
    }
}

/// What a step did, for the screen to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed {
    /// A face and whether it is taken away now.
    Face { face: u32, removed: bool },
    /// These points are somewhere else now (their places are in the image).
    Points(Vec<u32>),
}

/// Whether a face can be taken away: a drawn face (the markers, objects among them, are shown
/// and described but not taken away in this version).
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
    /// The image it works on must hold the points as that list puts them (`EditList::apply`'s).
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

    /// Whether a point is somewhere other than the stage's file has it.
    pub fn is_moved(&self, point: u32) -> bool {
        self.list.moved.contains_key(&point)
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
    pub fn remove(&mut self, image: &mut CourseImage, face: u32) -> Option<Changed> {
        let bytes = image.faces.get(face as usize)?;
        if !can_remove(bytes) || self.is_removed(face) {
            return None;
        }
        self.redo.clear();
        let step = Step::Remove(face);
        self.undo.push(step.clone());
        Some(self.take(image, &step))
    }

    /// Puts a face back (a new step). `None` where it is not taken away.
    pub fn restore(&mut self, image: &mut CourseImage, face: u32) -> Option<Changed> {
        if !self.is_removed(face) {
            return None;
        }
        self.redo.clear();
        let step = Step::Restore(face);
        self.undo.push(step.clone());
        Some(self.take(image, &step))
    }

    /// Moves points to the places given, together, as one step (a new step). Refused, with nothing
    /// changed: a point that is not in the course, or nothing that moves.
    pub fn move_points(
        &mut self,
        image: &mut CourseImage,
        targets: &[(u32, Point)],
    ) -> Result<Changed, EditError> {
        let mut steps: Vec<PointStep> = Vec::with_capacity(targets.len());
        for &(point, after) in targets {
            let Some(&before) = image.points.get(point as usize) else {
                return Err(EditError::new(format!(
                    "point {point} is not in the course"
                )));
            };
            if before != after && !steps.iter().any(|s| s.point == point) {
                steps.push(PointStep {
                    point,
                    before,
                    after,
                });
            }
        }
        if steps.is_empty() {
            return Err(EditError::new("nothing moves"));
        }
        self.redo.clear();
        let step = Step::Move(steps);
        self.undo.push(step.clone());
        Ok(self.take(image, &step))
    }

    /// Moves points by `delta` (a nudge). Refused as `move_points`, and where a place would pass
    /// the numbers the course can hold.
    pub fn translate(
        &mut self,
        image: &mut CourseImage,
        points: &[u32],
        delta: Point,
    ) -> Result<Changed, EditError> {
        let mut targets = Vec::with_capacity(points.len());
        for &point in points {
            let Some(at) = image.points.get(point as usize) else {
                return Err(EditError::new(format!(
                    "point {point} is not in the course"
                )));
            };
            let (Some(x), Some(y), Some(z)) = (
                at[0].checked_add(delta[0]),
                at[1].checked_add(delta[1]),
                at[2].checked_add(delta[2]),
            ) else {
                return Err(EditError::new(format!(
                    "point {point} would pass the numbers the course can hold"
                )));
            };
            targets.push((point, [x, y, z]));
        }
        self.move_points(image, &targets)
    }

    pub fn undo(&mut self, image: &mut CourseImage) -> Option<Changed> {
        let step = self.undo.pop()?;
        self.redo.push(step.clone());
        Some(self.take(image, &step.inverse()))
    }

    pub fn redo(&mut self, image: &mut CourseImage) -> Option<Changed> {
        let step = self.redo.pop()?;
        self.undo.push(step.clone());
        Some(self.take(image, &step))
    }

    /// Does a step to the list and the image.
    fn take(&mut self, image: &mut CourseImage, step: &Step) -> Changed {
        match step {
            Step::Remove(face) => {
                let kind = image.faces.get(*face as usize).map_or(0, |f| f[0]);
                self.list.removed.insert(*face, kind);
                Changed::Face {
                    face: *face,
                    removed: true,
                }
            }
            Step::Restore(face) => {
                self.list.removed.remove(face);
                Changed::Face {
                    face: *face,
                    removed: false,
                }
            }
            Step::Move(points) => {
                for p in points {
                    // The place the stage's file has it: the list's, or the one it is at now when
                    // the list does not move it yet.
                    let from = self.list.moved.get(&p.point).map_or(p.before, |m| m.from);
                    image.points[p.point as usize] = p.after;
                    if p.after == from {
                        self.list.moved.remove(&p.point);
                    } else {
                        self.list
                            .moved
                            .insert(p.point, PointMove { from, to: p.after });
                    }
                }
                Changed::Points(points.iter().map(|p| p.point).collect())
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
    use super::super::image::UNIT;
    use super::super::image::tests::straight;
    use super::*;

    fn session() -> (CourseImage, Session) {
        (straight(6, 10, 10), Session::new(EditList::new(3)))
    }

    #[test]
    fn remove_undo_and_redo() {
        let (mut image, mut s) = session();
        assert_eq!(
            s.remove(&mut image, 2),
            Some(Changed::Face {
                face: 2,
                removed: true
            })
        );
        assert!(s.is_removed(2));
        assert!(s.remove(&mut image, 2).is_none(), "already away");
        s.remove(&mut image, 4).unwrap();
        assert_eq!(s.list().removed.len(), 2);
        assert_eq!(
            s.undo(&mut image),
            Some(Changed::Face {
                face: 4,
                removed: false
            })
        );
        assert!(!s.is_removed(4));
        assert!(s.redo(&mut image).is_some());
        assert!(s.is_removed(4));
        assert!(s.redo(&mut image).is_none());
        s.restore(&mut image, 2).unwrap();
        assert!(!s.is_removed(2));
        assert!(s.undo(&mut image).is_some());
        assert!(s.is_removed(2));
    }

    #[test]
    fn a_new_step_forgets_what_could_be_redone() {
        let (mut image, mut s) = session();
        s.remove(&mut image, 1).unwrap();
        s.undo(&mut image).unwrap();
        assert!(s.can_redo());
        s.remove(&mut image, 3).unwrap();
        assert!(!s.can_redo());
    }

    #[test]
    fn markers_and_faces_past_the_course_are_not_removed() {
        let (mut image, mut s) = session();
        let marker = image.faces.iter().position(|f| f[0] == 0xFF).unwrap() as u32;
        assert!(s.remove(&mut image, marker).is_none());
        assert!(s.remove(&mut image, 9999).is_none());
        assert!(s.restore(&mut image, 0).is_none());
        assert!(!s.changed());
    }

    #[test]
    fn a_session_starts_from_the_list_it_is_given() {
        let mut image = straight(6, 10, 10);
        let mut list = EditList::new(3);
        list.removed.insert(1, 0);
        let mut s = Session::new(list);
        assert!(s.is_removed(1));
        assert!(!s.changed());
        s.restore(&mut image, 1).unwrap();
        assert!(s.list().is_empty());
        assert!(s.undo(&mut image).is_some());
        assert!(s.is_removed(1));
    }

    #[test]
    fn points_move_undo_and_redo_with_the_image_and_the_list() {
        let (mut image, mut s) = session();
        let vanilla = image.points.clone();
        let (a, b) = (0u32, 1u32);
        let up = [0, 3 * UNIT, 0];
        let changed = s.translate(&mut image, &[a, b], up).unwrap();
        assert_eq!(changed, Changed::Points(vec![a, b]));
        assert_eq!(
            image.points[a as usize][1],
            vanilla[a as usize][1] + 3 * UNIT
        );
        assert!(s.is_moved(a) && s.is_moved(b) && s.changed());
        assert_eq!(s.list().moved[&a].from, vanilla[a as usize]);
        // A second move of the same point keeps the stage's place as its start.
        s.translate(&mut image, &[a], up).unwrap();
        assert_eq!(s.list().moved[&a].from, vanilla[a as usize]);
        assert_eq!(s.list().moved[&a].to[1], vanilla[a as usize][1] + 6 * UNIT);
        // Undo twice: back to the stage's own places and nothing in the list.
        s.undo(&mut image).unwrap();
        assert_eq!(s.list().moved[&a].to[1], vanilla[a as usize][1] + 3 * UNIT);
        s.undo(&mut image).unwrap();
        assert_eq!(image.points, vanilla);
        assert!(s.list().is_empty());
        assert!(!s.is_moved(a));
        s.redo(&mut image).unwrap();
        assert!(s.is_moved(a) && s.is_moved(b));
        // Moving back by hand drops the points from the list.
        s.translate(&mut image, &[a, b], [0, -3 * UNIT, 0]).unwrap();
        assert!(s.list().is_empty());
        assert_eq!(image.points, vanilla);
    }

    #[test]
    fn a_wrong_move_changes_nothing() {
        let (mut image, mut s) = session();
        let before = image.clone();
        assert!(
            s.translate(&mut image, &[0], [0, 0, 0]).is_err(),
            "nothing moves"
        );
        assert!(s.translate(&mut image, &[99_999], [1, 0, 0]).is_err());
        assert!(s.translate(&mut image, &[0], [i32::MAX, 0, 0]).is_err());
        assert!(s.translate(&mut image, &[0], [0, i32::MAX, 0]).is_err());
        assert_eq!(image, before);
        assert!(!s.can_undo() && !s.changed());
    }

    #[test]
    fn a_move_forgets_what_could_be_redone_and_follows_the_list_it_started_from() {
        let (mut image, mut s) = session();
        s.remove(&mut image, 1).unwrap();
        s.undo(&mut image).unwrap();
        assert!(s.can_redo());
        s.translate(&mut image, &[2], [UNIT, 0, 0]).unwrap();
        assert!(!s.can_redo());
        // A session begun from a list that moved a point: the image has it there and the list
        // remembers where the file had it.
        let mut list = EditList::new(3);
        let from = image.points[4];
        let to = [from[0], from[1] + UNIT, from[2]];
        list.moved.insert(4, PointMove { from, to });
        let mut moved_image = image.clone();
        moved_image.points[4] = to;
        let mut s = Session::new(list);
        s.translate(&mut moved_image, &[4], [0, -UNIT, 0]).unwrap();
        assert!(s.list().is_empty());
        assert_eq!(moved_image.points[4], from);
        s.undo(&mut moved_image).unwrap();
        assert_eq!(s.list().moved[&4].from, from);
        assert_eq!(moved_image.points[4], to);
    }
}
