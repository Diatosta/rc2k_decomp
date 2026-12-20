//! A course a program built, and the same course after the program applied the document's
//! after-build entries (its second phase): what the second phase did, said as an edit list over the
//! first phase's course. The second phase keeps the first one's numbers (a face taken away is given
//! the type byte nothing draws, a moved corner is a moved point, a new face or point stands after the
//! last), so the editor shows the change as it shows an edit list of a stage: looks, moved points
//! and hidden faces in the scene as it is, added faces by making the scene again. A second phase
//! that does not keep the numbers is not an edit list: the editor then begins again from its course.

use super::EditError;
use super::edits::{
    Base, EditList, LightChange, LookChange, OpacityChange, PointMove, removal_key,
};
use super::image::{CourseImage, DRAWN_BELOW, FaceBytes, MARKER, dword, is_drawn, set_dword};
use super::look::{AddedFace, Look, OBJECT_GROUND, OBJECT_YAW, is_object, lights_of, put_lights};
use super::over::{opacity_of, put_opacity};

/// What the second phase did to the first phase's course, as an edit list and the faces it pointed
/// at other points.
#[derive(Clone, Debug)]
pub struct Rebuilt {
    /// The looks changed, the points moved and added, the faces hidden and added.
    pub list: EditList,
    /// The faces of the first phase whose corners are other points now (a corner moved apart from
    /// the faces that shared it is a new point of its own), each with the numbers of its four
    /// corner points as the second phase has them.
    pub repointed: Vec<(u32, [u32; 4])>,
    /// The objects of the first phase that stand elsewhere or turn otherwise now (the second phase
    /// moved the object on a point of its own, or turned it): each with its record as the second
    /// phase has it.
    pub objects: Vec<(u32, FaceBytes)>,
}

impl Rebuilt {
    /// The faces' corners as the second phase points them, put in `image`.
    pub fn put_corners(&self, image: &mut CourseImage) {
        for &(n, corners) in &self.repointed {
            if let Some(face) = image.faces.get_mut(n as usize) {
                for (k, &p) in corners.iter().enumerate() {
                    set_dword(face, CORNERS_AT + 4 * k, p);
                }
            }
        }
        for &(n, record) in &self.objects {
            if let Some(face) = image.faces.get_mut(n as usize) {
                *face = record;
            }
        }
    }
}

/// The edit list that turns `base`, the first phase's course, into `edited`, the second phase's.
/// Refused, in words: the second phase took faces or points away, or changed a face of the first
/// phase in more than its look (or its being hidden), or added a face the list cannot hold, or
/// pointed a face at other points.
pub fn edits_between(base: &CourseImage, edited: &CourseImage) -> Result<EditList, EditError> {
    let Rebuilt {
        list,
        repointed,
        objects,
    } = rebuild_between(base, edited)?;
    if let Some(n) = repointed
        .first()
        .map(|&(n, _)| n)
        .or_else(|| objects.first().map(|&(n, _)| n))
    {
        return Err(EditError::new(format!(
            "the second phase changed face {n} in more than its look or its being hidden"
        )));
    }
    Ok(list)
}

/// `edits_between`, a face of the first phase pointed at other points allowed: those faces are
/// listed besides the edit list.
pub fn rebuild_between(base: &CourseImage, edited: &CourseImage) -> Result<Rebuilt, EditError> {
    if edited.faces.len() < base.faces.len() || edited.points.len() < base.points.len() {
        return Err(EditError::new(format!(
            "the second phase left {} faces and {} points of the first phase's {} and {}",
            edited.faces.len(),
            edited.points.len(),
            base.faces.len(),
            base.points.len()
        )));
    }
    let mut list = EditList::new(0);
    for (n, (from, to)) in base.points.iter().zip(&edited.points).enumerate() {
        if from != to {
            list.moved.insert(
                n as u32,
                PointMove {
                    from: *from,
                    to: *to,
                },
            );
        }
    }
    list.added_points = edited.points[base.points.len()..].to_vec();
    let mut repointed = Vec::new();
    let mut objects = Vec::new();
    for (n, (from, to)) in base.faces.iter().zip(&edited.faces).enumerate() {
        if from == to {
            continue;
        }
        let n = n as u32;
        // The face as it is but for its corners: what is left over is a look or a hiding.
        let mut from = *from;
        // A face the second phase also took away may have been pointed at other points on the way
        // (a corner merged, then the face deleted): its corners are folded in first, so what is left
        // is its being hidden.
        let hidden = to[0] >= DRAWN_BELOW && to[0] != MARKER;
        if is_drawn(&from) && (is_drawn(to) || hidden) {
            let corners: [u32; 4] = std::array::from_fn(|k| dword(to, CORNERS_AT + 4 * k));
            if corners.iter().any(|&p| p as usize >= edited.points.len()) {
                return Err(EditError::new(format!(
                    "the second phase pointed face {n} at a point that is not there"
                )));
            }
            if corners != std::array::from_fn(|k| dword(&from, CORNERS_AT + 4 * k)) {
                for (k, &p) in corners.iter().enumerate() {
                    set_dword(&mut from, CORNERS_AT + 4 * k, p);
                }
                repointed.push((n, corners));
            }
        }
        // A face the second phase took away may have been given another look on the way (a
        // picture, switches, a light entry over a place or a fade, then the face deleted): what it
        // looked like does not show, and what is left is its being hidden.
        if is_drawn(&from) && hidden {
            // Its look read as the drawn face it was (the high bits of its textures are read only
            // from a drawn face's record).
            let mut was = *to;
            was[0] = from[0];
            Look::of(&was).put(&mut from);
            put_lights(&mut from, lights_of(to));
            put_opacity(&mut from, opacity_of(to));
        }
        // The corner lights the second phase changed (a document's light entries) are a list of
        // their own; what is left is a look or a hiding.
        if is_drawn(&from) && is_drawn(to) && lights_of(&from) != lights_of(to) {
            list.lit.insert(
                n,
                LightChange {
                    from: lights_of(&from),
                    to: lights_of(to),
                },
            );
            put_lights(&mut from, lights_of(to));
        }
        // So is the opacity of the picture over the face's own (a face whose second picture the
        // second phase took away or gave has its corners' opacities changed with the look).
        if is_drawn(&from) && is_drawn(to) && opacity_of(&from) != opacity_of(to) {
            list.opacity.insert(
                n,
                OpacityChange {
                    from: opacity_of(&from),
                    to: opacity_of(to),
                },
            );
            put_opacity(&mut from, opacity_of(to));
        }
        let from = &from;
        if from == to {
            continue;
        }
        if is_object(from) {
            // An object moved or turned: its point, its turn and the ground it stands on are all
            // that differ (an object moved and then taken away is taken away).
            let mut same = *from;
            set_dword(&mut same, CORNERS_AT, dword(to, CORNERS_AT));
            same[OBJECT_YAW] = to[OBJECT_YAW];
            set_dword(&mut same, OBJECT_GROUND, dword(to, OBJECT_GROUND));
            if is_object(to)
                && same == *to
                && (dword(to, CORNERS_AT) as usize) < edited.points.len()
            {
                objects.push((n, *to));
                continue;
            }
            if is_hidden_copy(&same, to) {
                list.removed.insert(n, removal_key(from));
                continue;
            }
        }
        if is_hidden_copy(from, to) {
            list.removed.insert(n, removal_key(from));
        } else if let Some(change) = look_change(from, to) {
            list.changed.insert(n, change);
        } else {
            let differ: Vec<String> = (0..from.len())
                .filter(|&k| from[k] != to[k])
                .map(|k| format!("{k}: {:02x} to {:02x}", from[k], to[k]))
                .collect();
            return Err(EditError::new(format!(
                "the second phase changed face {n} in more than its look or its being hidden (bytes {})",
                differ.join(", ")
            )));
        }
    }
    let total_points = edited.points.len();
    for (n, face) in edited.faces[base.faces.len()..].iter().enumerate() {
        // A face the second phase added and took away again (an object moved twice leaves its first
        // copy so) is nothing to add: the editor's own course has no such face.
        if face[0] >= DRAWN_BELOW && face[0] != MARKER {
            continue;
        }
        let added = AddedFace::whole(face);
        let corners = added.corners();
        if !(is_drawn(face) || is_object(face))
            || &added.to_bytes() != face
            || added.points[..corners]
                .iter()
                .any(|&p| p as usize >= total_points)
        {
            let hex: String = face.iter().take(16).map(|b| format!("{b:02x}")).collect();
            return Err(EditError::new(format!(
                "the second phase added face {} that is not a drawn face or an object the editor can hold (its record begins {hex}; {} points)",
                base.faces.len() + n,
                total_points
            )));
        }
        let key = (base.faces.len() + n) as u32;
        list.added_faces.push(AddedFace {
            picture: edited.pictures.get(&key).copied(),
            over_picture: edited
                .pictures
                .get(&(key | crate::race::extended_course::OVER_PICTURE))
                .copied(),
            ..added
        });
    }
    if list.adds() {
        list.base = Some(Base::of(base));
    }
    Ok(Rebuilt {
        list,
        repointed,
        objects,
    })
}

/// Where a drawn face's four corner points are in its bytes.
const CORNERS_AT: usize = 4;

/// Whether `to` is `from` taken away: the same face (or object) with a type byte nothing draws and
/// no marker uses (the editor's own scene hides faces so).
fn is_hidden_copy(from: &FaceBytes, to: &FaceBytes) -> bool {
    let mut hidden = *from;
    hidden[0] = to[0];
    (is_drawn(from) || is_object(from)) && to[0] >= DRAWN_BELOW && to[0] != MARKER && *to == hidden
}

/// The look change that turns `from` into `to`, when the look is all that differs.
fn look_change(from: &FaceBytes, to: &FaceBytes) -> Option<LookChange> {
    if !is_drawn(from) || !is_drawn(to) {
        return None;
    }
    let (before, after) = (Look::of(from), Look::of(to));
    let mut same = *from;
    after.put(&mut same);
    (same == *to && after.kind < DRAWN_BELOW).then_some(LookChange {
        from: before,
        to: after,
    })
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::super::image::{UNIT, set_dword_for_tests as set_dword};
    use super::*;

    fn course() -> CourseImage {
        straight(4, 0, 0)
    }

    #[test]
    fn a_course_that_is_the_same_has_no_edits() {
        let image = course();
        assert!(edits_between(&image, &image).unwrap().is_empty());
    }

    #[test]
    fn looks_moved_points_and_hidden_faces_are_edits_of_the_first_phases_numbers() {
        let base = course();
        let mut edited = base.clone();
        edited.faces[1][1] = 9;
        edited.faces[2][0] = 0x80;
        edited.points[3][1] += UNIT;
        let list = edits_between(&base, &edited).unwrap();
        assert_eq!(list.changed.keys().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(list.changed[&1].to.texture, 9);
        assert_eq!(list.removed.keys().copied().collect::<Vec<_>>(), [2]);
        assert_eq!(list.moved.keys().copied().collect::<Vec<_>>(), [3]);
        assert!(!list.adds());
        // The list applied to the first phase's course is the second phase's, the hidden face kept.
        let mut applied = base.clone();
        list.apply_keeping_removed(&mut applied).unwrap();
        assert_eq!(applied.points, edited.points);
        assert_eq!(applied.faces[1], edited.faces[1]);
    }

    #[test]
    fn faces_and_points_added_after_the_last_are_added_to_the_list() {
        let base = course();
        let mut edited = base.clone();
        let at = edited.points.len() as u32;
        edited.points.push([0, 60 * UNIT, 0]);
        let mut face = [0u8; super::super::image::FACE];
        face[1] = 3;
        for (k, p) in [0, 1, at, at].into_iter().enumerate() {
            set_dword(&mut face, 4 + 4 * k, p);
        }
        edited.faces.push(face);
        let list = edits_between(&base, &edited).unwrap();
        assert_eq!(list.added_points, [[0, 60 * UNIT, 0]]);
        assert_eq!(list.added_faces.len(), 1);
        assert_eq!(list.base, Some(Base::of(&base)));
        let mut applied = base.clone();
        list.apply_keeping_removed(&mut applied).unwrap();
        assert_eq!(applied.faces, edited.faces);
        assert_eq!(applied.points, edited.points);
    }

    #[test]
    fn a_face_pointed_at_a_point_of_its_own_is_listed_apart_from_the_edits() {
        let base = course();
        let mut edited = base.clone();
        // A corner moved apart from the faces that shared it: a new point, the face's corner now it.
        let at = edited.points.len() as u32;
        let mut moved = edited.points[1];
        moved[1] += UNIT;
        edited.points.push(moved);
        set_dword(&mut edited.faces[1], 8, at);
        // The same face is also given another picture.
        edited.faces[1][1] = 9;
        let rebuilt = rebuild_between(&base, &edited).unwrap();
        assert_eq!(rebuilt.repointed.len(), 1);
        assert_eq!(rebuilt.repointed[0].0, 1);
        assert_eq!(rebuilt.repointed[0].1[1], at);
        assert_eq!(rebuilt.list.added_points, [moved]);
        assert_eq!(
            rebuilt.list.changed.keys().copied().collect::<Vec<_>>(),
            [1]
        );
        // The list and the corners put in the first phase's course are the second phase's.
        let mut applied = base.clone();
        rebuilt.list.apply_keeping_removed(&mut applied).unwrap();
        rebuilt.put_corners(&mut applied);
        assert_eq!(applied.faces, edited.faces);
        assert_eq!(applied.points, edited.points);
        // The strict form still refuses a second phase that does not keep the faces' corners.
        assert!(
            edits_between(&base, &edited)
                .unwrap_err()
                .0
                .contains("more than its look")
        );
    }

    #[test]
    fn a_second_picture_taken_away_with_its_opacity_is_a_look_and_an_opacity_change() {
        // The first phase's face has a picture over its own, shown whole at three corners.
        let mut base = course();
        let over = Look::of(&base.faces[1]).with_second(0x83);
        over.put(&mut base.faces[1]);
        put_opacity(&mut base.faces[1], [0xFF, 0xFF, 0xFF, 0xF9]);
        // The second phase takes the picture away: no second picture, no opacity.
        let mut edited = base.clone();
        Look::of(&edited.faces[1])
            .without_second()
            .put(&mut edited.faces[1]);
        put_opacity(&mut edited.faces[1], [0; 4]);
        let rebuilt = rebuild_between(&base, &edited).unwrap();
        assert_eq!(
            rebuilt.list.changed.keys().copied().collect::<Vec<_>>(),
            [1]
        );
        assert_eq!(
            rebuilt.list.opacity[&1],
            OpacityChange {
                from: [0xFF, 0xFF, 0xFF, 0xF9],
                to: [0; 4],
            }
        );
        let mut applied = base.clone();
        rebuilt.list.apply_keeping_removed(&mut applied).unwrap();
        assert_eq!(applied.faces, edited.faces);
        // The opacity alone is an edit too.
        let mut fainter = base.clone();
        put_opacity(&mut fainter.faces[1], [0x40, 0xFF, 0xFF, 0xF9]);
        let rebuilt = rebuild_between(&base, &fainter).unwrap();
        assert!(rebuilt.list.changed.is_empty());
        assert_eq!(rebuilt.list.opacity[&1].to, [0x40, 0xFF, 0xFF, 0xF9]);
        // The bits beside the fourth opacity that say which way the face is for are not opacity.
        let mut other_way = base.clone();
        other_way.faces[1][0x25] ^= super::super::over::WAY_BITS;
        assert!(rebuild_between(&base, &other_way).is_err());
    }

    #[test]
    fn a_face_pointed_at_a_point_that_is_not_there_is_refused() {
        let base = course();
        let mut edited = base.clone();
        set_dword(&mut edited.faces[1], 8, 9999);
        let why = rebuild_between(&base, &edited).unwrap_err().0;
        assert!(why.contains("not there"), "{why}");
    }

    #[test]
    fn a_second_phase_that_does_not_keep_the_numbers_is_refused_with_the_reason() {
        let base = course();
        let mut fewer = base.clone();
        fewer.faces.pop();
        let mut other_corner = base.clone();
        set_dword(&mut other_corner.faces[0], 4, 5);
        let mut object_gone = base.clone();
        let last = object_gone.faces.len() - 1;
        object_gone.faces[last][1] = 6;
        // A face made a marker is not a hidden face: markers mean objects.
        let mut made_marker = base.clone();
        made_marker.faces[0][0] = MARKER;
        let mut added_far = base.clone();
        let mut face = base.faces[0];
        set_dword(&mut face, 4, 9999);
        added_far.faces.push(face);
        for (edited, what) in [
            (fewer, "left"),
            (other_corner, "more than its look"),
            (object_gone, "more than its look"),
            (made_marker, "more than its look"),
            (added_far, "added face"),
        ] {
            let why = edits_between(&base, &edited).unwrap_err().0;
            assert!(why.contains(what), "{what}: {why}");
        }
    }

    /// An object of slot 5 on a point of its own, added to `image`.
    fn put_object(image: &mut CourseImage) -> usize {
        let point = image.points.len() as u32;
        image.points.push([0, 40 * UNIT, 0]);
        let mut record = [0u8; super::super::image::FACE];
        record[0] = MARKER;
        record[1] = 5;
        set_dword(&mut record, 4, point);
        image.faces.push(record);
        image.faces.len() - 1
    }

    #[test]
    fn an_object_taken_away_and_one_put_are_edits_of_the_first_phases_numbers() {
        let mut base = course();
        let there = put_object(&mut base);
        // The second phase moves the object: the original is hidden, a copy stands at the end.
        let mut edited = base.clone();
        edited.faces[there][0] = 0x80;
        let copy = put_object(&mut edited);
        let list = edits_between(&base, &edited).unwrap();
        assert_eq!(
            list.removed.keys().copied().collect::<Vec<_>>(),
            [there as u32]
        );
        assert_eq!(
            list.removed[&(there as u32)],
            removal_key(&base.faces[there])
        );
        assert_eq!(list.added_faces.len(), 1);
        assert_eq!(list.added_faces[0].marker, Some(edited.faces[copy]));
        let mut applied = base.clone();
        list.apply_keeping_removed(&mut applied).unwrap();
        assert_eq!(applied.faces.len(), edited.faces.len());
        assert_eq!(applied.points, edited.points);
        // A marker whose record changes in anything else is no edit.
        let mut turned = base.clone();
        turned.faces[there][8] = 9;
        assert!(edits_between(&base, &turned).is_err());
    }

    #[test]
    fn an_object_moved_twice_leaves_its_first_copy_out_of_the_list() {
        let mut base = course();
        let there = put_object(&mut base);
        let mut edited = base.clone();
        edited.faces[there][0] = 0x80;
        let first = put_object(&mut edited);
        edited.faces[first][0] = 0x80;
        let second = put_object(&mut edited);
        let list = edits_between(&base, &edited).unwrap();
        // The original is taken away and the last copy is added; the copy taken away again is not.
        assert_eq!(
            list.removed.keys().copied().collect::<Vec<_>>(),
            [there as u32]
        );
        assert_eq!(list.added_faces.len(), 1);
        assert_eq!(list.added_faces[0].marker, Some(edited.faces[second]));
        let mut applied = base.clone();
        list.apply_keeping_removed(&mut applied).unwrap();
        assert_eq!(applied.faces.len(), edited.faces.len() - 1);
        assert_eq!(applied.faces.last(), edited.faces.last());
        // The list is a file's text and reads back.
        assert_eq!(&EditList::parse(&list.to_text()).unwrap(), &list);
    }

    #[test]
    fn an_object_moved_or_turned_in_place_is_listed_apart_from_the_edits() {
        let mut base = course();
        let there = put_object(&mut base);
        let mut edited = base.clone();
        let point = edited.points.len() as u32;
        edited.points.push([UNIT, 40 * UNIT, 2 * UNIT]);
        set_dword(&mut edited.faces[there], 4, point);
        edited.faces[there][8] = 64;
        set_dword(&mut edited.faces[there], 0x3C, 3);
        let rebuilt = rebuild_between(&base, &edited).unwrap();
        assert_eq!(rebuilt.objects, [(there as u32, edited.faces[there])]);
        assert!(rebuilt.list.removed.is_empty() && rebuilt.list.added_faces.is_empty());
        assert_eq!(rebuilt.list.added_points, [[UNIT, 40 * UNIT, 2 * UNIT]]);
        let mut shown = base.clone();
        rebuilt.list.apply_keeping_removed(&mut shown).unwrap();
        rebuilt.put_corners(&mut shown);
        assert_eq!(shown.faces, edited.faces);
        // The plain edit list holds no such change.
        assert!(edits_between(&base, &edited).is_err());
        // A record changed in anything else is none of this.
        let mut other = base.clone();
        other.faces[there][1] = 9;
        assert!(rebuild_between(&base, &other).is_err());
        // An object turned and then taken away is taken away.
        let mut gone = base.clone();
        gone.faces[there][8] = 64;
        gone.faces[there][0] = 0x80;
        let rebuilt = rebuild_between(&base, &gone).unwrap();
        assert_eq!(
            rebuilt.list.removed.keys().copied().collect::<Vec<_>>(),
            [there as u32]
        );
        assert!(rebuilt.objects.is_empty());
    }

    #[test]
    fn a_face_merged_and_then_deleted_is_a_hidden_face_whose_corners_moved() {
        let base = course();
        let mut edited = base.clone();
        let at = edited.points.len() as u32;
        let mut moved = edited.points[1];
        moved[1] += UNIT;
        edited.points.push(moved);
        set_dword(&mut edited.faces[1], 8, at);
        edited.faces[1][0] = 0x80;
        let rebuilt = rebuild_between(&base, &edited).unwrap();
        assert_eq!(
            rebuilt.list.removed.keys().copied().collect::<Vec<_>>(),
            [1]
        );
        assert_eq!(rebuilt.repointed.len(), 1);
    }

    #[test]
    fn a_face_lit_faded_or_given_a_picture_and_then_deleted_is_a_hidden_face() {
        let base = course();
        let mut edited = base.clone();
        put_lights(&mut edited.faces[1], [0x14, 0x20, 0x30, 0x40]);
        put_opacity(&mut edited.faces[2], [10, 20, 30, 40]);
        // A texture past the 256th keeps its high bits in a byte of its own.
        let look = Look::of(&edited.faces[3]).with_texture(0x107);
        look.put(&mut edited.faces[3]);
        for face in &mut edited.faces[1..=3] {
            face[0] = 0x80;
        }
        let list = edits_between(&base, &edited).unwrap();
        assert_eq!(list.removed.keys().copied().collect::<Vec<_>>(), [1, 2, 3]);
        assert!(list.lit.is_empty() && list.opacity.is_empty());
        // A drawn face whose light changed is still listed as lit.
        let mut lit = base.clone();
        put_lights(&mut lit.faces[1], [0x14, 0x20, 0x30, 0x40]);
        assert_eq!(edits_between(&base, &lit).unwrap().lit.len(), 1);
    }

    #[test]
    fn corner_lights_the_second_phase_changed_are_listed_as_lights() {
        let base = course();
        let mut edited = base.clone();
        let mut lights = lights_of(&edited.faces[1]);
        lights[2] = lights[2].wrapping_add(40);
        put_lights(&mut edited.faces[1], lights);
        edited.faces[1][1] = 9;
        let list = edits_between(&base, &edited).unwrap();
        assert_eq!(list.lit.keys().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(list.lit[&1].to, lights);
        assert_eq!(list.changed.keys().copied().collect::<Vec<_>>(), [1]);
        let mut applied = base.clone();
        list.apply_keeping_removed(&mut applied).unwrap();
        assert_eq!(applied.faces[1], edited.faces[1]);
    }
}
