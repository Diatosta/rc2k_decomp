//! The overlaps overlay (B): faces lying on top of each other, in magenta, with how many pairs
//! there are over the whole course, a button that picks the upper face of each pair (so Delete
//! cleans them in one step) and buttons that jump the camera from pair to pair.

use super::panel::{Screen, closed_segments, outline};
use super::state::{Editor, Mode};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::overlaps::Overlap;

/// The upper face of a pair, filled and outlined.
const UPPER: [f32; 4] = [1.0, 0.1, 0.9, 1.0];
/// The upper face's fill.
const UPPER_FILL: [f32; 4] = [1.0, 0.1, 0.9, 0.3];
/// The lower face's outline.
const LOWER: [f32; 4] = [0.8, 0.35, 1.0, 0.8];
/// The pair the camera last jumped to.
const CURRENT: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// The pairs within this many metres of the camera on the plan are drawn.
const DRAW_RADIUS: f64 = 90.0;

/// The most faces picked at once while a mod's mode is open: its program turns a deletion into
/// entries naming the faces and refuses more than this in one go (a course builder program may), so
/// the rest are picked by pressing the button again once these are gone.
const MOST_PICKED_IN_A_MODE: usize = 96;

/// The most pairs drawn.
const MOST_DRAWN: usize = 1500;

/// Shows or hides the overlay.
pub(super) fn toggle(editor: &mut Editor) {
    editor.show_overlaps = !editor.show_overlaps;
    editor.overlap_all = None;
    editor.overlap_at = None;
    editor.message = format!(
        "overlaps {}",
        if editor.show_overlaps {
            "shown in magenta (comma and period jump from pair to pair)"
        } else {
            "hidden"
        }
    );
}

/// The checkbox of the View section, and, while the overlay is on, the count and the buttons.
pub(super) fn section(ui: &Ui, editor: &mut Editor, wide: f32) {
    if ui.checkbox("Overlaps (B)", &mut editor.show_overlaps) {
        editor.overlap_all = None;
        editor.overlap_at = None;
    }
    if !editor.show_overlaps {
        return;
    }
    let count = editor.overlap_all.as_ref().map_or(0, Vec::len);
    ui.text_disabled(format!(
        "{} overlapping",
        super::words::count(count, "pair")
    ));
    let half = (wide - ui.clone_style().item_spacing()[0]) * 0.5;
    let _off = ui.begin_disabled_with_cond(count == 0);
    if ui.button_with_size("Prev (,)", [half, 0.0]) {
        jump(editor, false);
    }
    ui.same_line();
    if ui.button_with_size("Next (.)", [half, 0.0]) {
        jump(editor, true);
    }
    if ui.button_with_size("Pick overlapping faces", [wide, 0.0]) {
        pick_uppers(editor);
    }
}

/// The camera put at the next or previous pair (from the one last jumped to; the first jump goes
/// to the first or the last), the pair's upper face picked.
pub(super) fn jump(editor: &mut Editor, forward: bool) {
    let Some(list) = editor.overlap_all.as_ref().filter(|l| !l.is_empty()) else {
        editor.message = "no overlaps".to_owned();
        return;
    };
    let n = list.len();
    let next = match (editor.overlap_at, forward) {
        (Some(k), true) => (k + 1) % n,
        (Some(k), false) => (k + n - 1) % n,
        (None, true) => 0,
        (None, false) => n - 1,
    };
    let pair = list[next];
    editor.overlap_at = Some(next);
    editor.look_at = Some(pair.upper);
    editor.message = format!(
        "overlap {} of {n}: face {} lies on face {} ({:.1} m2)",
        next + 1,
        pair.upper,
        pair.lower,
        pair.area
    );
}

/// The upper face of every pair picked, to be taken away together.
pub(super) fn pick_uppers(editor: &mut Editor) {
    let Some(list) = editor.overlap_all.as_ref() else {
        return;
    };
    // A face lying on several others is picked once; a face that is the lower of one pair and the
    // upper of another stays (the pair it is the lower of loses its upper).
    let mut uppers: Vec<u32> = list.iter().map(|o| o.upper).collect();
    uppers.dedup();
    let all = uppers.len();
    let limit = if editor.modes.open.is_some() {
        MOST_PICKED_IN_A_MODE
    } else {
        usize::MAX
    };
    editor.mode = Mode::Faces;
    editor.hits.clear();
    editor.picked = 0;
    editor.selected = uppers.into_iter().take(limit).collect();
    editor.drop_picks();
    editor.message = if all > editor.selected.len() {
        format!(
            "{} of {all} overlapping faces picked (Delete takes them away; then pick the rest)",
            editor.selected.len()
        )
    } else {
        format!(
            "{} picked (Delete takes them away)",
            super::words::count(editor.selected.len(), "overlapping face")
        )
    };
}

/// The pairs near the camera: the upper face filled, both outlined, the jumped-to pair in white.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    let Some(list) = editor.overlap_all.as_ref().filter(|_| editor.show_overlaps) else {
        return;
    };
    let focus = editor.views.focus(&editor.camera);
    let near = |o: &Overlap| {
        let (dx, dz) = (o.at[0] - focus[0], o.at[2] - focus[2]);
        dx * dx + dz * dz <= DRAW_RADIUS * DRAW_RADIUS
    };
    let current = editor.overlap_at.and_then(|k| list.get(k));
    for o in list.iter().filter(|o| near(o)).take(MOST_DRAWN) {
        for (face, colour) in [(o.lower, LOWER), (o.upper, UPPER)] {
            if let Some(bytes) = editor.image.faces.get(face as usize) {
                outline(ui, screen, editor, bytes, colour);
            }
        }
        if let Some(bytes) = editor.image.faces.get(o.upper as usize) {
            let corners = editor.shown_corners(bytes);
            let ring: Vec<_> = closed_segments(&corners)
                .filter_map(|(a, _)| screen.on_window(a))
                .collect();
            // The list is taken only for the fill: `outline` takes its own.
            let draw_list = ui.get_background_draw_list();
            for k in 1..ring.len().saturating_sub(1) {
                draw_list
                    .add_triangle(ring[0], ring[k], ring[k + 1], UPPER_FILL)
                    .filled(true)
                    .build();
            }
        }
    }
    if let Some(o) = current {
        for face in [o.lower, o.upper] {
            if let Some(bytes) = editor.image.faces.get(face as usize) {
                outline(ui, screen, editor, bytes, CURRENT);
            }
        }
    }
}
