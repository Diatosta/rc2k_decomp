//! A road line's end attached to another road line, from the Lines tool: the buttons of the Item
//! panel (attach, the way along the road, detach). The rules are
//! `rc2k_core::stage_edit::road_attach`.

use super::lines::{metres_field, set_lines};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::lines::{Line, Spec};
use rc2k_core::stage_edit::road_attach::{self, Attach};

/// The name of the end of `line` that point `end` is.
fn end_name(line: &Line, end: usize) -> &'static str {
    if end == 0 && line.points.len() > 1 {
        "start"
    } else {
        "end"
    }
}

/// Sets point `end` of line `id` to be attached to `to` (or let go with `None`), one step. The
/// session puts the point on the road in the same step.
fn set(editor: &mut Editor, id: u32, end: usize, to: Option<Attach>) {
    let mut lines = editor.session.lines().to_vec();
    let Some(line) = lines.iter_mut().find(|l| l.id == id) else {
        return;
    };
    let Some(point) = line.points.get_mut(end) else {
        return;
    };
    point.attach = to;
    let label = line.label();
    let before = editor.session.lines().to_vec();
    let name = end_name(line, end);
    set_lines(editor, lines);
    if editor.session.lines() == before.as_slice() {
        return;
    }
    editor.message = match to {
        Some(a) => format!(
            "{label}: its {name} is attached to Road line {}, {:.1} m along it (Apply builds the road again)",
            a.road,
            f64::from(a.way) / 1000.0
        ),
        None => format!("{label}: its {name} is let go, where it is"),
    };
}

/// The Item panel's attach rows of a road line: for each end, what it is attached to (with the
/// way along that road and Detach) or a button for each road near it.
pub(super) fn buttons(ui: &Ui, editor: &mut Editor, line: &Line) {
    if !matches!(line.spec, Spec::Road(_)) || line.points.len() < 2 {
        return;
    }
    let last = line.points.len() - 1;
    for end in [0, last] {
        let name = end_name(line, end);
        let _id = ui.push_id(format!("attach {end}"));
        if let Some(a) = line.points[end].attach {
            let host = editor
                .session
                .line(a.road)
                .map_or_else(|| format!("Road line {}", a.road), Line::label);
            ui.text(format!(
                "Its {name} is attached to {host} (its height follows it)"
            ));
            if let Some(mm) = metres_field(ui, "Metres along it##attachway", a.way) {
                set(
                    editor,
                    line.id,
                    end,
                    Some(Attach {
                        way: mm.max(0),
                        ..a
                    }),
                );
            }
            if ui.button("Detach") {
                set(editor, line.id, end, None);
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    "Lets the end go: it stays where it is, as a point of its own that can be moved again.",
                );
            }
            continue;
        }
        let near = road_attach::offers(editor.session.lines(), line, end);
        for (road, way, away) in near {
            let host = editor
                .session
                .line(road)
                .map_or_else(|| format!("Road line {road}"), Line::label);
            if ui.button(format!("Attach the {name} to {host}##attach{road}")) {
                set(editor, line.id, end, Some(Attach { road, way }));
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    format!(
                        "The {name} then lies on the middle of {host}, {:.1} m along it ({away:.1} m from where it is now), at its height, and follows it when it is moved, reshaped or given other heights. The point is not moved on its own until you Detach it.",
                        f64::from(way) / 1000.0
                    ),
                );
            }
        }
    }
}
