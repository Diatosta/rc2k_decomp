//! Box select (Blender's): a left drag over the picture draws a rectangle and, on release, chooses
//! the faces (picking faces) or the corners (picking corners) inside it that are not hidden behind
//! other faces. Shift adds to what is chosen, Ctrl takes away. Here: what the box takes, and what is
//! drawn for it.

use super::panel::{CORNER_CHOSEN, Screen};
use super::state::{Editor, Mode, Tool};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::corner_picks;
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::image::is_drawn;
use rc2k_core::stage_edit::selection::{self, Combine, Rect, Seen};
use rc2k_core::stage_edit::weld::Corner;

/// The fewest window pixels a drag must cover, across or down, to be a box and not a click.
pub(super) const LEAST_BOX: f32 = 4.0;

/// How far behind the face over it, in the course's fixed point, a corner a box covers may be and
/// still be taken: a metre.
const CORNER_THROUGH: i32 = UNIT;

/// The most corners marked with a square each; a box that took more is marked by its places only
/// in the message.
const MOST_MARKS: usize = 4000;

/// A face's place on the screen: where its middle is (a marker's one point).
fn middle(editor: &Editor, face: &rc2k_core::stage_edit::image::FaceBytes) -> Option<[i32; 3]> {
    if is_drawn(face) {
        let corners = editor.shown_corners(face);
        if corners.is_empty() {
            return None;
        }
        let n = corners.len() as i64;
        Some(std::array::from_fn(|k| {
            (corners.iter().map(|c| i64::from(c[k])).sum::<i64>() / n) as i32
        }))
    } else {
        editor.shown_place(face)
    }
}

/// The faces drawn that hide what is behind them: the two triangles of each, where all their
/// corners are ahead of the eye.
fn hiding(editor: &Editor, screen: &Screen) -> Vec<[Seen; 3]> {
    let mut triangles = Vec::new();
    for (n, face) in editor.image.faces.iter().enumerate() {
        let n = n as u32;
        if !is_drawn(face) || editor.session.is_removed(n) || editor.view_hidden.contains(&n) {
            continue;
        }
        let corners: Vec<Option<Seen>> = editor
            .shown_corners(face)
            .into_iter()
            .map(|c| screen.projection.project_deep(c))
            .collect();
        let one = |a: usize, b: usize, c: usize| Some([corners[a]?, corners[b]?, corners[c]?]);
        let made = match corners.len() {
            3 => vec![one(0, 1, 2)],
            4 => vec![one(0, 1, 2), one(3, 2, 1)],
            _ => Vec::new(),
        };
        triangles.extend(made.into_iter().flatten());
    }
    triangles
}

/// The box from `from` to `to` (the window's pixels) ended: what it takes changes the choice.
pub(super) fn finish(
    editor: &mut Editor,
    screen: &Screen,
    from: [f32; 2],
    to: [f32; 2],
    combine: Combine,
) {
    let game = |p: [f32; 2]| {
        [
            f64::from(p[0] / screen.scale[0]),
            f64::from(p[1] / screen.scale[1]),
        ]
    };
    let rect = Rect::between(game(from), game(to));
    // The new face and wall tools take corners by their clicks, in order, so what a box chooses
    // there is faces.
    let mode = if editor.tool == Tool::Move {
        editor.mode
    } else {
        Mode::Faces
    };
    let items: Vec<(u32, Seen)> = match mode {
        Mode::Faces => editor
            .image
            .faces
            .iter()
            .enumerate()
            .filter(|(n, _)| editor.pickable(*n as u32))
            .filter_map(|(n, face)| {
                let at = screen.projection.project_deep(middle(editor, face)?)?;
                Some((n as u32, at))
            })
            .collect(),
        Mode::Corner => (0..editor.image.points.len() as u32)
            .filter(|&p| {
                editor
                    .users
                    .of(p)
                    .iter()
                    .any(|f| !editor.session.is_removed(*f) && !editor.view_hidden.contains(f))
            })
            .filter_map(|p| Some((p, screen.projection.project_deep(editor.shown(p)?)?)))
            .collect(),
    };
    // A box of faces takes the ones that can be seen. A box of corners takes the corners at a
    // face's surface as well as the ones just behind it (the end of one fence stands up to a metre
    // behind the face of the fence beside it), but not what is far behind.
    let through = if mode == Mode::Corner {
        f64::from(CORNER_THROUGH)
    } else {
        0.0
    };
    let took = selection::box_pick_through(rect, items, hiding(editor, screen), through);
    editor.hits.clear();
    editor.picked = 0;
    match mode {
        Mode::Faces => {
            editor.selected = combine.apply(&editor.selected, &took);
            editor.drop_picks();
            editor.message = format!(
                "box: {} chosen",
                super::words::count(editor.selected.len(), "face")
            );
        }
        Mode::Corner => {
            let found: Vec<Corner> = took
                .iter()
                .filter_map(|&point| {
                    Some(Corner {
                        face: editor.face_of_point(point)?,
                        point,
                    })
                })
                .collect();
            let changed = corner_picks::apply_box(
                &editor.image.points,
                &mut editor.merge_picks,
                &found,
                combine,
            );
            editor.sync_corners();
            // A box that starts the picks again leaves no face from an earlier click chosen: a
            // Delete would take away what the box did not pick.
            if combine == Combine::Replace {
                editor.selected.clear();
            }
            editor.message = format!(
                "box: {changed} place(s) {}, {} picked",
                if combine == Combine::Subtract {
                    "taken away"
                } else {
                    "picked"
                },
                editor.merge_picks.len()
            );
        }
    }
    editor.refusal = None;
}

/// The box's colours: a faint white wash, a white line with a thin dark rim (seen on pale ground and
/// on dark alike).
const BOX_FILL: [f32; 4] = [1.0, 1.0, 1.0, 0.12];
const BOX_RIM: [f32; 4] = [0.0, 0.0, 0.0, 0.6];
const BOX_EDGE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// How long a box that was let go stays drawn, fading, in seconds.
const AFTERGLOW: f32 = 0.4;

/// The line's width in window pixels at the interface's scale (a pixel at 720 lines high).
fn line(ui: &Ui, pixels: f32) -> f32 {
    (pixels * ui.current_font_size() / 13.0).max(pixels)
}

/// One box: a faint fill and a white line on a dark rim half a pixel wide each side, all at `fade`
/// of their strength.
/// The corners are put in order first: a rectangle from a lower or right corner is not drawn.
fn draw_box(ui: &Ui, from: [f32; 2], to: [f32; 2], fade: f32) {
    let list = ui.get_foreground_draw_list();
    let faded = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * fade];
    let low = [from[0].min(to[0]), from[1].min(to[1])];
    let high = [from[0].max(to[0]), from[1].max(to[1])];
    list.add_rect(low, high, faded(BOX_FILL))
        .filled(true)
        .build();
    list.add_rect(low, high, faded(BOX_RIM))
        .thickness(line(ui, 2.0))
        .build();
    list.add_rect(low, high, faded(BOX_EDGE))
        .thickness(line(ui, 1.0))
        .build();
}

/// The box being drawn (and the one just let go, fading), and the corners chosen in picking
/// corners: a square at each place. Drawn after everything else the editor puts in the view.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    if editor.mode == Mode::Corner {
        marks(ui, screen, editor);
    }
    if let Some(b) = editor.boxing {
        draw_box(ui, b.from, ui.mouse_pos(), 1.0);
    } else if let Some((from, to, when)) = editor.boxed {
        let fade = 1.0 - when.elapsed().as_secs_f32() / AFTERGLOW;
        if fade > 0.0 {
            draw_box(ui, from, to, fade);
        }
    }
}

/// A square at each place chosen in picking corners.
fn marks(ui: &Ui, screen: &Screen, editor: &Editor) {
    let list = ui.get_foreground_draw_list();
    let size = ui.current_font_size();
    let r = size * 0.35;
    // The corners by the place they are shown at.
    let mut places: std::collections::BTreeMap<[i32; 3], rc2k_core::stage_edit::image::Point> =
        std::collections::BTreeMap::new();
    for &p in editor.corners.iter().take(MOST_MARKS) {
        let Some(at) = editor.shown(p) else { continue };
        let cell = at.map(|v| v.div_euclid(selection::COINCIDENT));
        places.entry(cell).or_insert(at);
    }
    for place in places.into_values() {
        let Some(at) = screen.on_window(place) else {
            continue;
        };
        list.add_rect(
            [at[0] - r, at[1] - r],
            [at[0] + r, at[1] + r],
            CORNER_CHOSEN,
        )
        .filled(true)
        .build();
    }
}
