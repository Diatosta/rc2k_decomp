//! The editor's state apart from the screen: which faces are taken away, which points moved, which
//! faces and points added and which faces changed now, and the steps to undo and redo. Face and
//! point numbers are those of the stage's course file as it was loaded, the added ones numbered
//! after them; the image the session works on holds the points where the edits put them, the added
//! faces and points at its end and the faces' looks as changed (the faces taken away stay in it).

use super::EditError;
use super::edits::{
    Base, EditList, LightChange, LookChange, OpacityChange, PointMove, can_remove, removal_key,
};
use super::image::{CourseImage, FaceBytes, Point, dword, is_drawn};
use super::lines::{Line, Made, Owned, face_hash};
use super::look::{AddedFace, Look, is_object, lights_of, put_lights};
use super::object_pose::Pose;
use super::over::{OPAQUE, WAY_BITS, opacity_of, put_opacity};
use super::road_network::PlaceOverride;
use super::{line_tool, wall_attach};
use crate::race::extended_course::{
    ExtraTexture, Extras, OVER_PICTURE, PictureCorners, picture_face,
};
use std::collections::{HashMap, HashSet};

/// One point a step moved: where it was and where it went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PointStep {
    point: u32,
    before: Point,
    after: Point,
}

/// One face's look a step changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LookStep {
    face: u32,
    before: Look,
    after: Look,
}

/// One face's corner lights a step changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LightStep {
    face: u32,
    before: [u8; 4],
    after: [u8; 4],
}

/// One face's second picture's opacity a step changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OpacityStep {
    face: u32,
    before: [u8; 4],
    after: [u8; 4],
}

/// The object slots and skins a step set: each with what the list had (`None` for nothing) and
/// what it has after.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct TableStep {
    slots: Vec<(u8, Option<u32>, Option<u32>)>,
    skins: Vec<(u16, Option<u32>, Option<u32>)>,
    /// Pictures loaded with the stage: (picture, whether it was there, whether it is now).
    pictures: Vec<(u32, bool, bool)>,
    /// Textures of the stage's own put at the end of the list's (or taken off it again): each with
    /// whether it was there and whether it is now.
    textures: Vec<(ExtraTexture, bool, bool)>,
}

impl TableStep {
    fn is_empty(&self) -> bool {
        self.slots.is_empty()
            && self.skins.is_empty()
            && self.pictures.is_empty()
            && self.textures.is_empty()
    }

    fn inverse(&self) -> Self {
        Self {
            slots: self.slots.iter().map(|&(k, b, a)| (k, a, b)).collect(),
            skins: self.skins.iter().map(|&(k, b, a)| (k, a, b)).collect(),
            pictures: self.pictures.iter().map(|&(p, b, a)| (p, a, b)).collect(),
            textures: self
                .textures
                .iter()
                .map(|(t, b, a)| (t.clone(), *a, *b))
                .collect(),
        }
    }
}

/// One step the editor took.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// Object slots and skins of the stage's tables set.
    Tables(TableStep),
    Remove(u32),
    Restore(u32),
    /// Some points moved together (a drag, a nudge).
    Move(Vec<PointStep>),
    /// Points and faces added at the end of the lists.
    Append {
        points: Vec<Point>,
        faces: Vec<FaceBytes>,
    },
    /// The last of each taken off again (what an `Append` undone does).
    Truncate {
        points: Vec<Point>,
        faces: Vec<FaceBytes>,
    },
    /// An added face deleted (its number, and the faces after it number one lower).
    DeleteAdded {
        face: u32,
        bytes: FaceBytes,
    },
    /// An added face put back at its number.
    InsertAdded {
        face: u32,
        bytes: FaceBytes,
    },
    /// Some faces' looks changed together.
    Looks(Vec<LookStep>),
    /// Some faces' corner lights changed together.
    Lights(Vec<LightStep>),
    /// Some faces' second pictures' opacities changed together.
    Opacities(Vec<OpacityStep>),
    /// Steps done together, in order (undone together, last first).
    Group(Vec<Step>),
    /// Added faces deleted together (their numbers, ascending, with their records).
    RemoveMany(Vec<(u32, FaceBytes)>),
    /// Added faces put back at their numbers (ascending).
    InsertMany(Vec<(u32, FaceBytes)>),
    /// The stage's lines changed: what they were and what they are.
    Lines {
        before: Vec<Line>,
        after: Vec<Line>,
    },
    /// Faces' own picture corners given or taken off: each face with what it had and what it has
    /// (`None`: none of its own).
    Pictures(Vec<(u32, Option<PictureCorners>, Option<PictureCorners>)>),
    /// The places' overrides changed: what they were and what they are.
    Junctions {
        before: Vec<PlaceOverride>,
        after: Vec<PlaceOverride>,
    },
}

impl Step {
    /// About the bytes the step holds: its record and the items of its lists by their size.
    fn bytes(&self) -> usize {
        use std::mem::size_of_val;
        let inner = match self {
            Step::Tables(t) => {
                size_of_val(t.slots.as_slice())
                    + size_of_val(t.skins.as_slice())
                    + size_of_val(t.pictures.as_slice())
                    + t.textures
                        .iter()
                        .map(|(t, _, _)| size_of_val(t) + t.record.as_ref().map_or(0, |r| r.len()))
                        .sum::<usize>()
            }
            Step::Remove(_)
            | Step::Restore(_)
            | Step::DeleteAdded { .. }
            | Step::InsertAdded { .. } => 0,
            Step::Move(points) => size_of_val(points.as_slice()),
            Step::Append { points, faces } | Step::Truncate { points, faces } => {
                size_of_val(points.as_slice()) + size_of_val(faces.as_slice())
            }
            Step::Looks(looks) => size_of_val(looks.as_slice()),
            Step::Lights(lights) => size_of_val(lights.as_slice()),
            Step::Opacities(opacities) => size_of_val(opacities.as_slice()),
            Step::Group(steps) => steps.iter().map(Step::bytes).sum(),
            Step::RemoveMany(faces) | Step::InsertMany(faces) => size_of_val(faces.as_slice()),
            Step::Lines { before, after } => before.iter().chain(after).map(Line::bytes).sum(),
            Step::Pictures(pictures) => size_of_val(pictures.as_slice()),
            Step::Junctions { before, after } => {
                size_of_val(before.as_slice()) + size_of_val(after.as_slice())
            }
        };
        std::mem::size_of::<Step>() + inner
    }

    fn inverse(&self) -> Step {
        match self {
            Step::Tables(tables) => Step::Tables(tables.inverse()),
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
            Step::Append { points, faces } => Step::Truncate {
                points: points.clone(),
                faces: faces.clone(),
            },
            Step::Truncate { points, faces } => Step::Append {
                points: points.clone(),
                faces: faces.clone(),
            },
            Step::Pictures(faces) => Step::Pictures(
                faces
                    .iter()
                    .map(|&(face, before, after)| (face, after, before))
                    .collect(),
            ),
            Step::DeleteAdded { face, bytes } => Step::InsertAdded {
                face: *face,
                bytes: *bytes,
            },
            Step::InsertAdded { face, bytes } => Step::DeleteAdded {
                face: *face,
                bytes: *bytes,
            },
            Step::Looks(faces) => Step::Looks(
                faces
                    .iter()
                    .map(|l| LookStep {
                        face: l.face,
                        before: l.after,
                        after: l.before,
                    })
                    .collect(),
            ),
            Step::Lights(faces) => Step::Lights(
                faces
                    .iter()
                    .map(|l| LightStep {
                        face: l.face,
                        before: l.after,
                        after: l.before,
                    })
                    .collect(),
            ),
            Step::Opacities(faces) => Step::Opacities(
                faces
                    .iter()
                    .map(|l| OpacityStep {
                        face: l.face,
                        before: l.after,
                        after: l.before,
                    })
                    .collect(),
            ),
            Step::Group(steps) => Step::Group(steps.iter().rev().map(Step::inverse).collect()),
            Step::RemoveMany(faces) => Step::InsertMany(faces.clone()),
            Step::InsertMany(faces) => Step::RemoveMany(faces.clone()),
            Step::Lines { before, after } => Step::Lines {
                before: after.clone(),
                after: before.clone(),
            },
            Step::Junctions { before, after } => Step::Junctions {
                before: after.clone(),
                after: before.clone(),
            },
        }
    }
}

/// What a step did, for the screen to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed {
    /// A face and whether it is taken away now.
    Face { face: u32, removed: bool },
    /// Several faces and whether they are taken away now (one step).
    Faces { faces: Vec<u32>, removed: bool },
    /// These points are somewhere else now (their places are in the image).
    Points(Vec<u32>),
    /// Faces and points were added or taken off the end, or an added face deleted: the numbers
    /// of the added faces may have changed, so the scene is made again.
    Structure,
    /// As `Structure`, and these points are somewhere else now (a merge that took faces away).
    Reshaped(Vec<u32>),
    /// Points are somewhere else now and faces are taken away or put back (a merge that took faces
    /// away): no face changed its number, so what was picked is still there.
    Settled(Vec<u32>),
    /// These faces look different now (their records are in the image).
    Looks(Vec<u32>),
    /// The lines (their points and settings) changed; no face did.
    Lines,
    /// These faces look different now and the textures of the stage's own changed (a face names
    /// one, or no longer does): the scene is made again to have them, the faces keep their numbers.
    Textures(Vec<u32>),
}

/// What building a line did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub changed: Changed,
    /// How many faces the line made, and how many of its earlier ones it replaced.
    pub made: usize,
    pub replaced: usize,
    /// The faces edited by hand that were kept (they stay the line's, flagged).
    pub kept: Vec<u32>,
}

/// The ground a line gives back (`Session::ground_back`).
#[derive(Debug, Default)]
struct GroundBack {
    /// The faces of the course put back.
    restored: Vec<u32>,
    /// The pieces that stay, for the faces that stay away because a piece of them was edited by
    /// hand.
    pieces_kept: Vec<u32>,
}

/// Refuses a face that is not a drawn face of corners at different points that are there (among
/// `total` points), or an object at a point that is there.
fn validate_added(total: usize, faces: &[AddedFace]) -> Result<(), EditError> {
    for face in faces {
        let corners = face.corners();
        let named = &face.points[..corners];
        let object = face
            .marker
            .as_ref()
            .is_some_and(|record| is_object(record) && dword(record, 4) == face.points[0]);
        let kind_fits = if face.marker.is_some() {
            object
        } else {
            face.look.kind < 0x10
        };
        if !kind_fits
            || named.iter().any(|&p| p as usize >= total)
            || (corners > 1
                && (named[0] == named[1] || named[0] == named[2] || named[1] == named[2]))
        {
            return Err(EditError::new(
                "a new face must be a drawn face of corners at different points that are there, or an object at a point that is there",
            ));
        }
    }
    Ok(())
}

/// What a look given to faces changes (`Session::give_look`), face by face; a face may be in some
/// of the lists only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GivenLook {
    /// Faces with the looks they are to have.
    pub looks: Vec<(u32, Look)>,
    /// Faces with their four corner lights.
    pub lights: Vec<(u32, [u8; 4])>,
    /// Faces with the opacity of the picture over their own at their four corners.
    pub opacities: Vec<(u32, [u8; 4])>,
    /// Faces' own picture corners by their key (a face's number, with `OVER_PICTURE` for those of
    /// the picture over it): the corners they are to have, none for none.
    pub pictures: Vec<(u32, Option<PictureCorners>)>,
}

/// The editing of one stage.
#[derive(Clone, Debug)]
pub struct Session {
    list: EditList,
    base: Base,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// How many steps were done when the edits were last saved (or the session began); `None`
    /// once those steps cannot be come back to (some were undone and a new step made instead).
    saved_at: Option<usize>,
    /// While a save is being written (`save_begun`): what `saved_at` was before it, which a save
    /// that fails gives back.
    saved_before: Option<Option<usize>>,
    /// How the last step done, undone or done again numbered the faces anew, in order.
    renumbered: Vec<Renumber>,
    /// While several steps are made as one (`as_one`): how the steps before the last one numbered
    /// the faces anew.
    numbered_together: Option<Vec<Renumber>>,
}

/// One change of the faces' numbers a step makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Renumber {
    /// The face at this number deleted: those after it number one lower.
    Delete(u32),
    /// A face put at this number: it and those after it number one higher.
    Insert(u32),
    /// The faces from this number on taken off the end.
    Cut(u32),
}

/// The faces' own picture corners after a change of the faces' numbers.
fn renumber_pictures(
    pictures: &mut std::collections::BTreeMap<u32, PictureCorners>,
    change: Renumber,
) {
    if pictures.is_empty() {
        return;
    }
    *pictures = std::mem::take(pictures)
        .into_iter()
        .filter_map(|(key, corners)| {
            let face = change.of(picture_face(key))?;
            Some((face | (key & OVER_PICTURE), corners))
        })
        .collect();
}

impl Renumber {
    /// The number face `face` has after the change (`None`: it is gone).
    fn of(self, face: u32) -> Option<u32> {
        match self {
            Renumber::Delete(at) if face == at => None,
            Renumber::Delete(at) if face > at => Some(face - 1),
            Renumber::Insert(at) if face >= at => Some(face + 1),
            Renumber::Cut(from) if face >= from => None,
            _ => Some(face),
        }
    }
}

impl Session {
    /// A session over a stage whose own course file has `base` faces and points, that starts from the
    /// edits it already has (the mod folder's list). The image it works on must hold the stage as that
    /// list makes it (`EditList::apply_keeping_removed`'s).
    pub fn new(mut list: EditList, base: Base) -> Self {
        list.base = Some(base);
        Self {
            list,
            base,
            undo: Vec::new(),
            redo: Vec::new(),
            saved_at: Some(0),
            saved_before: None,
            renumbered: Vec::new(),
            numbered_together: None,
        }
    }

    /// The number a face had before the last step done, undone or done again has after it; `None`
    /// for a face the step deleted (an added face) or took off the end. A face the step took away
    /// keeps its number.
    pub fn follow_face(&self, face: u32) -> Option<u32> {
        self.renumbered
            .iter()
            .try_fold(face, |face, change| change.of(face))
    }

    /// The edits as they stand.
    pub fn list(&self) -> &EditList {
        &self.list
    }

    /// The stage's own file's counts.
    pub fn base(&self) -> Base {
        self.base
    }

    pub fn is_removed(&self, face: u32) -> bool {
        self.list.removed.contains_key(&face)
    }

    /// Whether a point is somewhere other than the stage's file has it.
    #[cfg(test)]
    pub fn is_moved(&self, point: u32) -> bool {
        self.list.moved.contains_key(&point)
    }

    /// Whether a face is one the edits added.
    pub fn is_added_face(&self, face: u32) -> bool {
        face >= self.base.faces
    }

    /// About the bytes the session holds: its edit list and its steps to undo and redo.
    pub fn bytes(&self) -> usize {
        self.list.bytes()
            + self
                .undo
                .iter()
                .chain(&self.redo)
                .map(Step::bytes)
                .sum::<usize>()
    }

    /// The edits as they stand become where the session starts: no step is left to undo or redo
    /// (the steps that built the other lines again after a road line's Apply are part of it).
    pub fn begin_here(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.saved_at = Some(0);
        self.saved_before = None;
        self.renumbered.clear();
    }

    /// How many steps can be undone (a step made raises it, an undo lowers it).
    pub fn steps(&self) -> usize {
        self.undo.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Whether the edits differ from the last save (or the start): undoing back to it is not a
    /// change, and a new step made after undoing past it is one however many steps there are.
    pub fn changed(&self) -> bool {
        self.saved_at != Some(self.undo.len())
    }

    fn push(&mut self, image: &mut CourseImage, step: Step) -> Changed {
        // The saved steps undone are forgotten with what could be redone: the save is out of reach.
        let steps = self.undo.len();
        self.saved_at = self.saved_at.filter(|&saved| saved <= steps);
        self.saved_before = self
            .saved_before
            .map(|before| before.filter(|&saved| saved <= steps));
        self.redo.clear();
        self.undo.push(step.clone());
        if let Some(together) = &mut self.numbered_together {
            together.append(&mut self.renumbered);
        }
        self.renumbered.clear();
        self.take(image, &step)
    }

    /// Takes a face away (a new step: what could be redone is forgotten); an added face is deleted.
    /// `None` where it is not a face that can be taken away (drawn or an object), or is away already.
    pub fn remove(&mut self, image: &mut CourseImage, face: u32) -> Option<Changed> {
        let bytes = *image.faces.get(face as usize)?;
        if !can_remove(&bytes) || self.is_removed(face) {
            return None;
        }
        let step = if self.is_added_face(face) {
            let delete = Step::DeleteAdded { face, bytes };
            // Its picture corners go first, so that undoing puts them back with it.
            let held: Vec<(u32, Option<PictureCorners>, Option<PictureCorners>)> =
                [face, face | OVER_PICTURE]
                    .into_iter()
                    .filter_map(|key| Some((key, Some(*image.pictures.get(&key)?), None)))
                    .collect();
            let picture = (!held.is_empty()).then_some(Step::Pictures(held));
            let lines = self.lines_after_deleting(&[face]);
            if picture.is_none() && lines.is_none() {
                delete
            } else {
                Step::Group(picture.into_iter().chain([delete]).chain(lines).collect())
            }
        } else {
            Step::Remove(face)
        };
        Some(self.push(image, step))
    }

    /// The step that numbers the lines' faces anew after the added faces `deleted` (ascending)
    /// are deleted, if any line owns a face after the first of them.
    fn lines_after_deleting(&self, deleted: &[u32]) -> Option<Step> {
        let first = *deleted.first()?;
        let owns = |l: &Line| l.owned.iter().any(|o| o.face >= first);
        self.list.lines.iter().any(owns).then(|| Step::Lines {
            before: self.list.lines.clone(),
            after: self
                .list
                .lines
                .iter()
                .map(|l| l.after_deleting(deleted))
                .collect(),
        })
    }

    /// Puts a face back (a new step). `None` where it is not taken away.
    pub fn restore(&mut self, image: &mut CourseImage, face: u32) -> Option<Changed> {
        if !self.is_removed(face) {
            return None;
        }
        Some(self.push(image, Step::Restore(face)))
    }

    /// Takes faces away (`away`) or puts them back, together, as one step. The ones that cannot
    /// change (not drawn or an object, or in that state already) are left out; `None` where none
    /// can. An added face is deleted, which makes the scene's structure change.
    pub fn set_removed(
        &mut self,
        image: &mut CourseImage,
        faces: &[u32],
        away: bool,
    ) -> Option<Changed> {
        let (mut steps, mut done, structure) = self.removal_steps(image, faces, away);
        match steps.len() {
            0 => None,
            1 if !structure => {
                let step = steps.remove(0);
                Some(self.push(image, step))
            }
            _ => {
                self.push(image, Step::Group(steps));
                done.reverse();
                Some(if structure {
                    Changed::Structure
                } else {
                    Changed::Faces {
                        faces: done,
                        removed: away,
                    }
                })
            }
        }
    }

    /// The steps that take `faces` away (`away`) or put them back, the faces they change (highest
    /// first) and whether one deletes an added face.
    fn removal_steps(
        &self,
        image: &CourseImage,
        faces: &[u32],
        away: bool,
    ) -> (Vec<Step>, Vec<u32>, bool) {
        // Highest first: deleting an added face renumbers the faces after it only.
        let mut wanted: Vec<u32> = faces.to_vec();
        wanted.sort_unstable_by(|a, b| b.cmp(a));
        wanted.dedup();
        let mut steps = Vec::new();
        let mut done = Vec::new();
        let mut structure = false;
        for face in wanted {
            let Some(&bytes) = image.faces.get(face as usize) else {
                continue;
            };
            if away {
                if !can_remove(&bytes) || self.is_removed(face) {
                    continue;
                }
                if self.is_added_face(face) {
                    structure = true;
                    steps.push(Step::DeleteAdded { face, bytes });
                } else {
                    steps.push(Step::Remove(face));
                }
            } else {
                if !self.is_removed(face) {
                    continue;
                }
                steps.push(Step::Restore(face));
            }
            done.push(face);
        }
        let mut deleted: Vec<u32> = steps
            .iter()
            .filter_map(|s| match s {
                Step::DeleteAdded { face, .. } => Some(*face),
                _ => None,
            })
            .collect();
        deleted.sort_unstable();
        if let Some(lines) = self.lines_after_deleting(&deleted) {
            steps.push(lines);
        }
        // The picture corners of the added faces deleted are taken off first, so that undoing
        // puts them back with the faces.
        let pictures: Vec<(u32, Option<PictureCorners>, Option<PictureCorners>)> = deleted
            .iter()
            .flat_map(|&face| [face, face | OVER_PICTURE])
            .filter_map(|key| Some((key, Some(*image.pictures.get(&key)?), None)))
            .collect();
        if !pictures.is_empty() {
            steps.insert(0, Step::Pictures(pictures));
            structure = true;
        }
        (steps, done, structure)
    }

    /// Moves points to the places given, together, as one step (a new step). Refused, with nothing
    /// changed: a point that is not in the course, or nothing that moves.
    pub fn move_points(
        &mut self,
        image: &mut CourseImage,
        targets: &[(u32, Point)],
    ) -> Result<Changed, EditError> {
        let step = Self::move_step(image, targets)?;
        Ok(self.push(image, step))
    }

    /// Moves points to the places given and takes `faces` away (those that can be), together, as
    /// one step: a merge that leaves faces with no area. Refused as `move_points`.
    pub fn move_points_removing(
        &mut self,
        image: &mut CourseImage,
        targets: &[(u32, Point)],
        faces: &[u32],
    ) -> Result<Changed, EditError> {
        let mut steps = vec![Self::move_step(image, targets)?];
        steps.extend(self.removal_steps(image, faces, true).0);
        if steps.len() == 1 {
            let step = steps.remove(0);
            return Ok(self.push(image, step));
        }
        Ok(self.push(image, Step::Group(steps)))
    }

    /// The step that moves points to the places given.
    fn move_step(image: &CourseImage, targets: &[(u32, Point)]) -> Result<Step, EditError> {
        let mut steps: Vec<PointStep> = Vec::with_capacity(targets.len());
        let mut seen = HashSet::new();
        for &(point, after) in targets {
            let Some(&before) = image.points.get(point as usize) else {
                return Err(EditError::new(format!(
                    "point {point} is not in the course"
                )));
            };
            if before != after && seen.insert(point) {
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
        Ok(Step::Move(steps))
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

    /// Adds points and faces at the end of the course (one step). The faces' corners name points as
    /// the course will number them: the existing ones, or the new ones from `image.points.len()` on.
    /// Refused, with nothing changed: nothing to add, a face that is not a drawn one, a corner at a
    /// point that is not there, two corners of a face at one point.
    pub fn add(
        &mut self,
        image: &mut CourseImage,
        points: &[Point],
        faces: &[AddedFace],
    ) -> Result<Changed, EditError> {
        self.add_with_looks(image, points, faces, &[])
    }

    /// As `add`, with the looks of some of the course's faces changed in the same step (the ground
    /// made solid beside a wall): `looks` gives each face its new look. Refused as `add`, and for a
    /// face that is not a drawn face of the course.
    pub fn add_with_looks(
        &mut self,
        image: &mut CourseImage,
        points: &[Point],
        faces: &[AddedFace],
        looks: &[(u32, Look)],
    ) -> Result<Changed, EditError> {
        self.add_with_tables(image, points, faces, looks, &Extras::default())
    }

    /// Adds an object (its point and its record) in one step with the object slots and skins of
    /// `tables` it needs set in the stage's tables (`Extras::object_slots` and `skins`; those the
    /// list has already as they are change nothing). Refused as `add` does, and for a slot or a
    /// skin the game has no place for.
    pub fn add_object(
        &mut self,
        image: &mut CourseImage,
        point: Point,
        face: &AddedFace,
        tables: &Extras,
    ) -> Result<Changed, EditError> {
        self.add_with_tables(image, &[point], std::slice::from_ref(face), &[], tables)
    }

    /// What setting `tables` in the stage's tables changes.
    fn table_step(&self, tables: &Extras) -> TableStep {
        TableStep {
            slots: tables
                .object_slots
                .iter()
                .map(|&(slot, kind)| (slot, self.list.object_slots.get(&slot).copied(), Some(kind)))
                .filter(|(_, before, after)| before != after)
                .collect(),
            skins: tables
                .skins
                .iter()
                .map(|&(kind, picture)| {
                    (
                        kind,
                        self.list.object_skins.get(&kind).copied(),
                        Some(picture),
                    )
                })
                .filter(|(_, before, after)| before != after)
                .collect(),
            pictures: tables
                .pictures
                .iter()
                .filter(|p| !self.list.object_pictures.contains(p))
                .map(|&p| (p, false, true))
                .collect(),
            textures: tables
                .textures
                .iter()
                .filter(|t| !self.list.textures.contains(t))
                .map(|t| (t.clone(), false, true))
                .collect(),
        }
    }

    fn add_with_tables(
        &mut self,
        image: &mut CourseImage,
        points: &[Point],
        faces: &[AddedFace],
        looks: &[(u32, Look)],
        tables: &Extras,
    ) -> Result<Changed, EditError> {
        if let Some(why) = tables.problem() {
            return Err(EditError::new(format!("the object's tables: {why}")));
        }
        if points.is_empty() && faces.is_empty() {
            return Err(EditError::new("nothing to add"));
        }
        let total = image.points.len() + points.len();
        validate_added(total, faces)?;
        let mut steps = vec![Step::Append {
            points: points.to_vec(),
            faces: faces.iter().map(AddedFace::to_bytes).collect(),
        }];
        let set = self.table_step(tables);
        if !set.is_empty() {
            steps.push(Step::Tables(set));
        }
        let mut changes = Vec::new();
        let mut seen = HashSet::new();
        for &(face, after) in looks {
            let bytes = image
                .faces
                .get(face as usize)
                .filter(|f| is_drawn(f))
                .ok_or_else(|| {
                    EditError::new(format!("face {face} is not a drawn face of the course"))
                })?;
            let before = Look::of(bytes);
            if before != after && seen.insert(face) {
                changes.push(LookStep {
                    face,
                    before,
                    after,
                });
            }
        }
        if !changes.is_empty() {
            steps.push(Step::Looks(changes));
        }
        Ok(self.push(image, Step::Group(steps)))
    }

    /// Faces laid again as others, one step (the knife's cut): the faces `away` are taken away (an
    /// added one deleted), and `points` and `faces` added at the end, each face with its own picture
    /// corners where it carries them. The faces added are the last of the image after it. Refused,
    /// with nothing changed: nothing to add, a face added that names a point that is not there.
    pub fn replace_faces(
        &mut self,
        image: &mut CourseImage,
        away: &[u32],
        points: &[Point],
        faces: &[AddedFace],
    ) -> Result<Changed, EditError> {
        if faces.is_empty() {
            return Err(EditError::new("nothing to add"));
        }
        validate_added(image.points.len() + points.len(), faces)?;
        let (mut steps, _, _) = self.removal_steps(image, away, true);
        let deleted = steps
            .iter()
            .map(|s| match s {
                Step::DeleteAdded { .. } => 1,
                _ => 0,
            })
            .sum::<usize>();
        let first = image.faces.len() - deleted;
        steps.push(Step::Append {
            points: points.to_vec(),
            faces: faces.iter().map(AddedFace::to_bytes).collect(),
        });
        let pictures: Vec<(u32, Option<PictureCorners>, Option<PictureCorners>)> = faces
            .iter()
            .enumerate()
            .flat_map(|(n, f)| {
                let key = (first + n) as u32;
                [
                    f.picture.map(|c| (key, None, Some(c))),
                    f.over_picture.map(|c| (key | OVER_PICTURE, None, Some(c))),
                ]
            })
            .flatten()
            .collect();
        if !pictures.is_empty() {
            steps.push(Step::Pictures(pictures));
        }
        self.push(image, Step::Group(steps));
        Ok(Changed::Structure)
    }

    /// Turns objects, each to the yaw given (a turn is 256), together, as one step: as
    /// `stand_objects` with the rest of each one's pose as it is.
    pub fn turn_objects(
        &mut self,
        image: &mut CourseImage,
        turns: &[(u32, u8)],
    ) -> Result<Changed, EditError> {
        let poses: Vec<(u32, Pose)> = turns
            .iter()
            .filter_map(|&(face, yaw)| {
                let bytes = image.faces.get(face as usize)?;
                Some((
                    face,
                    Pose {
                        yaw,
                        ..Pose::of(bytes)
                    },
                ))
            })
            .collect();
        self.stand_objects(image, &poses)
            .map_err(|_| EditError::new("no object to turn (or they face that way)"))
    }

    /// Stands objects in the poses given (turn, lean, size), together, as one step: a stage's own
    /// object is taken away and an object of the same record so posed put in its place at the end
    /// of the course (the list has no pose of its own: it holds the usual entries), an added one
    /// is replaced the same way. What is not an object, is taken away or stands so already is
    /// left out. The objects are the last faces of the image after it. Refused, with nothing
    /// changed, where none changes.
    pub fn stand_objects(
        &mut self,
        image: &mut CourseImage,
        poses: &[(u32, Pose)],
    ) -> Result<Changed, EditError> {
        // Highest first: deleting an added face renumbers the faces after it only.
        let mut wanted: Vec<(u32, Pose)> = poses.to_vec();
        wanted.sort_by_key(|t| std::cmp::Reverse(t.0));
        wanted.dedup_by_key(|t| t.0);
        let mut steps = Vec::new();
        let mut posed = Vec::new();
        for (face, pose) in wanted {
            let Some(&bytes) = image.faces.get(face as usize) else {
                continue;
            };
            let after = pose.put(&bytes);
            if !is_object(&bytes) || self.is_removed(face) || after == bytes {
                continue;
            }
            steps.push(if self.is_added_face(face) {
                Step::DeleteAdded { face, bytes }
            } else {
                Step::Remove(face)
            });
            posed.push(after);
        }
        if posed.is_empty() {
            return Err(EditError::new("no object to change (or they stand so)"));
        }
        posed.reverse();
        steps.push(Step::Append {
            points: Vec::new(),
            faces: posed,
        });
        Ok(self.push(image, Step::Group(steps)))
    }

    /// The steps `change` makes of the looks of `faces`; refused, with the reason, when a face is not
    /// a drawn face that is there or a look is out of range (no steps: nothing changes).
    fn look_steps(
        &self,
        image: &CourseImage,
        faces: &[u32],
        change: impl Fn(u32, &FaceBytes, Look) -> Result<Look, EditError>,
    ) -> Result<Vec<LookStep>, EditError> {
        let mut steps = Vec::new();
        let mut seen = HashSet::new();
        for &face in faces {
            let Some(bytes) = image.faces.get(face as usize) else {
                return Err(EditError::new(format!("face {face} is not in the course")));
            };
            if !is_drawn(bytes) || self.is_removed(face) {
                return Err(EditError::new(format!(
                    "face {face} is not a drawn face that is there"
                )));
            }
            let before = Look::of(bytes);
            let after = change(face, bytes, before)?;
            if after.kind >= 0x10 {
                return Err(EditError::new("a drawn face's type byte stays below 0x10"));
            }
            if before != after && seen.insert(face) {
                steps.push(LookStep {
                    face,
                    before,
                    after,
                });
            }
        }
        Ok(steps)
    }

    /// The steps that give faces the lights listed; refused, with the reason, when a face is not a
    /// drawn face that is there (no steps: nothing changes).
    fn light_steps(
        &self,
        image: &CourseImage,
        lights: &[(u32, [u8; 4])],
    ) -> Result<Vec<LightStep>, EditError> {
        let mut steps: Vec<LightStep> = Vec::new();
        let mut seen = HashSet::new();
        for &(face, after) in lights {
            let Some(bytes) = image.faces.get(face as usize) else {
                return Err(EditError::new(format!("face {face} is not in the course")));
            };
            if !is_drawn(bytes) || self.is_removed(face) {
                return Err(EditError::new(format!(
                    "face {face} is not a drawn face that is there"
                )));
            }
            let before = lights_of(bytes);
            if before != after && seen.insert(face) {
                steps.push(LightStep {
                    face,
                    before,
                    after,
                });
            }
        }
        Ok(steps)
    }

    /// Changes faces' looks together (one step), each by `change` of its present look. Refused,
    /// with nothing changed: a face that is not a drawn face of the course or is taken away, or
    /// nothing that changes.
    pub fn change_looks(
        &mut self,
        image: &mut CourseImage,
        faces: &[u32],
        change: impl Fn(Look) -> Look,
    ) -> Result<Changed, EditError> {
        self.change_looks_each(image, faces, |_, _, look| Ok(change(look)))
    }

    /// `change_looks` where the change may depend on the face (its number and bytes) and may
    /// refuse (the reason then refuses the whole step, nothing changed).
    pub fn change_looks_each(
        &mut self,
        image: &mut CourseImage,
        faces: &[u32],
        change: impl Fn(u32, &FaceBytes, Look) -> Result<Look, EditError>,
    ) -> Result<Changed, EditError> {
        self.change_looks_adding(image, faces, &[], change)
    }

    /// `change_looks_each` in the same step as the textures of the stage's own `textures` put in the
    /// list (those it has already change nothing): the looks may name them (numbered from 256 after
    /// the list's own).
    pub fn change_looks_adding(
        &mut self,
        image: &mut CourseImage,
        faces: &[u32],
        textures: &[ExtraTexture],
        change: impl Fn(u32, &FaceBytes, Look) -> Result<Look, EditError>,
    ) -> Result<Changed, EditError> {
        let steps = self.look_steps(image, faces, change)?;
        if steps.is_empty() {
            return Err(EditError::new("nothing changes"));
        }
        let set = self.table_step(&Extras {
            textures: textures.to_vec(),
            ..Extras::default()
        });
        if set.is_empty() {
            return Ok(self.push(image, Step::Looks(steps)));
        }
        Ok(self.push(
            image,
            Step::Group(vec![Step::Tables(set), Step::Looks(steps)]),
        ))
    }

    /// Gives faces a look in one step (the eyedropper's gift): the looks, corner lights, opacities
    /// of the pictures over and own picture corners `given` lists (any may be empty, not all
    /// unchanged). Refused, with nothing changed, as `change_looks`, `set_lights` and
    /// `set_opacities` are, or when nothing changes.
    pub fn give_look(
        &mut self,
        image: &mut CourseImage,
        given: &GivenLook,
    ) -> Result<Changed, EditError> {
        let faces: Vec<u32> = given.looks.iter().map(|&(f, _)| f).collect();
        let wanted: HashMap<u32, Look> = given.looks.iter().copied().collect();
        let look_steps = self.look_steps(image, &faces, |face, _, _| Ok(wanted[&face]))?;
        let light_steps = self.light_steps(image, &given.lights)?;
        let opacity_steps = self.opacity_steps(image, &given.opacities)?;
        let keyed: Vec<u32> = given
            .pictures
            .iter()
            .map(|&(key, _)| key & !OVER_PICTURE)
            .collect();
        self.drawn_faces(image, &keyed)?;
        let mut seen = HashSet::new();
        let pictures: Vec<(u32, Option<PictureCorners>, Option<PictureCorners>)> = given
            .pictures
            .iter()
            .filter_map(|&(key, after)| {
                let before = image.pictures.get(&key).copied();
                (before != after && seen.insert(key)).then_some((key, before, after))
            })
            .collect();
        let mut steps = Vec::new();
        if !look_steps.is_empty() {
            steps.push(Step::Looks(look_steps));
        }
        if !pictures.is_empty() {
            steps.push(Step::Pictures(pictures));
        }
        if !light_steps.is_empty() {
            steps.push(Step::Lights(light_steps));
        }
        if !opacity_steps.is_empty() {
            steps.push(Step::Opacities(opacity_steps));
        }
        match steps.len() {
            0 => Err(EditError::new("nothing changes")),
            1 => Ok(self.push(image, steps.remove(0))),
            _ => Ok(self.push(image, Step::Group(steps))),
        }
    }

    /// Changes faces' looks and the opacities of their second pictures in one step: each face with
    /// the look and the four opacities it is to have. Refused, with nothing changed, as
    /// `set_opacities` is, or when nothing changes.
    pub fn give_looks_and_opacities(
        &mut self,
        image: &mut CourseImage,
        faces: &[(u32, Look, [u8; 4])],
    ) -> Result<Changed, EditError> {
        let numbers: Vec<u32> = faces.iter().map(|&(f, _, _)| f).collect();
        let wanted: HashMap<u32, Look> = faces.iter().map(|&(f, look, _)| (f, look)).collect();
        let look_steps = self.look_steps(image, &numbers, |face, _, _| Ok(wanted[&face]))?;
        let opacities: Vec<(u32, [u8; 4])> = faces.iter().map(|&(f, _, o)| (f, o)).collect();
        let opacity_steps = self.opacity_steps(image, &opacities)?;
        let mut steps = Vec::new();
        if !look_steps.is_empty() {
            steps.push(Step::Looks(look_steps));
        }
        if !opacity_steps.is_empty() {
            steps.push(Step::Opacities(opacity_steps));
        }
        match steps.len() {
            0 => Err(EditError::new("nothing changes")),
            1 => Ok(self.push(image, steps.remove(0))),
            _ => Ok(self.push(image, Step::Group(steps))),
        }
    }

    /// Sets faces' four corner lights together (one step): each face with the lights it is to have.
    /// Refused, with nothing changed: a face that is not a drawn face of the course or is taken
    /// away, or nothing that changes.
    pub fn set_lights(
        &mut self,
        image: &mut CourseImage,
        lights: &[(u32, [u8; 4])],
    ) -> Result<Changed, EditError> {
        let steps = self.light_steps(image, lights)?;
        if steps.is_empty() {
            return Err(EditError::new("nothing changes"));
        }
        Ok(self.push(image, Step::Lights(steps)))
    }

    /// The checked faces of an edit of second pictures: each a drawn face of the course that is
    /// there, once.
    fn drawn_faces(&self, image: &CourseImage, faces: &[u32]) -> Result<Vec<u32>, EditError> {
        let mut checked: Vec<u32> = Vec::new();
        for &face in faces {
            let Some(bytes) = image.faces.get(face as usize) else {
                return Err(EditError::new(format!("face {face} is not in the course")));
            };
            if !is_drawn(bytes) || self.is_removed(face) {
                return Err(EditError::new(format!(
                    "face {face} is not a drawn face that is there"
                )));
            }
            if !checked.contains(&face) {
                checked.push(face);
            }
        }
        Ok(checked)
    }

    /// Sets the opacity of faces' second pictures at their four corners together (one step): each
    /// face with the opacities it is to have. Refused, with nothing changed, as `set_lights`.
    pub fn set_opacities(
        &mut self,
        image: &mut CourseImage,
        opacities: &[(u32, [u8; 4])],
    ) -> Result<Changed, EditError> {
        let steps = self.opacity_steps(image, opacities)?;
        if steps.is_empty() {
            return Err(EditError::new("nothing changes"));
        }
        Ok(self.push(image, Step::Opacities(steps)))
    }

    fn opacity_steps(
        &self,
        image: &CourseImage,
        opacities: &[(u32, [u8; 4])],
    ) -> Result<Vec<OpacityStep>, EditError> {
        let faces: Vec<u32> = opacities.iter().map(|&(f, _)| f).collect();
        self.drawn_faces(image, &faces)?;
        let mut steps: Vec<OpacityStep> = Vec::new();
        let mut seen = HashSet::new();
        for &(face, mut after) in opacities {
            // The fourth corner's byte is the face's flags too: its way bits are not opacity.
            after[3] &= !WAY_BITS;
            let before = opacity_of(&image.faces[face as usize]);
            if before != after && seen.insert(face) {
                steps.push(OpacityStep {
                    face,
                    before,
                    after,
                });
            }
        }
        Ok(steps)
    }

    /// Puts the picture `texture` over `faces`' own, as the face's own is laid: it shows whole
    /// (a face that shows none of a picture over its own now gets full opacity at its corners; one
    /// that shows some keeps it). One step. Refused, with nothing changed, as `change_looks`.
    pub fn set_over(
        &mut self,
        image: &mut CourseImage,
        faces: &[u32],
        texture: u16,
    ) -> Result<Changed, EditError> {
        let faces = self.drawn_faces(image, faces)?;
        let mut looks = Vec::new();
        let mut opacities = Vec::new();
        for &face in &faces {
            let bytes = &image.faces[face as usize];
            let before = Look::of(bytes);
            let after = before.with_second(texture);
            if before != after {
                looks.push(LookStep {
                    face,
                    before,
                    after,
                });
            }
            if opacity_of(bytes) == [0; 4] {
                opacities.push((face, [OPAQUE; 4]));
            }
        }
        let mut steps = Vec::new();
        if !looks.is_empty() {
            steps.push(Step::Looks(looks));
        }
        let opacities = self.opacity_steps(image, &opacities)?;
        if !opacities.is_empty() {
            steps.push(Step::Opacities(opacities));
        }
        if steps.is_empty() {
            return Err(EditError::new("nothing changes"));
        }
        Ok(self.push(image, Step::Group(steps)))
    }

    /// Takes the picture over `faces`' own away (and its opacities). One step. Refused, with
    /// nothing changed, as `set_over`.
    pub fn remove_over(
        &mut self,
        image: &mut CourseImage,
        faces: &[u32],
    ) -> Result<Changed, EditError> {
        let faces = self.drawn_faces(image, faces)?;
        let mut looks = Vec::new();
        let mut opacities = Vec::new();
        for &face in &faces {
            let bytes = &image.faces[face as usize];
            let before = Look::of(bytes);
            let after = before.without_second();
            if before != after {
                looks.push(LookStep {
                    face,
                    before,
                    after,
                });
            }
            opacities.push((face, [0; 4]));
        }
        let mut steps = Vec::new();
        if !looks.is_empty() {
            steps.push(Step::Looks(looks));
        }
        let opacities = self.opacity_steps(image, &opacities)?;
        if !opacities.is_empty() {
            steps.push(Step::Opacities(opacities));
        }
        if steps.is_empty() {
            return Err(EditError::new("nothing changes"));
        }
        Ok(self.push(image, Step::Group(steps)))
    }

    /// The stage's lines.
    pub fn lines(&self) -> &[Line] {
        &self.list.lines
    }

    /// The roads the places where roads meet were told run through them.
    pub fn junctions(&self) -> &[PlaceOverride] {
        &self.list.junctions
    }

    /// Changes which road runs through each place (one step). `None` where nothing changes.
    pub fn set_junctions(
        &mut self,
        image: &mut CourseImage,
        after: Vec<PlaceOverride>,
    ) -> Option<Changed> {
        if after == self.list.junctions {
            return None;
        }
        let before = self.list.junctions.clone();
        Some(self.push(image, Step::Junctions { before, after }))
    }

    /// The overrides a course built from a document had when it was saved, put back with no step of
    /// undo.
    pub fn restore_junctions(&mut self, told: Vec<PlaceOverride>) {
        self.list.junctions = told;
    }

    /// The line of this number.
    pub fn line(&self, id: u32) -> Option<&Line> {
        self.list.lines.iter().find(|l| l.id == id)
    }

    /// Changes the lines (one step): their points and settings. The faces they made stay as they are
    /// until a line is built again. `None` where nothing changes.
    pub fn set_lines(&mut self, image: &mut CourseImage, mut after: Vec<Line>) -> Option<Changed> {
        // A road's first point holds no section of its own: one a change left there is the road's
        // first section.
        for line in &mut after {
            line.settle_first_section();
        }
        // The ends attached to a road go with it in the same step. Where that cannot be done
        // (the reason is `road_attach::resolve`'s, shown by the line's panel and by Apply) the
        // ends stay where they were.
        let mut resolved = after.clone();
        if super::road_attach::resolve(&mut resolved).is_ok() {
            after = resolved;
        }
        if wall_attach::any(&after) {
            wall_attach::follow_gaps(&self.list.lines, &mut after);
            wall_attach::resolve(&mut after, &|l, k| self.laid_place(image, l, k));
        }
        if after == self.list.lines {
            return None;
        }
        let before = self.list.lines.clone();
        Some(self.push(image, Step::Lines { before, after }))
    }

    /// Where point `k` of `line` stands as the line is laid on the ground as it is
    /// (`wall_attach::laid_place`), in millimetres.
    pub fn laid_place(&self, image: &CourseImage, line: &Line, k: usize) -> [i32; 2] {
        // (Which faces the line may cut takes a look at the whole course: only for a line that snaps.)
        if line_tool::snapping(line).is_none() {
            return wall_attach::drawn_place(line, k);
        }
        wall_attach::laid_place(line, k, image, &line_tool::cuttable(image, self, line))
    }

    /// The wall ends attached to another wall's end put where that end stands on the ground as it
    /// is now (one step): the ground under a line that snaps may have changed since the lines did.
    /// `None` where nothing changes.
    pub fn follow_attached(&mut self, image: &mut CourseImage) -> Option<Changed> {
        if !wall_attach::any(&self.list.lines) {
            return None;
        }
        let before = self.list.lines.clone();
        let mut after = before.clone();
        wall_attach::resolve(&mut after, &|l, k| self.laid_place(image, l, k));
        (after != before).then(|| self.push(image, Step::Lines { before, after }))
    }

    /// The steps `make` makes as one step. Where it refuses, what it made is taken back and nothing
    /// is changed.
    pub fn as_one<T, E>(
        &mut self,
        image: &mut CourseImage,
        make: impl FnOnce(&mut Self, &mut CourseImage) -> Result<T, E>,
    ) -> Result<T, E> {
        let (first, redo) = (self.undo.len(), self.redo.clone());
        let saved = (self.saved_at, self.saved_before);
        // (What the step before numbered anew is not this one's.)
        self.renumbered.clear();
        let outer = self.numbered_together.replace(Vec::new());
        let done = make(self, image);
        let numbered = std::mem::replace(&mut self.numbered_together, outer);
        if done.is_err() {
            while self.undo.len() > first {
                if let Some(step) = self.undo.pop() {
                    self.take(image, &step.inverse());
                }
            }
            self.redo = redo;
            (self.saved_at, self.saved_before) = saved;
            self.renumbered.clear();
            return done;
        }
        if self.undo.len() > first + 1 {
            let steps = self.undo.split_off(first);
            self.undo.push(Step::Group(steps));
            // The faces were numbered anew by each step in turn.
            self.renumbered.splice(0..0, numbered.unwrap_or_default());
        }
        done
    }

    /// The lines a course built from a document had when it was saved, put back with no step of
    /// undo (what they made is in the document, not in the lines).
    pub fn restore_lines(&mut self, lines: Vec<Line>) {
        self.list.lines = lines;
    }

    /// Line `id` is noted as built from its present points and settings, with no step of undo: a
    /// course built from a document (a mod's program) holds what a line made in the document, not in
    /// the line.
    pub fn mark_line_built(&mut self, id: u32) {
        if let Some(line) = self.list.lines.iter_mut().find(|l| l.id == id) {
            line.made_for = Some(line.fingerprint());
        }
    }

    /// The faces of a line that were edited by hand since it made them (or were kept so before):
    /// their record is no longer the one it made.
    pub fn edited_by_hand(&self, image: &CourseImage, line: &Line) -> Vec<u32> {
        let at = |n: u32| image.points.get(n as usize).copied();
        line.owned
            .iter()
            .filter(|o| {
                o.kept
                    || image
                        .faces
                        .get(o.face as usize)
                        .is_none_or(|f| face_hash(f, &at) != o.hash)
            })
            .map(|o| o.face)
            .collect()
    }

    /// The ground `line` cut that comes back when the line no longer cuts it (`still_cut` says
    /// which faces it goes on cutting): the faces of the course to put back, and the pieces of the
    /// faces that stay away. A face comes back whole unless a piece of it is among `kept` (edited by
    /// hand): then the face stays away and all its pieces stay, so that the hand work is not lost
    /// and the ground has no hole. A line read from a file that does not name its pieces gives each
    /// face back, and its pieces edited by hand stay over it.
    fn ground_back(
        &self,
        image: &CourseImage,
        line: &Line,
        kept: &[u32],
        still_cut: &dyn Fn(u32) -> bool,
    ) -> GroundBack {
        let mut back = GroundBack::default();
        for &face in &line.replaced {
            if still_cut(face) || !self.is_removed(face) {
                continue;
            }
            let pieces: Vec<u32> = line
                .owned
                .iter()
                .filter(|o| o.of == Some(face) && (o.face as usize) < image.faces.len())
                .map(|o| o.face)
                .collect();
            if pieces.iter().any(|p| kept.contains(p)) {
                back.pieces_kept.extend(pieces);
            } else {
                back.restored.push(face);
            }
        }
        back
    }

    /// Builds line `id` again from what `made` is (one step): the faces it made before are
    /// replaced by the new ones, except those edited by hand, which stay (flagged) and are named in
    /// the answer. The stage's tables get what `tables` sets. Refused, with nothing changed: a line
    /// that is not there, a course that would have more faces than the game has room for, new faces
    /// that are not valid.
    pub fn apply_line(
        &mut self,
        image: &mut CourseImage,
        id: u32,
        made: &Made,
        tables: &Extras,
    ) -> Result<Applied, EditError> {
        let line = self
            .line(id)
            .ok_or_else(|| EditError::new(format!("line {id} is not there")))?
            .clone();
        let mut kept = self.edited_by_hand(image, &line);
        // The faces the line cut before come back, but for those with a piece edited by hand.
        let back = self.ground_back(image, &line, &kept, &|f| made.replaces.contains(&f));
        kept.extend(&back.pieces_kept);
        let mut deleted: Vec<u32> = line
            .owned
            .iter()
            .map(|o| o.face)
            .filter(|f| !kept.contains(f) && (*f as usize) < image.faces.len())
            .collect();
        deleted.sort_unstable();
        if let Some(why) = tables.problem() {
            return Err(EditError::new(format!("the object's tables: {why}")));
        }
        let total = image.points.len() + made.points.len();
        validate_added(total, &made.faces)?;
        let faces_after = image.faces.len() - deleted.len() + made.faces.len();
        if faces_after > super::check::MOST_FACES {
            return Err(EditError::new(format!(
                "{} would make the course {faces_after} faces, the game has room for {}",
                line.label(),
                super::check::MOST_FACES
            )));
        }
        let records: Vec<FaceBytes> = made.faces.iter().map(AddedFace::to_bytes).collect();
        let at = |n: u32| {
            image
                .points
                .get(n as usize)
                .or_else(|| {
                    made.points
                        .get((n as usize).checked_sub(image.points.len())?)
                })
                .copied()
        };
        let first = (image.faces.len() - deleted.len()) as u32;
        let mut now = line.after_deleting(&deleted);
        for o in &mut now.owned {
            o.kept = true;
        }
        let pieces: HashMap<u32, u32> = made.cut_from.iter().copied().collect();
        for (k, record) in records.iter().enumerate() {
            now.owned.push(Owned {
                face: first + k as u32,
                hash: face_hash(record, &at),
                kept: false,
                of: pieces.get(&(k as u32)).copied(),
            });
        }
        now.made_for = Some(now.fingerprint());
        // The faces it cuts now go.
        let goes: Vec<u32> = made
            .replaces
            .iter()
            .copied()
            .filter(|&f| !self.is_removed(f))
            .collect();
        if let Some(&bad) = goes.iter().find(|&&f| {
            image
                .faces
                .get(f as usize)
                .is_none_or(|b| !super::edits::can_remove(b))
                || f >= self.base.faces
        }) {
            return Err(EditError::new(format!(
                "{} cuts face {bad}, which cannot be deleted",
                line.label()
            )));
        }
        now.replaced.clone_from(&made.replaces);
        // A face no longer cut (it stays away for its pieces edited by hand) leaves its pieces
        // plain faces of the line.
        for o in &mut now.owned {
            o.of = o.of.filter(|f| now.replaced.contains(f));
        }
        let after: Vec<Line> = self
            .list
            .lines
            .iter()
            .map(|l| {
                if l.id == id {
                    now.clone()
                } else {
                    l.after_deleting(&deleted)
                }
            })
            .collect();
        let mut steps = Vec::new();
        if !deleted.is_empty() {
            steps.push(Step::RemoveMany(
                deleted
                    .iter()
                    .map(|&f| (f, image.faces[f as usize]))
                    .collect(),
            ));
        }
        steps.extend(back.restored.iter().map(|&f| Step::Restore(f)));
        steps.extend(goes.iter().map(|&f| Step::Remove(f)));
        steps.push(Step::Append {
            points: made.points.clone(),
            faces: records,
        });
        let set = self.table_step(tables);
        if !set.is_empty() {
            steps.push(Step::Tables(set));
        }
        steps.push(Step::Lines {
            before: self.list.lines.clone(),
            after,
        });
        let changed = self.push(image, Step::Group(steps));
        let kept: Vec<u32> = now
            .owned
            .iter()
            .filter(|o| o.kept)
            .map(|o| o.face)
            .collect();
        Ok(Applied {
            changed,
            made: made.faces.len(),
            replaced: deleted.len(),
            kept,
        })
    }

    /// Takes line `id` away (one step) with the faces it made, except those edited by hand, which
    /// stay as plain faces; the ground it cut comes back (`ground_back`). `None` where there is no
    /// such line.
    pub fn remove_line(&mut self, image: &mut CourseImage, id: u32) -> Option<Applied> {
        let line = self.line(id)?.clone();
        let kept = self.edited_by_hand(image, &line);
        let back = self.ground_back(image, &line, &kept, &|_| false);
        let staying: Vec<u32> = kept.iter().chain(&back.pieces_kept).copied().collect();
        let mut deleted: Vec<u32> = line
            .owned
            .iter()
            .map(|o| o.face)
            .filter(|f| !staying.contains(f) && (*f as usize) < image.faces.len())
            .collect();
        deleted.sort_unstable();
        let after: Vec<Line> = self
            .list
            .lines
            .iter()
            .filter(|l| l.id != id)
            .map(|l| l.after_deleting(&deleted))
            .collect();
        let mut steps = Vec::new();
        if !deleted.is_empty() {
            steps.push(Step::RemoveMany(
                deleted
                    .iter()
                    .map(|&f| (f, image.faces[f as usize]))
                    .collect(),
            ));
        }
        steps.extend(back.restored.iter().map(|&f| Step::Restore(f)));
        steps.push(Step::Lines {
            before: self.list.lines.clone(),
            after,
        });
        let changed = self.push(image, Step::Group(steps));
        Some(Applied {
            changed,
            made: 0,
            replaced: deleted.len(),
            kept,
        })
    }

    /// Line `second` taken into `joined`, which stands in the place of line `first` (one step): what
    /// both lines made is taken away (but for the faces edited by hand, which stay), the ground they
    /// cut comes back (`ground_back`), and the joined line is to be applied again. `None` when
    /// `first` or `second` is not a line.
    pub fn join_lines(
        &mut self,
        image: &mut CourseImage,
        first: u32,
        second: u32,
        joined: Line,
    ) -> Option<Applied> {
        let (a, b) = (self.line(first)?.clone(), self.line(second)?.clone());
        let mut kept = self.edited_by_hand(image, &a);
        kept.extend(self.edited_by_hand(image, &b));
        let (mut restored, mut staying) = (Vec::new(), kept.clone());
        for line in [&a, &b] {
            let back = self.ground_back(image, line, &kept, &|_| false);
            staying.extend(back.pieces_kept);
            restored.extend(back.restored);
        }
        let mut deleted: Vec<u32> = a
            .owned
            .iter()
            .chain(&b.owned)
            .map(|o| o.face)
            .filter(|f| !staying.contains(f) && (*f as usize) < image.faces.len())
            .collect();
        deleted.sort_unstable();
        deleted.dedup();
        let after: Vec<Line> = self
            .list
            .lines
            .iter()
            .filter(|l| l.id != second)
            .map(|l| {
                if l.id == first {
                    joined.clone()
                } else {
                    l.after_deleting(&deleted)
                }
            })
            .collect();
        let mut steps = Vec::new();
        if !deleted.is_empty() {
            steps.push(Step::RemoveMany(
                deleted
                    .iter()
                    .map(|&f| (f, image.faces[f as usize]))
                    .collect(),
            ));
        }
        steps.extend(restored.iter().map(|&f| Step::Restore(f)));
        steps.push(Step::Lines {
            before: self.list.lines.clone(),
            after,
        });
        let changed = self.push(image, Step::Group(steps));
        Some(Applied {
            changed,
            made: 0,
            replaced: deleted.len(),
            kept,
        })
    }

    pub fn undo(&mut self, image: &mut CourseImage) -> Option<Changed> {
        let step = self.undo.pop()?;
        self.redo.push(step.clone());
        self.renumbered.clear();
        Some(self.take(image, &step.inverse()))
    }

    pub fn redo(&mut self, image: &mut CourseImage) -> Option<Changed> {
        let step = self.redo.pop()?;
        self.undo.push(step.clone());
        self.renumbered.clear();
        Some(self.take(image, &step))
    }

    /// Makes the list say what the added end of the image holds.
    fn sync_added(&mut self, image: &CourseImage) {
        let (faces, points) = (self.base.faces as usize, self.base.points as usize);
        self.list.added_points = image.points[points.min(image.points.len())..].to_vec();
        self.list.added_faces = (faces.min(image.faces.len())..image.faces.len())
            .filter_map(|n| AddedFace::of_image(image, n))
            .collect();
    }

    /// Does a step to the list and the image (the faces' own picture corners follow their faces'
    /// numbers).
    fn take(&mut self, image: &mut CourseImage, step: &Step) -> Changed {
        let from = self.renumbered.len();
        let changed = self.take_step(image, step);
        if !matches!(step, Step::Group(_)) {
            for &change in &self.renumbered[from..] {
                renumber_pictures(&mut image.pictures, change);
            }
            if from < self.renumbered.len() {
                self.sync_added(image);
            }
        }
        changed
    }

    fn take_step(&mut self, image: &mut CourseImage, step: &Step) -> Changed {
        match step {
            Step::Pictures(faces) => {
                for &(face, _, after) in faces {
                    match after {
                        Some(corners) => image.pictures.insert(face, corners),
                        None => image.pictures.remove(&face),
                    };
                }
                self.sync_added(image);
                Changed::Looks(faces.iter().map(|f| picture_face(f.0)).collect())
            }
            Step::Remove(face) => {
                let key = image.faces.get(*face as usize).map_or(0, removal_key);
                self.list.removed.insert(*face, key);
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
                    image.points[p.point as usize] = p.after;
                    if p.point >= self.base.points {
                        continue;
                    }
                    // The place the stage's file has it: the list's, or the one it is at now when
                    // the list does not move it yet.
                    let from = self.list.moved.get(&p.point).map_or(p.before, |m| m.from);
                    if p.after == from {
                        self.list.moved.remove(&p.point);
                    } else {
                        self.list
                            .moved
                            .insert(p.point, PointMove { from, to: p.after });
                    }
                }
                self.sync_added(image);
                Changed::Points(points.iter().map(|p| p.point).collect())
            }
            Step::Append { points, faces } => {
                image.points.extend_from_slice(points);
                image.faces.extend_from_slice(faces);
                self.sync_added(image);
                Changed::Structure
            }
            Step::Truncate { points, faces } => {
                image.points.truncate(image.points.len() - points.len());
                image.faces.truncate(image.faces.len() - faces.len());
                self.renumbered
                    .push(Renumber::Cut(image.faces.len() as u32));
                self.sync_added(image);
                Changed::Structure
            }
            Step::DeleteAdded { face, .. } => {
                image.faces.remove(*face as usize);
                self.renumbered.push(Renumber::Delete(*face));
                self.sync_added(image);
                Changed::Structure
            }
            Step::InsertAdded { face, bytes } => {
                image.faces.insert(*face as usize, *bytes);
                self.renumbered.push(Renumber::Insert(*face));
                self.sync_added(image);
                Changed::Structure
            }
            Step::RemoveMany(faces) => {
                // Deleted from the last down, each number is the one the face has when it goes.
                self.renumbered
                    .extend(faces.iter().rev().map(|&(at, _)| Renumber::Delete(at)));
                let mut next = 0;
                let mut at = 0u32;
                image.faces.retain(|_| {
                    let gone = faces.get(next).is_some_and(|f| f.0 == at);
                    if gone {
                        next += 1;
                    }
                    at += 1;
                    !gone
                });
                self.sync_added(image);
                Changed::Structure
            }
            Step::InsertMany(faces) => {
                // Put from the first up, each at the number it ends with.
                self.renumbered
                    .extend(faces.iter().map(|&(at, _)| Renumber::Insert(at)));
                let total = image.faces.len() + faces.len();
                let mut old = std::mem::take(&mut image.faces).into_iter();
                let mut put = faces.iter().peekable();
                let mut out = Vec::with_capacity(total);
                while out.len() < total {
                    match put.peek() {
                        Some(&&(at, bytes)) if at as usize == out.len() => {
                            out.push(bytes);
                            put.next();
                        }
                        _ => out.extend(old.next()),
                    }
                }
                image.faces = out;
                self.sync_added(image);
                Changed::Structure
            }
            Step::Lines { after, .. } => {
                self.list.lines.clone_from(after);
                Changed::Lines
            }
            Step::Junctions { after, .. } => {
                self.list.junctions.clone_from(after);
                Changed::Lines
            }
            Step::Tables(tables) => {
                for &(slot, _, after) in &tables.slots {
                    match after {
                        Some(kind) => self.list.object_slots.insert(slot, kind),
                        None => self.list.object_slots.remove(&slot),
                    };
                }
                for &(picture, _, after) in &tables.pictures {
                    if after {
                        self.list.object_pictures.insert(picture);
                    } else {
                        self.list.object_pictures.remove(&picture);
                    }
                }
                for &(kind, _, after) in &tables.skins {
                    match after {
                        Some(picture) => self.list.object_skins.insert(kind, picture),
                        None => self.list.object_skins.remove(&kind),
                    };
                }
                for (texture, _, after) in &tables.textures {
                    let at = self.list.textures.iter().position(|t| t == texture);
                    match (after, at) {
                        (true, None) => self.list.textures.push(texture.clone()),
                        (false, Some(at)) => {
                            self.list.textures.remove(at);
                        }
                        _ => {}
                    }
                }
                Changed::Structure
            }
            Step::Group(steps) => {
                // Steps that only change looks and the like change those faces only; one that
                // adds or takes faces makes the numbers change.
                let mut looked: Vec<u32> = Vec::new();
                let mut moved: Vec<u32> = Vec::new();
                let mut structure = false;
                let mut settled = false;
                let mut textures = false;
                for step in steps {
                    let changed = self.take(image, step);
                    match (step, changed) {
                        (Step::Tables(tables), _) if !tables.textures.is_empty() => {
                            textures = true;
                        }
                        (_, Changed::Looks(faces)) => looked.extend(faces),
                        (_, Changed::Points(points)) => {
                            moved.extend(points);
                            settled = true;
                        }
                        (_, Changed::Face { .. } | Changed::Faces { .. }) => settled = true,
                        _ => structure = true,
                    }
                }
                moved.sort_unstable();
                moved.dedup();
                if structure && !moved.is_empty() {
                    Changed::Reshaped(moved)
                } else if structure {
                    Changed::Structure
                } else if settled {
                    Changed::Settled(moved)
                } else {
                    looked.sort_unstable();
                    looked.dedup();
                    if textures {
                        Changed::Textures(looked)
                    } else {
                        Changed::Looks(looked)
                    }
                }
            }
            Step::Lights(faces) => {
                for l in faces {
                    if let Some(bytes) = image.faces.get_mut(l.face as usize) {
                        put_lights(bytes, l.after);
                    }
                    if l.face < self.base.faces {
                        let from = self.list.lit.get(&l.face).map_or(l.before, |c| c.from);
                        if l.after == from {
                            self.list.lit.remove(&l.face);
                        } else {
                            self.list
                                .lit
                                .insert(l.face, LightChange { from, to: l.after });
                        }
                    }
                }
                self.sync_added(image);
                Changed::Looks(faces.iter().map(|l| l.face).collect())
            }
            Step::Opacities(faces) => {
                for l in faces {
                    if let Some(bytes) = image.faces.get_mut(l.face as usize) {
                        put_opacity(bytes, l.after);
                    }
                    if l.face < self.base.faces {
                        let from = self.list.opacity.get(&l.face).map_or(l.before, |c| c.from);
                        if l.after == from {
                            self.list.opacity.remove(&l.face);
                        } else {
                            self.list
                                .opacity
                                .insert(l.face, OpacityChange { from, to: l.after });
                        }
                    }
                }
                self.sync_added(image);
                Changed::Looks(faces.iter().map(|l| l.face).collect())
            }
            Step::Looks(faces) => {
                for l in faces {
                    if let Some(bytes) = image.faces.get_mut(l.face as usize) {
                        l.after.put(bytes);
                    }
                    if l.face < self.base.faces {
                        // The look the file has: the list's, or the one the face has now when the
                        // list does not change it yet.
                        let from = self.list.changed.get(&l.face).map_or(l.before, |c| c.from);
                        if l.after == from {
                            self.list.changed.remove(&l.face);
                        } else {
                            self.list
                                .changed
                                .insert(l.face, LookChange { from, to: l.after });
                        }
                    }
                }
                self.sync_added(image);
                Changed::Looks(faces.iter().map(|l| l.face).collect())
            }
        }
    }

    /// What reading the edit list found to tell (`EditList::read_notes`), taken: it is said once.
    pub fn take_read_notes(&mut self) -> Vec<super::road_file::ReadNote> {
        std::mem::take(&mut self.list.read_notes)
    }

    /// The edits are saved: nothing is unsaved now (the steps stay for undo).
    pub fn saved(&mut self) {
        self.saved_at = Some(self.undo.len());
        self.saved_before = None;
    }

    /// A save of the edits as they stand has begun and is written elsewhere: they count as saved
    /// from here, so the steps made while it is written are unsaved, until `save_done` or
    /// `save_failed` says how it ended.
    pub fn save_begun(&mut self) {
        // A save begun while another is being written keeps what the first one would give back.
        self.saved_before.get_or_insert(self.saved_at);
        self.saved_at = Some(self.undo.len());
    }

    /// The save begun was written: what it saved stays saved.
    pub fn save_done(&mut self) {
        self.saved_before = None;
    }

    /// The save begun was not written: the edits are unsaved as they were before it (the steps
    /// made since are unsaved either way).
    pub fn save_failed(&mut self) {
        if let Some(before) = self.saved_before.take() {
            self.saved_at = before;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::image::UNIT;
    use super::super::image::tests::straight;
    use super::super::look::object_yaw;
    use super::*;

    fn session() -> (CourseImage, Session) {
        {
            let image = straight(6, 10, 10);
            let base = Base::of(&image);
            (image, Session::new(EditList::new(3), base))
        }
    }

    #[test]
    fn a_merge_with_faces_taken_away_is_one_step() {
        let (mut image, mut s) = session();
        let (was_point, was_other) = (image.points[0], image.points[1]);
        let changed = s
            .move_points_removing(&mut image, &[(0, was_other)], &[2, 3])
            .unwrap();
        // No face changes its number, so the picks made before it stand (merge, undo and redo).
        assert_eq!(changed, Changed::Settled(vec![0]));
        assert_eq!(image.points[0], was_other);
        assert!(s.is_removed(2) && s.is_removed(3));
        assert_eq!(s.steps(), 1);
        assert_eq!(s.undo(&mut image).unwrap(), Changed::Settled(vec![0]));
        assert_eq!(image.points[0], was_point);
        assert!(!s.is_removed(2) && !s.is_removed(3));
        assert_eq!(s.redo(&mut image).unwrap(), Changed::Settled(vec![0]));
        assert!(s.is_removed(3) && image.points[0] == was_other);
        // Nothing to take away: a plain move; nothing to move: refused.
        let (mut image, mut s) = session();
        assert!(matches!(
            s.move_points_removing(&mut image, &[(0, was_other)], &[]),
            Ok(Changed::Points(_))
        ));
        assert!(
            s.move_points_removing(&mut image, &[(0, was_other)], &[2])
                .is_err()
        );
        assert!(!s.is_removed(2));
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
    fn a_picture_over_a_face_is_one_step_with_its_opacity_and_undone_whole() {
        let (mut image, mut s) = session();
        let file_look = Look::of(&image.faces[2]);
        s.set_over(&mut image, &[2, 3, 2], 9).unwrap();
        for face in [2, 3] {
            let look = Look::of(&image.faces[face]);
            assert_eq!((look.second_texture, look.second_kind), (9, look.kind & 7));
            assert_eq!(
                opacity_of(&image.faces[face]),
                [OPAQUE, OPAQUE, OPAQUE, 0xF9]
            );
        }
        assert_eq!(
            image.faces[2][1], file_look.texture as u8,
            "the face's own stays"
        );
        assert_eq!(s.steps(), 1);
        assert_eq!(s.list().changed.len(), 2);
        assert_eq!(s.list().opacity.len(), 2);
        // The opacity at some corners alone: another step, kept against the file's own.
        s.set_opacities(&mut image, &[(2, [0, 0, 128, 0xF9])])
            .unwrap();
        assert_eq!(
            s.list().opacity[&2],
            OpacityChange {
                from: [0; 4],
                to: [0, 0, 128, 0xF9]
            }
        );
        assert!(
            s.set_opacities(&mut image, &[(2, [0, 0, 128, 255])])
                .is_err()
        );
        s.undo(&mut image).unwrap();
        s.undo(&mut image).unwrap();
        assert_eq!(Look::of(&image.faces[2]), file_look);
        assert!(s.list().changed.is_empty() && s.list().opacity.is_empty());
        s.redo(&mut image).unwrap();
        assert_eq!(Look::of(&image.faces[3]).second_texture, 9);
        // Taking it away is one step too, and the file's list shows nothing left of it.
        s.remove_over(&mut image, &[2, 3]).unwrap();
        assert_eq!(opacity_of(&image.faces[3]), [0; 4]);
        assert_eq!(Look::of(&image.faces[3]).second_texture, 0);
        assert!(s.list().changed.is_empty() && s.list().opacity.is_empty());
        assert!(
            s.remove_over(&mut image, &[2]).is_err(),
            "nothing to delete"
        );
        assert!(s.set_over(&mut image, &[999], 9).is_err());
        let marker = image.faces.iter().position(|f| !is_drawn(f)).unwrap() as u32;
        assert!(s.set_over(&mut image, &[marker], 9).is_err());
    }

    #[test]
    fn corner_lights_are_one_step_kept_against_the_files_own() {
        let (mut image, mut s) = session();
        let file = lights_of(&image.faces[2]);
        let dim = [10, file[1], file[2], 20];
        assert_eq!(
            s.set_lights(&mut image, &[(2, dim), (4, dim), (2, dim)]),
            Ok(Changed::Looks(vec![2, 4]))
        );
        assert_eq!(lights_of(&image.faces[4]), dim);
        assert_eq!(s.list().lit.len(), 2);
        assert_eq!(
            s.list().lit[&2],
            LightChange {
                from: file,
                to: dim
            }
        );
        assert!(s.set_lights(&mut image, &[(2, dim)]).is_err(), "no change");
        assert_eq!(s.steps(), 1);
        s.undo(&mut image).unwrap();
        assert_eq!(lights_of(&image.faces[2]), file);
        assert!(s.list().lit.is_empty());
        s.redo(&mut image).unwrap();
        assert_eq!(s.list().lit.len(), 2);
        // The list's text round trips and applies to a fresh image.
        let again = EditList::parse(&s.list().to_text()).unwrap();
        assert_eq!(again.lit, s.list().lit);
        let mut fresh = straight(6, 10, 10);
        again.apply(&mut fresh).unwrap();
        assert_eq!(lights_of(&fresh.faces[2]), dim);
        s.remove(&mut image, 4).unwrap();
        assert!(s.set_lights(&mut image, &[(4, file)]).is_err());
    }

    #[test]
    fn a_look_and_its_lights_given_together_are_one_step() {
        let (mut image, mut s) = session();
        let (look2, lights2) = (Look::of(&image.faces[2]), lights_of(&image.faces[2]));
        let new_look = look2.with_texture(look2.texture ^ 1);
        let dim = [1, 2, 3, 4];
        let gift = |looks: &[(u32, Look)], lights: &[(u32, [u8; 4])]| GivenLook {
            looks: looks.to_vec(),
            lights: lights.to_vec(),
            ..GivenLook::default()
        };
        assert!(s.give_look(&mut image, &gift(&[], &[])).is_err());
        s.give_look(&mut image, &gift(&[(2, new_look)], &[(2, dim)]))
            .unwrap();
        assert_eq!(Look::of(&image.faces[2]), new_look);
        assert_eq!(lights_of(&image.faces[2]), dim);
        assert_eq!(s.steps(), 1);
        s.undo(&mut image).unwrap();
        assert_eq!(Look::of(&image.faces[2]), look2);
        assert_eq!(lights_of(&image.faces[2]), lights2);
        // Either part alone is a step too; a face that is not drawn refuses the whole.
        s.give_look(&mut image, &gift(&[], &[(2, dim)])).unwrap();
        assert_eq!(s.steps(), 1);
        let marker = image.faces.iter().position(|f| !is_drawn(f)).unwrap() as u32;
        assert!(
            s.give_look(&mut image, &gift(&[(marker, new_look)], &[(2, lights2)]))
                .is_err()
        );
        assert_eq!(lights_of(&image.faces[2]), dim);
    }

    #[test]
    fn a_look_with_its_opacity_and_picture_corners_is_one_step() {
        let (mut image, mut s) = session();
        let look2 = Look::of(&image.faces[2]);
        let mut new_look = look2;
        new_look.second_texture = 7;
        let (opacity2, corners) = (
            opacity_of(&image.faces[2]),
            [[1, 2], [3, 4], [5, 6], [7, 8]],
        );
        let given = GivenLook {
            looks: vec![(2, new_look)],
            opacities: vec![(2, [120, 255, 255, 120])],
            pictures: vec![(2 | OVER_PICTURE, Some(corners)), (2, None)],
            ..GivenLook::default()
        };
        s.give_look(&mut image, &given).unwrap();
        assert_eq!(s.steps(), 1);
        assert_eq!(Look::of(&image.faces[2]).second_texture, 7);
        assert_eq!(opacity_of(&image.faces[2])[..3], [120, 255, 255]);
        assert_eq!(image.pictures.get(&(2 | OVER_PICTURE)), Some(&corners));
        s.undo(&mut image).unwrap();
        assert_eq!(Look::of(&image.faces[2]), look2);
        assert_eq!(opacity_of(&image.faces[2]), opacity2);
        assert!(image.pictures.is_empty());
        // Corners for a face that is not drawn refuse the whole.
        let marker = image.faces.iter().position(|f| !is_drawn(f)).unwrap() as u32;
        let bad = GivenLook {
            pictures: vec![(marker, Some(corners))],
            ..given
        };
        assert!(s.give_look(&mut image, &bad).is_err());
        assert_eq!(Look::of(&image.faces[2]), look2);
    }

    #[test]
    fn several_faces_taken_away_and_put_back_are_one_step() {
        let (mut image, mut s) = session();
        s.remove(&mut image, 3).unwrap();
        // Face 3 is away already: the others go, in one step.
        let got = s.set_removed(&mut image, &[1, 3, 4, 1], true);
        assert_eq!(
            got,
            Some(Changed::Faces {
                faces: vec![1, 4],
                removed: true
            })
        );
        assert_eq!(s.steps(), 2);
        assert!(s.is_removed(1) && s.is_removed(3) && s.is_removed(4));
        assert!(s.set_removed(&mut image, &[1, 3, 4], true).is_none());
        assert!(s.undo(&mut image).is_some());
        assert!(!s.is_removed(1) && s.is_removed(3) && !s.is_removed(4));
        assert!(s.redo(&mut image).is_some());
        assert!(s.is_removed(1) && s.is_removed(4));
        s.set_removed(&mut image, &[1, 3, 4], false).unwrap();
        assert!(s.list().removed.is_empty());
        assert_eq!(s.steps(), 3);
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
    fn a_step_made_after_undoing_past_the_save_is_unsaved_whatever_the_count() {
        let (mut image, mut s) = session();
        s.remove(&mut image, 1).unwrap();
        s.saved();
        assert!(!s.changed());
        // Undone and done again: the saved edits are back.
        s.undo(&mut image).unwrap();
        assert!(s.changed());
        s.redo(&mut image).unwrap();
        assert!(!s.changed());
        // Undone and another step made in its place: as many steps as were saved, other edits.
        s.undo(&mut image).unwrap();
        s.remove(&mut image, 2).unwrap();
        assert_eq!(s.steps(), 1);
        assert!(s.changed());
        // No undo or step brings the saved edits back; saving again does.
        s.undo(&mut image).unwrap();
        assert!(s.changed());
        s.saved();
        assert!(!s.changed());
    }

    #[test]
    fn steps_made_while_a_save_is_written_stay_unsaved_when_it_is_done() {
        let (mut image, mut s) = session();
        s.remove(&mut image, 1).unwrap();
        s.save_begun();
        // What is being written counts as saved; a step made meanwhile does not.
        assert!(!s.changed());
        s.remove(&mut image, 3).unwrap();
        assert!(s.changed());
        s.save_done();
        assert!(s.changed());
        // Back at what was written: nothing is unsaved.
        s.undo(&mut image).unwrap();
        assert!(!s.changed());
    }

    #[test]
    fn a_save_that_fails_leaves_the_edits_unsaved_as_before_it() {
        let (mut image, mut s) = session();
        s.saved();
        s.remove(&mut image, 1).unwrap();
        s.save_begun();
        s.save_failed();
        assert!(s.changed());
        // The edits saved before it are still the saved ones.
        s.undo(&mut image).unwrap();
        assert!(!s.changed());
        // Not when a step made meanwhile put them out of reach.
        s.remove(&mut image, 1).unwrap();
        s.remove(&mut image, 3).unwrap();
        s.saved();
        s.remove(&mut image, 4).unwrap();
        s.save_begun();
        s.undo(&mut image).unwrap();
        s.undo(&mut image).unwrap();
        s.remove(&mut image, 2).unwrap();
        s.save_failed();
        s.undo(&mut image).unwrap();
        assert!(s.changed());
        // A second save begun while the first is written gives back what the first would.
        let (mut image, mut s) = session();
        s.remove(&mut image, 1).unwrap();
        s.save_begun();
        s.remove(&mut image, 3).unwrap();
        s.save_begun();
        s.save_failed();
        assert!(s.changed());
        s.undo(&mut image).unwrap();
        s.undo(&mut image).unwrap();
        assert!(!s.changed());
    }

    #[test]
    fn a_session_begun_here_keeps_its_edits_and_has_no_step_and_its_bytes_count_the_steps() {
        let (mut image, mut s) = session();
        let bare = s.bytes();
        s.remove(&mut image, 1).unwrap();
        s.remove(&mut image, 2).unwrap();
        s.undo(&mut image).unwrap();
        let (quad_points, quad) = new_quad(&image);
        s.replace_faces(&mut image, &[], &quad_points, std::slice::from_ref(&quad))
            .unwrap();
        // The steps and the list's entries are counted: the added face's record and points most.
        assert!(s.bytes() >= bare + FACE_BYTES_OF_A_QUAD, "{}", s.bytes());
        let (faces, list) = (image.faces.len(), s.list().clone());
        s.begin_here();
        assert!(!s.can_undo() && !s.can_redo() && s.steps() == 0);
        assert!(!s.changed());
        assert_eq!(s.list(), &list);
        assert_eq!(image.faces.len(), faces);
        assert!(s.undo(&mut image).is_none());
        // What is held now is the list alone.
        assert_eq!(s.bytes(), s.list().bytes());
    }

    /// The least an added quad adds to a session's bytes: its record in the list and in its step.
    const FACE_BYTES_OF_A_QUAD: usize = 2 * 4 * 12;

    #[test]
    fn markers_but_objects_and_faces_past_the_course_are_not_removed() {
        let (mut image, mut s) = session();
        let marker = image.faces.iter().position(|f| f[0] == 0xFF).unwrap() as u32;
        // A route marker stays; the tree (an object marker) can go and come back.
        assert!(s.remove(&mut image, marker).is_none());
        let tree = image
            .faces
            .iter()
            .position(|f| f[0] == 0xFF && f[1] == 5)
            .unwrap() as u32;
        assert!(s.remove(&mut image, tree).is_some());
        assert_eq!(s.list().removed[&tree], 0x05FF);
        assert!(s.restore(&mut image, tree).is_some());
        assert!(s.remove(&mut image, 9999).is_none());
        assert!(s.restore(&mut image, 0).is_none());
        assert!(s.list().is_empty());
    }

    #[test]
    fn objects_turn_as_one_step_a_stage_own_one_by_a_copy_and_an_added_one_in_place_of_itself() {
        let (mut image, mut s) = session();
        let tree = image
            .faces
            .iter()
            .position(|f| f[0] == 0xFF && f[1] == 5)
            .unwrap() as u32;
        let (faces, yaw) = (image.faces.len(), object_yaw(&image.faces[tree as usize]));
        // Not an object, or standing so already: nothing to turn.
        assert!(s.turn_objects(&mut image, &[(0, 7), (9999, 7)]).is_err());
        assert!(s.turn_objects(&mut image, &[(tree, yaw)]).is_err());
        let turn = yaw.wrapping_add(64);
        assert_eq!(
            s.turn_objects(&mut image, &[(tree, turn), (tree, turn)]),
            Ok(Changed::Structure)
        );
        assert_eq!(s.steps(), 1);
        assert!(s.is_removed(tree));
        // The copy is the last face: the same record, turned.
        let copy = image.faces[faces];
        assert_eq!(object_yaw(&copy), turn);
        assert_eq!(
            Pose {
                yaw,
                ..Pose::of(&copy)
            }
            .put(&copy),
            image.faces[tree as usize]
        );
        assert_eq!(s.list().added_faces.len(), 1);
        // The copy turns again: the added face is replaced, the stage's own stays taken away.
        let again = turn.wrapping_add(64);
        s.turn_objects(&mut image, &[(faces as u32, again)])
            .unwrap();
        assert_eq!(image.faces.len(), faces + 1);
        assert_eq!(object_yaw(&image.faces[faces]), again);
        assert_eq!(s.list().added_faces.len(), 1);
        assert_eq!(s.steps(), 2);
        // The edits are the usual entries and read back.
        let text = s.list().to_text();
        let back = EditList::parse(&text).unwrap();
        assert_eq!(&back, s.list());
        // One undo each.
        s.undo(&mut image).unwrap();
        assert_eq!(object_yaw(&image.faces[faces]), turn);
        s.undo(&mut image).unwrap();
        assert_eq!(image.faces.len(), faces);
        assert!(!s.is_removed(tree));
        assert!(s.list().is_empty());
        s.redo(&mut image).unwrap();
        assert_eq!(object_yaw(&image.faces[faces]), turn);
    }

    #[test]
    fn objects_lean_and_size_as_one_step_kept_in_the_edit_list() {
        let (mut image, mut s) = session();
        let tree = image
            .faces
            .iter()
            .position(|f| f[0] == 0xFF && f[1] == 5)
            .unwrap() as u32;
        let faces = image.faces.len();
        let before = Pose::of(&image.faces[tree as usize]);
        assert!(s.stand_objects(&mut image, &[(tree, before)]).is_err());
        let after = Pose {
            lean: 20,
            lean_heading: 64,
            size: 40,
            ..before
        };
        s.stand_objects(&mut image, &[(tree, after)]).unwrap();
        assert_eq!(s.steps(), 1);
        assert!(s.is_removed(tree));
        assert_eq!(Pose::of(&image.faces[faces]), after);
        // The rest of the record is the object's own.
        assert_eq!(after.put(&image.faces[tree as usize]), image.faces[faces]);
        let back = EditList::parse(&s.list().to_text()).unwrap();
        assert_eq!(&back, s.list());
        s.undo(&mut image).unwrap();
        assert_eq!(image.faces.len(), faces);
        assert!(!s.is_removed(tree));
    }

    #[test]
    fn a_session_starts_from_the_list_it_is_given() {
        let mut image = straight(6, 10, 10);
        let mut list = EditList::new(3);
        list.removed.insert(1, 0);
        let mut s = Session::new(list, Base::of(&image));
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
        let mut s = Session::new(list, Base::of(&moved_image));
        s.translate(&mut moved_image, &[4], [0, -UNIT, 0]).unwrap();
        assert!(s.list().is_empty());
        assert_eq!(moved_image.points[4], from);
        s.undo(&mut moved_image).unwrap();
        assert_eq!(s.list().moved[&4].from, from);
        assert_eq!(moved_image.points[4], to);
    }

    /// A quad over four new points beside the course's first quad.
    fn new_quad(image: &CourseImage) -> (Vec<Point>, AddedFace) {
        let n = image.points.len() as u32;
        let at = |x: i32, z: i32| [x * UNIT, 60 * UNIT, z * UNIT];
        (
            vec![at(0, 0), at(4, 0), at(0, 4), at(4, 4)],
            AddedFace::new(
                Look {
                    texture: 7,
                    ..Look::default()
                },
                [n, n + 1, n + 2, n + 3],
                None,
            ),
        )
    }

    #[test]
    fn faces_laid_again_carry_their_picture_corners_through_undo_and_redo() {
        use crate::race::extended_course::OVER_PICTURE;
        let (mut image, mut s) = session();
        let base = s.base().faces;
        let (points, face) = new_quad(&image);
        let pieces = [
            AddedFace {
                picture: Some([[1, 1]; 4]),
                ..face
            },
            AddedFace {
                over_picture: Some([[2, 2]; 4]),
                ..face
            },
        ];
        s.replace_faces(&mut image, &[0], &points, &pieces).unwrap();
        assert!(s.is_removed(0));
        assert_eq!(image.pictures.get(&base), Some(&[[1, 1]; 4]));
        assert_eq!(
            image.pictures.get(&((base + 1) | OVER_PICTURE)),
            Some(&[[2, 2]; 4])
        );
        assert_eq!(s.list().added_faces[1].over_picture, Some([[2, 2]; 4]));
        s.undo(&mut image).unwrap();
        assert!(image.pictures.is_empty(), "{:?}", image.pictures);
        assert!(!s.is_removed(0));
        s.redo(&mut image).unwrap();
        assert_eq!(image.pictures.len(), 2);
        // An added face with picture corners deleted, and put back by undo.
        s.remove(&mut image, base).unwrap();
        assert_eq!(image.pictures.len(), 1);
        assert!(image.pictures.contains_key(&(base | OVER_PICTURE)));
        s.undo(&mut image).unwrap();
        assert_eq!(image.pictures.get(&base), Some(&[[1, 1]; 4]));
        assert_eq!(image.pictures.len(), 2);
    }

    #[test]
    fn laying_a_cut_piece_again_gives_its_picture_corners_back_on_undo() {
        use crate::race::extended_course::OVER_PICTURE;
        let (mut image, mut s) = session();
        let base = s.base().faces;
        let (points, face) = new_quad(&image);
        let first = [
            AddedFace {
                picture: Some([[1, 1]; 4]),
                over_picture: Some([[3, 3]; 4]),
                ..face
            },
            AddedFace {
                picture: Some([[4, 4]; 4]),
                ..face
            },
        ];
        s.replace_faces(&mut image, &[], &points, &first).unwrap();
        let before = image.pictures.clone();
        assert_eq!(before.len(), 3);
        // The first piece cut again: its own corners go with it, the other piece's follow its number.
        let n = image.points.len() as u32;
        let again = AddedFace {
            picture: Some([[9, 9]; 4]),
            ..AddedFace::new(Look::default(), [n, n + 1, n + 2, n + 3], None)
        };
        let more: Vec<Point> = points.iter().map(|p| [p[0], p[1] + UNIT, p[2]]).collect();
        s.replace_faces(&mut image, &[base], &more, &[again])
            .unwrap();
        assert_eq!(image.pictures.get(&base), Some(&[[4, 4]; 4]));
        assert_eq!(image.pictures.get(&(base + 1)), Some(&[[9, 9]; 4]));
        assert!(!image.pictures.contains_key(&(base | OVER_PICTURE)));
        s.undo(&mut image).unwrap();
        assert_eq!(image.pictures, before);
    }

    #[test]
    fn the_faces_are_followed_through_their_numbers_as_steps_add_and_delete_them() {
        let (mut image, mut s) = session();
        let base = s.base().faces;
        let (points, face) = new_quad(&image);
        s.add(&mut image, &points, &[face, face, face]).unwrap();
        // Added: every face keeps its number.
        assert_eq!(s.follow_face(0), Some(0));
        assert_eq!(s.follow_face(base + 2), Some(base + 2));
        // The first added face deleted: it is gone, the ones after it number one lower; a face of
        // the stage taken away keeps its number.
        s.remove(&mut image, base).unwrap();
        assert_eq!(s.follow_face(base), None);
        assert_eq!(s.follow_face(base + 2), Some(base + 1));
        assert_eq!(s.follow_face(1), Some(1));
        s.remove(&mut image, 1).unwrap();
        assert_eq!(s.follow_face(1), Some(1));
        // Undone: the face taken away is back at its number, then the deleted one comes back.
        s.undo(&mut image).unwrap();
        assert_eq!(s.follow_face(1), Some(1));
        s.undo(&mut image).unwrap();
        assert_eq!(s.follow_face(base), Some(base + 1));
        assert_eq!(s.follow_face(base + 1), Some(base + 2));
        // The adding undone: the added faces are gone, the stage's keep their numbers.
        s.undo(&mut image).unwrap();
        assert_eq!(s.follow_face(base + 1), None);
        assert_eq!(s.follow_face(base - 1), Some(base - 1));
    }

    #[test]
    fn faces_and_points_are_added_moved_deleted_and_undone() {
        let (mut image, mut s) = session();
        let base = s.base();
        let (points, face) = new_quad(&image);
        assert_eq!(
            s.add(&mut image, &points, &[face]).unwrap(),
            Changed::Structure
        );
        assert_eq!(image.faces.len() as u32, base.faces + 1);
        assert_eq!(image.points.len() as u32, base.points + 4);
        assert_eq!(s.list().added_faces, [face]);
        assert_eq!(s.list().added_points, points);
        assert!(s.is_added_face(base.faces) && !s.is_added_face(0));
        // An added point moved is folded into the added points, not into the moves.
        let added_point = base.points + 1;
        s.translate(&mut image, &[added_point], [0, UNIT, 0])
            .unwrap();
        assert!(s.list().moved.is_empty());
        assert_eq!(s.list().added_points[1][1], 61 * UNIT);
        // The new face looks different: it is rewritten in the list.
        s.change_looks(&mut image, &[base.faces], |l| l.with_texture(9))
            .unwrap();
        assert_eq!(s.list().added_faces[0].look.texture, 9);
        assert!(s.list().changed.is_empty());
        // Deleting it takes it out of the image and the list; undoing puts it back.
        assert_eq!(s.remove(&mut image, base.faces), Some(Changed::Structure));
        assert_eq!(image.faces.len() as u32, base.faces);
        assert!(s.list().added_faces.is_empty());
        assert_eq!(s.list().added_points.len(), 4);
        s.undo(&mut image).unwrap();
        assert_eq!(s.list().added_faces[0].look.texture, 9);
        // Undo all the way: the course as it was, an empty list.
        while s.undo(&mut image).is_some() {}
        assert_eq!(image, straight(6, 10, 10));
        assert!(s.list().is_empty());
        // Redo all the way: the same edits again.
        while s.redo(&mut image).is_some() {}
        assert_eq!(s.list().added_faces.len(), 0);
        assert_eq!(s.list().added_points.len(), 4);
    }

    #[test]
    fn an_object_is_added_stands_on_its_ground_and_is_undone_in_one_step() {
        let (mut image, mut s) = session();
        let base = s.base();
        let tree = *image.faces.last().unwrap();
        assert_eq!(tree[1], 5);
        let place = [12 * UNIT, 51 * UNIT, 10 * UNIT];
        let n = image.points.len() as u32;
        let object = AddedFace::object(&tree, n, 64, 2);
        assert_eq!(
            s.add(&mut image, &[place], &[object]).unwrap(),
            Changed::Structure
        );
        let added = image.faces[base.faces as usize];
        assert_eq!((added[0], added[1], added[8]), (0xFF, 5, 64));
        assert_eq!(dword(&added, 4), n);
        assert_eq!(dword(&added, 0x3C), 2);
        assert_eq!(image.points[n as usize], place);
        assert_eq!(s.list().added_faces, [object]);
        // The list says the same in its text and applies the same to the stage's file.
        let text = s.list().to_text();
        let read = EditList::parse(&text).unwrap();
        assert_eq!(read.added_faces, [object]);
        let mut again = straight(6, 10, 10);
        read.apply(&mut again).unwrap();
        assert_eq!(again, image);
        // An object at a point that is not there, or a record that is not an object's, is refused.
        let before = image.clone();
        let far = AddedFace::object(&tree, 99_999, 0, 2);
        assert!(s.add(&mut image, &[], &[far]).is_err());
        let mut chain = [0u8; crate::stage_edit::image::FACE];
        chain[0] = 0xFF;
        chain[1] = 0x3E;
        let mut not_object = object;
        not_object.marker = Some(chain);
        assert!(s.add(&mut image, &[], &[not_object]).is_err());
        assert_eq!(image, before);
        // One undo takes the object and its point away.
        s.undo(&mut image).unwrap();
        assert_eq!(image, straight(6, 10, 10));
        assert!(s.list().is_empty());
        // The point of an object deleted is not kept by the list.
        s.redo(&mut image).unwrap();
        assert_eq!(s.remove(&mut image, base.faces), Some(Changed::Structure));
        assert!(s.list().added_faces.is_empty());
        assert!(s.list().without_unused_points().added_points.is_empty());
    }

    #[test]
    fn a_wrong_add_changes_nothing() {
        let (mut image, mut s) = session();
        let before = image.clone();
        let (points, face) = new_quad(&image);
        assert!(s.add(&mut image, &[], &[]).is_err());
        // A corner at a point that is not there; two corners at one point; not a drawn face.
        let mut far = face;
        far.points[3] = 99_999;
        let mut twice = face;
        twice.points[1] = twice.points[0];
        let mut marker = face;
        marker.look.kind = 0xFF;
        for bad in [far, twice, marker] {
            assert!(s.add(&mut image, &points, &[bad]).is_err());
        }
        assert_eq!(image, before);
        assert!(!s.can_undo());
        // A triangle names its third corner for its fourth.
        let mut triangle = face;
        triangle.points[3] = triangle.points[2];
        assert!(s.add(&mut image, &points, &[triangle]).is_ok());
    }

    #[test]
    fn a_look_changes_with_the_list_checking_the_files_own() {
        let (mut image, mut s) = session();
        let vanilla = Look::of(&image.faces[2]);
        s.change_looks(&mut image, &[2, 3], |l| {
            l.with_texture(8).with_switches(0x400, 0)
        })
        .unwrap();
        assert_eq!(s.list().changed.len(), 2);
        assert_eq!(s.list().changed[&2].from, vanilla);
        assert_eq!(Look::of(&image.faces[2]).texture, 8);
        // One undo step for both faces.
        s.undo(&mut image).unwrap();
        assert!(s.list().changed.is_empty());
        assert_eq!(Look::of(&image.faces[2]), vanilla);
        s.redo(&mut image).unwrap();
        // Changed back by hand: out of the list.
        s.change_looks(&mut image, &[2], |_| vanilla).unwrap();
        assert_eq!(s.list().changed.len(), 1);
        // A marker, a taken-away face, nothing that changes: refused.
        let marker = image.faces.iter().position(|f| f[0] == 0xFF).unwrap() as u32;
        assert!(
            s.change_looks(&mut image, &[marker], |l| l.with_texture(1))
                .is_err()
        );
        s.remove(&mut image, 4).unwrap();
        assert!(
            s.change_looks(&mut image, &[4], |l| l.with_texture(1))
                .is_err()
        );
        assert!(s.change_looks(&mut image, &[0], |l| l).is_err());
        assert!(
            s.change_looks(&mut image, &[0], |l| Look { kind: 0x20, ..l })
                .is_err()
        );
    }

    #[test]
    fn a_wall_is_one_step_of_new_faces_and_the_looks_beside_it() {
        let (mut image, mut s) = session();
        let (points, face) = new_quad(&image);
        let vanilla = Look::of(&image.faces[1]);
        let walled = vanilla.with_switches(0x400, 0);
        s.add_with_looks(&mut image, &points, &[face], &[(1, walled), (2, walled)])
            .unwrap();
        assert_eq!(s.list().added_faces.len(), 1);
        assert_eq!(s.list().changed.len(), 2);
        assert_eq!(Look::of(&image.faces[1]), walled);
        s.undo(&mut image).unwrap();
        assert!(s.list().is_empty());
        assert_eq!(image, straight(6, 10, 10));
        s.redo(&mut image).unwrap();
        assert_eq!(s.list().changed.len(), 2);
        assert_eq!(s.list().added_points.len(), 4);
        // A look for something that is not a drawn face of the course refuses the whole step.
        let before = image.clone();
        let marker = image.faces.iter().position(|f| f[0] == 0xFF).unwrap() as u32;
        assert!(
            s.add_with_looks(&mut image, &[], &[], &[(marker, walled)])
                .is_err()
        );
        assert_eq!(image, before);
    }

    fn fence_line() -> Line {
        use super::super::lines::{LinePoint, Spec, Wall};
        let mut line = Line::new(
            1,
            Spec::Wall(Wall {
                texture: 3,
                ..Wall::default()
            }),
        );
        line.points = vec![
            LinePoint::new(14_000, 10_000),
            LinePoint::new(46_000, 10_000),
        ];
        line
    }

    fn built(image: &CourseImage, line: &Line) -> Made {
        use super::super::lines::{Ground, Spec, build_wall};
        let ground = Ground::new(image, |_| true);
        let Spec::Wall(f) = line.spec else {
            unreachable!()
        };
        // These tests are about the line's faces, not the snapping.
        let f = super::super::lines::Wall { snap: false, ..f };
        build_wall(
            line,
            &f,
            &ground,
            image,
            &|_| true,
            &std::collections::HashSet::new(),
        )
        .unwrap()
    }

    #[test]
    fn a_line_is_built_again_in_place_undone_and_keeps_what_was_edited_by_hand() {
        let (mut image, mut s) = session();
        let original = image.clone();
        s.set_lines(&mut image, vec![fence_line()]).unwrap();
        let line = s.line(1).unwrap().clone();
        let made = built(&image, &line);
        let first = s
            .apply_line(&mut image, 1, &made, &Extras::default())
            .unwrap();
        assert_eq!((first.made, first.replaced), (made.faces.len(), 0));
        let count = image.faces.len();
        assert_eq!(s.line(1).unwrap().owned.len(), made.faces.len());
        assert!(s.line(1).unwrap().is_built());
        assert!(s.edited_by_hand(&image, s.line(1).unwrap()).is_empty());
        // Built again: the same count, nothing piled up.
        let again = s
            .apply_line(&mut image, 1, &made, &Extras::default())
            .unwrap();
        assert_eq!(again.replaced, made.faces.len());
        assert_eq!(image.faces.len(), count);
        // A face of it edited by hand is kept, flagged, and the rest is replaced.
        let owned = s.line(1).unwrap().owned[0].face;
        s.change_looks(&mut image, &[owned], |l| l.with_first_texture(9))
            .unwrap();
        let hand = s
            .apply_line(&mut image, 1, &made, &Extras::default())
            .unwrap();
        assert_eq!(hand.kept, vec![owned]);
        assert_eq!(image.faces.len(), count + 1);
        s.undo(&mut image).unwrap();
        assert_eq!(image.faces.len(), count);
        s.undo(&mut image).unwrap();
        s.undo(&mut image).unwrap();
        s.undo(&mut image).unwrap();
        s.undo(&mut image).unwrap();
        assert_eq!(image, original);
        assert!(s.lines().is_empty());
    }

    #[test]
    fn deleting_a_face_before_a_lines_faces_numbers_them_anew() {
        let (mut image, mut s) = session();
        let (points, face) = new_quad(&image);
        s.add(&mut image, &points, &[face]).unwrap();
        s.set_lines(&mut image, vec![fence_line()]).unwrap();
        let line = s.line(1).unwrap().clone();
        let made = built(&image, &line);
        s.apply_line(&mut image, 1, &made, &Extras::default())
            .unwrap();
        let before = s.line(1).unwrap().owned.clone();
        // The added face before the line's goes: the line's numbers follow.
        let faces = s.base().faces;
        s.remove(&mut image, faces).unwrap();
        let after = &s.line(1).unwrap().owned;
        assert_eq!(after.len(), before.len());
        assert_eq!(after[0].face + 1, before[0].face);
        let before = after.clone();
        // A face of the line deleted by hand leaves the line.
        s.remove(&mut image, before[0].face).unwrap();
        assert_eq!(s.line(1).unwrap().owned.len(), before.len() - 1);
        s.undo(&mut image).unwrap();
        assert_eq!(s.line(1).unwrap().owned.len(), before.len());
        assert!(s.edited_by_hand(&image, s.line(1).unwrap()).is_empty());
        // A line taken away takes its faces with it.
        let gone = s.remove_line(&mut image, 1).unwrap();
        assert_eq!(gone.replaced, before.len());
        assert!(s.lines().is_empty());
    }

    #[test]
    fn a_line_over_the_room_of_the_game_is_refused_naming_it() {
        let (mut image, mut s) = session();
        s.set_lines(&mut image, vec![fence_line()]).unwrap();
        let mut made = built(&image, s.line(1).unwrap());
        let face = made.faces[0];
        made.faces = vec![face; super::super::check::MOST_FACES + 1];
        let why = s
            .apply_line(&mut image, 1, &made, &Extras::default())
            .unwrap_err();
        assert!(why.0.contains("Wall line 1"), "{}", why.0);
    }

    #[test]
    fn looks_changed_with_textures_of_the_stages_own_are_one_step() {
        let (mut image, mut s) = session();
        let own = ExtraTexture {
            kind: 10020,
            record: Some(Box::new([7; 0x80])),
            ..ExtraTexture::default()
        };
        let before = Look::of(&image.faces[1]);
        s.change_looks_adding(
            &mut image,
            &[1, 2],
            std::slice::from_ref(&own),
            |_, _, l| Ok(l.with_first_texture(256)),
        )
        .unwrap();
        assert_eq!(s.list().textures, std::slice::from_ref(&own));
        assert_eq!(Look::of(&image.faces[2]).texture, 256);
        // The texture is kept once however many steps name it.
        s.change_looks_adding(&mut image, &[3], std::slice::from_ref(&own), |_, _, l| {
            Ok(l.with_first_texture(256))
        })
        .unwrap();
        assert_eq!(s.list().textures.len(), 1);
        s.undo(&mut image).unwrap();
        assert_eq!(s.list().textures.len(), 1, "the first step still holds it");
        s.undo(&mut image).unwrap();
        assert!(s.list().textures.is_empty());
        assert_eq!(Look::of(&image.faces[1]), before);
        s.redo(&mut image).unwrap();
        assert_eq!(s.list().textures, [own]);
        assert_eq!(Look::of(&image.faces[1]).texture, 256);
    }
}
