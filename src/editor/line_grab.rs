//! The Lines tool's G grab: the chosen points follow the mouse over the ground, X, Y and Z lock the
//! move to an axis (or, pressed again or with Shift, to the plane without it), a typed number is
//! the exact distance along the locked axis, and a click or Enter keeps it as one step. A move up
//! or down fixes the points' heights. The rules are `rc2k_core::stage_edit::line_grab`.

use super::lines;
use super::panel::{Screen, game_place};
use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::handle::Axis;
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::line_grab::{Lock, Typed, axis_colour, offset, status};
use rc2k_core::stage_edit::line_tool::{self, snapping};
use rc2k_core::stage_edit::pick::Ray;

/// How far, in metres, the axis line drawn through the grabbed point reaches each way.
const AXIS_REACH: f64 = 400.0;
/// What the status line says when the grab begins.
const HINT: &str = "grab: move the mouse; X, Y, Z lock an axis (again: its plane), type a distance, click or Enter keeps it, Escape or a right click cancels";

/// A grab of the chosen points of the line being edited.
#[derive(Clone, Debug)]
pub struct LineGrab {
    /// The line grabbed from.
    pub line: u32,
    /// The points with their places (millimetres) when it began.
    pub points: Vec<(usize, [i32; 2])>,
    /// The points with the heights they are shown at (millimetres).
    pub heights: Vec<(usize, i32)>,
    /// The first chosen point's place (metres): where the axis line goes through.
    pub origin: [f64; 3],
    /// The mouse's line of sight when it began.
    pub start: Ray,
    pub lock: Lock,
    pub typed: Typed,
    /// How far the points have moved (metres).
    pub delta: [f64; 3],
}

impl LineGrab {
    /// The move over the ground, in millimetres.
    pub fn offset_mm(&self) -> [i32; 2] {
        [self.delta[0], self.delta[2]].map(|m| (m * 1000.0).round() as i32)
    }

    /// The lift of the heights (metres); 0 when the points keep their height rule.
    pub fn lift(&self) -> f64 {
        if (self.delta[1] * 1000.0).round() == 0.0 {
            0.0
        } else {
            self.delta[1]
        }
    }
}

/// G with the Lines tool up: the chosen points of the line being edited grabbed at the mouse.
pub(super) fn begin(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    let Some(line) = lines::current(editor).cloned() else {
        editor.refuse("nothing to grab: choose a line's points first");
        return;
    };
    // A tied line's points are worked out from the road: G takes its nearer end along the road.
    if line.tie.is_some() {
        super::lines_tie_ui::grab_end(editor, screen, at);
        return;
    }
    if editor.lines.selected.is_empty() {
        editor.refuse("nothing to grab: choose a point of the line first (click, or drag a box)");
        return;
    }
    let ground = lines::ground_of(editor);
    let unit = f64::from(UNIT);
    // The points are lifted by the heights the road works out for them: the grab starts from
    // where they are drawn.
    let drawn = editor.lines.worked.lifted(&line);
    let chosen: Vec<_> = editor
        .lines
        .selected
        .iter()
        .filter_map(|&k| Some((k, drawn.points.get(k)?)))
        .collect();
    let Some(&(_, first)) = chosen.first() else {
        return;
    };
    let origin = lines::world(&ground, first, 0.0).map(|v| f64::from(v) / unit);
    let Some(start) = screen.projection.ray(game_place(screen, at)) else {
        editor.refuse("cannot grab: the mouse is not over the view");
        return;
    };
    editor.lines.drag = None;
    editor.lines.grab = Some(LineGrab {
        line: line.id,
        points: chosen.iter().map(|&(k, p)| (k, [p.x, p.z])).collect(),
        heights: chosen
            .iter()
            .map(|&(k, p)| {
                let y = f64::from(lines::world(&ground, p, 0.0)[1]) / unit;
                (k, (y * 1000.0).round() as i32)
            })
            .collect(),
        origin,
        start,
        lock: Lock::Free,
        typed: Typed::default(),
        delta: [0.0; 3],
    });
    editor.message = HINT.to_owned();
}

/// The keys while grabbing: X, Y, Z lock (with Shift: the plane without it), digits, minus and the
/// point type a distance, Backspace takes the last back, Enter keeps the move.
pub(super) fn take_keys(editor: &mut Editor, pressed: &dyn Fn(usize) -> bool, shift: bool) {
    use super::run::{key, typed_characters};
    let Some(grab) = editor.lines.grab.as_mut() else {
        return;
    };
    for (code, axis) in [(key::X, Axis::X), (key::Y, Axis::Y), (key::Z, Axis::Z)] {
        if pressed(code) {
            grab.lock = grab.lock.pressed(axis, shift);
            // A distance typed for one axis is not one for another.
            grab.typed = Typed::default();
        }
    }
    for c in typed_characters(pressed) {
        // A distance is typed along an axis.
        if matches!(grab.lock, Lock::Axis(_)) {
            grab.typed.push(c);
        }
    }
    if pressed(key::BACKSPACE) {
        grab.typed.backspace();
    }
    // What is typed is the move at once, whether or not the mouse moves again.
    if let Lock::Axis(axis) = grab.lock
        && let Some(typed) = grab.typed.value()
    {
        grab.delta = [0.0; 3];
        grab.delta[axis.index()] = typed;
    }
    if pressed(key::ENTER) {
        keep(editor);
    }
}

/// The grab followed to the mouse (Ctrl, or the Snap switch, rounds it to the step).
pub(super) fn follow(editor: &mut Editor, screen: &Screen, at: [f32; 2], control: bool) {
    let snap = (control || editor.snap).then_some(f64::from(editor.step));
    let still_there = editor
        .lines
        .grab
        .as_ref()
        .is_some_and(|g| lines::current(editor).is_some_and(|l| l.id == g.line));
    if !still_there {
        editor.lines.grab = None;
        return;
    }
    let Some(grab) = editor.lines.grab.as_mut() else {
        return;
    };
    if let Some(now) = screen.projection.ray(game_place(screen, at))
        && let Some(delta) = offset(
            grab.lock,
            &grab.start,
            &now,
            grab.origin,
            grab.typed.value(),
            snap,
        )
    {
        grab.delta = delta;
    } else if let Lock::Axis(axis) = grab.lock
        && let Some(typed) = grab.typed.value()
    {
        // A typed distance does not need the mouse.
        grab.delta = [0.0; 3];
        grab.delta[axis.index()] = typed;
    } else {
        // The mouse's line of sight misses the plane the points move on (above the horizon of a
        // level one): they stay where they were last taken, and the status line says why.
        editor.message = format!(
            "{} (the mouse's line of sight does not meet the plane the points move on: point lower, or lock an axis)",
            status(grab.lock, grab.delta, &grab.typed)
        );
        return;
    }
    editor.message = status(grab.lock, grab.delta, &grab.typed);
}

/// The grab kept: the points are where it took them, with the heights fixed where it lifted them
/// (one step of the session).
pub(super) fn keep(editor: &mut Editor) {
    let Some(grab) = editor.lines.grab.take() else {
        return;
    };
    let (offset, lift) = (grab.offset_mm(), grab.lift());
    if offset == [0, 0] && lift == 0.0 {
        editor.message = "not moved".to_owned();
        return;
    }
    let count = grab.points.len();
    let road = lines::road_mode(editor);
    let snap = lines::current(editor)
        .cloned()
        .and_then(|l| snapping(&l).map(|f| (lines::graph_of(editor, &l), f)));
    let moved = lines::edit_taken(editor, |line, _| {
        if offset != [0, 0] {
            let snap = snap.as_ref().map(|(graph, fence)| (&**graph, fence));
            line_tool::move_points(line, &grab.points, offset, snap);
        }
        if lift != 0.0 {
            line_tool::raise_points(line, &grab.heights, lift, road);
        }
    });
    if !moved {
        return;
    }
    let points = super::words::count(count, "point");
    editor.message = if lift != 0.0 {
        line_tool::raised_message(&points, lift)
    } else {
        format!("{points} moved (Apply builds the line again)")
    };
}

/// The grab given up: the points stay where they were.
pub(super) fn cancel(editor: &mut Editor) -> bool {
    let was = editor.lines.grab.take().is_some();
    if was {
        editor.message = "grab cancelled".to_owned();
    }
    was
}

/// The axis line through the grabbed point, in the axis's colour, while an axis is locked (for a
/// plane, the two axes it holds).
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    let Some(grab) = &editor.lines.grab else {
        return;
    };
    let axes: Vec<Axis> = match grab.lock {
        Lock::Free => return,
        Lock::Axis(a) => vec![a],
        Lock::Plane(without) => Axis::ALL.into_iter().filter(|&a| a != without).collect(),
    };
    let list = ui.get_background_draw_list();
    let unit = f64::from(UNIT);
    let scale = ui.current_font_size() / 13.0;
    // The line goes through where the first point is now.
    let through: [f64; 3] = std::array::from_fn(|k| grab.origin[k] + grab.delta[k]);
    for axis in axes {
        let end = |sign: f64| {
            let mut p = through;
            p[axis.index()] += sign * AXIS_REACH;
            p.map(|v| (v * unit).round() as i32)
        };
        if let Some((a, b)) = screen.segment(end(-1.0), end(1.0)) {
            list.add_line(a, b, axis_colour(axis))
                .thickness(2.0 * scale)
                .build();
        }
    }
}

/// Whether the Lines tool is grabbing (the keys and the mouse then belong to the grab).
pub(super) fn active(editor: &Editor) -> bool {
    editor.tool == Tool::Line && editor.lines.grab.is_some()
}
