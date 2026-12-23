//! The `object` entries of the joins file: objects of any kind of the game put on the finished
//! course. Each takes a slot of the course's table of objects for its kind (a free one when the
//! stages have none of the kind), has its pictures put in the places of the first stage's picture
//! lists that are empty, and stands as a marker on the ground face under it.
//!
//! An object is left out, with a note, when no face lies under its place or the table has no slot
//! left; the build goes on.

use crate::course::{CourseImage, FACE, FaceBytes, MARKER, UNIT, is_object, set_dword};
use crate::inspect::{face_under, ground_under};
use crate::joins::ObjectText;
use crate::prefs::Plan;

/// Where an object's record keeps its point, its turn, and the ground face it stands on.
const POINT_AT: usize = 4;
const YAW_AT: usize = 8;
const GROUND_AT: usize = 0x3C;

/// What putting the objects did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Put {
    /// How many stand on the course.
    pub placed: usize,
    /// Why the others do not, a line each.
    pub notes: Vec<String>,
    /// The objects that were not put, by their number in the list given, with the reason.
    pub failed: Vec<(usize, String)>,
}

/// The objects put on `course`, whose table of objects and picture lists are `plan`'s.
pub fn put(course: &mut CourseImage, plan: &mut Plan, objects: &[ObjectText]) -> Put {
    let mut out = Put::default();
    for (n, object) in objects.iter().enumerate() {
        let name = format!("object {} (entry {})", object.kind, n + 1);
        let Some(slot) = plan.slot_for_kind(object.kind) else {
            let why = "the course's table of objects has no slot left for its kind: not put";
            out.notes.push(format!("{name}: {why}"));
            out.failed.push((n, why.to_owned()));
            continue;
        };
        let among: Vec<usize> = (0..course.faces.len()).collect();
        // The ground the car drives on; where there is none the face the object was put on.
        let Some((_, ground)) = ground_under(course, &among, object.at, None)
            .or_else(|| face_under(course, &among, object.at))
        else {
            let why = format!(
                "no face under {:.1}, {:.1}, {:.1} to stand on: not put",
                object.at[0], object.at[1], object.at[2]
            );
            out.notes.push(format!("{name}: {why}"));
            out.failed.push((n, why));
            continue;
        };
        for &[kind, picture] in &object.skins {
            plan.put_skin(kind, picture);
        }
        for &picture in &object.pictures {
            if !plan.add_picture(picture) {
                out.notes.push(format!(
                    "{name}: no room to load picture {picture} with the course"
                ));
            }
        }
        let mut record = object
            .record_bytes()
            .or_else(|| template(course, plan, object.kind))
            .unwrap_or([0; FACE]);
        let point = course.points.len() as u32;
        course.points.push(
            object
                .at
                .map(|metres| (metres * f64::from(UNIT)).round() as i32),
        );
        record[0] = MARKER;
        record[1] = slot;
        set_dword(&mut record, POINT_AT, point);
        record[YAW_AT] = object.yaw();
        set_dword(&mut record, GROUND_AT, ground as u32);
        course.faces.push(record);
        // A face the builder made has no origin: the list of origins, when the course has one, goes on.
        if course.origin.len() + 1 == course.faces.len() {
            course.origin.push(None);
        }
        out.placed += 1;
    }
    out
}

/// The record of an object of kind `kind` standing in the course, if one does.
fn template(course: &CourseImage, plan: &Plan, kind: u32) -> Option<FaceBytes> {
    course
        .faces
        .iter()
        .find(|f| is_object(f) && plan.kind_of(f[1]) == Some(kind))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::tests::straight;

    fn object(at: [f64; 3]) -> ObjectText {
        ObjectText {
            kind: 77,
            at,
            turn: 90.0,
            record: None,
            skins: Vec::new(),
            pictures: Vec::new(),
        }
    }

    fn plan_of(course: &mut CourseImage) -> Plan {
        let mut prefs = vec![0u8; crate::game::PREFS_SIZE];
        prefs[0x500 + 4 * 5..0x500 + 4 * 5 + 4].copy_from_slice(&6u32.to_le_bytes());
        crate::prefs::plan(std::slice::from_mut(course), &[prefs], &[41]).unwrap()
    }

    #[test]
    fn an_object_stands_on_the_ground_under_it_in_a_slot_of_its_kind() {
        let mut course = straight(30, 0, 0);
        let mut plan = plan_of(&mut course);
        let faces = course.faces.len();
        let points = course.points.len();
        let put = put(&mut course, &mut plan, &[object([0.5, 50.0, 1.0])]);
        assert_eq!((put.placed, put.notes.len()), (1, 0), "{:?}", put.notes);
        assert_eq!(
            (course.faces.len(), course.points.len()),
            (faces + 1, points + 1)
        );
        let record = course.faces[faces];
        assert!(is_object(&record));
        assert_eq!(record[YAW_AT], 64);
        assert_eq!(
            u32::from_le_bytes(record[POINT_AT..POINT_AT + 4].try_into().unwrap()),
            points as u32
        );
        assert_eq!(plan.kind_of(record[1]), Some(77));
        // The ground it names is a face of the course.
        let ground = u32::from_le_bytes(record[GROUND_AT..GROUND_AT + 4].try_into().unwrap());
        assert!((ground as usize) < faces);
    }

    #[test]
    fn an_object_off_the_ground_is_left_out_with_a_note() {
        let mut course = straight(30, 0, 0);
        let mut plan = plan_of(&mut course);
        let faces = course.faces.len();
        let put = put(&mut course, &mut plan, &[object([5000.0, 0.0, 5000.0])]);
        assert_eq!(put.placed, 0);
        assert!(put.notes[0].contains("no face under"), "{:?}", put.notes);
        assert_eq!(course.faces.len(), faces);
    }

    #[test]
    fn an_objects_pictures_fill_empty_places_only() {
        let mut course = straight(30, 0, 0);
        let mut plan = plan_of(&mut course);
        let mut o = object([0.5, 50.0, 1.0]);
        o.skins = vec![[18, 311], [0x80, 211]];
        o.pictures = vec![129];
        assert!(plan.put_skin(0x80, 999));
        put(&mut course, &mut plan, &[o]);
        let word = |at: usize| u32::from_le_bytes(plan.base[at..at + 4].try_into().unwrap());
        assert_eq!(word(0x18C8 + 4 * 18), 311);
        // The place that held a picture keeps it.
        assert_eq!(word(0x18C8 + 0x200), 999);
        assert!(!plan.put_skin(0x34, 5), "no place in the lists");
        assert!(plan.extra_pictures.iter().any(|p| p.picture == 129));
    }
}
