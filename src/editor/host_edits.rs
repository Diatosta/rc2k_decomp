//! The editor's own tools in a mode that takes their edits over (a course a mod's program builds):
//! what a tool made (faces laid, an object put, objects moved or taken away) is said to the mode as
//! one host edit, which its program turns into entries of its document. Nothing is added to the
//! editor's own session: the course the program makes of the entries is what the editor shows.
//!
//! A tool that adds faces gives its result as a `Plan` (`rc2k_core::stage_edit::build`) and calls
//! `laid`, whatever the tool is; the mode's `HostEdits::ADD_FACES` says it takes them.

use super::state::Editor;
use rc2k_core::stage_edit::build::Plan;
use rc2k_core::stage_edit::image::{Point, UNIT, dword};
use rc2k_core::stage_edit::look::{AddedFace, Look, is_object};
use rc2k_program::editor::calls::{
    HostEditIn, LaidFace, MOST_LAID, MOST_OBJECTS, PutObject, SwitchChange,
};
use rc2k_program::editor::mode::HostEdits;
use std::collections::BTreeMap;

/// The places (course units) of the objects among `faces`: what names an object to a mode, whose
/// document holds no face numbers.
pub(super) fn object_places(editor: &Editor, faces: &[u32]) -> Vec<Point> {
    faces
        .iter()
        .filter_map(|&n| {
            let face = editor.image.faces.get(n as usize)?;
            is_object(face).then_some(())?;
            editor.image.points.get(dword(face, 4) as usize).copied()
        })
        .collect()
}

/// Whether face `n` is an object standing on the course.
pub(super) fn is_object_face(editor: &Editor, n: u32) -> bool {
    editor.image.faces.get(n as usize).is_some_and(is_object)
}

/// The objects among `faces` taken away. The drawn faces among them are the caller's. Returns
/// whether the mode was asked.
pub(super) fn take_away_objects(editor: &mut Editor, faces: &[u32]) -> bool {
    let at = object_places(editor, faces);
    if at.is_empty() {
        return false;
    }
    if at.len() > MOST_OBJECTS {
        editor.refuse(format!(
            "not taken away: {MOST_OBJECTS} objects at most in one step"
        ));
        return true;
    }
    editor.ask_mode(HostEditIn::ObjectsAway { at });
    true
}

/// The objects among the selected faces moved by `by` (and turned to `turn` degrees). Returns
/// whether the mode was asked.
pub(super) fn move_objects(editor: &mut Editor, by: Point, turn: Option<i32>) -> bool {
    let faces: Vec<u32> = editor.selected.iter().copied().collect();
    let at = object_places(editor, &faces);
    if at.is_empty() {
        return false;
    }
    if at.len() > MOST_OBJECTS {
        editor.refuse(format!(
            "not moved: {MOST_OBJECTS} objects at most in one step"
        ));
        return true;
    }
    editor.follow_objects = at
        .iter()
        .map(|p| std::array::from_fn(|k| p[k].saturating_add(by[k])))
        .collect();
    editor.ask_mode(HostEditIn::ObjectsMoved { at, by, turn });
    true
}

/// How far, in course units, an object's place may be from the one a step named for it to be the one
/// picked (a document keeps places in whole millimetres).
const FOLLOW_WITHIN: i64 = 1 << 11;

/// The objects standing where the last step put or moved them are picked: the faces they were
/// (taken away now) are not.
pub(super) fn pick_followed(editor: &mut Editor) {
    let places = std::mem::take(&mut editor.follow_objects);
    if places.is_empty() {
        return;
    }
    let mut picked: Vec<u32> = Vec::new();
    for want in places {
        let found = editor
            .image
            .faces
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, face)| is_object(face))
            .find(|(_, face)| {
                editor
                    .image
                    .points
                    .get(dword(*face, 4) as usize)
                    .is_some_and(|p| {
                        (0..3)
                            .all(|k| (i64::from(p[k]) - i64::from(want[k])).abs() <= FOLLOW_WITHIN)
                    })
            })
            .map(|(n, _)| n as u32);
        picked.extend(found);
    }
    if !picked.is_empty() {
        editor.selected = picked.into_iter().collect();
        editor.sync_corners();
    }
}

/// An object of the New object tool's choice put at `at` (course units), turned `degrees`.
pub(super) fn put_object(
    editor: &mut Editor,
    entry: &super::objects::Entry,
    at: Point,
    degrees: f64,
) {
    if entry.from_mod.is_some() {
        editor.refuse(
            "not put: a model a mod adds cannot be put in a course a mod's program builds yet",
        );
        return;
    }
    let turn = (degrees.round() as i32).rem_euclid(360);
    editor.ask_mode(HostEditIn::PutObject(PutObject {
        kind: entry.choice.kind,
        at,
        turn,
        record: entry.choice.record.to_vec(),
        skins: entry
            .skins
            .iter()
            .map(|&(kind, picture)| [u32::from(kind), picture])
            .collect(),
        pictures: entry.places.clone(),
    }));
    editor.follow_objects = vec![at];
    editor.message = format!(
        "object {} put at {:.1}, {:.1}, {:.1} m (Ctrl+Z takes it back)",
        entry.choice.kind,
        f64::from(at[0]) / f64::from(UNIT),
        f64::from(at[1]) / f64::from(UNIT),
        f64::from(at[2]) / f64::from(UNIT)
    );
}

/// What a tool's plan made (faces, and the looks it changes on faces of the course), said to the
/// mode as one edit. Refused, with the reason: a plan the mode cannot lay (too many faces, a look
/// changed in more than its switches, a picture the course's table has no kind for).
pub(super) fn laid(editor: &mut Editor, plan: &Plan, what: &str) {
    match laid_edit(editor, plan) {
        Ok(edit) => {
            editor.ask_mode(edit);
            editor.message = format!("{what} (Ctrl+Z takes it back)");
            editor.refusal = None;
        }
        Err(why) => editor.refuse(format!("not made: {why}")),
    }
}

/// The host edit a plan is, or why it is none.
fn laid_edit(editor: &Editor, plan: &Plan) -> Result<HostEditIn, String> {
    if plan.faces.len() > MOST_LAID {
        return Err(format!(
            "a mod's course takes {MOST_LAID} faces at most in one step: this makes {}",
            plan.faces.len()
        ));
    }
    let table = editor.texture_table();
    let kind_of = |texture: u16| -> Result<u32, String> {
        if texture == 0 {
            return Ok(0);
        }
        table
            .get(usize::from(texture))
            .copied()
            .ok_or_else(|| format!("the course has no texture {texture}"))
    };
    let have = editor.image.points.len();
    let place = |p: u32| -> Result<Point, String> {
        let p = p as usize;
        match p.checked_sub(have) {
            None => editor.image.points.get(p).copied(),
            Some(new) => plan.points.get(new).copied(),
        }
        .ok_or_else(|| "a corner names a point that is not there".to_owned())
    };
    let mut faces = Vec::with_capacity(plan.faces.len());
    for face in &plan.faces {
        faces.push(laid_face(face, &kind_of, &place)?);
    }
    // The faces of the course whose look the tool changes: only their switches (the ground made
    // solid beside a wall) are said.
    let mut by_bits: BTreeMap<(u16, u16), Vec<u32>> = BTreeMap::new();
    for &(n, look) in &plan.looks {
        let bytes = editor
            .image
            .faces
            .get(n as usize)
            .ok_or("a face the tool changes is not there")?;
        let now = Look::of(bytes);
        if (Look {
            switches: now.switches,
            ..look
        }) != now
        {
            return Err(
                "the tool changes more than the switches of the faces beside what it made, which a mod's course takes no other way"
                    .to_owned(),
            );
        }
        let (set, clear) = (look.switches & !now.switches, now.switches & !look.switches);
        if set | clear != 0 {
            by_bits.entry((set, clear)).or_default().push(n);
        }
    }
    let switches = by_bits
        .into_iter()
        .map(|((set, clear), faces)| SwitchChange { set, clear, faces })
        .collect();
    Ok(HostEditIn::Laid { faces, switches })
}

/// One face of a plan as the mode takes it: its corners' places, its record and the kinds of its
/// pictures.
fn laid_face(
    face: &AddedFace,
    kind_of: &dyn Fn(u16) -> Result<u32, String>,
    place: &dyn Fn(u32) -> Result<Point, String>,
) -> Result<LaidFace, String> {
    if face.marker.is_some() {
        return Err("an object is put by the New object tool".to_owned());
    }
    let corners = if face.is_triangle() { 3 } else { 4 };
    let mut places = Vec::with_capacity(corners);
    for &p in &face.points[..corners] {
        places.push(place(p)?);
    }
    let mut record = face.to_bytes();
    // The corners and the pictures' numbers are the mode's: the kinds say which pictures.
    for k in 0..4 {
        record[4 + 4 * k..8 + 4 * k].fill(0);
    }
    Ok(LaidFace {
        corners: places,
        record: record.to_vec(),
        texture: kind_of(face.look.texture)?,
        over: kind_of(face.look.second_texture)?,
    })
}

/// Whether the open mode takes the edits of tools that add faces.
pub(super) fn takes_faces(editor: &Editor) -> bool {
    editor.mode_takes(HostEdits::ADD_FACES)
}

/// Whether the open mode takes the edits of objects.
pub(super) fn takes_objects(editor: &Editor) -> bool {
    editor.mode_takes(HostEdits::OBJECTS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(points: [u32; 4], texture: u16) -> AddedFace {
        AddedFace::new(
            Look {
                kind: 0,
                texture,
                switches: 0x80,
                second_kind: 0,
                second_texture: 0,
            },
            points,
            None,
        )
    }

    #[test]
    fn a_face_is_said_by_its_corners_places_and_its_pictures_kinds() {
        let places = [[0, 0, 0], [10, 0, 0], [10, 0, 10], [0, 0, 10]];
        let place = |p: u32| places.get(p as usize).copied().ok_or("no point".to_owned());
        let kind = |t: u16| Ok(u32::from(t) * 100);
        let laid = laid_face(&face([0, 1, 3, 2], 7), &kind, &place).unwrap();
        assert_eq!(laid.corners, [places[0], places[1], places[3], places[2]]);
        assert_eq!((laid.texture, laid.over), (700, 0));
        assert_eq!(laid.record.len(), 64);
        // The corners' point numbers are the mode's: none stays in the record.
        assert!(laid.record[4..20].iter().all(|&b| b == 0));
        // A triangle has three corners.
        let triangle = laid_face(&face([0, 1, 2, 2], 7), &kind, &place).unwrap();
        assert_eq!(triangle.corners.len(), 3);
        // A point the course and the plan do not have refuses the face.
        assert!(laid_face(&face([0, 1, 9, 9], 7), &kind, &place).is_err());
    }
}
