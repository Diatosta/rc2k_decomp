//! What is under the mouse, for the status bar in every tool: the place on the stage's surface (its
//! x and z and its height in metres), and, with the Lines tool's road line having one point chosen,
//! that point's height and the road's width there; and the object a click of a tool that picks
//! would take there (its outline is drawn).

use super::panel::{Screen, along, game_place};
use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::image::{Point, UNIT, is_drawn};
use rc2k_core::stage_edit::lines::Spec;
use rc2k_core::stage_edit::pick::pick;
use rc2k_core::stage_edit::road_line::point_facts;
use rc2k_core::stage_edit::road_sections;

/// The place under the mouse as last found, with what it was found for.
#[derive(Default)]
pub struct Hover {
    /// The window's pixels, and the course's revision, it was found at.
    found_for: Option<([f32; 2], u32)>,
    /// The place on the surface (course units), if the mouse is over it.
    place: Option<Point>,
    /// The object a click would pick there, when the tool picks (its outline is drawn), and the
    /// way the view looks there (an object turned to the view is outlined so turned).
    pub object: Option<(u32, [f64; 3])>,
}

/// Finds the place under the mouse (again only when the mouse or the course moved), unless the mouse
/// is over a panel or off the window.
pub(super) fn update(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    let mouse = ui.mouse_pos();
    if ui.io().want_capture_mouse() || !mouse.iter().all(|v| v.is_finite() && *v >= 0.0) {
        editor.hover.found_for = None;
        editor.hover.place = None;
        editor.hover.object = None;
        return;
    }
    let key = (mouse, editor.course_revision);
    if editor.hover.found_for == Some(key) {
        return;
    }
    editor.hover.found_for = Some(key);
    let ray = screen.projection.ray(game_place(screen, mouse));
    editor.hover.object = match &ray {
        Some(ray) if matches!(editor.tool, Tool::Move | Tool::Mod) => {
            super::object_shapes::pick_pickable(editor, ray)
                .first()
                .map(|hit| hit.face)
                .filter(|&f| super::host_edits::is_object_face(editor, f))
                .map(|f| (f, ray.direction))
        }
        _ => None,
    };
    editor.hover.place = ray.and_then(|ray| {
        let hit = pick(&editor.image, &ray, |f| {
            !editor.session.is_removed(f)
                && !editor.view_hidden.contains(&f)
                && editor.image.faces.get(f as usize).is_some_and(is_drawn)
        })
        .into_iter()
        .next()?;
        Some(along(&ray, hit.distance))
    });
}

/// The text for the status bar's right: the place under the mouse, and the chosen road point.
pub(super) fn text(editor: &Editor) -> String {
    let metres = |v: i32| f64::from(v) / f64::from(UNIT);
    let mut parts = Vec::new();
    if let Some(p) = editor.hover.place {
        parts.push(format!(
            "x {:.1}  z {:.1}  height {:.2} m",
            metres(p[0]),
            metres(p[2]),
            metres(p[1])
        ));
    }
    if let Some(point) = road_point(editor) {
        parts.push(point);
    }
    parts.join("   |   ")
}

/// The chosen point of the road line (when the Lines tool is up and exactly one is chosen): its
/// height and what the road is there.
fn road_point(editor: &Editor) -> Option<String> {
    if editor.tool != Tool::Line {
        return None;
    }
    let line = editor.session.line(editor.lines.current?)?;
    let Spec::Road(road) = line.spec else {
        return None;
    };
    let mut chosen = editor.lines.selected.iter();
    let (&k, None) = (chosen.next()?, chosen.next()) else {
        return None;
    };
    let facts = point_facts(line, &road, k)?;
    let sidewalk = |side: usize| {
        let s = facts.cross.sides[road_sections::by_offsets(side)];
        (s.present && s.width > 0.0).then_some(s.width)
    };
    let walks = match (
        sidewalk(road_sections::LEFT),
        sidewalk(road_sections::RIGHT),
    ) {
        (None, None) => String::new(),
        (Some(l), Some(r)) => format!(", sidewalks {l:.1} m left and {r:.1} m right"),
        (Some(l), None) => format!(", a sidewalk {l:.1} m wide on the left"),
        (None, Some(r)) => format!(", a sidewalk {r:.1} m wide on the right"),
    };
    Some(format!(
        "point {}: height {:.2} m{}, road {:.1} m wide, {:.1} m along it{walks}",
        k + 1,
        facts.height,
        if facts.fixed { " (fixed)" } else { "" },
        facts.cross.half * 2.0,
        facts.way
    ))
}
