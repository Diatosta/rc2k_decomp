//! The place a refusal of the road builder is at: a red ring where it is and a short red stretch of
//! the line round it, drawn over everything in every view, and the camera put to look at it (the
//! "Show the problem" button, its key, a click on the status line or on an entry of the history).
//! The rest of the preview stays as it is, apart from the stretch of road at fault, drawn red.

use super::lines::{ground_of, ground_of_ref, world};
use super::panel::Screen;
use super::state::Editor;
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::image::{Point, UNIT};
use rc2k_core::stage_edit::lines::LinePoint;
use rc2k_core::stage_edit::trouble::{STRETCH, Where};

/// The colour of the ring and the stretch.
pub(super) const RED: [f32; 4] = [1.0, 0.15, 0.12, 1.0];
/// The colour of the rings of a build's warnings (the build was made; these may look wrong).
pub(super) const AMBER: [f32; 4] = [1.0, 0.7, 0.1, 1.0];
/// The warnings' ring is a little smaller than the refusal's and thinner.
const WARNING_RADIUS: f32 = 1.0;
const WARNING_THICKNESS: f32 = 0.16;
/// How far above the ground the marker is drawn, in metres.
const LIFT: f64 = 0.3;
/// The ring's radius and thickness, in font sizes.
const RING_RADIUS: f32 = 1.3;
const RING_THICKNESS: f32 = 0.22;
/// The stretch's thickness, in font sizes.
const STRETCH_THICKNESS: f32 = 0.3;
/// How far the camera is put from the place, in metres, and its pitch (looking down).
const FRAME_DISTANCE: f64 = 45.0;
const FRAME_PITCH: f64 = -0.6;

/// The place on the ground of `place`, in the course's units.
fn world_of(editor: &Editor, place: &Where, lift: f64) -> Point {
    let ground = ground_of_ref(editor);
    world(&ground, &LinePoint::new(place.at[0], place.at[1]), lift)
}

/// The ground place of a point of the line, in the course's units.
fn point_of(editor: &Editor, line: u32, k: usize) -> Option<Point> {
    let point = editor.session.line(line)?.points.get(k).copied()?;
    Some(world(&ground_of_ref(editor), &point, LIFT))
}

/// The marker: a ring at the place, and a red stretch of the line from the point before to the
/// point after, cut to `STRETCH` metres each side of the place.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    draw_warnings(ui, screen, editor);
    let Some(place) = editor.lines.preview.place() else {
        return;
    };
    let list = ui.get_foreground_draw_list();
    let size = ui.current_font_size();
    let centre = world_of(editor, &place, LIFT);
    let unit = f64::from(UNIT);
    let metres = |p: Point| [f64::from(p[0]) / unit, f64::from(p[2]) / unit];
    if let Some(line) = place.line {
        let reach = |from: Option<Point>| {
            // The end of the stretch: the point, or the place `STRETCH` metres toward it.
            let from = from?;
            let (a, b) = (metres(centre), metres(from));
            let away = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            let share = if away > STRETCH { STRETCH / away } else { 1.0 };
            Some([
                (f64::from(centre[0]) + f64::from(from[0] - centre[0]) * share).round() as i32,
                from[1],
                (f64::from(centre[2]) + f64::from(from[2] - centre[2]) * share).round() as i32,
            ])
        };
        let before = reach(point_of(editor, line, place.between.0));
        let after = reach(point_of(editor, line, place.between.1));
        let stretch: Vec<[f32; 2]> = [before, Some(centre), after]
            .into_iter()
            .flatten()
            .filter_map(|p| screen.on_window(p))
            .collect();
        if stretch.len() >= 2 {
            list.add_polyline(stretch, RED)
                .thickness(size * STRETCH_THICKNESS)
                .build();
        }
    }
    if let Some(at) = screen.on_window(centre) {
        list.add_circle(at, size * RING_RADIUS, RED)
            .thickness(size * RING_THICKNESS)
            .build();
    }
}

/// An amber ring at each warning of the last build (all at once, in every view). Drawn under the
/// windows, so that a ring beyond the view does not cover a panel.
fn draw_warnings(ui: &Ui, screen: &Screen, editor: &Editor) {
    if editor.build_warnings.is_empty() {
        return;
    }
    let list = ui.get_background_draw_list();
    let size = ui.current_font_size();
    for warning in &editor.build_warnings {
        let centre = world_of(editor, &warning.place, LIFT);
        if let Some(at) = screen.on_window(centre) {
            list.add_circle(at, size * WARNING_RADIUS, AMBER)
                .thickness(size * WARNING_THICKNESS)
                .build();
        }
    }
}

/// The places of the last build's warnings on the ground, in the course's units (for a view that
/// draws them itself: the whole-stage view).
pub(super) fn warning_points(editor: &Editor) -> Vec<Point> {
    editor
        .build_warnings
        .iter()
        .map(|w| world_of(editor, &w.place, 0.0))
        .collect()
}

/// The colour of a warning's ring in the whole-stage view.
pub(super) fn warning_colour() -> [f32; 4] {
    AMBER
}

/// Whether a face with these corners is in the stretch at fault (its middle within `STRETCH` metres
/// of the place on the ground), to be drawn red.
pub(super) fn in_stretch(place: &Where, corners: &[Point]) -> bool {
    if corners.is_empty() {
        return false;
    }
    let n = corners.len() as f64;
    let unit = f64::from(UNIT);
    let middle = |axis: usize| corners.iter().map(|c| f64::from(c[axis])).sum::<f64>() / n / unit;
    let (x, z) = (middle(0), middle(2));
    let (px, pz) = (
        f64::from(place.at[0]) / 1000.0,
        f64::from(place.at[1]) / 1000.0,
    );
    ((x - px).powi(2) + (z - pz).powi(2)).sqrt() <= STRETCH
}

/// Whether there is a place to show.
pub(super) fn has_place(editor: &Editor) -> bool {
    editor.lines.preview.place().is_some()
}

/// The camera put to look at the place (the top view keeps looking down, a perspective camera
/// looks at it from a little above).
pub(super) fn show(editor: &mut Editor) {
    let Some(place) = editor.lines.preview.place() else {
        return;
    };
    look_at(editor, place);
}

/// The camera put to look at `place`, with no refusal's marker.
pub(super) fn look_at(editor: &mut Editor, place: Where) {
    // Found again if the course changed.
    let _ = ground_of(editor);
    let at = world_of(editor, &place, 0.0).map(|c| f64::from(c) / f64::from(UNIT));
    if let Some(ortho) = editor.views.ortho.as_mut() {
        ortho.target = at;
        return;
    }
    editor.camera.pitch = FRAME_PITCH;
    let ahead = super::run::forward(&editor.camera);
    editor.camera.place = std::array::from_fn(|k| at[k] - ahead[k] * FRAME_DISTANCE);
    editor.map = None;
    editor.map_cache = None;
}

/// Shows the place of an old refusal again: it becomes the marked place and the camera goes to it.
pub(super) fn show_again(editor: &mut Editor, place: Where) {
    editor.lines.preview.set_place(Some(place));
    show(editor);
}

/// The "Show the problem" button, when the refusal has a place. `id` tells it from the other such
/// buttons a panel shows at once (they carry the same words, and a widget's identity is its label).
pub(super) fn button(ui: &Ui, editor: &mut Editor, id: &str) {
    if has_place(editor)
        && ui.button(format!(
            "Show the problem ({})##{id}",
            rc2k_core::stage_edit::commands::Cmd::ShowProblem.key_name()
        ))
    {
        show(editor);
    }
}
