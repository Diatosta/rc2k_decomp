//! Box select (Blender's): a left drag over the picture draws a rectangle and, on release, chooses
//! the faces (picking faces) or the corners (picking corners) inside it that are not hidden behind
//! other faces. Shift adds to what is chosen, Ctrl takes away. Here: what the box takes, and what is
//! drawn for it.

use super::panel::{CORNER_CHOSEN, Screen};
use super::state::{Editor, Mode, Tool};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::image::is_drawn;
use rc2k_core::stage_edit::selection::{self, Combine, Rect, Seen};
use std::collections::BTreeSet;

/// The fewest window pixels a drag must cover, across or down, to be a box and not a click.
pub(super) const LEAST_BOX: f32 = 4.0;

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
            .filter(|(n, _)| {
                !editor.session.is_removed(*n as u32) && !editor.view_hidden.contains(&(*n as u32))
            })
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
    let took = selection::box_pick(rect, items, hiding(editor, screen));
    editor.hits.clear();
    editor.picked = 0;
    match mode {
        Mode::Faces => {
            editor.selected = combine.apply(&editor.selected, &took);
            editor.corners.clear();
            editor.message = format!("box: {} face(s) chosen", editor.selected.len());
        }
        Mode::Corner => {
            let now: BTreeSet<u32> = editor.corners.iter().copied().collect();
            editor.corners = combine.apply(&now, &took).into_iter().collect();
            editor.message = format!("box: {} corner(s) chosen", editor.corners.len());
        }
    }
    editor.refusal = None;
}

/// The box being drawn, and the corners chosen in picking corners: a square at each place, with
/// the count where several corners stand there.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    let list = ui.get_foreground_draw_list();
    if let Some(b) = editor.boxing {
        let to = ui.mouse_pos();
        list.add_rect(b.from, to, [1.0, 1.0, 1.0, 0.9])
            .thickness(1.0)
            .build();
    }
    if editor.mode != Mode::Corner {
        return;
    }
    let size = ui.current_font_size();
    let r = size * 0.35;
    // The corners by the place they are shown at, counted.
    let mut places: std::collections::BTreeMap<
        [i32; 3],
        (rc2k_core::stage_edit::image::Point, usize),
    > = std::collections::BTreeMap::new();
    for &p in editor.corners.iter().take(MOST_MARKS) {
        let Some(at) = editor.shown(p) else { continue };
        let cell = at.map(|v| v.div_euclid(selection::COINCIDENT));
        places.entry(cell).or_insert((at, 0)).1 += 1;
    }
    for (place, count) in places.into_values() {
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
        if count > 1 {
            list.add_text(
                [at[0] + size * 0.6, at[1] - size * 0.9],
                CORNER_CHOSEN,
                count.to_string(),
            );
        }
    }
}
