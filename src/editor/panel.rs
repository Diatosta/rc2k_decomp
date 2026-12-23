//! What the editor does with the scene and the mouse, with the debug UI's toolkit: the edits (take
//! away, put back, undo, redo, save, nudge, merge), the picking and the box, the picked face's
//! outline and the faint outlines of the faces taken away, the faces that follow a move, the move
//! handle, the corners picked for what is new. Mouse: a click picks (Shift adds a face to the
//! selection, Alt+click again the next face under it), a drag draws a box that chooses the faces
//! or corners inside it (Shift adds, Ctrl takes away); with the new-face and wall tools a click
//! picks a corner and a drag a box of faces; the handle's axes drag, the right button held turns
//! the camera. The windows are in `layout`.

use super::save;
use super::state::{
    Boxing, Drag, Editor, Grab, MOST_WIRE, Mode, SPEEDS, StageTarget, Target, Tool,
};
use crate::owners::Owners;
use crate::platform::ffi::imgui::ui::{ItemHoveredFlags, MouseButton, Ui, WindowFlags};
use rc2k_core::stage_edit::build::{self, Corner, Plan};
use rc2k_core::stage_edit::check::texture_problem;
use rc2k_core::stage_edit::dropper::Parts;
use rc2k_core::stage_edit::favourites::Clicked;
use rc2k_core::stage_edit::free_corner::Landing;
use rc2k_core::stage_edit::handle::{self, Axis};
use rc2k_core::stage_edit::image::{FaceBytes, Point, UNIT, is_drawn};
use rc2k_core::stage_edit::look::Look;
use rc2k_core::stage_edit::object_pose::{Pose, degrees_of_byte, times_of_size};
use rc2k_core::stage_edit::objects::{self, NATURAL_SIZE};
use rc2k_core::stage_edit::pick::{Ray, pick};
use rc2k_core::stage_edit::selection::{self, Combine};
use rc2k_core::stage_edit::session::Changed;
use rc2k_core::stage_edit::stage_save::Outcome;
use rc2k_core::stage_edit::timeline::Owner;
use rc2k_core::stage_edit::view::Projection;
use rc2k_core::stage_edit::weld::{MergeKind, Place, merge_rungs, pair_picks, strip_places};
use rc2k_program::editor::calls::HostEditIn;
use rc2k_program::editor::mode::HostEdits;
use std::collections::BTreeSet;
use std::time::Instant;

/// How far the mouse turns the camera, in radians for a pixel.
const LOOK: f64 = 0.004;

/// The most faces a click lists, nearest first.
const MOST_HITS: usize = 64;

/// The handle's axes on the game's screen, in pixels.
const HANDLE_PIXELS: f64 = 90.0;

/// How near, in window pixels at the panel's usual font size, the mouse must be to grab an axis or
/// a corner.
const GRAB: f32 = 9.0;

/// How far apart, in window pixels, two clicks may be to be at one place.
const CLICK_REACH: f32 = 4.0;

/// How near, in the game's pixels, the gamepad's cross must be to a corner to choose it.
const PAD_REACH: f64 = 40.0;

/// How near, in units, a place picked for a new corner must be to a point the stage has to join it.
pub(super) const SNAP_REACH: f64 = 1.0;

pub(super) const PICKED: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const FOLLOWS: [f32; 4] = [1.0, 0.55, 0.1, 0.9];
const AXIS_COLOURS: [[f32; 4]; 3] = [
    [1.0, 0.25, 0.25, 1.0],
    [0.3, 1.0, 0.3, 1.0],
    [0.35, 0.55, 1.0, 1.0],
];
const STATUS: [f32; 4] = [0.75, 0.95, 0.8, 1.0];
/// The dark plate behind the view's name and the picking mode.
const MARK_PLATE: [f32; 4] = [0.05, 0.07, 0.09, 0.78];
const CORNER: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
pub(super) const CORNER_CHOSEN: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const NEW: [f32; 4] = [0.4, 1.0, 0.5, 0.9];
const WIRE: [f32; 4] = [0.85, 0.85, 0.85, 0.55];
const GAP: [f32; 4] = [1.0, 0.1, 0.1, 1.0];
const GHOST: [f32; 4] = [0.5, 0.8, 1.0, 0.35];
const GHOST_PICKED: [f32; 4] = [0.5, 0.9, 1.0, 1.0];

/// What a step did, said in a line.
pub(super) fn said(editor: &mut Editor, did: Option<Changed>, nothing: &str) {
    if did.is_some() {
        editor.last_edit = Instant::now();
        editor.check_structure = true;
        editor.nearby_stale = true;
    }
    match did {
        Some(Changed::Face { face, removed }) => {
            editor.scene_stale = true;
            editor.course_changed();
            editor.message = format!(
                "face {face} {}",
                if removed { "deleted" } else { "put back" }
            );
        }
        Some(Changed::Faces { faces, removed }) => {
            editor.scene_stale = true;
            editor.course_changed();
            editor.message = format!(
                "{} {}",
                super::words::count(faces.len(), "face"),
                if removed { "deleted" } else { "put back" }
            );
        }
        Some(Changed::Points(points)) => {
            editor.points_stale = true;
            editor.course_changed();
            editor.touched.extend(points.iter().copied());
            editor.message = format!(
                "{} moved ({} follow)",
                super::words::count(points.len(), "point"),
                super::words::count(editor.followers().len(), "other face")
            );
        }
        Some(change @ (Changed::Structure | Changed::Reshaped(_))) => {
            // Faces were added or deleted: what is picked follows its face to its new number.
            if let Changed::Reshaped(points) = &change {
                editor.touched.extend(points.iter().copied());
            }
            editor.users = editor.image.point_users();
            editor.scene_stale = true;
            editor.course_changed();
            editor.points_stale = true;
            editor.course_changed();
            editor.follow_renumbered();
            editor.message = format!(
                "{} face(s) and {} point(s) added so far",
                editor.session.list().added_faces.len(),
                editor.session.list().added_points.len()
            );
        }
        Some(Changed::Settled(points)) => {
            // Points moved and faces went or came back, and every face kept its number: what is
            // picked stays picked (the corners that are still used, a merged place once).
            editor.touched.extend(points.iter().copied());
            editor.scene_stale = true;
            editor.points_stale = true;
            editor.course_changed();
            editor.keep_corner_picks();
            editor.message = format!(
                "{} moved, faces deleted or put back",
                super::words::count(points.len(), "point")
            );
        }
        Some(Changed::Looks(faces)) => {
            editor.looks_dirty.extend(faces.iter().copied());
            editor.message = format!("{} face(s) look different", faces.len());
        }
        Some(Changed::Textures(faces)) => {
            // The stage's own textures changed: the scene is made again to have them.
            editor.looks_dirty.extend(faces.iter().copied());
            editor.reload = true;
            editor.message = format!("{} face(s) look different", faces.len());
        }
        Some(Changed::Lines) => editor.message = "the lines changed (Apply builds them)".to_owned(),
        None => editor.message = nothing.to_owned(),
    }
}

/// The picked faces (all the selected, or the one picked) taken away, or put back when they all are
/// away already, as one step.
pub(super) fn toggle_removed(editor: &mut Editor) {
    let faces = faces_to_take_away(editor);
    if faces.is_empty() && corners_decide(editor) {
        editor.message = "no face has all its corners picked".to_owned();
        return;
    }
    if editor.mode_takes(HostEdits::HIDE) && !faces.is_empty() {
        // The mode deletes the faces from the built course (an entry; deleting the entry puts them
        // back); the objects among them go the way of objects.
        let mut drawn = faces.clone();
        if super::host_edits::takes_objects(editor) {
            // Too many objects refuse the whole step, the faces with them.
            if super::host_edits::objects_refused(editor, &faces, "deleted") {
                return;
            }
            super::host_edits::take_away_objects(editor, &faces);
            drawn.retain(|&f| !super::host_edits::is_object_face(editor, f));
        }
        if !drawn.is_empty() {
            editor.ask_mode(HostEditIn::Hide { faces: drawn });
        }
        // The program's own reply replaces this when it comes.
        editor.message = format!(
            "{} deleted, told to the mode",
            super::words::count(faces.len(), "face")
        );
        return;
    }
    if faces.is_empty() {
        editor.message = "no face picked".to_owned();
        return;
    }
    if editor.host_edits_refused() {
        return;
    }
    let all_away = faces.iter().all(|&f| editor.session.is_removed(f));
    let did = editor
        .session
        .set_removed(&mut editor.image, &faces, !all_away);
    let nothing = if all_away {
        "nothing to put back"
    } else {
        "only drawn faces and objects are deleted"
    };
    said(editor, did, nothing);
}

/// The faces taken away, under the view's tick: how many, and a button to the outliner's group of
/// them (a click there picks one; Put back (Del) then brings it back). The button is always there,
/// greyed while none is taken away, so the rows under it never move.
pub(super) fn taken_away_list(ui: &Ui, editor: &mut Editor) {
    let listed = rc2k_core::stage_edit::pick::taken_away_listed(
        editor.session.list().removed.keys().copied(),
        editor.image.faces.len(),
    );
    let none = listed.is_empty();
    let pressed = {
        let _off = ui.begin_disabled_with_cond(none);
        ui.button_with_size(
            format!("Deleted ({}) (F4)", listed.len()),
            [ui.content_region_avail()[0], 0.0],
        )
    };
    if pressed {
        editor
            .outliner
            .show(rc2k_core::stage_edit::outline::GroupId::TakenAway);
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(
            ui,
            if none {
                "No face is deleted: the faces deleted are listed here"
            } else if editor.mode_takes(HostEdits::HIDE) {
                "The outliner lists them: click one to pick it (the mode's entries took them: delete the entry to bring one back)"
            } else {
                "The outliner lists them: click one to pick it, then Put back (Del)"
            },
        );
    }
}

/// Whether Delete goes by the corners picked: in Corner mode with corners picked, a face is taken
/// away when all of its corners are picked, whatever faces were clicked on.
pub(super) fn corners_decide(editor: &Editor) -> bool {
    editor.mode == Mode::Corner && !editor.merge_picks.is_empty()
}

/// The faces Delete (Take away, Put back) acts on: those with every corner picked in Corner mode
/// (a ground face with only some corners picked stays, a marker goes with its point), else the
/// faces picked.
pub(super) fn faces_to_take_away(editor: &Editor) -> Vec<u32> {
    if !corners_decide(editor) {
        return faces_to_act_on(editor);
    }
    selection::faces_with_all_corners(
        &editor.corners,
        |point| {
            editor
                .users
                .of(point)
                .iter()
                .copied()
                .filter(|&f| !editor.view_hidden.contains(&f) && !editor.session.is_removed(f))
                .collect()
        },
        |face| {
            editor
                .image
                .faces
                .get(face as usize)
                .map_or_else(Vec::new, |bytes| editor.image.face_points(bytes))
        },
    )
    .into_iter()
    .collect()
}

/// The faces an edit of the picked faces acts on: the selection, or the face picked when the
/// selection is empty.
pub(super) fn faces_to_act_on(editor: &Editor) -> Vec<u32> {
    let mut faces: Vec<u32> = editor.selected.iter().copied().collect();
    if faces.is_empty() {
        faces.extend(editor.picked_face());
    }
    faces
}

/// Notes the steps each history has made since the last look, so that the timeline has them in
/// the order they were made (looked at each frame and before every undo and redo).
pub(super) fn sync_timeline(editor: &mut Editor) {
    let timeline = &mut editor.modes.timeline;
    timeline.see(Owner::Stage, editor.session.steps());
    timeline.see(Owner::Sections, editor.sections.doc.steps());
    timeline.see(Owner::Props, editor.kind_props.depth());
    timeline.see(Owner::PaceNotes, editor.pace.doc.steps());
    // A step made after a road line's Apply was taken back leaves it nothing to do again: the
    // stages kept for it are let go.
    if !timeline.can_redo_of(Owner::Apply) && editor.apply_history.redoable() > 0 {
        editor.apply_history.forget_redo();
    }
}

/// Undo: the step made last of any kind (the stage's edits, the sections, the object properties,
/// an open mode's document, the road line's Apply, the pace notes), whatever window has the focus.
pub(super) fn undo(editor: &mut Editor) {
    step_back_or_forward(editor, false);
}

/// Redo: the step taken back last, of any kind.
pub(super) fn redo(editor: &mut Editor) {
    step_back_or_forward(editor, true);
}

fn step_back_or_forward(editor: &mut Editor, redo: bool) {
    editor.sculpt.give_up();
    sync_timeline(editor);
    // Steps tied together go at once: none of them while the stage is still being made again.
    let chain = if redo {
        editor.modes.timeline.redo_chain()
    } else {
        editor.modes.timeline.undo_chain()
    };
    if chain.len() > 1 && chain.contains(&Owner::Apply) && editor.remaking() {
        return;
    }
    // The line of the chain's first-made step, which the player is told (the last one undone, the
    // first one done again).
    let mut first_line: Option<String> = None;
    loop {
        let next = if redo {
            editor.modes.timeline.next_redo()
        } else {
            editor.modes.timeline.next_undo()
        };
        let Some(owner) = next else {
            match first_line {
                Some(line) => editor.message = line,
                None if redo => editor.message = "nothing to redo".to_owned(),
                None => editor.message = "nothing to undo".to_owned(),
            }
            return;
        };
        let moved = if redo {
            editor.modes.timeline.redo()
        } else {
            editor.modes.timeline.undo()
        };
        debug_assert_eq!(moved, Some(owner));
        let did = match owner {
            Owner::Stage => step_stage(editor, redo),
            Owner::Document => super::mod_ui::step_document(editor, redo),
            Owner::Sections => super::sections_ui::undo_sections(editor, redo),
            Owner::Props => super::kind_props::undo_props(editor, redo),
            Owner::PaceNotes => super::pace_notes::undo_step(editor, redo),
            Owner::Apply => {
                let did = if redo {
                    super::lines::redo_apply(editor)
                } else {
                    super::lines::undo_apply(editor)
                };
                if !did && editor.remaking() {
                    // The stage is still being made again: the step stays for the next press.
                    if redo {
                        editor.modes.timeline.undo();
                    } else {
                        editor.modes.timeline.redo();
                    }
                    return;
                }
                did
            }
        };
        settle_timeline(editor);
        if did {
            let tied = if redo {
                editor.modes.timeline.next_redo_tied()
            } else {
                editor.modes.timeline.undone_tied()
            };
            if !tied {
                if let Some(line) = first_line {
                    editor.message = line;
                }
                return;
            }
            if redo {
                first_line.get_or_insert_with(|| editor.message.clone());
            }
        }
        // The history had no such step (it was started again): the entry is dropped, the next one
        // is tried; a step tied to the next one goes on to it.
    }
}

/// The depths the histories have after one of them stepped on its own.
fn settle_timeline(editor: &mut Editor) {
    let timeline = &mut editor.modes.timeline;
    timeline.settle(Owner::Stage, editor.session.steps());
    timeline.settle(Owner::Sections, editor.sections.doc.steps());
    timeline.settle(Owner::Props, editor.kind_props.depth());
    timeline.settle(Owner::PaceNotes, editor.pace.doc.steps());
}

/// The stage's newest edit taken back (or done again), said in a line. False: there was none.
fn step_stage(editor: &mut Editor, redo: bool) -> bool {
    // What is picked, named before the step: faces the step takes off are found again by their
    // places (a cut taken back picks the face it was cut from, a cut done again its pieces).
    let names = editor.pick_names().made_from(editor.image.faces.len());
    let lines_before = editor.session.lines().to_vec();
    let did = if redo {
        editor.session.redo(&mut editor.image)
    } else {
        editor.session.undo(&mut editor.image)
    };
    let did_any = did.is_some();
    // A step of the lines is named by what it changed (the change done, also when it is undone).
    let lines_step = (did == Some(Changed::Lines))
        .then(|| {
            let (from, to) = if redo {
                (lines_before.as_slice(), editor.session.lines())
            } else {
                (editor.session.lines(), lines_before.as_slice())
            };
            rc2k_core::stage_edit::lines_said::changed(from, to)
        })
        .flatten();
    let renumbered = matches!(did, Some(Changed::Structure | Changed::Reshaped(_)));
    said(editor, did, "nothing to undo");
    if renumbered {
        let session = &editor.session;
        let count = editor.image.faces.len();
        let follow = |face: u32| session.follow_face(face).filter(|&n| (n as usize) < count);
        // A face the step deleted or took off is looked for by its places.
        let kept: std::collections::BTreeMap<u32, u32> = names
            .numbers()
            .filter_map(|f| Some((f, follow(f)?)))
            .collect();
        if let Some(note) = editor.refind_picks(&names, &|face| kept.get(&face).copied()) {
            editor.message = format!("{}; {note}", editor.message);
        }
    }
    if let Some(what) = lines_step {
        editor.message = format!("{what} (Apply builds the line)");
    }
    if did_any {
        editor.message = format!(
            "{}: {}",
            if redo { "done again" } else { "undone" },
            editor.message
        );
    }
    did_any
}

/// The edits saved into the mod named in the panel: the edit list of a stage of the game, or the
/// whole course of a stage of the mod's.
pub(super) fn save_now(editor: &mut Editor) -> bool {
    // A stage of a mod is written on a thread of its own, the editor going on meanwhile.
    if super::save_job::takes(editor) {
        return super::save_job::ask(editor);
    }
    let worked = save_edits_and_document(editor);
    if worked && let Some(line) = super::lines::old_shape_saved(editor) {
        crate::program_log::log(&format!("editor: {line}"));
        editor.message = format!("{}; {line}", editor.message);
    }
    // The reference pictures go beside the edits.
    if let Some(line) = super::reference_images::save(editor) {
        editor.message = format!("{}; {line}", editor.message);
    }
    if let Some(line) = super::kind_props::save(editor) {
        editor.message = format!("{}; {line}", editor.message);
    }
    worked
}

/// `save_now`, waited for: true when everything is saved (what leaves the stage asks this way).
pub(super) fn save_and_wait(editor: &mut Editor) -> bool {
    save_now(editor) && super::save_job::wait(editor)
}

/// The stage just saved kept as the editor holds it: the saved course it was to begin again from
/// is let go and the session is marked saved, its steps kept for undo (a test drive keeps the
/// editor whole through the race).
pub(super) fn keep_session_after_save(editor: &mut Editor) {
    if editor.rebase.take().is_some() {
        editor.rebase_lines = None;
        editor.session.saved();
    }
}

/// Why the edits cannot be saved now, when they cannot (the Save button is greyed out with it).
/// (A new stage not made yet can be: Save takes the player to the form that makes it.)
pub(super) fn save_unavailable(editor: &Editor) -> Option<&'static str> {
    if editor.program.is_some() {
        return None;
    }
    if editor.modes.document_dirty() && !editor.session.changed() {
        return Some(
            "the mode's document cannot be written to a file yet; its entries stay in this session",
        );
    }
    None
}

fn save_edits_and_document(editor: &mut Editor) -> bool {
    if editor.program.is_some() {
        // The course is the program's: what is saved is the mode's document.
        let saved = super::document_file::save(editor);
        let worked = saved.is_ok();
        editor.message = match saved {
            Ok(done) => done,
            Err(why) => format!("not saved: {why}"),
        };
        crate::program_log::log(&format!("editor: {}", editor.message));
        return worked;
    }
    let document = editor.modes.document_dirty();
    if document && !editor.session.changed() {
        editor.refuse(
            "not saved: the mode's document cannot be written to a file yet; its entries stay in this session",
        );
        return false;
    }
    if editor.blank {
        editor.form.show = true;
        editor.refuse(format!(
            "not saved: this is a new stage that is not made yet: fill in its name in the New stage window (Name) and press Create; it goes into the mod \"{}\" (the Mod field)",
            editor.mod_id
        ));
        return false;
    }
    if matches!(editor.target, Target::Edits)
        && super::foreign_mod::held_back(editor, super::foreign_mod::Resume::Save)
    {
        return false;
    }
    let saved = match &editor.target {
        Target::Edits => save_edits(editor),
        // A stage of a mod is the save thread's (`save_now` sends it there before this).
        Target::Stage(_) => return super::save_job::ask(editor),
        Target::Program => unreachable!("a program's course saves its document above"),
    };
    let worked = match saved {
        Ok(mut said) => {
            if document {
                said.add(
                    "the mode's document is not written to a file yet, its entries stay in this session",
                );
            } else {
                said.add(&super::foreign_mod::line(&editor.mod_id));
            }
            if said.whole() {
                editor.message = said.line();
            } else {
                // The edits are saved; the part named is not, and stays unsaved.
                editor.refuse(said.line());
            }
            said.whole() && !document
        }
        Err(why) => {
            editor.message = format!("not saved: {why}");
            false
        }
    };
    crate::program_log::log(&format!("editor: {}", editor.message));
    worked
}

/// The edit list saved: without the points no added face uses, with every texture it names in the
/// stage's table.
fn save_edits(editor: &mut Editor) -> Result<Outcome, String> {
    let list = editor.session.list().without_unused_points();
    list.check_textures(&editor.base_table)
        .map_err(|e| {
            format!(
                "{} (an edit list names the textures of the stage's own table: a stage of a mod can have more)",
                e.0
            )
        })?;
    // The sections are checked before anything is written.
    let sections = super::sections_ui::plan(editor)?;
    let done = save::save(&list, &editor.mod_id)?;
    editor.session.saved();
    editor.road_work_unsaved = false;
    let mut said = Outcome::of(done);
    said.part(
        super::save_job::SECTIONS,
        super::sections_ui::commit(editor, None, sections),
    );
    Ok(said)
}

/// The stage `name` saved into the mod named in the panel, as its whole course, at once (a stage
/// made new of the one open; the open stage's own saves are `save_job`'s); the editor then goes on
/// from the file saved (`run`'s rebase). `new`: the stage must not be in the mod yet.
pub(super) fn save_stage(
    editor: &mut Editor,
    name: &str,
    display: &str,
    new: bool,
) -> Result<Outcome, String> {
    if let Some(why) = texture_problem(&editor.image, &editor.texture_table()) {
        return Err(why);
    }
    use rc2k_core::stage_edit::stage_save::{MapOut, Shot, map_key};
    // A save of the open stage being written is ended first: its files are not written twice
    // at once.
    super::save_job::wait(editor);
    let place = super::save_job::place_of(&editor.mod_id, name);
    let key = map_key(editor.session.lines(), editor.session.junctions());
    let map_there = !new
        && save::stage_file_exists(&editor.mod_id, name, rc2k_core::mods::stage::MAP)
            .unwrap_or(false);
    let shot = Shot {
        image: editor.image.clone(),
        list: editor.session.list().clone(),
        extras: editor.extras_to_save()?,
        laid: editor.laid_reference.clone(),
        // The map the roads' last build made, when it is at hand: the roads are built for it
        // only when it is not.
        map: editor.maps.plan(&place, key.as_ref(), map_there),
    };
    let file = shot.course().map_err(|e| e.0)?;
    let lines = shot.lines(&file).map_err(|e| e.0)?;
    let map = shot.map().map_err(|e| e.0)?;
    let done = put_stage(editor, name, display, file, new, lines, map.bytes())?;
    if let (Some(key), MapOut::Write { map, made: true }) = (&key, map) {
        editor.maps.keep(key.clone(), map);
    }
    editor.maps.written(&place, key, new);
    Ok(done)
}

/// The course `file` saved as the stage `name` of the mod named in the panel, the editor going on
/// from it. Once the stage's files are written the stage is saved: its sections and pace notes
/// are each written or named as not saved in what is told.
pub(super) fn put_stage(
    editor: &mut Editor,
    name: &str,
    display: &str,
    file: Vec<u8>,
    new: bool,
    lines: Option<rc2k_core::stage_edit::line_sidecar::Sidecar>,
    map: Option<&[u8]>,
) -> Result<Outcome, String> {
    // The lines on the disk that could not be opened are the player's: they are left alone, and
    // lines made now would write over them.
    let unread = editor.lines_unread.as_deref() == Some(name);
    let lines_save = match (&lines, unread) {
        (Some(_), true) => {
            return Err(super::save_job::unread_lines_refusal(&editor.mod_id, name));
        }
        (None, true) => save::LinesSave::Keep,
        (Some(side), false) => save::LinesSave::Write(side),
        (None, false) => save::LinesSave::Remove,
    };
    // The sections and the pace notes are checked before anything is written.
    let sections = super::sections_ui::plan(editor)?;
    let pace = super::pace_notes::plan(editor, name, &file)?;
    let typed = super::details_ui::typed(editor)?;
    let (details, left_out) = typed.for_course(&file);
    let done = save::save_stage(
        &editor.mod_id,
        name,
        display,
        editor.stage,
        save::StageFiles {
            course: &file,
            lines: lines_save,
            map,
            details: &details,
            mending: editor.repair.as_ref().and_then(|r| r.manifest()),
        },
        new,
    )?;
    editor.blank = false;
    editor.road_work_unsaved = false;
    super::run::remember_mod_stage(editor.mod_id.trim(), name);
    editor.target = Target::Stage(StageTarget {
        name: name.to_owned(),
        display: display.to_owned(),
    });
    editor.rebase = Some(file);
    editor.rebase_lines = lines;
    editor.keep_message = true;
    // The manifest was written with the details typed.
    editor.details.mark_saved(typed.details);
    let at_read = editor.details.times_left_out.take().is_some();
    let mut said = Outcome::of(super::details_ui::said_with_left_out(
        done,
        left_out.as_ref(),
        at_read,
    ));
    said.part(
        super::save_job::SECTIONS,
        super::sections_ui::commit(editor, Some(name), sections),
    );
    said.part(
        super::save_job::PACE_NOTES,
        super::pace_notes::commit(editor, name, pace),
    );
    Ok(said)
}

/// The next face the last click met, farther along its line of sight. With `add` (Shift) it takes
/// the place of the face left among the faces picked; the others stay picked.
pub(super) fn next_hit(editor: &mut Editor, add: bool) {
    if !editor.hits.is_empty() {
        let left = editor.picked_face();
        editor.picked = (editor.picked + 1) % editor.hits.len();
        editor.selected = selection::after_cycle(&editor.selected, left, editor.picked_face(), add);
        editor.sync_corners();
    }
}

/// The selected faces' (or the corner's) points nudged one step along `direction` (each part -1, 0
/// or 1), `coarse` ten steps.
pub(super) fn nudge(editor: &mut Editor, direction: [i32; 3], coarse: bool) {
    if !editor.mode_takes(HostEdits::MOVE_CORNERS) && editor.host_edits_refused() {
        return;
    }
    let points = editor.moving_points();
    if points.is_empty() {
        editor.message = match editor.mode {
            Mode::Faces => "pick a face to move".to_owned(),
            Mode::Corner => "pick a corner of the face to move".to_owned(),
        };
        return;
    }
    let step = f64::from(editor.step) * if coarse { 10.0 } else { 1.0 };
    let delta: Point = std::array::from_fn(|k| handle::to_fixed(f64::from(direction[k]) * step));
    move_by(editor, &points, delta);
}

/// The `points` moved by `delta` (the file's numbers), one step of the session.
pub(super) fn move_by(editor: &mut Editor, points: &[u32], delta: Point) {
    if editor.mode_takes(HostEdits::MOVE_CORNERS) {
        editor.settle_move(points, delta);
        // The objects among the picked faces are moved as objects, the rest as places.
        let objects = editor.mode == Mode::Faces
            && super::host_edits::takes_objects(editor)
            && super::host_edits::move_objects(editor, delta, None);
        let others = editor.mode == Mode::Corner
            || editor
                .selected
                .iter()
                .any(|&f| !super::host_edits::is_object_face(editor, f));
        if !objects || others {
            editor.ask_mode(HostEditIn::Move { by: delta });
        }
        return;
    }
    match editor.session.translate(&mut editor.image, points, delta) {
        Ok(changed) => said(editor, Some(changed), ""),
        Err(why) => editor.refuse(format!("not moved: {why}")),
    }
}

/// The move tool's mode switched (faces or one corner).
pub(super) fn switch_mode(editor: &mut Editor) {
    editor.mode = match editor.mode {
        Mode::Faces => Mode::Corner,
        Mode::Corner => Mode::Faces,
    };
    editor.drop_picks();
    editor.message = match editor.mode {
        Mode::Faces => "picking faces (Tab for corners)".to_owned(),
        Mode::Corner => {
            "picking corners: click the first, Shift+click the second (Ctrl+J merges them; Tab for faces)"
                .to_owned()
        }
    };
}

/// A drag that is not finished is given up.
pub(super) fn cancel_drag(editor: &mut Editor) {
    if editor.drag.take().is_some() {
        editor.points_stale = true;
        editor.course_changed();
        editor.message = "move cancelled".to_owned();
    }
}

/// The view of the last frame, as the screen's pixels turned into the window's.
pub(super) struct Screen {
    pub(super) projection: Projection,
    /// The window's pixels for one of the game screen's.
    pub(super) scale: [f32; 2],
}

impl Screen {
    pub(super) fn of(o: &Owners<'static>, ui: &Ui) -> Option<Self> {
        let projection = crate::debug::ui::projection()?;
        let [w, h] = ui.io().display_size();
        let (width, height) = crate::shell::frame::screen_size(o.system);
        Some(Self {
            projection,
            scale: [w / width.max(1) as f32, h / height.max(1) as f32],
        })
    }

    /// The segment from `a` to `b` in the window's pixels, cut at the near plane so that an outline
    /// stays drawn while the camera is close to it.
    pub(super) fn segment(&self, a: Point, b: Point) -> Option<([f32; 2], [f32; 2])> {
        let (a, b) = self.projection.project_segment(a, b)?;
        let flat = |p: [f64; 2]| [p[0] as f32 * self.scale[0], p[1] as f32 * self.scale[1]];
        Some((flat(a), flat(b)))
    }

    pub(super) fn on_window(&self, p: Point) -> Option<[f32; 2]> {
        let at = self.projection.project(p)?;
        Some([at[0] as f32 * self.scale[0], at[1] as f32 * self.scale[1]])
    }
}

/// A click: the faces under the cursor (the window's pixels). `add`: the nearest joins the selection
/// instead of replacing it.
fn click(editor: &mut Editor, screen: &Screen, at: [f32; 2], add: bool) {
    let game = [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ];
    pick_at(editor, &screen.projection, game, add);
}

/// The faces under a place of the game's screen are listed; the nearest is picked and selected.
pub(super) fn pick_at(editor: &mut Editor, projection: &Projection, game: [f64; 2], add: bool) {
    let Some(ray) = projection.ray(game) else {
        editor.refuse("not picked: the view cannot be turned back into a place on the ground");
        return;
    };
    let mut hits = super::object_shapes::pick_pickable(editor, &ray);
    hits.truncate(MOST_HITS);
    editor.picked = 0;
    editor.message = if hits.is_empty() {
        "nothing there".to_owned()
    } else {
        format!(
            "{} under the cursor (Alt+click again for the next)",
            super::words::count(hits.len(), "face")
        )
    };
    editor.hits = hits;
    editor.sync_corners();
    match (editor.picked_face(), add) {
        (Some(face), true) => editor.selected = selection::toggled(&editor.selected, face),
        (Some(face), false) => editor.selected = std::iter::once(face).collect(),
        (None, true) => {}
        (None, false) => editor.selected.clear(),
    }
}

/// The corner point of the picked face whose place on the screen (`place_of`) is nearest `target` and
/// within `reach` of it.
fn corner_nearest(
    editor: &Editor,
    place_of: impl Fn(Point) -> Option<[f64; 2]>,
    target: [f64; 2],
    reach: f64,
) -> Option<u32> {
    editor
        .picked_points()
        .into_iter()
        .filter_map(|p| {
            let on = place_of(editor.shown(p)?)?;
            let d = ((on[0] - target[0]).powi(2) + (on[1] - target[1]).powi(2)).sqrt();
            (d <= reach).then_some((p, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(p, _)| p)
}

/// The corner nearest the middle of the game's screen (the gamepad's cursor), chosen if one is near.
pub(super) fn corner_at_centre(
    editor: &mut Editor,
    projection: &Projection,
    game: [f64; 2],
) -> bool {
    let found = corner_nearest(editor, |p| projection.project(p), game, PAD_REACH);
    if let Some(point) = found {
        editor.choose_corner(point);
    }
    found.is_some()
}

/// The outline of a drawn face's corners (a quad's run 0, 1, 3, 2), as segments.
pub(super) fn closed_segments(corners: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    let order = |k: usize| {
        if corners.len() == 4 && k >= 2 {
            5 - k
        } else {
            k
        }
    };
    (0..corners.len()).map(move |k| (corners[order(k)], corners[order((k + 1) % corners.len())]))
}

/// A face's outline, in the colour.
pub(super) fn outline(
    ui: &Ui,
    screen: &Screen,
    editor: &Editor,
    face: &FaceBytes,
    colour: [f32; 4],
) {
    outline_of_width(ui, screen, editor, face, colour, OUTLINE_WIDTH);
}

/// The width of the picked faces' outlines, in pixels; the faces that follow a move are thinner.
const OUTLINE_WIDTH: f32 = 2.0;
const FOLLOWER_WIDTH: f32 = 1.0;

/// `outline` with a line `width` pixels wide.
fn outline_of_width(
    ui: &Ui,
    screen: &Screen,
    editor: &Editor,
    face: &FaceBytes,
    colour: [f32; 4],
    width: f32,
) {
    let list = ui.get_background_draw_list();
    if face[0] < 0x10 {
        let corners = editor.shown_corners(face);
        for (a, b) in closed_segments(&corners) {
            if let Some((a, b)) = screen.segment(a, b) {
                list.add_line(a, b, colour).thickness(width).build();
            }
        }
        return;
    }
    // A marker: a cross where it stands.
    let Some(p) = editor.shown_place(face) else {
        return;
    };
    let Some(at) = screen.on_window(p) else {
        return;
    };
    let r = ui.current_font_size() * 0.6;
    list.add_line([at[0] - r, at[1]], [at[0] + r, at[1]], colour)
        .thickness(width)
        .build();
    list.add_line([at[0], at[1] - r], [at[0], at[1] + r], colour)
        .thickness(width)
        .build();
}

/// The handle where it is: the middle of the points that move, with the window's places of the ends
/// of its three axes.
struct HandleView {
    /// The middle, in units.
    origin: [f64; 3],
    at: [f32; 2],
    ends: [[f32; 2]; 3],
}

fn handle_view(screen: &Screen, editor: &Editor) -> Option<HandleView> {
    let places: Vec<Point> = editor
        .moving_points()
        .into_iter()
        .filter_map(|p| editor.shown(p))
        .collect();
    let middle = handle::centre(&places)?;
    let length = screen.projection.units_for_pixels(middle, HANDLE_PIXELS)?;
    let origin = handle::in_units(middle);
    let at = screen.on_window(middle)?;
    let mut ends = [[0.0f32; 2]; 3];
    for axis in Axis::ALL {
        let mut end = middle;
        end[axis.index()] = end[axis.index()].saturating_add(handle::to_fixed(length));
        ends[axis.index()] = screen.on_window(end)?;
    }
    Some(HandleView { origin, at, ends })
}

/// The handle drawn: each axis a line with its letter, the one dragged or about to be lit up.
fn draw_handle(ui: &Ui, view: &HandleView, lit: Option<Axis>) {
    let list = ui.get_background_draw_list();
    let size = ui.current_font_size();
    for axis in Axis::ALL {
        let end = view.ends[axis.index()];
        let mut colour = AXIS_COLOURS[axis.index()];
        let thick = if lit == Some(axis) {
            colour[3] = 1.0;
            5.0
        } else {
            colour[3] = 0.85;
            3.0
        };
        list.add_line(view.at, end, colour).thickness(thick).build();
        list.add_circle(end, size * 0.4, colour)
            .filled(true)
            .build();
        list.add_text(
            [end[0] + size * 0.5, end[1] - size * 0.5],
            colour,
            match axis {
                Axis::X => "x",
                Axis::Y => "y",
                Axis::Z => "z",
            },
        );
    }
    list.add_circle(view.at, size * 0.3, [1.0, 1.0, 1.0, 1.0])
        .filled(true)
        .build();
}

/// The wireframe of the faces round the camera and the gaps among them in red.
fn draw_nearby(ui: &Ui, screen: &Screen, editor: &Editor) {
    let Some(nearby) = &editor.nearby else {
        return;
    };
    let list = ui.get_background_draw_list();
    if editor.wireframe {
        for &n in nearby
            .wire
            .iter()
            .filter(|n| !editor.view_hidden.contains(n))
            .take(MOST_WIRE)
        {
            let Some(bytes) = editor.image.faces.get(n as usize) else {
                continue;
            };
            let corners = editor.shown_corners(bytes);
            for (a, b) in closed_segments(&corners) {
                if let Some((a, b)) = screen.segment(a, b) {
                    list.add_line(a, b, WIRE).build();
                }
            }
        }
    }
    if editor.show_gaps {
        let fixed = |m: [f64; 3]| -> Point { m.map(|v| (v * f64::from(UNIT)) as i32) };
        for g in &nearby.gaps {
            if let Some((a, b)) = screen.segment(fixed(g.from), fixed(g.to)) {
                list.add_line(a, b, GAP).thickness(3.0).build();
            }
        }
    }
}

/// The overlay: the faces taken away as ghosts, the selection outlined, the faces that follow a
/// move, the corners, the handle, the pad's cursor.
pub(super) fn overlay(ui: &Ui, screen: &Screen, editor: &Editor) {
    let picked = editor.picked_face();
    draw_nearby(ui, screen, editor);
    super::free_corner_ui::draw(ui, screen, editor);
    super::overlaps::draw(ui, screen, editor);
    if editor.show_ghosts {
        for &face in editor.session.list().removed.keys() {
            if let Some(bytes) = editor.image.faces.get(face as usize) {
                let colour = if Some(face) == picked {
                    GHOST_PICKED
                } else {
                    GHOST
                };
                outline(ui, screen, editor, bytes, colour);
            }
        }
    }
    // The faces added that the scene does not show yet.
    for face in editor.session.base().faces..editor.image.faces.len() as u32 {
        if editor.scene_face(face).is_none()
            && let Some(bytes) = editor.image.faces.get(face as usize)
        {
            outline(ui, screen, editor, bytes, NEW);
        }
    }
    let picks = |ui: &Ui, places: &[Point], closed: bool| {
        let list = ui.get_background_draw_list();
        let r = ui.current_font_size() * 0.4;
        for pair in places.windows(2) {
            if let Some((a, b)) = screen.segment(pair[0], pair[1]) {
                list.add_line(a, b, NEW).thickness(2.0).build();
            }
        }
        if closed
            && places.len() > 2
            && let Some((a, b)) = screen.segment(places[places.len() - 1], places[0])
        {
            list.add_line(a, b, NEW).thickness(1.0).build();
        }
        let at: Vec<Option<[f32; 2]>> = places.iter().map(|&p| screen.on_window(p)).collect();
        for p in at.into_iter().flatten() {
            list.add_circle(p, r, NEW).filled(true).build();
        }
    };
    if !editor.new_corners.is_empty() {
        let places: Vec<Point> = editor
            .new_corners
            .iter()
            .filter_map(|c| match c {
                Corner::New(p) => Some(*p),
                Corner::Point(n) => editor.shown(*n),
            })
            .collect();
        picks(ui, &places, true);
    }
    for face in editor.followers() {
        if let Some(bytes) = editor.image.faces.get(face as usize) {
            outline_of_width(ui, screen, editor, bytes, FOLLOWS, FOLLOWER_WIDTH);
        }
    }
    let chosen: Vec<u32> = match editor.mode {
        Mode::Faces => editor.selected.iter().copied().collect(),
        Mode::Corner => picked.into_iter().collect(),
    };
    for face in chosen {
        if !editor.session.is_removed(face)
            && let Some(bytes) = editor.image.faces.get(face as usize)
        {
            outline(ui, screen, editor, bytes, PICKED);
        }
    }
    if editor.mode == Mode::Corner {
        let list = ui.get_background_draw_list();
        let r = ui.current_font_size() * 0.4;
        for p in editor.picked_points() {
            if let Some(at) = editor.shown(p).and_then(|q| screen.on_window(q)) {
                let colour = if editor.corners.contains(&p) {
                    CORNER_CHOSEN
                } else {
                    CORNER
                };
                list.add_rect([at[0] - r, at[1] - r], [at[0] + r, at[1] + r], colour)
                    .filled(editor.corners.contains(&p))
                    .thickness(2.0)
                    .build();
            }
        }
    }
    if editor.tool == Tool::Move
        && let Some(view) = handle_view(screen, editor)
    {
        let lit = editor.drag.as_ref().map(|d| d.axis).or_else(|| {
            let mouse = ui.mouse_pos();
            let at = [f64::from(mouse[0]), f64::from(mouse[1])];
            let ends = view.ends.map(|e| [f64::from(e[0]), f64::from(e[1])]);
            handle::grabbed(
                [f64::from(view.at[0]), f64::from(view.at[1])],
                ends,
                at,
                f64::from(GRAB * ui.current_font_size() / 13.0),
            )
        });
        draw_handle(ui, &view, lit);
    }
    if editor.pad_seen && editor.pad_driving {
        // The pad's cursor, at the middle of the screen.
        let [w, h] = ui.io().display_size();
        let list = ui.get_foreground_draw_list();
        let r = ui.current_font_size();
        let (x, y) = (w / 2.0, h / 2.0);
        for colour in [[0.0, 0.0, 0.0, 0.8], [1.0, 1.0, 1.0, 0.9]] {
            let width = if colour[0] == 0.0 { 4.0 } else { 2.0 };
            list.add_line([x - r, y], [x - r * 0.35, y], colour)
                .thickness(width)
                .build();
            list.add_line([x + r * 0.35, y], [x + r, y], colour)
                .thickness(width)
                .build();
            list.add_line([x, y - r], [x, y - r * 0.35], colour)
                .thickness(width)
                .build();
            list.add_line([x, y + r * 0.35], [x, y + r], colour)
                .thickness(width)
                .build();
        }
    }
}

/// A drag of the handle begun at the mouse on `axis`, if the line of sight can say where along it.
fn begin_drag(editor: &mut Editor, screen: &Screen, view: &HandleView, axis: Axis, at: [f32; 2]) {
    if !editor.mode_takes(HostEdits::MOVE_CORNERS) && editor.host_edits_refused() {
        return;
    }
    let game = [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ];
    let points: Vec<(u32, Point)> = editor
        .moving_points()
        .into_iter()
        .filter_map(|p| Some((p, *editor.image.points.get(p as usize)?)))
        .collect();
    let start = screen
        .projection
        .ray(game)
        .and_then(|ray| handle::along_axis(&ray, view.origin, axis));
    let Some(start) = start else {
        editor.message =
            "that axis points at the camera: turn the view to drag along it".to_owned();
        return;
    };
    editor.drag = Some(Drag {
        axis,
        points,
        origin: view.origin,
        start,
        amount: 0.0,
    });
}

/// The drag followed to the mouse.
fn follow_drag(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    let snap = editor.snap.then_some(f64::from(editor.step));
    let Some(drag) = editor.drag.as_mut() else {
        return;
    };
    let game = [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ];
    let along = screen
        .projection
        .ray(game)
        .and_then(|ray| handle::along_axis(&ray, drag.origin, drag.axis));
    if let Some(along) = along {
        let amount = along - drag.start;
        drag.amount = snap.map_or(amount, |step| handle::snap(amount, step));
        editor.points_stale = true;
        editor.course_changed();
    }
}

/// The drag ends where it is: the move is a step of the session.
fn end_drag(editor: &mut Editor) {
    let Some(drag) = editor.drag.take() else {
        return;
    };
    editor.points_stale = true;
    editor.course_changed();
    let points: Vec<u32> = drag.points.iter().map(|(p, _)| *p).collect();
    let delta = handle::delta(drag.axis, drag.amount);
    if delta == [0; 3] {
        editor.message = "not moved".to_owned();
        return;
    }
    move_by(editor, &points, delta);
}

/// The game's screen place of a place in the window's pixels.
pub(super) fn game_place(screen: &Screen, at: [f32; 2]) -> [f64; 2] {
    [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ]
}

/// A click in the corner-picking mode: the face under the mouse is picked and its corner nearest the
/// mouse is the corner chosen; it is also the next of the corners to merge. A plain click replaces
/// the corners picked with that one; `add` (Shift) adds it to them.
fn pick_merge_corner(editor: &mut Editor, screen: &Screen, at: [f32; 2], add: bool) {
    let chosen = editor.selected.clone();
    pick_at(editor, &screen.projection, game_place(screen, at), false);
    // The faces the corners were picked through are the faces a command on the picked faces
    // (Delete, Hide) acts on: Shift+click keeps those of the corners picked before.
    let keep_chosen = |editor: &mut Editor| {
        if add {
            editor.selected = chosen.clone();
        }
    };
    let Some(face) = editor.picked_face() else {
        keep_chosen(editor);
        editor.refuse("not picked: no face there, click the ground or a wall");
        return;
    };
    let nearest = editor
        .image
        .faces
        .get(face as usize)
        .map(|f| editor.image.face_points(f))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| {
            let on = screen.on_window(editor.shown(p)?)?;
            let d = (on[0] - at[0]).powi(2) + (on[1] - at[1]).powi(2);
            Some((p, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((point, _)) = nearest else {
        keep_chosen(editor);
        editor.refuse("not picked: that face has no corner in view");
        return;
    };
    if !add {
        editor.drop_picks();
    }
    if !editor.pick_corner(face, point) {
        keep_chosen(editor);
        editor.refuse(format!(
            "not added: the place of point {point} is picked already"
        ));
        return;
    }
    editor.selected = selection::after_corner_click(&chosen, face, add);
    editor.refusal = None;
    let n = editor.merge_picks.len();
    editor.message = match n {
        1 => format!("corner 1: point {point} of face {face}; Shift+click adds the next corner"),
        2 => format!(
            "corner 2: point {point} of face {face}; Ctrl+J merges the two (Shift+click adds more)"
        ),
        _ => format!(
            "corner {n}: point {point} of face {face}; Ctrl+J merges the {n} (Shift+click adds more)"
        ),
    };
}

/// The merge menu's choice made: the corners picked go to the merged place, one step of the session.
fn apply_merge(editor: &mut Editor, at: Place) {
    if editor.mode_takes(HostEdits::MOVE_CORNERS) {
        // The mode merges the picked places by an entry of its document.
        editor.ask_mode(HostEditIn::Merge {
            place: place_number(at),
        });
        return;
    }
    if editor.host_edits_refused() {
        return;
    }
    use rc2k_core::stage_edit::selection::with_coincident;
    use rc2k_core::stage_edit::weld::merge_places;
    if editor.merge_picks.len() < 2 {
        editor.refuse("not merged: pick two corners first (Tab for corners, click the first, then Shift+click the second)");
        return;
    }
    // Points kept apart at one corner's place go with it: a place counts once. Corners exactly at
    // one place already are refused by `merge_places`.
    let did = merge_places(&editor.image, &editor.merge_picks, at)
        .map(|moves| with_coincident(&editor.image.points, moves))
        .and_then(|moves| editor.session.move_points(&mut editor.image, &moves));
    match did {
        Ok(changed) => {
            let count = editor.merge_picks.len();
            said(editor, Some(changed), "");
            editor.keep_corner_picks();
            editor.refusal = None;
            editor.message = format!("merged {count} corners: {}", at.name());
        }
        Err(why) => editor.refuse(format!("not merged: {why}")),
    }
}

/// G: the selection (the corner or the faces) grabbed at the mouse.
fn begin_grab(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    if !editor.mode_takes(HostEdits::MOVE_CORNERS) && editor.host_edits_refused() {
        return;
    }
    let points: Vec<(u32, Point)> = editor
        .moving_points()
        .into_iter()
        .filter_map(|p| Some((p, *editor.image.points.get(p as usize)?)))
        .collect();
    let places: Vec<Point> = points.iter().map(|(_, at)| *at).collect();
    let Some(middle) = handle::centre(&places) else {
        editor.refuse("nothing to grab: pick a face (or, picking corners, a corner) first");
        return;
    };
    let normal = super::run::forward(&editor.camera);
    let Some(ray) = screen.projection.ray(game_place(screen, at)) else {
        editor.refuse(
            "cannot grab: the view cannot be turned back into a line of sight at the mouse",
        );
        return;
    };
    // The mouse moves the selection on a plane facing the view: through its middle, or, when that
    // is behind the view or beside it, ahead of the view (so a selection out of sight moves too).
    let origin = handle::grab_plane(ray.origin, normal, handle::in_units(middle));
    let Some(start) = handle::on_plane(&ray, origin, normal) else {
        editor.refuse(
            "cannot grab: the mouse's line of sight runs along the view's plane (turn the view)",
        );
        return;
    };
    editor.grab = Some(Grab {
        points,
        origin,
        normal,
        start,
        lock: None,
        offset: [0.0; 3],
        typed: Default::default(),
    });
    editor.message =
        "grab: move the mouse; X, Y, Z lock an axis (then type a distance in metres); a click or Enter keeps it, Escape or a right click cancels"
            .to_owned();
}

/// The grab followed to the mouse.
fn follow_grab(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    let Some(grab) = editor.grab.as_mut() else {
        return;
    };
    let hit = screen
        .projection
        .ray(game_place(screen, at))
        .and_then(|ray| handle::on_plane(&ray, grab.origin, grab.normal));
    // A distance typed along the locked axis is the move, wherever the mouse is.
    let typed = grab.lock.zip(grab.typed.value());
    if let Some((axis, metres)) = typed {
        let mut offset = [0.0; 3];
        offset[axis.index()] = metres;
        grab.offset = offset;
    } else if let Some(hit) = hit {
        grab.offset = handle::grab_offset(grab.start, hit, grab.lock);
    } else {
        return;
    }
    editor.points_stale = true;
    editor.course_changed();
}

/// The grab kept: the move is a step of the session.
fn keep_grab(editor: &mut Editor) {
    let Some(grab) = editor.grab.take() else {
        return;
    };
    editor.points_stale = true;
    editor.course_changed();
    let points: Vec<u32> = grab.points.iter().map(|(p, _)| *p).collect();
    let delta: Point = grab.offset.map(handle::to_fixed);
    if delta == [0; 3] {
        editor.message = "not moved".to_owned();
        return;
    }
    move_by(editor, &points, delta);
}

/// H hides the picked faces from view (it edits nothing), Alt+H shows them again.
fn hide_faces(editor: &mut Editor, hide: bool) {
    if hide {
        let faces: BTreeSet<u32> = editor
            .selected
            .iter()
            .copied()
            .chain(editor.picked_face())
            .collect();
        if faces.is_empty() {
            editor.refuse("nothing to hide: pick a face first");
            return;
        }
        editor.view_hidden.extend(faces.iter().copied());
        // What is hidden cannot stay picked: the point of hiding is to reach what is behind it.
        editor.selected.retain(|f| !editor.view_hidden.contains(f));
        editor.hits.clear();
        editor.picked = 0;
        editor.sync_corners();
        editor.message = format!(
            "{} hidden from view (Alt+H shows them)",
            super::words::count(faces.len(), "face")
        );
    } else {
        editor.message = format!(
            "{} shown again",
            super::words::count(editor.view_hidden.len(), "face")
        );
        editor.view_hidden.clear();
    }
    editor.scene_stale = true;
    editor.course_changed();
}

/// What the editor's keys asked for (G grab, X Y Z, Enter, H, Ctrl+J), done where the mouse and the view are.
pub(super) fn blender_keys(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    let asks = std::mem::take(&mut editor.asks);
    if let Some(axis) = asks.lock
        && let Some(grab) = editor.grab.as_mut()
    {
        // The same key again lets the lock go; a distance typed for one axis is not one for another.
        grab.lock = (grab.lock != Some(axis)).then_some(axis);
        grab.typed = Default::default();
        follow_grab(editor, screen, ui.mouse_pos());
    }
    if asks.typed
        && let Some(grab) = editor.grab.as_ref()
    {
        editor.message = match grab.lock {
            Some(axis) if !grab.typed.is_empty() => format!(
                "grab: {} {} m typed (Backspace edits; a click or Enter keeps it)",
                axis.name(),
                grab.typed.as_str()
            ),
            _ => "grab: the mouse moves it again (X, Y, Z lock an axis to type a distance)"
                .to_owned(),
        };
        follow_grab(editor, screen, ui.mouse_pos());
    }
    if asks.keep {
        keep_grab(editor);
    }
    if asks.grab && editor.tool == Tool::Line {
        super::line_grab::begin(editor, screen, ui.mouse_pos());
    } else if asks.grab {
        begin_grab(editor, screen, ui.mouse_pos());
    }
    if let Some(hide) = asks.hide {
        hide_faces(editor, hide);
    }
    if let Some(kind) = asks.merge {
        ask_merge(editor, kind);
    }
    if asks.extrude {
        super::face_copy_ui::begin_extrude(editor, screen, ui.mouse_pos());
    }
    if asks.duplicate {
        super::face_copy_ui::begin_duplicate(editor, screen, ui.mouse_pos());
    }
}

/// The merge menu asked for: refused, with the reason, when what it merges is not there to merge.
fn ask_merge(editor: &mut Editor, kind: MergeKind) {
    let refused = match kind {
        MergeKind::Corners if editor.merge_picks.len() < 2 => Some(
            "not merged: pick two corners first (Tab for corners, click the first, then Shift+click the second)".to_owned(),
        ),
        MergeKind::Corners => None,
        MergeKind::Pairs => pair_picks(&editor.image, &editor.merge_picks)
            .err()
            .map(|why| format!("not merged in pairs: {why}")),
        MergeKind::Collapse => strip_places(&editor.image, &faces_to_act_on(editor))
            .err()
            .map(|why| format!("not collapsed: {why}")),
    };
    match refused {
        Some(why) => {
            editor.context.back = false;
            editor.refuse(why);
        }
        None => editor.merge_ask = Some(kind),
    }
}

/// The merge menu (Ctrl+J, Ctrl+Shift+J, Collapse), at the mouse: where the merged corners go. Escape
/// or a click outside closes it; Up, Down and Enter choose by the keyboard, and Left goes back to the
/// right-click menu when it was opened from there. Hovering (or highlighting) an entry of the pairs'
/// or the strip's shows the pairs.
pub(super) fn merge_menu(ui: &Ui, editor: &mut Editor) {
    use rc2k_core::stage_edit::commands::{MenuMove, menu_key};
    const MENU: &str = "merge corners";
    if let Some(kind) = editor.merge_ask.take() {
        editor.merge_kind = kind;
        editor.merge_chosen = None;
        editor.merge_back = std::mem::take(&mut editor.context.back);
        ui.open_popup(MENU);
    }
    let kind = editor.merge_kind;
    let mut chosen = None;
    let mut hovered = false;
    let mut back = false;
    let mut lit = editor.merge_chosen;
    ui.popup(MENU, || {
        let moved = super::context_menu::mouse_moved(ui);
        let places: Vec<(Place, &str)> = Place::ALL.into_iter().zip(kind.names()).collect();
        for (n, &(place, name)) in places.iter().enumerate() {
            if ui.selectable_config(name).selected(lit == Some(n)).build() {
                chosen = Some(place);
            }
            if ui.is_item_hovered() {
                hovered = true;
                if moved {
                    lit = Some(n);
                }
            }
        }
        if let Some(key) = super::context_menu::key_pressed(ui) {
            match menu_key(lit, places.len(), key) {
                MenuMove::Choose(n) => lit = Some(n),
                MenuMove::Run(n) => {
                    chosen = Some(places[n].0);
                    ui.close_current_popup();
                }
                MenuMove::Back => {
                    back = true;
                    ui.close_current_popup();
                }
                MenuMove::Close => ui.close_current_popup(),
                MenuMove::Stay => {}
            }
        }
        hovered |= lit.is_some();
    });
    editor.merge_chosen = lit;
    let was_open = editor.merge_open;
    editor.merge_open = ui.is_popup_open(MENU);
    if was_open && !editor.merge_open {
        super::context_menu::closed(editor);
    }
    if back && editor.merge_back {
        editor.context.reopen = true;
    }
    if hovered {
        show_pairs(editor, kind);
    }
    if let Some(place) = chosen {
        match kind {
            MergeKind::Corners => apply_merge(editor, place),
            MergeKind::Pairs => apply_pairs(editor, place),
            MergeKind::Collapse => apply_collapse(editor, place),
        }
    }
}

/// The pairs of places `kind` would merge shown as lines (while a button or menu entry is hovered).
pub(super) fn show_pairs(editor: &mut Editor, kind: MergeKind) {
    let rungs = match kind {
        MergeKind::Corners => return,
        MergeKind::Pairs => pair_picks(&editor.image, &editor.merge_picks),
        MergeKind::Collapse => strip_places(&editor.image, &faces_to_act_on(editor)),
    };
    editor.preview = rungs.unwrap_or_default();
}

/// What a pairs or collapse merge did, said: one step of the session (or an entry of the mode).
fn merged_rungs(editor: &mut Editor, what: &str, at: Place, rungs: Vec<[Point; 2]>) {
    let plan = merge_rungs(&editor.image, &rungs, at, |f| editor.session.is_removed(f));
    let did = plan.and_then(|plan| {
        editor
            .session
            .move_points_removing(&mut editor.image, &plan.moves, &plan.remove)
            .map(|changed| (changed, plan.rungs.len(), plan.remove.len()))
    });
    match did {
        Ok((changed, pairs, away)) => {
            said(editor, Some(changed), "");
            editor.keep_corner_picks();
            editor.refusal = None;
            editor.message = format!(
                "{what}: {pairs} place(s), {away} face(s) deleted ({})",
                at.name()
            );
        }
        Err(why) => editor.refuse(format!("not {what}: {why}")),
    }
}

/// Ctrl+Shift+J's menu choice made: the two rows of corners picked merged in pairs.
fn apply_pairs(editor: &mut Editor, at: Place) {
    let rungs = match pair_picks(&editor.image, &editor.merge_picks) {
        Ok(rungs) => rungs,
        Err(why) => {
            editor.refuse(format!("not merged in pairs: {why}"));
            return;
        }
    };
    if editor.mode_takes(HostEdits::MOVE_CORNERS) {
        editor.ask_mode(HostEditIn::MergePairs {
            place: place_number(at),
        });
        return;
    }
    if editor.host_edits_refused() {
        return;
    }
    merged_rungs(editor, "merged in pairs", at, rungs);
}

/// The collapse menu's choice made: the shorter edges of the strip of faces picked collapsed.
fn apply_collapse(editor: &mut Editor, at: Place) {
    let faces = faces_to_act_on(editor);
    let rungs = match strip_places(&editor.image, &faces) {
        Ok(rungs) => rungs,
        Err(why) => {
            editor.refuse(format!("not collapsed: {why}"));
            return;
        }
    };
    if editor.mode_takes(HostEdits::MOVE_CORNERS) {
        editor.ask_mode(HostEditIn::Collapse {
            place: place_number(at),
            faces,
        });
        return;
    }
    if editor.host_edits_refused() {
        return;
    }
    merged_rungs(editor, "collapsed", at, rungs);
}

/// The number a mode is told a menu's choice by.
fn place_number(at: Place) -> u8 {
    Place::ALL.iter().position(|&p| p == at).unwrap_or_default() as u8
}

/// The mode of picking and the corners picked to merge, drawn over the scene.
pub(super) fn picking_marks(ui: &Ui, screen: &Screen, editor: &Editor) {
    let list = ui.get_background_draw_list();
    let size = ui.current_font_size();
    let [w, _] = ui.io().display_size();
    // Each on a dark plate: the sky and the ground behind are often as pale as the text.
    let plated = |at: [f32; 2], text: String| {
        let wide = ui.calc_text_size(&text)[0];
        let pad = size * 0.3;
        list.add_rect(
            [at[0] - pad, at[1] - pad * 0.5],
            [at[0] + wide + pad, at[1] + size + pad * 0.5],
            MARK_PLATE,
        )
        .filled(true)
        .rounding(pad)
        .build();
        list.add_text(at, STATUS, text);
    };
    plated([size * 0.8, size * 0.5], editor.views.name(&editor.camera));
    let doing = if editor.placing {
        "Placing the car: click the ground (P or Esc leaves)".to_owned()
    } else {
        match editor.tool {
            Tool::Move => match editor.mode {
                Mode::Faces => "Picking: faces (Tab for corners)".to_owned(),
                Mode::Corner => "Picking: corners (Tab for faces)".to_owned(),
            },
            Tool::Face => format!(
                "New face: {}",
                super::words::count(editor.new_corners.len(), "corner")
            ),
            Tool::Object => "New object: click the ground".to_owned(),
            Tool::Sculpt => "Sculpt the ground".to_owned(),
            Tool::Line => match super::lines::current(editor) {
                Some(line) => format!(
                    "Lines: {}, {}",
                    line.label(),
                    super::words::count(line.points.len(), "point")
                ),
                None => "Lines: click the ground to start a line".to_owned(),
            },
            Tool::Mod => super::mod_ui::tool_name(editor),
        }
    };
    let wide = ui.calc_text_size(&doing)[0];
    plated([(w - size * 28.0).max(w - wide - size), size * 0.5], doing);
    for pair in &editor.preview {
        if let [Some(a), Some(b)] = pair.map(|p| screen.on_window(p)) {
            list.add_line(a, b, CORNER_CHOSEN).thickness(3.0).build();
        }
    }
    for (n, pick) in editor.merge_picks.iter().enumerate() {
        let Some(at) = editor.shown(pick.point).and_then(|p| screen.on_window(p)) else {
            continue;
        };
        list.add_circle(at, size * 0.7, CORNER_CHOSEN)
            .thickness(2.0)
            .build();
        list.add_text(
            [at[0] + size * 0.8, at[1] - size * 0.8],
            CORNER_CHOSEN,
            (n + 1).to_string(),
        );
    }
}

/// The mouse's work on the handle, the camera and the picking.
pub(super) fn mouse(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    let at = ui.mouse_pos();
    if ui.io().mouse_delta() != [0.0, 0.0]
        || [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
            .iter()
            .any(|&b| ui.is_mouse_down(b))
    {
        // The mouse drives: the pad's cursor goes until the pad is used again.
        editor.pad_driving = false;
    }
    super::free_corner_ui::follow(ui, screen, editor, at);
    if super::knife_ui::active(editor) {
        super::knife_ui::mouse(ui, screen, editor, at);
        return;
    }
    if super::face_copy_ui::active(editor) {
        if ui.is_mouse_clicked(MouseButton::Right) {
            super::face_copy_ui::lay(editor, true);
        } else if ui.is_mouse_clicked(MouseButton::Left) {
            super::face_copy_ui::lay(editor, false);
        } else {
            super::face_copy_ui::follow(editor, screen, at);
        }
        return;
    }
    if super::line_grab::active(editor) {
        if ui.is_mouse_clicked(MouseButton::Right) {
            super::line_grab::cancel(editor);
        } else if ui.is_mouse_clicked(MouseButton::Left) {
            super::line_grab::keep(editor);
        } else {
            super::line_grab::follow(editor, screen, at, ui.io().key_ctrl());
        }
        return;
    }
    if editor.grab.is_some() {
        if ui.is_mouse_clicked(MouseButton::Right) {
            editor.cancel_grab();
        } else if ui.is_mouse_clicked(MouseButton::Left) {
            keep_grab(editor);
        } else {
            follow_grab(editor, screen, at);
        }
        return;
    }
    if super::turn_scale_ui::active(editor) {
        super::turn_scale_ui::follow_mouse(ui, editor);
        return;
    }
    if editor.objects.turning.is_some() {
        // R turns, tips or sizes the New object tool's object or the selected objects by the mouse
        // (and Shift and the wheel a notch at a time): a click keeps the change, the right button
        // gives it back (Escape does too).
        if ui.is_mouse_clicked(MouseButton::Right) {
            editor.objects.cancel_turning();
            editor.message = "change given back".to_owned();
        } else if ui.is_mouse_clicked(MouseButton::Left) {
            keep_turn(editor);
        } else {
            editor.objects.mouse_turns(ui.io().mouse_delta()[0]);
            let notches =
                rc2k_core::stage_edit::wheel::steps(&mut editor.wheel_sum, ui.io().mouse_wheel());
            if notches != 0 && ui.io().key_shift() {
                editor.objects.wheel(notches);
            }
        }
        return;
    }
    if editor.sculpt.is_stroking() {
        if ui.is_mouse_clicked(MouseButton::Right) {
            super::sculpt::cancel(editor);
        } else if ui.is_mouse_down(MouseButton::Left) {
            super::sculpt::follow(ui, screen, editor);
        } else {
            super::sculpt::release(editor);
        }
        return;
    }
    if super::lines_tie_ui::grabbed(editor) {
        // A handle G took: it follows the mouse, a click keeps it, the right button gives it back.
        if ui.is_mouse_clicked(MouseButton::Right) {
            super::lines::cancel(editor);
        } else if ui.is_mouse_clicked(MouseButton::Left) {
            super::lines::release(editor);
        } else {
            super::lines::follow(editor, screen, at, ui.io().key_ctrl());
        }
        return;
    }
    if super::lines::dragging(editor) {
        if ui.is_mouse_clicked(MouseButton::Right) {
            super::lines::cancel(editor);
        } else if ui.is_mouse_down(MouseButton::Left) {
            super::lines::follow(editor, screen, at, ui.io().key_ctrl());
        } else {
            super::lines::release(editor);
        }
        return;
    }
    if editor.drag.is_some() {
        if ui.is_mouse_clicked(MouseButton::Right) {
            cancel_drag(editor);
        } else if ui.is_mouse_down(MouseButton::Left) {
            follow_drag(editor, screen, at);
        } else {
            end_drag(editor);
        }
        return;
    }
    if super::pace_notes_ui::dragging(editor) {
        super::pace_notes_ui::follow(ui, screen, editor);
        return;
    }
    if let Some(begun) = editor.boxing {
        if ui.is_mouse_clicked(MouseButton::Right) {
            editor.boxing = None;
            editor.message = "box cancelled".to_owned();
        } else if !ui.is_mouse_down(MouseButton::Left) {
            editor.boxing = None;
            editor.boxed = Some((begun.from, at, std::time::Instant::now()));
            let moved = (at[0] - begun.from[0])
                .abs()
                .max((at[1] - begun.from[1]).abs());
            if moved < super::boxsel::LEAST_BOX {
                // Hardly moved: a click where it began.
                if super::network_overlay::click(editor, screen, begun.from) {
                    // A place of the road network overlay picked for its box.
                } else if editor.placing {
                    super::place_car::click(
                        editor,
                        &screen.projection,
                        game_place(screen, begun.from),
                    );
                } else if editor.tool == Tool::Mod {
                    let held = super::mod_ui::modifier_bits(
                        ui.io().key_shift(),
                        ui.io().key_ctrl(),
                        ui.io().key_alt(),
                    );
                    editor.modes.requests.push(super::mode::Request::Click {
                        at: begun.from,
                        modifiers: held,
                    });
                } else if editor.tool == Tool::Line {
                    super::lines::click(
                        editor,
                        screen,
                        begun.from,
                        ui.current_font_size(),
                        ui.io().key_alt(),
                    );
                } else if editor.tool != Tool::Move {
                    let snap = f64::from(
                        super::free_corner_ui::SNAP_PIXELS / screen.scale[0].max(f32::MIN_POSITIVE),
                    );
                    add_corner(
                        editor,
                        &screen.projection,
                        game_place(screen, begun.from),
                        snap,
                    );
                } else if begun.combine == Combine::Subtract {
                    // Ctrl+click (Shift+Ctrl+click adds): the row from the face or corner picked to this one.
                    super::row_pick::click(editor, screen, begun.from, begun.shift);
                } else if editor.mode == Mode::Corner {
                    pick_merge_corner(editor, screen, begun.from, begun.combine == Combine::Add);
                } else if ui.io().key_alt()
                    && !editor.hits.is_empty()
                    && near(editor.last_click, begun.from)
                {
                    // Alt+click again where the last click was: the next face under it.
                    next_hit(editor, begun.combine == Combine::Add);
                    editor.message = format!(
                        "face {} of the {} under the cursor",
                        editor.picked + 1,
                        editor.hits.len()
                    );
                } else {
                    click(editor, screen, begun.from, begun.combine == Combine::Add);
                    editor.last_click = begun.from;
                }
            } else if !editor.placing && editor.tool == Tool::Line {
                super::lines::box_select(editor, screen, begun.from, at, begun.combine);
            } else if !editor.placing {
                super::boxsel::finish(editor, screen, begun.from, at, begun.combine);
            }
        }
        return;
    }
    if ui.io().want_capture_mouse() {
        editor.context.press = None;
        return;
    }
    if super::sections_ui::pick_click(ui, screen, editor) {
        return;
    }
    if super::pace_notes_ui::click(ui, screen, editor) {
        return;
    }
    let sculpting = editor.tool == Tool::Sculpt;
    if sculpting && super::sculpt::mouse(ui, screen, editor) {
        return;
    }
    // The wheel moves the camera along the view, a step a notch (a notch comes over several frames);
    // the Sculpt tool's wheel sets its radius, and Ctrl and the wheel move the camera; while X is
    // held for painting the wheel is the paint brush's.
    let notches = if (sculpting && !ui.io().key_ctrl()) || super::paint::takes_wheel(ui, editor) {
        0
    } else {
        rc2k_core::stage_edit::wheel::steps(&mut editor.wheel_sum, ui.io().mouse_wheel())
    };
    let shift = ui.io().key_shift()
        || crate::input::held_keys::is_down(super::run::key::SHIFT)
        || crate::input::held_keys::is_down(super::run::key::RIGHT_SHIFT);
    if notches != 0 && editor.tool == Tool::Object && shift {
        // Shift and the wheel turn the New object tool's object a notch (15 degrees) at a time.
        editor.objects.wheel(notches);
        editor.message = format!("turned to {:.0} degrees", editor.objects.degrees);
    } else if notches != 0 && shift && !selected_objects(editor).is_empty() {
        // The same turns the objects selected on the course, each a notch from where it stands.
        turn_selected(
            editor,
            Turn::By(notches as f32 * super::objects::DEGREES_PER_NOTCH),
        );
    } else if notches != 0 && editor.map.is_none() && editor.views.is_ortho() {
        // An orthographic view zooms: about the cursor.
        let (_, _, centre) = screen.projection.parts();
        let about = [
            f64::from(at[0] / screen.scale[0] - centre[0]),
            f64::from(at[1] / screen.scale[1] - centre[1]),
        ];
        editor.views.zoom(&editor.camera, notches, about);
    } else if notches != 0 && editor.map.is_none() {
        let by = rc2k_core::stage_edit::wheel::dolly(
            super::run::forward(&editor.camera),
            SPEEDS[editor.speed],
            notches,
        );
        for k in 0..3 {
            editor.camera.place[k] += by[k];
        }
    }
    if ui.is_mouse_down(MouseButton::Middle) && editor.views.is_ortho() {
        let [dx, dy] = ui.io().mouse_delta();
        editor.views.drag(
            &editor.camera,
            [
                f64::from(dx / screen.scale[0]),
                f64::from(dy / screen.scale[1]),
            ],
        );
    }
    right_button(ui, screen, editor, at);
    if ui.is_mouse_clicked(MouseButton::Left) {
        let reach = GRAB * ui.current_font_size() / 13.0;
        if editor.tool == Tool::Line
            && super::lines::press(
                editor,
                screen,
                at,
                ui.current_font_size(),
                ui.io().key_shift(),
                ui.io().key_alt() || ui.io().key_ctrl(),
            )
        {
            return;
        }
        if editor.tool != Tool::Move {
            // A click adds a corner or a point; a drag is a box that chooses faces (the faces chosen
            // lend their lights and their look to what is made).
            editor.boxing = Some(Boxing {
                from: at,
                combine: Combine::of_keys(ui.io().key_shift(), ui.io().key_ctrl()),
                shift: ui.io().key_shift(),
            });
            return;
        }
        if let Some(view) = handle_view(screen, editor) {
            let ends = view.ends.map(|e| [f64::from(e[0]), f64::from(e[1])]);
            let grabbed = handle::grabbed(
                [f64::from(view.at[0]), f64::from(view.at[1])],
                ends,
                [f64::from(at[0]), f64::from(at[1])],
                f64::from(reach),
            );
            if let Some(axis) = grabbed {
                begin_drag(editor, screen, &view, axis, at);
                return;
            }
        }
        // A click or a box: which, the release says.
        editor.boxing = Some(Boxing {
            from: at,
            combine: Combine::of_keys(ui.io().key_shift(), ui.io().key_ctrl()),
            shift: ui.io().key_shift(),
        });
    }
}

/// The right button in the view: held and moved it turns the camera; pressed and let go without
/// moving it opens the menu of the selection's commands (`right_click::CLICK_REACH`).
fn right_button(ui: &Ui, screen: &Screen, editor: &mut Editor, at: [f32; 2]) {
    use rc2k_core::stage_edit::right_click::{CLICK_REACH, Press};
    if ui.is_mouse_clicked(MouseButton::Right) {
        editor.context.press = Some(Press::begin(at));
    }
    let Some(press) = editor.context.press.as_mut() else {
        return;
    };
    if ui.is_mouse_down(MouseButton::Right) {
        let reach = CLICK_REACH * ui.current_font_size() / 13.0;
        if press.follow(at, reach) {
            let [dx, dy] = ui.io().mouse_delta();
            editor.camera.yaw += f64::from(dx) * LOOK;
            editor.camera.pitch -= f64::from(dy) * LOOK;
        }
        return;
    }
    let click = press.is_click();
    editor.context.press = None;
    if click {
        editor.context.clicked = pick_for_menu(editor, screen, at, ui.current_font_size());
        editor.context.ask = true;
    }
}

/// What a right click is on, for the menu. With the Move tool (or a mode's), a right click on a face
/// that is not selected picks it first (as Blender's does); one on a face of the selection, or on
/// nothing, leaves the selection as it is. In the Lines tool it is a line's point, a line's curve
/// or the ground (`lines::menu_target`).
fn pick_for_menu(editor: &mut Editor, screen: &Screen, at: [f32; 2], font: f32) -> Clicked {
    if editor.map.is_some() {
        return Clicked::Ground;
    }
    if editor.tool == Tool::Line {
        return super::lines::menu_target(editor, screen, at, font);
    }
    let game = [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ];
    let Some(ray) = screen.projection.ray(game) else {
        return Clicked::Ground;
    };
    let Some(face) = super::object_shapes::pick_pickable(editor, &ray)
        .first()
        .map(|h| h.face)
    else {
        return Clicked::Ground;
    };
    if !matches!(editor.tool, Tool::Move | Tool::Mod) {
        return Clicked::Ground;
    }
    if !editor.selected.contains(&face) && editor.tool == Tool::Move {
        pick_at(editor, &screen.projection, game, false);
    }
    if editor.mode == Mode::Corner {
        Clicked::Corner
    } else if super::host_edits::is_object_face(editor, face) {
        Clicked::Object
    } else {
        Clicked::Face
    }
}

/// Whether two places of the window (pixels) are within a few pixels of each other.
fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() <= CLICK_REACH && (a[1] - b[1]).abs() <= CLICK_REACH
}

/// The place on a line of sight `distance` along it, in the points' fixed point.
pub(super) fn along(ray: &Ray, distance: f64) -> Point {
    std::array::from_fn(|k| {
        ((ray.origin[k] + ray.direction[k] * distance) * f64::from(UNIT)).round() as i32
    })
}

/// A corner picked for what is new: the drawn face under a place of the game's screen (not one taken
/// away) gives the place; a wall's takes the face's nearest corner point, a face's joins a point the
/// stage has within reach or makes a new one. A New face corner over empty space, once a corner is
/// picked, lands on a corner or an edge within `snap` pixels of the game's screen, else on the plane
/// of the corners picked (`free_corner_ui`).
pub(super) fn add_corner(
    editor: &mut Editor,
    projection: &rc2k_core::stage_edit::view::Projection,
    game: [f64; 2],
    snap: f64,
) {
    let Some(ray) = projection.ray(game) else {
        editor.refuse("not picked: the view cannot be turned back into a place on the ground");
        return;
    };
    let hits = pick(&editor.image, &ray, |f| {
        !editor.session.is_removed(f)
            && !editor.view_hidden.contains(&f)
            && editor.image.faces.get(f as usize).is_some_and(is_drawn)
    });
    let Some(hit) = hits.first() else {
        if editor.tool != Tool::Face || editor.new_corners.is_empty() {
            editor.refuse("not picked: no face there, click the ground or a wall");
            return;
        }
        match super::free_corner_ui::land(editor, projection, &ray, game, snap) {
            Ok(landing) => {
                let reach = super::free_corner_ui::plane_snap();
                let corner = super::free_corner_ui::corner_of(landing);
                let before = editor.new_corners.len();
                pick_corner(editor, corner, reach);
                if editor.new_corners.len() > before {
                    editor.message.push_str(match landing {
                        Landing::Point(_) => " (over empty space: on the corner near the mouse)",
                        Landing::Edge(_) => " (over empty space: on the edge near the mouse)",
                        Landing::Plane(_) => {
                            " (over empty space: on the plane of the corners picked)"
                        }
                    });
                }
            }
            Err(why) => editor.refuse(why.0),
        }
        return;
    };
    let at = along(&ray, hit.distance);
    if editor.tool == Tool::Object {
        put_object(editor, at, hit.face);
        return;
    }
    let reach = (SNAP_REACH * f64::from(UNIT)) as i32;
    let corner =
        build::nearest_point(&editor.image, at, reach).map_or(Corner::New(at), Corner::Point);
    pick_corner(editor, corner, reach);
}

/// Where a corner picked for a new face lies.
fn corner_place(editor: &Editor, corner: Corner) -> Option<Point> {
    match corner {
        Corner::New(p) => Some(p),
        Corner::Point(n) => editor.shown(n),
    }
}

/// Whether two corners are the same place, within the reach a pick joins a point by.
fn same_corner(editor: &Editor, a: Corner, b: Corner, reach: i32) -> bool {
    if a == b {
        return true;
    }
    let (Some(a), Some(b)) = (corner_place(editor, a), corner_place(editor, b)) else {
        return false;
    };
    let square: i128 = (0..3)
        .map(|k| {
            let d = i128::from(a[k]) - i128::from(b[k]);
            d * d
        })
        .sum();
    square <= i128::from(reach) * i128::from(reach)
}

/// A corner picked for the new face: it joins the corners, unless it is the first one again (the
/// face is then closed and made, from three corners or four), or one that is in the face already
/// (refused, with the reason).
fn pick_corner(editor: &mut Editor, corner: Corner, reach: i32) {
    let count = editor.new_corners.len();
    if count >= 3 && same_corner(editor, editor.new_corners[0], corner, reach) {
        make_new(editor);
        return;
    }
    if let Some(at) =
        (0..count).find(|&k| same_corner(editor, editor.new_corners[k], corner, reach))
    {
        editor.refuse(format!(
            "not picked: that is corner {} already, click another place{}",
            at + 1,
            if count >= 3 {
                " (or the first corner again to close the face)"
            } else {
                ""
            }
        ));
        return;
    }
    if count >= 4 {
        editor.refuse(
            "not picked: a face has four corners at most: click the first corner to close it, or clear the corners",
        );
        return;
    }
    editor.refusal = None;
    editor.message = match corner {
        Corner::Point(p) => format!("corner {}: the stage's point {p}", count + 1),
        Corner::New(p) => format!("corner {}: a new point at {}", count + 1, units_text(p)),
    };
    editor.message.push_str(match count + 1 {
        1 | 2 => "; click the next corner",
        3 => "; click the first corner again to close a triangle, or a fourth corner",
        _ => "; click the first corner again to close the face",
    });
    editor.new_corners.push(corner);
}

/// How the selected objects are turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Turn {
    /// To face this many degrees.
    To(f32),
    /// This many degrees more, each from where it stands.
    By(f32),
}

/// The selected faces that are objects standing on the course and not taken away.
pub(super) fn selected_objects(editor: &Editor) -> Vec<u32> {
    editor
        .selected
        .iter()
        .copied()
        .filter(|&f| {
            !editor.session.is_removed(f)
                && editor
                    .image
                    .faces
                    .get(f as usize)
                    .is_some_and(rc2k_core::stage_edit::look::is_object)
        })
        .collect()
}

/// R: the turn by the mouse begins, of the New object tool's object or, with another tool up, of the
/// selected objects (which then start from the first one's pose). X, Y, Z and S then choose what
/// the mouse changes (`choose_axis`).
pub(super) fn begin_turn(editor: &mut Editor) {
    let of_selection = editor.tool != Tool::Object;
    if of_selection {
        let Some(&first) = selected_objects(editor).first() else {
            editor.refuse("nothing to turn: select an object first");
            return;
        };
        if !super::host_edits::takes_objects(editor) && editor.host_edits_refused() {
            return;
        }
        let pose = Pose::of(&editor.image.faces[first as usize]);
        let tool = editor.objects.pose();
        editor.objects.set_pose(super::objects::ToolPose {
            degrees: super::objects::degrees_of(pose.yaw),
            lean: pose.lean,
            lean_heading: pose.lean_heading,
            size: Some(pose.size),
        });
        editor.objects.begin_turning(Some(tool));
    } else {
        editor.objects.begin_turning(None);
    }
    editor.message =
        "turning the object: move the mouse or type degrees; X or Z tips it about that \
                      axis, Y turns it, S sizes it; Enter keeps it, Esc gives it back"
            .to_owned();
}

/// X, Y, Z or S while turning: what the mouse and the typed number change.
pub(super) fn choose_axis(editor: &mut Editor, axis: super::objects::Axis) {
    let usual = tool_usual_size(editor);
    editor.objects.switch_axis(axis, usual);
    editor.message = format!(
        "{} the object: move the mouse or type {}, Enter keeps it, Esc gives it back",
        axis.what(),
        if axis == super::objects::Axis::Size {
            "how many times the model"
        } else {
            "degrees"
        }
    );
}

/// The size the New object tool's kind is put at when the tool sets none.
fn tool_usual_size(editor: &Editor) -> u8 {
    editor
        .objects
        .kind
        .and_then(|kind| editor.objects.catalogue.entry(kind))
        .map_or(NATURAL_SIZE, |e| Pose::of(&e.choice.record).size)
}

/// Enter or a click: the change is kept. Of the selected objects it is made, as one step.
pub(super) fn keep_turn(editor: &mut Editor) {
    use super::objects::Axis;
    let Some(turning) = editor.objects.turning.clone() else {
        return;
    };
    // What the change came to, before the tool takes its own pose back.
    let size = editor.objects.size;
    let degrees = editor.objects.degrees;
    editor.objects.keep_turning();
    if !turning.of_selection {
        editor.message = format!(
            "kept: {:.0} degrees, leaning {:.0} degrees, size {}",
            editor.objects.degrees,
            degrees_of_byte(editor.objects.lean),
            editor
                .objects
                .size
                .map_or("as usual".to_owned(), |s| format!(
                    "{:.2}",
                    times_of_size(s)
                ))
        );
        return;
    }
    match turning.axis {
        Axis::Upright => turn_selected(editor, Turn::To(degrees)),
        Axis::Level(axis) => {
            pose_selected(editor, "tipped", |own| turning.tip(own, axis));
        }
        Axis::Size => {
            let Some(size) = size else {
                return;
            };
            pose_selected(editor, "sized", |own| Pose { size, ..own });
        }
    }
}

/// The selected objects each given the pose `change` makes of its own, as one step of the session
/// (they stay selected); `done` says what was done ("tipped").
pub(super) fn pose_selected(editor: &mut Editor, done: &str, change: impl Fn(Pose) -> Pose) {
    let faces = selected_objects(editor);
    if faces.is_empty() {
        editor.refuse("nothing to change: select an object first");
        return;
    }
    let poses: Vec<(u32, Pose)> = faces
        .iter()
        .map(|&f| (f, change(Pose::of(&editor.image.faces[f as usize]))))
        .collect();
    if super::host_edits::takes_objects(editor) {
        super::host_edits::pose_objects(editor, &poses, done);
        return;
    }
    if editor.host_edits_refused() {
        return;
    }
    let changed_count = poses
        .iter()
        .filter(|&&(f, pose)| Pose::of(&editor.image.faces[f as usize]) != pose)
        .count() as u32;
    match editor.session.stand_objects(&mut editor.image, &poses) {
        Ok(changed) => {
            said(editor, Some(changed), "");
            let end = editor.image.faces.len() as u32;
            editor.selected = (end - changed_count..end).collect();
            editor.message = format!("{changed_count} object(s) {done} (Ctrl+Z takes it back)");
        }
        Err(why) => editor.refuse(format!("not {done}: {}", why.0)),
    }
}

/// The selected objects turned as one step of the session (the turned ones stay selected).
pub(super) fn turn_selected(editor: &mut Editor, how: Turn) {
    let faces = selected_objects(editor);
    if faces.is_empty() {
        editor.refuse("nothing to turn: select an object first");
        return;
    }
    let turns: Vec<(u32, u8)> = faces
        .iter()
        .map(|&f| {
            let now = rc2k_core::stage_edit::look::object_yaw(&editor.image.faces[f as usize]);
            let to = match how {
                Turn::To(degrees) => super::objects::record_yaw(degrees),
                Turn::By(degrees) => now.wrapping_add(super::objects::record_yaw(degrees)),
            };
            (f, to)
        })
        .collect();
    if super::host_edits::takes_objects(editor) {
        super::host_edits::turn_objects(editor, &turns);
        return;
    }
    if editor.host_edits_refused() {
        return;
    }
    let turned = turns
        .iter()
        .filter(|&&(f, to)| {
            rc2k_core::stage_edit::look::object_yaw(&editor.image.faces[f as usize]) != to
        })
        .count() as u32;
    match editor.session.turn_objects(&mut editor.image, &turns) {
        Ok(changed) => {
            said(editor, Some(changed), "");
            let end = editor.image.faces.len() as u32;
            editor.selected = (end - turned..end).collect();
            editor.message = format!("{turned} object(s) turned (Ctrl+Z takes it back)");
        }
        Err(why) => editor.refuse(format!("not turned: {}", why.0)),
    }
}

/// A new object of the chosen kind at `at`, on the ground face `ground`, turned as the tool has it: one
/// step of the session (with the stage's table of objects and picture lists it needs), the object picked.
fn put_object(editor: &mut Editor, at: Point, ground: u32) {
    let Some(entry) = editor
        .objects
        .kind
        .and_then(|kind| editor.objects.catalogue.entry(kind))
        .cloned()
    else {
        editor.refuse("not put: choose an object in the tool's list first");
        return;
    };
    // The record stands as the tool has it: leant, and sized (or at the kind's usual size).
    let mut entry = entry;
    let usual = Pose::of(&entry.choice.record).size;
    entry.choice.record = editor.objects.record_pose(usual).put(&entry.choice.record);
    if super::host_edits::takes_objects(editor) {
        let degrees = editor.objects.degrees;
        super::host_edits::put_object(editor, &entry, at, f64::from(degrees));
        return;
    }
    if editor.host_edits_refused() {
        return;
    }
    let Some(prefs) = super::objects::stage_prefs(editor) else {
        editor.refuse("not put: the stage's settings are not known");
        return;
    };
    let yaw = editor.objects.yaw();
    let kind = entry.choice.kind;
    let plan = match objects::plan(
        &editor.image,
        &prefs,
        &entry.choice,
        &entry.skins,
        &entry.places,
        at,
        yaw,
        ground,
    ) {
        Ok(plan) => plan,
        Err(why) => {
            editor.refuse(format!("not put: {}", why.0));
            return;
        }
    };
    let before = editor.image.faces.len();
    match editor
        .session
        .add_object(&mut editor.image, plan.point, &plan.face, &plan.tables)
    {
        Ok(changed) => {
            said(editor, Some(changed), "");
            editor.selected = (before as u32..editor.image.faces.len() as u32).collect();
            editor.refusal = None;
            let notes = if plan.notes.is_empty() {
                String::new()
            } else {
                format!("; {}", plan.notes.join("; "))
            };
            editor.message = format!(
                "object {kind} put on face {ground} at {}, turned {:.0} degrees{notes} (Ctrl+Z takes it back)",
                units_text(at),
                editor.objects.degrees
            );
        }
        Err(why) => editor.refuse(format!("not put: {}", why.0)),
    }
}

/// What the new face or wall is made as, or why it cannot be.
fn new_look(editor: &mut Editor) -> Option<Look> {
    if editor.new_look.texture == 0 {
        editor.refuse(
            "not made: choose a texture for what is new first (the Textures window, or \"Copy the picked face's look\")",
        );
        return None;
    }
    Some(editor.new_look)
}

/// A plan added to the course as one step; what it made is selected.
fn apply_plan(editor: &mut Editor, plan: &Plan, what: &str) {
    if super::host_edits::takes_faces(editor) {
        // A mode that takes the faces the tools add lays them from the document: any tool that ends
        // here is covered.
        super::host_edits::laid(editor, plan, what);
        return;
    }
    if editor.host_edits_refused() {
        return;
    }
    let before = editor.image.faces.len();
    match editor
        .session
        .add_with_looks(&mut editor.image, &plan.points, &plan.faces, &plan.looks)
    {
        Ok(changed) => {
            editor
                .looks_dirty
                .extend(plan.looks.iter().map(|(f, _)| *f));
            said(editor, Some(changed), "");
            editor.selected = (before as u32..editor.image.faces.len() as u32).collect();
            editor.new_corners.clear();
            editor.refusal = None;
            let notes = if plan.notes.is_empty() {
                String::new()
            } else {
                format!(" ({})", plan.notes.join("; "))
            };
            editor.message = format!(
                "{what}: {} face(s), {} new point(s), {} ground face(s) made solid{notes}",
                plan.faces.len(),
                plan.points.len(),
                plan.looks.len()
            );
        }
        Err(why) => editor.refuse(format!("not added: {why}")),
    }
}

/// The new face made of the corners picked.
pub(super) fn make_new(editor: &mut Editor) {
    match editor.tool {
        Tool::Move | Tool::Mod => {
            editor.refuse("nothing made: pick the New face tool first");
        }
        Tool::Object => {
            editor.refuse("click the ground to put the object there");
        }
        Tool::Line => {
            editor.refuse("nothing made: Apply builds the line being edited");
        }
        Tool::Sculpt if editor.sculpt.mode == super::sculpt::Mode::Bumps => {
            super::sculpt_bumps::enter(editor);
        }
        Tool::Sculpt => {
            editor.refuse("nothing made: drag over the ground to sculpt it");
        }
        Tool::Face => {
            let count = editor.new_corners.len();
            if !(3..=4).contains(&count) {
                editor.refuse(format!(
                    "not made: a face needs three or four corners, {count} picked: click the ground for each corner"
                ));
                return;
            }
            let Some(look) = new_look(editor) else {
                return;
            };
            // The face the corners are picked on first lends its lights.
            let like = editor
                .selected
                .iter()
                .next()
                .and_then(|&f| editor.image.faces.get(f as usize))
                .filter(|f| is_drawn(f))
                .copied();
            match build::ground_face(&editor.image, &editor.new_corners, look, like.as_ref()) {
                Ok(plan) => apply_plan(editor, &plan, "a face added"),
                Err(why) => editor.refuse(format!("not added: {why}")),
            }
        }
    }
}

/// The faces selected that a look can be changed on (drawn, there).
pub(super) fn looks_to_change(editor: &Editor) -> Vec<u32> {
    editor
        .selected
        .iter()
        .copied()
        .filter(|&f| {
            !editor.session.is_removed(f)
                && editor.image.faces.get(f as usize).is_some_and(is_drawn)
        })
        .collect()
}

/// The faces of `faces` that a look can be changed on (drawn, there).
pub(super) fn looks_to_change_in(editor: &Editor, faces: &[u32]) -> Vec<u32> {
    faces
        .iter()
        .copied()
        .filter(|&f| {
            !editor.session.is_removed(f)
                && editor.image.faces.get(f as usize).is_some_and(is_drawn)
        })
        .collect()
}

/// The switches `set` put on the selected faces and `clear` taken off them.
pub(super) fn switch_selected(editor: &mut Editor, set: u16, clear: u16) {
    let faces = looks_to_change(editor);
    if faces.is_empty() {
        editor.message = "select a drawn face first".to_owned();
        return;
    }
    if editor.mode_takes(HostEdits::SWITCHES) {
        editor.ask_mode(HostEditIn::Switches { set, clear, faces });
        return;
    }
    if editor.program_looks_refused("the switches of faces cannot be changed in this course") {
        return;
    }
    match editor
        .session
        .change_looks(&mut editor.image, &faces, |l| l.with_switches(set, clear))
    {
        Ok(changed) => said(editor, Some(changed), ""),
        Err(why) => editor.message = format!("not changed: {why}"),
    }
}

/// The texture put on the selected faces.
pub(super) fn retexture_selected(editor: &mut Editor, texture: u16) {
    if editor.texture_target == super::over_ui::TextureTarget::Over {
        super::over_ui::put_texture(editor, texture);
        return;
    }
    let faces = looks_to_change(editor);
    if faces.is_empty() {
        editor.message = "select a drawn face first".to_owned();
        return;
    }
    if editor.mode_takes(HostEdits::TEXTURE) {
        // The mode names the texture by its kind: its entry's number changes when the course is built again.
        let Some(kind) = editor.texture_kind(usize::from(texture)) else {
            editor.refuse(format!("not changed: the course has no texture {texture}"));
            return;
        };
        editor.ask_mode(HostEditIn::Texture {
            texture,
            kind,
            faces,
        });
        return;
    }
    if editor.program_looks_refused("a texture from the list cannot be put on faces in this course")
    {
        return;
    }
    match editor
        .session
        .change_looks(&mut editor.image, &faces, |l| l.with_first_texture(texture))
    {
        Ok(changed) => said(editor, Some(changed), ""),
        Err(why) => editor.message = format!("not changed: {why}"),
    }
}

/// Ctrl+T: the picked face (the one clicked last) gives its own picture to the other selected faces
/// (a picture over theirs stays), as one step.
pub(super) fn copy_picture(editor: &mut Editor) {
    let Some(source) = editor.picked_face() else {
        editor.message =
            "pick the face whose picture it is, then the faces that take it".to_owned();
        return;
    };
    let faces: Vec<u32> = looks_to_change(editor)
        .into_iter()
        .filter(|&f| f != source)
        .collect();
    let Some(taken) = super::give::taken_of(editor, source) else {
        editor.refuse("not changed: the picked face is not a drawn face");
        return;
    };
    if faces.is_empty() {
        editor.message =
            "select the faces that take the picture too (Shift+click), the one clicked last gives it"
                .to_owned();
        return;
    }
    super::give::give(
        editor,
        &faces,
        super::give::Gift::Look(Box::new(taken), Parts::PICTURE_ONLY),
    );
}

/// The light of the corners picked (the points the move tool would move) set or stepped, in every
/// face that uses them, as one step.
pub(super) fn light_corners(editor: &mut Editor, edit: rc2k_core::stage_edit::light::LightEdit) {
    use rc2k_core::stage_edit::light::LightEdit;
    // A course a mod's program builds is lit by entries of the mode's document: the mode makes
    // them, as its own buttons do.
    if editor.mode_takes(HostEdits::LIGHT) {
        editor.ask_mode(match edit {
            LightEdit::Set(value) => HostEditIn::LightTo(value),
            LightEdit::Step(by) => HostEditIn::LightStep(by),
        });
        return;
    }
    if editor.program_looks_refused("the corner lights of this course cannot be changed here") {
        return;
    }
    let points = editor.moving_points();
    if points.is_empty() {
        editor.message = "pick corners (Tab) or faces first".to_owned();
        return;
    }
    let lights = rc2k_core::stage_edit::light::corner_lights(
        &editor.image,
        &editor.users,
        &points,
        |f| !editor.session.is_removed(f),
        edit,
    );
    if lights.is_empty() {
        editor.message = "nothing to change: the corners have that light".to_owned();
        return;
    }
    match editor.session.set_lights(&mut editor.image, &lights) {
        Ok(changed) => said(editor, Some(changed), ""),
        Err(why) => editor.message = format!("not changed: {why}"),
    }
}

/// A place in units as the panel writes it.
pub(super) fn units_text(p: Point) -> String {
    let u = |v: i32| f64::from(v) / f64::from(UNIT);
    format!("{:.3}, {:.3}, {:.3}", u(p[0]), u(p[1]), u(p[2]))
}

/// What is not saved and where it goes, for the question asked before the editor closes.
pub(super) fn unsaved_words(editor: &Editor) -> String {
    use super::words::count;
    let list = editor.session.list();
    let edits = list.removed.len()
        + list.moved.len()
        + list.added_faces.len()
        + list.added_points.len()
        + list.changed.len()
        + list.lit.len();
    let mut parts = Vec::new();
    if editor.session.changed() && edits > 0 {
        parts.push(count(edits, "stage edit"));
    }
    if editor.road_work_unsaved {
        parts.push("the roads laid by Apply".to_owned());
    }
    if editor.modes.document_dirty() {
        parts.push("the mod mode's document".to_owned());
    }
    if editor.refs.dirty {
        parts.push("the reference pictures".to_owned());
    }
    if editor.sections.unsaved() {
        parts.push("the sections".to_owned());
    }
    if editor.pace.unsaved() {
        parts.push("the pace notes".to_owned());
    }
    if editor.kind_props.unsaved() {
        parts.push("object properties".to_owned());
    }
    if editor.details_unsaved() {
        parts.push("the stage details".to_owned());
    }
    let what = if parts.is_empty() {
        "edits".to_owned()
    } else {
        parts.join(", ")
    };
    let into = if editor.mod_id.trim().is_empty() {
        String::new()
    } else {
        format!(" (into the mod {})", editor.mod_id.trim())
    };
    let course = match &editor.target {
        Target::Stage(target) => format!("Stage {}", target.display),
        _ => editor.course_title(),
    };
    format!("{course}: {what} not saved{into}.")
}

/// The question asked when a way out is taken with edits unsaved: Save (then close), Don't save
/// (close) or Cancel (stay; Escape is Cancel too).
pub(super) fn close_question(ui: &Ui, editor: &mut Editor) {
    use rc2k_core::stage_edit::closing::{Answer, follow};
    const TITLE: &str = "Unsaved changes";
    if editor.confirm_close && !ui.is_popup_open(TITLE) {
        ui.open_popup(TITLE);
    }
    let mut answer = None;
    let asked = editor.confirm_close;
    let unsaved = unsaved_words(editor);
    // Not remembered from a session ago: it opens in the middle of the window.
    let flags = WindowFlags::NO_SAVED_SETTINGS | WindowFlags::ALWAYS_AUTO_RESIZE;
    if let Some(_open) = ui.begin_modal_popup_config(TITLE).flags(flags).begin() {
        if !asked {
            // Escape answered it (Cancel) elsewhere: the popup goes.
            ui.close_current_popup();
            return;
        }
        ui.text(unsaved);
        if ui.button("Save") {
            answer = Some(Answer::Save);
        }
        ui.same_line();
        if ui.button("Don't save") {
            answer = Some(Answer::DontSave);
        }
        ui.same_line();
        if ui.button("Cancel") || ui.is_key_pressed(crate::platform::ffi::imgui::ui::Key::Escape) {
            answer = Some(Answer::Cancel);
        }
        if answer.is_some() {
            ui.close_current_popup();
        }
    }
    if editor.confirm_close && answer.is_none() && !ui.is_popup_open(TITLE) {
        // Closed by the popup's own Escape.
        answer = Some(Answer::Cancel);
        editor.escape_eaten = true;
    }
    let Some(answer) = answer else { return };
    editor.confirm_close = false;
    editor.escape_eaten = answer == Answer::Cancel;
    let (save, close) = follow(answer);
    let saved = !save || save_and_wait(editor);
    editor.close = close && saved;
    if !editor.close {
        // Stayed (Cancel, or the save failed): the window's close is not carried on.
        editor.quit_after = false;
    }
}
