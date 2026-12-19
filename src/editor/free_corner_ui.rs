//! The New face tool's corner over empty space (a hole, the sky): it lands on a corner or an edge of
//! the course a few pixels from the mouse, else on the plane of the corners picked or the level of
//! the last one (`rc2k_core::stage_edit::free_corner`). While corners are being picked, a marker
//! shows where a click over empty space would put the next one.

use super::panel::{SNAP_REACH, Screen, game_place};
use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::EditError;
use rc2k_core::stage_edit::build::{self, Corner};
use rc2k_core::stage_edit::free_corner::{self, Landing, Reach};
use rc2k_core::stage_edit::image::{Point, UNIT, is_drawn};
use rc2k_core::stage_edit::pick::{Ray, pick};
use rc2k_core::stage_edit::view::Projection;

/// How near, in window pixels, a corner or an edge of the course must be to the mouse to take a
/// corner clicked over empty space.
pub(super) const SNAP_PIXELS: f32 = 8.0;
/// The marker's colours: on a corner or an edge, and on the plane.
const ON_COURSE: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const ON_PLANE: [f32; 4] = [0.4, 0.8, 1.0, 1.0];
const RIM: [f32; 4] = [0.0, 0.0, 0.0, 0.8];

/// Where a click at the mouse would land a corner over empty space, kept while the view, the mouse
/// and the corners are as they were.
#[derive(Clone, Debug)]
pub struct Hover {
    ray: Ray,
    corners: usize,
    /// The course's revision and how many faces are hidden: either changes what a click lands on.
    course: (u32, usize),
    landing: Option<Landing>,
}

/// The reach of `pixels` of the game's screen about the place `game`, as distances from the line of
/// sight there (in a perspective view it grows along the line, in an orthographic one it stands).
fn reach(projection: &Projection, game: [f64; 2], pixels: f64) -> Option<Reach> {
    let (a, b) = (
        projection.ray(game)?,
        projection.ray([game[0] + pixels, game[1]])?,
    );
    let length = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (la, lb) = (length(a.direction), length(b.direction));
    if la <= 0.0 || lb <= 0.0 {
        return None;
    }
    let apart = |p: [f64; 3], q: [f64; 3]| length(std::array::from_fn(|k| p[k] - q[k]));
    Some(Reach {
        at_eye: apart(a.origin, b.origin),
        per_distance: apart(a.direction.map(|v| v / la), b.direction.map(|v| v / lb)),
    })
}

/// Whether a face is one a corner may land on: drawn, not taken away, not hidden from view.
fn usable(editor: &Editor, face: u32) -> bool {
    !editor.session.is_removed(face)
        && !editor.view_hidden.contains(&face)
        && editor.image.faces.get(face as usize).is_some_and(is_drawn)
}

/// The places of the corners picked for the new face.
fn picked_places(editor: &Editor) -> Vec<Point> {
    editor
        .new_corners
        .iter()
        .filter_map(|c| match *c {
            Corner::New(p) => Some(p),
            Corner::Point(n) => editor.shown(n),
        })
        .collect()
}

/// Where a corner clicked along `ray` at `game` (no face under it) lands, `pixels` of the game's
/// screen being the snapping reach.
pub(super) fn land(
    editor: &Editor,
    projection: &Projection,
    ray: &Ray,
    game: [f64; 2],
    pixels: f64,
) -> Result<Landing, EditError> {
    let reach = reach(projection, game, pixels)
        .ok_or_else(|| EditError::new("not picked: no line of sight there"))?;
    let landing = free_corner::land(&editor.image, ray, &picked_places(editor), reach, &|f| {
        usable(editor, f)
    })?;
    // A place on the plane joins a point of the stage within reach, as a click on a face does;
    // the marker and the click both take it from here.
    Ok(match landing {
        Landing::Plane(at) => {
            build::nearest_point(&editor.image, at, plane_snap()).map_or(landing, Landing::Point)
        }
        _ => landing,
    })
}

/// How far a click on the plane's place reaches for a point of the stage to join, in the
/// course's units.
pub(super) fn plane_snap() -> i32 {
    (SNAP_REACH * f64::from(UNIT)) as i32
}

/// The corner a landing gives.
pub(super) fn corner_of(landing: Landing) -> Corner {
    match landing {
        Landing::Point(n) => Corner::Point(n),
        Landing::Edge(p) | Landing::Plane(p) => Corner::New(p),
    }
}

/// The mouse at `at` (window pixels) while the New face tool picks corners: where a click over
/// empty space would land is worked out again when the view, the mouse or the corners change.
pub(super) fn follow(ui: &Ui, screen: &Screen, editor: &mut Editor, at: [f32; 2]) {
    if editor.tool != Tool::Face || editor.new_corners.is_empty() || ui.io().want_capture_mouse() {
        editor.free_hover = None;
        return;
    }
    let game = game_place(screen, at);
    let Some(ray) = screen.projection.ray(game) else {
        editor.free_hover = None;
        return;
    };
    let corners = editor.new_corners.len();
    let course = (editor.course_revision, editor.view_hidden.len());
    if editor
        .free_hover
        .as_ref()
        .is_some_and(|h| h.ray == ray && h.corners == corners && h.course == course)
    {
        return;
    }
    let over_face = !pick(&editor.image, &ray, |f| usable(editor, f)).is_empty();
    let landing = if over_face {
        None
    } else {
        let pixels = f64::from(SNAP_PIXELS / screen.scale[0].max(f32::MIN_POSITIVE));
        land(editor, &screen.projection, &ray, game, pixels).ok()
    };
    editor.free_hover = Some(Hover {
        ray,
        corners,
        course,
        landing,
    });
}

/// The marker where a click over empty space would put the next corner: a ring on a corner or an
/// edge of the course, a cross in a ring on the plane.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    if editor.tool != Tool::Face {
        return;
    }
    let Some(landing) = editor.free_hover.as_ref().and_then(|h| h.landing) else {
        return;
    };
    let Some(at) = landing
        .place(&editor.image)
        .and_then(|p| screen.on_window(p))
    else {
        return;
    };
    let list = ui.get_foreground_draw_list();
    let r = ui.current_font_size() * 0.45;
    let colour = match landing {
        Landing::Point(_) | Landing::Edge(_) => ON_COURSE,
        Landing::Plane(_) => ON_PLANE,
    };
    list.add_circle(at, r + 1.0, RIM).thickness(3.0).build();
    list.add_circle(at, r, colour).thickness(2.0).build();
    if let Landing::Plane(_) = landing {
        list.add_line([at[0] - r, at[1]], [at[0] + r, at[1]], colour)
            .thickness(1.5)
            .build();
        list.add_line([at[0], at[1] - r], [at[0], at[1] + r], colour)
            .thickness(1.5)
            .build();
    }
}
