//! Picking a row (Blender's "pick shortest path"): with a face (or a corner) picked, Ctrl+click on
//! another picks every face on the shortest way between the two over the edges the faces share (every
//! corner on the shortest way over the faces' edges); Shift+Ctrl+click adds the row to what is
//! picked. The search is `rc2k_core::stage_edit::path`.

use super::panel::{Screen, game_place, pick_at};
use super::state::{Editor, Mode};
use rc2k_core::stage_edit::image::Point;
use rc2k_core::stage_edit::path;
use rc2k_core::stage_edit::weld::Corner;
use std::collections::{HashMap, HashSet};

/// The click made with Ctrl held (and Shift when `add`) in the Move tool.
pub(super) fn click(editor: &mut Editor, screen: &Screen, at: [f32; 2], add: bool) {
    match editor.mode {
        Mode::Faces => faces(editor, screen, at, add),
        Mode::Corner => corners(editor, screen, at, add),
    }
}

/// Whether the faces of the course are on the ways: drawn (the way's search takes only those), not
/// taken away and not hidden from the view.
fn usable(editor: &Editor) -> impl Fn(u32) -> bool + '_ {
    |f| !editor.session.is_removed(f) && !editor.view_hidden.contains(&f)
}

fn faces(editor: &mut Editor, screen: &Screen, at: [f32; 2], add: bool) {
    let Some(start) = editor.picked_face().filter(|f| editor.selected.contains(f)) else {
        // Nothing picked yet: the click picks, as a click does.
        pick_at(editor, &screen.projection, game_place(screen, at), add);
        editor.message = format!(
            "{} (Ctrl+click another face picks the row between the two)",
            editor.message
        );
        return;
    };
    let before = editor.selected.clone();
    pick_at(editor, &screen.projection, game_place(screen, at), false);
    let Some(goal) = editor.picked_face() else {
        editor.selected = before;
        editor.refuse("not picked: no face there to end the row at");
        return;
    };
    let way = path::face_path(&editor.image, start, goal, usable(editor));
    let Some(way) = way else {
        editor.selected = before;
        editor.refuse(format!(
            "not picked: no row of faces joined by shared edges leads from face {start} to face {goal}"
        ));
        return;
    };
    editor.selected = way.iter().copied().collect();
    if add {
        editor.selected.extend(before);
    }
    editor.refusal = None;
    editor.message = format!(
        "{} face(s) in the row from face {start} to face {goal}{}",
        way.len(),
        if add { " (added)" } else { "" }
    );
}

fn corners(editor: &mut Editor, screen: &Screen, at: [f32; 2], add: bool) {
    let Some(start) = editor
        .merge_picks
        .last()
        .and_then(|c| editor.image.points.get(c.point as usize).copied())
    else {
        editor.refuse(
            "not picked: pick a corner first (click a face, then its corner), then Ctrl+click the corner the row \
             ends at (Shift+Ctrl+click adds the row to the corners picked)",
        );
        return;
    };
    let before = editor.merge_picks.clone();
    pick_at(editor, &screen.projection, game_place(screen, at), false);
    let Some((face, goal)) = nearest_corner(editor, screen, at) else {
        editor.refuse("not picked: no corner there to end the row at (click close to a corner)");
        return;
    };
    let goal_at = editor.image.points[goal as usize];
    let Some(way) = path::corner_path(&editor.image, start, goal_at, usable(editor)) else {
        editor.refuse(format!(
            "not picked: no row of edges leads from the corner picked to point {goal} of face {face}"
        ));
        return;
    };
    let found = corners_at(editor, &way);
    editor.merge_picks = if add { before } else { Vec::new() };
    for corner in &found {
        editor.pick_corner(corner.face, corner.point);
    }
    editor.sync_corners();
    editor.refusal = None;
    editor.message = format!(
        "{} corner(s) in the row from the corner picked to point {goal}{}",
        found.len(),
        if add { " (added)" } else { "" }
    );
}

/// The corner of the face just picked that is nearest the click, as the face and its point.
fn nearest_corner(editor: &Editor, screen: &Screen, at: [f32; 2]) -> Option<(u32, u32)> {
    let face = editor.picked_face()?;
    let bytes = editor.image.faces.get(face as usize)?;
    editor
        .image
        .face_points(bytes)
        .into_iter()
        .filter_map(|p| {
            let on = screen.on_window(editor.shown(p)?)?;
            Some((p, (on[0] - at[0]).powi(2) + (on[1] - at[1]).powi(2)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(p, _)| (face, p))
}

/// The corners (a point and a face that uses it) standing at the places of `way`, in its order.
fn corners_at(editor: &Editor, way: &[Point]) -> Vec<Corner> {
    let wanted: HashSet<Point> = way.iter().copied().collect();
    let mut found: HashMap<Point, Corner> = HashMap::new();
    for (n, &p) in editor.image.points.iter().enumerate() {
        if found.contains_key(&p) || !wanted.contains(&p) {
            continue;
        }
        let user = editor
            .users
            .of(n as u32)
            .iter()
            .copied()
            .find(|&f| !editor.session.is_removed(f));
        if let Some(face) = user {
            found.insert(
                p,
                Corner {
                    face,
                    point: n as u32,
                },
            );
        }
    }
    way.iter().filter_map(|p| found.get(p).copied()).collect()
}
