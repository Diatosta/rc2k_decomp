//! The editor's own tools in a mode that takes their edits over (a course a mod's program builds):
//! what a tool made (faces laid, an object put, objects moved, turned, leant, sized or taken away)
//! is said to the mode as one host edit, which its program turns into entries of its document.
//! Nothing is added to the editor's own session: the course the program makes of the entries is
//! what the editor shows.
//!
//! A tool that adds faces gives its result as a `Plan` (`rc2k_core::stage_edit::build`) and calls
//! `laid`, whatever the tool is; the mode's `HostEdits::ADD_FACES` says it takes them.

use super::state::Editor;
use rc2k_core::stage_edit::build::Plan;
use rc2k_core::stage_edit::image::{Point, UNIT, dword};
use rc2k_core::stage_edit::lines::{Made, Spec};
use rc2k_core::stage_edit::look::{AddedFace, Look, is_object, object_yaw};
use rc2k_core::stage_edit::object_pose::{Pose, degrees_of_byte};
use rc2k_core::stage_edit::timeline::Owner;
use rc2k_program::editor::calls::{
    HostEditIn, LaidFace, MOST_LAID, MOST_OBJECTS, MOST_SCULPTED, PosedObject, PutObject,
    SculptedPlace, SwitchChange,
};
use rc2k_program::editor::mode::HostEdits;
use rc2k_program::editor::ops::Op;
use std::collections::BTreeMap;

/// The places (course units) of the objects among `faces`: what names an object to a mode, whose
/// document holds no face numbers. An object moved by a step the course does not show yet is named
/// where that step puts it: the document's entries apply one after the other.
pub(super) fn object_places(editor: &Editor, faces: &[u32]) -> Vec<Point> {
    faces
        .iter()
        .filter_map(|&n| {
            let face = editor.image.faces.get(n as usize)?;
            is_object(face).then_some(())?;
            let shown = editor.image.points.get(dword(face, 4) as usize).copied()?;
            Some(
                editor
                    .moving
                    .iter()
                    .find(|(from, _)| *from == shown)
                    .map_or(shown, |&(_, now)| now),
            )
        })
        .collect()
}

/// The places the shown course has the objects among `faces` at.
fn object_shown_places(editor: &Editor, faces: &[u32]) -> Vec<Point> {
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

/// Whether the objects among `faces` are more than one step of a mode takes: then the step is
/// refused, with what it would have done (`done`, "taken away").
pub(super) fn objects_refused(editor: &mut Editor, faces: &[u32], done: &str) -> bool {
    let objects = faces.iter().filter(|&&n| is_object_face(editor, n)).count();
    if objects <= MOST_OBJECTS {
        return false;
    }
    editor.refuse(format!(
        "not {done}: {objects} objects are picked, {MOST_OBJECTS} at most in one step"
    ));
    true
}

/// The objects among `faces` taken away. The drawn faces among them are the caller's. Returns
/// whether the mode was asked (or refused it).
pub(super) fn take_away_objects(editor: &mut Editor, faces: &[u32]) -> bool {
    let at = object_places(editor, faces);
    if at.is_empty() {
        return false;
    }
    if objects_refused(editor, faces, "taken away") {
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
    if objects_refused(editor, &faces, "moved") {
        return true;
    }
    let to: Vec<Point> = at
        .iter()
        .map(|p| std::array::from_fn(|k| p[k].saturating_add(by[k])))
        .collect();
    // The objects stand where the course shows them until it shows this step: the places the shown
    // course has them at lead to where they are going.
    for (&shown, &was) in object_shown_places(editor, &faces).iter().zip(&at) {
        match editor.moving.iter_mut().find(|(from, _)| *from == shown) {
            Some(entry) => entry.1 = std::array::from_fn(|k| was[k].saturating_add(by[k])),
            None => editor
                .moving
                .push((shown, std::array::from_fn(|k| was[k].saturating_add(by[k])))),
        }
    }
    editor.follow_objects = to;
    editor.ask_mode(HostEditIn::ObjectsMoved { at, by, turn });
    true
}

/// The objects (by face) turned to the yaws given, the turn each is to: told to the mode as one
/// step (objects that already face that way are left out).
pub(super) fn turn_objects(editor: &mut Editor, turns: &[(u32, u8)]) {
    if editor.laying.is_some() {
        editor.refuse("not turned: a line is being laid, wait for the course to show it");
        return;
    }
    let mut by_yaw: BTreeMap<u8, Vec<u32>> = BTreeMap::new();
    for &(face, yaw) in turns {
        let Some(bytes) = editor.image.faces.get(face as usize) else {
            continue;
        };
        if is_object(bytes) && object_yaw(bytes) != yaw {
            by_yaw.entry(yaw).or_default().push(face);
        }
    }
    if by_yaw.is_empty() {
        editor.refuse("no object to turn (or they face that way)");
        return;
    }
    let count: usize = by_yaw.values().map(Vec::len).sum();
    if count > MOST_OBJECTS {
        editor.refuse(format!(
            "not turned: {MOST_OBJECTS} objects at most in one step"
        ));
        return;
    }
    begin(editor, None, "turn objects");
    for (yaw, faces) in by_yaw {
        let at = object_places(editor, &faces);
        editor.ask_mode(HostEditIn::ObjectsMoved {
            at,
            by: [0; 3],
            turn: Some((f64::from(yaw) * 360.0 / 256.0).round() as i32),
        });
    }
    editor.modes.requests.push(super::mode::Request::LaidDone);
    editor.follow_objects = object_places(
        editor,
        &turns.iter().map(|&(face, _)| face).collect::<Vec<_>>(),
    );
    editor.message = format!("{count} object(s) turned (Ctrl+Z takes it back)");
}

/// The objects (by face) given the poses listed (the lean and size, and the turn a tip changes):
/// told to the mode as one step (objects that stand so already are left out). `done` says what
/// was done ("tipped").
pub(super) fn pose_objects(editor: &mut Editor, poses: &[(u32, Pose)], done: &str) {
    if editor.laying.is_some() {
        editor.refuse(format!(
            "not {done}: a line is being laid, wait for the course to show it"
        ));
        return;
    }
    let degrees = |byte: u8| degrees_of_byte(byte).round() as i32;
    let mut faces = Vec::new();
    let mut objects = Vec::new();
    for &(face, pose) in poses {
        let Some(bytes) = editor.image.faces.get(face as usize) else {
            continue;
        };
        if !is_object(bytes) || pose.put(bytes) == *bytes {
            continue;
        }
        let Some(&at) = object_places(editor, &[face]).first() else {
            continue;
        };
        let pose = pose.canonical();
        faces.push(face);
        objects.push(PosedObject {
            at,
            turn: degrees(pose.yaw),
            lean: degrees(pose.lean),
            lean_heading: degrees(pose.lean_heading),
            size: pose.size,
        });
    }
    if objects.is_empty() {
        editor.refuse("no object to change (or they stand so)");
        return;
    }
    if objects.len() > MOST_OBJECTS {
        editor.refuse(format!(
            "not {done}: {MOST_OBJECTS} objects at most in one step"
        ));
        return;
    }
    let count = objects.len();
    editor.ask_mode(HostEditIn::ObjectsPosed { objects });
    editor.follow_objects = object_places(editor, &faces);
    editor.message = format!("{count} object(s) {done} (Ctrl+Z takes it back)");
}

/// How far, in course units, an object's place may be from the one a step named for it to be the one
/// picked (a document keeps places in whole millimetres).
const FOLLOW_WITHIN: i64 = 1 << 11;

/// The objects standing where the last step put or moved them are picked: the faces they were
/// (taken away now) are not.
pub(super) fn pick_followed(editor: &mut Editor) {
    editor.moving.clear();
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

/// What the Lines tool or a tool that adds faces makes in a mode, told in as many calls as it
/// takes (a call holds `MOST_LAID` of each part) and joined into one step of undo.
#[derive(Debug)]
pub struct Job {
    /// The line it is for (its earlier entries are taken away first).
    line: Option<u32>,
    /// What undo says of it.
    label: String,
    /// The document's serial before the first step of the job.
    mark: u64,
    /// The entries the job has made.
    pub entries: Vec<u32>,
    /// A call or an op was refused: what was done is undone.
    pub failed: bool,
    /// The line's earlier entries are taken away: the course is waited for, then the line is built.
    waiting: bool,
}

/// What a tool's plan made (faces, and the looks it changes on faces of the course), said to the
/// mode as edits of one step. Refused, with the reason: a plan the mode cannot lay (a look changed
/// in more than its switches, a picture the course's table has no kind for).
pub(super) fn laid(editor: &mut Editor, plan: &Plan, what: &str) {
    if editor.laying.is_some() {
        editor.refuse("not made: a line is being laid, wait for the course to show it");
        return;
    }
    match laid_edit(editor, plan, &[]) {
        Ok(edit) => {
            let label = what.to_owned();
            begin(editor, None, &label);
            send(editor, edit);
            editor.message = format!("{what} (Ctrl+Z takes it back)");
            editor.refusal = None;
        }
        Err(why) => editor.refuse(format!("not made: {why}")),
    }
}

/// Edits asked of the mode as one step of its document: all of them, or none when the mode refuses
/// one (its reason is said, and the edits after it are not asked). False, with the reason, when
/// they cannot be asked now (a line is being laid) or there are none.
pub(super) fn ask_as_one_step(editor: &mut Editor, label: &str, edits: Vec<HostEditIn>) -> bool {
    if edits.is_empty() {
        editor.refuse("not changed: nothing to give");
        return false;
    }
    if editor.laying.is_some() {
        editor.refuse("not changed: a line is being laid, wait for the course to show it");
        return false;
    }
    begin(editor, None, label);
    editor.refusal = None;
    for edit in edits {
        editor.ask_mode(edit);
    }
    editor.modes.requests.push(super::mode::Request::LaidDone);
    true
}

/// A job begun: the document's steps from now on are its own.
fn begin(editor: &mut Editor, line: Option<u32>, label: &str) {
    let mark = editor
        .modes
        .open
        .as_ref()
        .map_or(0, |open| open.document.next_serial());
    editor.laying = Some(Job {
        line,
        label: label.to_owned(),
        mark,
        entries: Vec::new(),
        failed: false,
        waiting: false,
    });
}

/// An edit that lays faces asked of the mode in calls of `MOST_LAID` of each part, then the job
/// is told to be done.
fn send(editor: &mut Editor, edit: HostEditIn) {
    for call in split_laid(edit) {
        if let HostEditIn::Laid {
            faces,
            switches,
            hides,
            objects,
        } = &call
        {
            crate::program_log::log(&format!(
                "editor: a tool's edit is told to the mode: {} face(s), {} object(s), {} switch change(s), {} face(s) taken away",
                faces.len(),
                objects.len(),
                switches.len(),
                hides.len()
            ));
        }
        editor.ask_mode(call);
    }
    editor.modes.requests.push(super::mode::Request::LaidDone);
}

/// A `Laid` edit told in calls that hold `MOST_LAID` faces, objects, faces whose switches change
/// or faces taken away at most: the faces first, then the objects, the switches and the faces taken
/// away. Any other edit is one call.
fn split_laid(edit: HostEditIn) -> Vec<HostEditIn> {
    let HostEditIn::Laid {
        faces,
        switches,
        hides,
        objects,
    } = edit
    else {
        return vec![edit];
    };
    let only = |faces: &[LaidFace], objects: &[PutObject], hides: &[u32]| HostEditIn::Laid {
        faces: faces.to_vec(),
        switches: Vec::new(),
        hides: hides.to_vec(),
        objects: objects.to_vec(),
    };
    let mut calls = Vec::new();
    calls.extend(faces.chunks(MOST_LAID).map(|c| only(c, &[], &[])));
    calls.extend(objects.chunks(MOST_LAID).map(|c| only(&[], c, &[])));
    for change in switches {
        calls.extend(
            change
                .faces
                .chunks(MOST_LAID)
                .map(|chunk| HostEditIn::Laid {
                    faces: Vec::new(),
                    switches: vec![SwitchChange {
                        set: change.set,
                        clear: change.clear,
                        faces: chunk.to_vec(),
                    }],
                    hides: Vec::new(),
                    objects: Vec::new(),
                }),
        );
    }
    calls.extend(hides.chunks(MOST_LAID).map(|c| only(&[], &[], c)));
    calls
}

/// The job's calls are all done: its steps are one step of undo, and what a line made is kept by the
/// line. A job that failed is taken back.
pub(super) fn done(editor: &mut Editor) {
    let Some(job) = editor.laying.take() else {
        return;
    };
    let Some(open) = editor.modes.open.as_mut() else {
        return;
    };
    let joined = open.document.join_since(job.mark, &job.label);
    editor.modes.timeline.joined(Owner::Document, joined);
    if job.failed {
        if joined > 0 {
            if let Some(open) = editor.modes.open.as_mut() {
                open.document.undo();
            }
            editor.modes.timeline.undo();
            // The refusal said stays the message, with what became of the rest.
            let why = editor.refusal.clone().unwrap_or_default();
            editor.refuse(format!("{why} (nothing of \"{}\" was kept)", job.label));
        }
        return;
    }
    if let Some(line) = job.line {
        editor
            .line_entries
            .entry(line)
            .or_default()
            .extend(job.entries);
        mark_built(editor, line);
    }
}

/// Line `id` is the line as it was last built (the panel stops asking for an Apply).
fn mark_built(editor: &mut Editor, id: u32) {
    editor.session.mark_line_built(id);
}

/// The entries of line `id` the document still holds.
fn entries_of_line(editor: &Editor, id: u32) -> Vec<u32> {
    let (Some(open), Some(ids)) = (editor.modes.open.as_ref(), editor.line_entries.get(&id)) else {
        return Vec::new();
    };
    ids.iter()
        .copied()
        .filter(|&entry| open.document.entry(entry).is_some())
        .collect()
}

/// Apply of line `id` in a mode that takes faces: what the line made before is taken away (the
/// course is then built again from the document), and the line is built on what is left and laid as
/// entries.
pub(super) fn apply_line(editor: &mut Editor, id: u32) {
    if editor.laying.is_some() {
        editor.refuse("not applied: a line is being laid, wait for the course to show it");
        return;
    }
    let Some(line) = editor.session.line(id).cloned() else {
        return;
    };
    if matches!(line.spec, Spec::Road(_)) {
        editor.refuse(
            "not applied: a road line builds a new stage, and this course is built by a mod's program",
        );
        return;
    }
    let label = format!("{} laid", line.label());
    begin(editor, Some(id), &label);
    let earlier = entries_of_line(editor, id);
    if earlier.is_empty() {
        lay_line(editor);
        return;
    }
    for chunk in earlier.chunks(AWAY_PER_CALL) {
        let ops = chunk.iter().map(|&id| Op::Remove { id }).collect();
        super::mod_ui::carry_out(
            editor,
            vec![Op::Group {
                label: "take a line's entries away".into(),
                ops,
            }],
        );
    }
    if let Some(job) = editor.laying.as_mut() {
        job.waiting = true;
    }
    editor.message = format!(
        "{}: its earlier {} entr(ies) are taken away, the line is built on the course without them",
        line.label(),
        earlier.len()
    );
}

/// The most entries taken away in one call (a call holds `MAX_EDITOR_OPS` ops).
const AWAY_PER_CALL: usize = 200;

/// Every frame: a line whose earlier entries were taken away is built once the course shows the
/// document without them.
pub(super) fn resume_line(editor: &mut Editor) {
    if editor.laying.as_ref().is_none_or(|job| !job.waiting) {
        return;
    }
    if editor.laying.as_ref().is_some_and(|job| job.failed) {
        editor.modes.requests.push(super::mode::Request::LaidDone);
        if let Some(job) = editor.laying.as_mut() {
            job.waiting = false;
        }
        return;
    }
    if !super::program::course_is_current(editor) {
        return;
    }
    if let Some(job) = editor.laying.as_mut() {
        job.waiting = false;
    }
    lay_line(editor);
}

/// The line of the job built on the course as it is, and told to the mode.
fn lay_line(editor: &mut Editor) {
    let Some(id) = editor.laying.as_ref().and_then(|job| job.line) else {
        return;
    };
    let built = super::lines::build_made(editor, id)
        .map_err(|e| e.0)
        .and_then(|(made, _, notes)| {
            let object = match editor.session.line(id).map(|l| &l.spec) {
                Some(Spec::Poles(poles)) => Some(
                    editor
                        .objects
                        .catalogue
                        .entry(poles.kind)
                        .cloned()
                        .ok_or_else(|| format!("object {} is not known", poles.kind))?,
                ),
                _ => None,
            };
            let edit = made_edit(editor, &made, object.as_ref())?;
            Ok((edit, made, notes))
        });
    match built {
        Ok((edit, made, notes)) => {
            let notes = if notes.is_empty() {
                String::new()
            } else {
                format!("; {}", notes.join("; "))
            };
            let label = editor
                .session
                .line(id)
                .map_or_else(String::new, rc2k_core::stage_edit::lines::Line::label);
            editor.message = format!(
                "{label} built: {} face(s), {} replaced{notes} (Ctrl+Z takes it back)",
                made.faces.len(),
                made.replaces.len()
            );
            if !made.warnings.is_empty() {
                let tail = super::lines::warnings_tail(made.warnings.len());
                editor.message.push_str(&tail);
            }
            super::lines::told_warnings(editor, made.warnings);
            editor.refusal = None;
            send(editor, edit);
        }
        Err(why) => {
            if let Some(job) = editor.laying.as_mut() {
                job.failed = true;
            }
            editor.modes.requests.push(super::mode::Request::LaidDone);
            editor.refuse(format!("not applied: {why}"));
        }
    }
}

/// What a line made (new faces, the ground it cut, the objects it stands) as the edit to tell the mode.
fn made_edit(
    editor: &Editor,
    made: &Made,
    object: Option<&super::objects::Entry>,
) -> Result<HostEditIn, String> {
    let plan = Plan {
        points: made.points.clone(),
        faces: made
            .faces
            .iter()
            .filter(|f| f.marker.is_none())
            .cloned()
            .collect(),
        looks: Vec::new(),
        notes: Vec::new(),
    };
    let HostEditIn::Laid {
        faces,
        switches,
        hides,
        ..
    } = laid_edit(editor, &plan, &made.replaces)?
    else {
        return Err("the line's edit is not one that lays faces".to_owned());
    };
    let have = editor.image.points.len();
    let mut objects = Vec::new();
    for face in made.faces.iter().filter(|f| f.marker.is_some()) {
        let entry = object.ok_or("an object made by a line that is not a line of poles")?;
        let record = face.marker.ok_or("an object has no record")?;
        let at = face.points[0]
            .checked_sub(have as u32)
            .and_then(|new| made.points.get(new as usize).copied())
            .or_else(|| editor.image.points.get(face.points[0] as usize).copied())
            .ok_or("an object stands at a point that is not there")?;
        objects.push(PutObject {
            kind: entry.choice.kind,
            at,
            turn: (f64::from(object_yaw(&record)) * 360.0 / 256.0).round() as i32,
            record: record.to_vec(),
            skins: entry
                .skins
                .iter()
                .map(|&(kind, picture)| [u32::from(kind), picture])
                .collect(),
            pictures: entry.places.clone(),
        });
    }
    Ok(HostEditIn::Laid {
        faces,
        switches,
        hides,
        objects,
    })
}

/// The kind of picture texture `texture` of the course's `table` is, or why it has none a face can be
/// laid with: no such slot, or a slot the table gives no picture (kind 0).
fn texture_kind(table: &[u32], texture: u16) -> Result<u32, String> {
    match table.get(usize::from(texture)).copied() {
        None => Err(format!("the course has no texture {texture}")),
        Some(0) => Err(format!(
            "texture {texture} has no picture in the course's table, so a face laid with it would not show: choose another texture"
        )),
        Some(kind) => Ok(kind),
    }
}

/// The host edit a plan is (and the faces of the course taken away, `hides`), or why it is none.
fn laid_edit(editor: &Editor, plan: &Plan, hides: &[u32]) -> Result<HostEditIn, String> {
    let table = editor.texture_table();
    let kind_of = |texture: u16| texture_kind(&table, texture);
    let over_of = |texture: u16| {
        if texture == 0 {
            Ok(0)
        } else {
            texture_kind(&table, texture)
        }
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
        faces.push(laid_face(face, &kind_of, &over_of, &place)?);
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
    Ok(HostEditIn::Laid {
        faces,
        switches,
        hides: hides.to_vec(),
        objects: Vec::new(),
    })
}

/// One face of a plan as the mode takes it: its corners' places, its record and the kinds of its
/// pictures.
fn laid_face(
    face: &AddedFace,
    kind_of: &dyn Fn(u16) -> Result<u32, String>,
    over_of: &dyn Fn(u16) -> Result<u32, String>,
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
        over: over_of(face.look.second_texture)?,
    })
}

/// Whether the open mode takes the edits of tools that add faces.
pub(super) fn takes_faces(editor: &Editor) -> bool {
    editor.mode_takes(HostEdits::ADD_FACES)
}

/// The points a Sculpt stroke moved (`targets`: the point and the place it goes to), said to the mode
/// as the places moved and how far up each went. They are shown where they go until the course the
/// mode builds shows them.
pub(super) fn sculpted(editor: &mut Editor, targets: &[(u32, Point)]) {
    let mut moves: Vec<SculptedPlace> = Vec::new();
    for &(point, to) in targets {
        let Some(&from) = editor.image.points.get(point as usize) else {
            continue;
        };
        let dy = to[1].saturating_sub(from[1]);
        if dy != 0 && !moves.iter().any(|m| m.at == from) {
            moves.push(SculptedPlace { at: from, dy });
        }
    }
    if moves.is_empty() {
        editor.message = "not sculpted: the stroke moved nothing".to_owned();
        return;
    }
    if moves.len() > MOST_SCULPTED {
        editor.refuse(format!(
            "not sculpted: the stroke moves {} places, {MOST_SCULPTED} at most (a smaller circle)",
            moves.len()
        ));
        return;
    }
    editor.settle_points(targets);
    let count = moves.len();
    editor.ask_mode(HostEditIn::Sculpted { moves });
    editor.message = format!("sculpted {count} place(s) (Ctrl+Z takes the stroke back)");
    editor.refusal = None;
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
    fn a_long_plan_is_told_in_calls_of_the_most_one_call_holds() {
        let laid = LaidFace {
            corners: vec![[0; 3]; 4],
            record: vec![0; 64],
            texture: 1,
            over: 0,
        };
        let edit = HostEditIn::Laid {
            faces: vec![laid; MOST_LAID * 2 + 1],
            switches: vec![SwitchChange {
                set: 1,
                clear: 0,
                faces: (0..MOST_LAID as u32 + 1).collect(),
            }],
            hides: (0..MOST_LAID as u32 * 3).collect(),
            objects: Vec::new(),
        };
        let calls = split_laid(edit);
        // Three of faces, two of switches, three of faces taken away.
        assert_eq!(calls.len(), 3 + 2 + 3);
        let mut faces = 0;
        let mut hides = 0;
        for call in &calls {
            let HostEditIn::Laid {
                faces: f,
                switches,
                hides: h,
                ..
            } = call
            else {
                panic!("not a Laid");
            };
            assert!(f.len() <= MOST_LAID && h.len() <= MOST_LAID);
            assert!(switches.iter().all(|s| s.faces.len() <= MOST_LAID));
            faces += f.len();
            hides += h.len();
        }
        assert_eq!((faces, hides), (MOST_LAID * 2 + 1, MOST_LAID * 3));
        // Another edit is one call.
        assert_eq!(split_laid(HostEditIn::OverFade), [HostEditIn::OverFade]);
    }

    #[test]
    fn a_face_is_said_by_its_corners_places_and_its_pictures_kinds() {
        let places = [[0, 0, 0], [10, 0, 0], [10, 0, 10], [0, 0, 10]];
        let place = |p: u32| places.get(p as usize).copied().ok_or("no point".to_owned());
        let kind = |t: u16| Ok(u32::from(t) * 100);
        let laid = laid_face(&face([0, 1, 3, 2], 7), &kind, &kind, &place).unwrap();
        assert_eq!(laid.corners, [places[0], places[1], places[3], places[2]]);
        assert_eq!((laid.texture, laid.over), (700, 0));
        assert_eq!(laid.record.len(), 64);
        // The corners' point numbers are the mode's: none stays in the record.
        assert!(laid.record[4..20].iter().all(|&b| b == 0));
        // A triangle has three corners.
        let triangle = laid_face(&face([0, 1, 2, 2], 7), &kind, &kind, &place).unwrap();
        assert_eq!(triangle.corners.len(), 3);
        // A point the course and the plan do not have refuses the face.
        assert!(laid_face(&face([0, 1, 9, 9], 7), &kind, &kind, &place).is_err());
    }

    #[test]
    fn a_texture_the_table_cannot_draw_is_refused_with_the_reason() {
        let table = [0, 2020, 0, 2016];
        assert_eq!(texture_kind(&table, 1), Ok(2020));
        // A slot with kind 0 would lay faces that do not show.
        let why = texture_kind(&table, 2).unwrap_err();
        assert!(
            why.contains("texture 2") && why.contains("no picture"),
            "{why}"
        );
        // Texture 0 is no texture; a number past the table is none either.
        assert!(texture_kind(&table, 0).is_err());
        assert!(
            texture_kind(&table, 9)
                .unwrap_err()
                .contains("no texture 9")
        );
    }
}
