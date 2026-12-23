//! The Move tool's turn and scale of the selected faces or corners about their middle (R, then X, Y
//! or Z; R then S, then an axis or none): the points follow the mouse, Shift and the wheel or a typed
//! number, shown before they are kept as one step. The corners the selection shares with other
//! faces, and the points kept apart at the same places, go with it, so nothing tears; the objects
//! among the selected faces go to their turned or scaled places, their own stance kept.

use super::panel::{Screen, said};
use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::{MouseButton, Ui};
use rc2k_core::stage_edit::handle::{self, Axis};
use rc2k_core::stage_edit::image::{Point, dword, is_drawn};
use rc2k_core::stage_edit::line_grab::axis_colour;
use rc2k_core::stage_edit::look::is_object;
use rc2k_core::stage_edit::selection::with_coincident;
use rc2k_core::stage_edit::turn_scale::{Change, TurnScale, carried_moves};
use rc2k_program::editor::calls::{HostEditIn, MOST_MOVED_PLACES, MOST_OBJECTS, PlaceMove};
use rc2k_program::editor::mode::HostEdits;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The pivot's mark: its radius and the length of its cross's arms, in pixels at the usual text
/// size; and how far the axis line reaches each way from it, in units.
const PIVOT_RADIUS: f32 = 6.0;
const PIVOT_ARM: f32 = 10.0;
const AXIS_REACH: f64 = 30.0;
const PIVOT_COLOUR: [f32; 4] = [1.0, 0.85, 0.2, 1.0];
const PIVOT_RIM: [f32; 4] = [0.0, 0.0, 0.0, 0.8];
/// The text size the pixel sizes above are for.
const USUAL_FONT: f32 = 13.0;

/// A turn or a scale in progress. Nothing is in the session until it is kept.
#[derive(Clone, Debug)]
pub struct TurnScaling {
    /// The points turned or scaled, with the place each had when it began.
    pub points: Vec<(u32, Point)>,
    /// The middle of their places (the centre of their bounding box, where the move handle sits).
    pub pivot: Point,
    pub change: TurnScale,
    /// Where each point is shown now; empty while the change as it is would be refused.
    shown: HashMap<u32, Point>,
    /// Why the change as it is would not be made.
    refused: Option<String>,
}

impl TurnScaling {
    /// Where point `p` is shown while the change goes on, if it is one of the points.
    pub fn shown(&self, p: u32) -> Option<Point> {
        self.shown.get(&p).copied()
    }

    /// The points being changed.
    pub fn moving(&self) -> impl Iterator<Item = u32> + '_ {
        self.points.iter().map(|(p, _)| *p)
    }
}

/// Whether R turns the selected faces or corners (and not the objects alone, which R turns as
/// objects: their own stance): the Move tool, a selection with a face that is not an object or
/// corners picked.
pub(super) fn takes_r(editor: &Editor) -> bool {
    if editor.tool != Tool::Move || editor.moving_points().is_empty() {
        return false;
    }
    match editor.mode {
        super::state::Mode::Corner => true,
        super::state::Mode::Faces => editor
            .selected
            .iter()
            .any(|&f| !editor.image.faces.get(f as usize).is_some_and(is_object)),
    }
}

/// Whether a turn or a scale is in progress.
pub(super) fn active(editor: &Editor) -> bool {
    editor.turn_scale.is_some()
}

/// R: the selection's turn about the upright axis begins.
pub(super) fn begin(editor: &mut Editor) {
    if !editor.mode_takes(HostEdits::MOVE_CORNERS) && editor.host_edits_refused() {
        return;
    }
    let picked: Vec<(u32, Point)> = editor
        .moving_points()
        .into_iter()
        .filter_map(|p| Some((p, *editor.image.points.get(p as usize)?)))
        .collect();
    let places: Vec<Point> = picked.iter().map(|(_, at)| *at).collect();
    let Some(pivot) = handle::centre(&places) else {
        editor.refuse("nothing to turn: pick a face (or, picking corners, a corner) first");
        return;
    };
    // The points of drawn faces kept apart at the selection's places go along (their place is
    // their own, so the list of them with their places is the list of moves to where they are); an
    // object standing there that is not selected stays.
    let chosen: HashSet<u32> = picked.iter().map(|(p, _)| *p).collect();
    let drawn = |p: u32| {
        editor.users.of(p).iter().any(|&f| {
            editor
                .image
                .faces
                .get(f as usize)
                .is_some_and(|face| !is_object(face))
        })
    };
    let points: Vec<(u32, Point)> = with_coincident(&editor.image.points, picked)
        .into_iter()
        .filter(|&(p, _)| chosen.contains(&p) || drawn(p))
        .collect();
    editor.turn_scale = Some(TurnScaling {
        points,
        pivot,
        change: TurnScale::default(),
        shown: HashMap::new(),
        refused: None,
    });
    update(editor);
}

/// The keys while turning or scaling: X, Y and Z choose the axis, S scales, R turns, the digits,
/// the minus and the point type the degrees or the factor, Backspace takes the last back, Enter
/// keeps it (Escape and the right button give it back: the caller's).
pub(super) fn take_keys(editor: &mut Editor, pressed: &dyn Fn(usize) -> bool) {
    use super::run::key;
    let Some(turning) = editor.turn_scale.as_mut() else {
        return;
    };
    for (code, axis) in [(key::X, Axis::X), (key::Y, Axis::Y), (key::Z, Axis::Z)] {
        if pressed(code) {
            turning.change.axis_key(axis);
        }
    }
    if pressed(key::S) {
        turning.change.scale_key();
    }
    if pressed(key::R) {
        turning.change.turn_key();
    }
    for character in super::run::typed_characters(pressed) {
        turning.change.type_char(character);
    }
    if pressed(key::BACKSPACE) {
        turning.change.backspace();
    }
    update(editor);
    if pressed(key::ENTER) {
        keep(editor);
    }
}

/// The mouse while turning or scaling: a click keeps it, the right button gives it back, a move to
/// the right turns or enlarges (to the left the other way), Shift and the wheel a notch at a time.
pub(super) fn follow_mouse(ui: &Ui, editor: &mut Editor) {
    if ui.is_mouse_clicked(MouseButton::Right) {
        cancel(editor);
        return;
    }
    if ui.is_mouse_clicked(MouseButton::Left) {
        keep(editor);
        return;
    }
    let notches = rc2k_core::stage_edit::wheel::steps(&mut editor.wheel_sum, ui.io().mouse_wheel());
    let dx = f64::from(ui.io().mouse_delta()[0]);
    let Some(turning) = editor.turn_scale.as_mut() else {
        return;
    };
    turning.change.mouse(dx);
    if notches != 0 && ui.io().key_shift() {
        turning.change.wheel(notches);
    }
    if dx != 0.0 || notches != 0 {
        update(editor);
    }
}

/// The points shown where the change has them now, and the status line told.
fn update(editor: &mut Editor) {
    let Some(turning) = editor.turn_scale.as_mut() else {
        return;
    };
    match turning.change.targets(&turning.points, turning.pivot) {
        Ok(targets) => {
            turning.shown = targets.into_iter().collect();
            turning.refused = None;
        }
        Err(why) => {
            turning.shown.clear();
            turning.refused = Some(why);
        }
    }
    let why = turning
        .refused
        .as_ref()
        .map_or(String::new(), |why| format!(" - not made: {why}"));
    editor.message = format!(
        "{}{why}; X Y Z choose the axis, S scales, R turns, type a number; Enter or a click keeps it, Escape gives it back",
        turning.change.status()
    );
    editor.points_stale = true;
    editor.course_changed();
}

/// Escape or the right button: the points go back where they were.
pub(super) fn cancel(editor: &mut Editor) {
    if editor.turn_scale.take().is_some() {
        editor.points_stale = true;
        editor.course_changed();
        editor.message = "turn or scale given back".to_owned();
    }
}

/// Enter or a click: the change made as one step (refused, with the reason, it goes on).
fn keep(editor: &mut Editor) {
    let Some(turning) = editor.turn_scale.as_ref() else {
        return;
    };
    let targets = match turning.change.targets(&turning.points, turning.pivot) {
        Ok(targets) => targets,
        Err(why) => {
            editor.refuse(format!("not made: {why}"));
            return;
        }
    };
    let Some(turning) = editor.turn_scale.take() else {
        return;
    };
    editor.points_stale = true;
    editor.course_changed();
    let moves: Vec<(u32, Point)> = targets
        .into_iter()
        .zip(&turning.points)
        .filter(|((_, to), (_, at))| to != at)
        .map(|(target, _)| target)
        .collect();
    if moves.is_empty() {
        editor.message = "not moved".to_owned();
        return;
    }
    let done = turning.change.status();
    if editor.mode_takes(HostEdits::MOVE_CORNERS) {
        ask_mode(editor, &turning, &moves, &done);
        return;
    }
    match editor.session.move_points(&mut editor.image, &moves) {
        Ok(changed) => {
            said(editor, Some(changed), "");
            editor.message = format!("{done}: {} point(s) moved", moves.len());
        }
        Err(why) => editor.refuse(format!("not made: {why}")),
    }
}

/// The change told to the mod's program that builds the course: the places of the drawn faces'
/// corners each moved by its own distance, and the objects among the selected faces moved to their
/// new places, as one step; shown where they go until the course is built again.
fn ask_mode(editor: &mut Editor, turning: &TurnScaling, moves: &[(u32, Point)], done: &str) {
    // The selected objects: their points, and the places the program knows them at (where the
    // steps not yet built have them).
    let object_faces: Vec<u32> = match editor.mode {
        super::state::Mode::Faces => editor
            .selected
            .iter()
            .copied()
            .filter(|&f| super::host_edits::is_object_face(editor, f))
            .collect(),
        // A corner picked at an object's place picks the object (it has the one corner); the
        // faces with every corner picked are the same rule Delete goes by.
        super::state::Mode::Corner => super::panel::faces_to_take_away(editor)
            .into_iter()
            .filter(|&f| super::host_edits::is_object_face(editor, f))
            .collect(),
    };
    if !object_faces.is_empty() && !super::host_edits::takes_objects(editor) {
        editor.refuse("not made: the mode does not move objects; select faces without them");
        return;
    }
    let known = super::host_edits::object_places(editor, &object_faces);
    let object_points: HashMap<u32, Point> = object_faces
        .iter()
        .filter_map(|&f| Some(dword(editor.image.faces.get(f as usize)?, 4)))
        .zip(known)
        .collect();
    // A marker that is neither a drawn face nor an object has no corner in the built course: it is
    // left out, the rest turn or scale as they would have.
    let (moves, left_out) = carried_moves(moves, |p| {
        object_points.contains_key(&p)
            || editor.users.of(p).iter().any(|&f| {
                !editor.session.is_removed(f)
                    && editor.image.faces.get(f as usize).is_some_and(is_drawn)
            })
    });
    if moves.is_empty() {
        editor.refuse(
            "not made: only markers are picked; the mode turns and scales drawn faces and objects"
                .to_owned(),
        );
        return;
    }
    let moves = &moves[..];
    let before: HashMap<u32, Point> = turning.points.iter().copied().collect();
    let mut places: BTreeMap<Point, Point> = BTreeMap::new();
    let mut objects: Vec<PlaceMove> = Vec::new();
    for &(p, to) in moves {
        let Some(&at) = before.get(&p) else {
            continue;
        };
        let by: Point = std::array::from_fn(|k| to[k].saturating_sub(at[k]));
        match object_points.get(&p) {
            Some(&known) => objects.push(PlaceMove { at: known, by }),
            None => {
                places.insert(at, by);
            }
        }
    }
    if places.len() > MOST_MOVED_PLACES || objects.len() > MOST_OBJECTS {
        editor.refuse(format!(
            "not made: {} corner places and {} objects are more than one step holds ({MOST_MOVED_PLACES} and {MOST_OBJECTS} at most)",
            places.len(),
            objects.len()
        ));
        return;
    }
    editor.settle_points(moves);
    // The objects stand where the course shows them until it shows this step.
    let mut follow = Vec::with_capacity(objects.len());
    for &(p, _) in moves {
        let (Some(&shown), Some(m)) = (
            before.get(&p),
            object_points
                .get(&p)
                .and_then(|&known| objects.iter().find(|o| o.at == known)),
        ) else {
            continue;
        };
        let to: Point = std::array::from_fn(|k| m.at[k].saturating_add(m.by[k]));
        match editor.moving.iter_mut().find(|(from, _)| *from == shown) {
            Some(entry) => entry.1 = to,
            None => editor.moving.push((shown, to)),
        }
        follow.push(to);
    }
    if !follow.is_empty() {
        editor.follow_objects = follow;
    }
    editor.ask_mode(HostEditIn::MovedEach {
        places: places
            .into_iter()
            .map(|(at, by)| PlaceMove { at, by })
            .collect(),
        objects,
    });
    editor.message = if left_out == 0 {
        format!("{done}: told to the mode")
    } else {
        format!(
            "{done}: told to the mode ({} left out: no drawn face or object)",
            super::words::count(left_out, "marker")
        )
    };
}

/// The pivot marked while turning or scaling, with the axis line through it in the axis's colour
/// (none for a scale along all the axes).
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    let Some(turning) = &editor.turn_scale else {
        return;
    };
    let list = ui.get_foreground_draw_list();
    let scale = ui.current_font_size() / USUAL_FONT;
    let axis = match turning.change.change {
        Change::Turn(axis) | Change::Scale(Some(axis)) => Some(axis),
        Change::Scale(None) => None,
    };
    if let Some(axis) = axis {
        let end = |sign: f64| {
            let mut p = handle::in_units(turning.pivot);
            p[axis.index()] += sign * AXIS_REACH;
            p.map(handle::to_fixed)
        };
        if let Some((a, b)) = screen.segment(end(-1.0), end(1.0)) {
            list.add_line(a, b, axis_colour(axis))
                .thickness(2.0 * scale)
                .build();
        }
    }
    let Some(at) = screen.on_window(turning.pivot) else {
        return;
    };
    let (r, arm) = (PIVOT_RADIUS * scale, PIVOT_ARM * scale);
    list.add_circle(at, r + 1.0, PIVOT_RIM)
        .thickness(3.0 * scale)
        .build();
    list.add_circle(at, r, PIVOT_COLOUR)
        .thickness(2.0 * scale)
        .build();
    for (dx, dy) in [(arm, 0.0), (0.0, arm)] {
        list.add_line(
            [at[0] - dx, at[1] - dy],
            [at[0] + dx, at[1] + dy],
            PIVOT_COLOUR,
        )
        .thickness(1.5 * scale)
        .build();
    }
}
