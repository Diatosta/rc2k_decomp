//! The Lines tool's commands of its right-click menu (`rc2k_core::stage_edit::line_menu`): on a
//! point of the line being edited (a split, the start and finish lines, the junctions, a side road,
//! a section, the bend radius, deleting it), on a line (taking it away, choosing it whole) and on the
//! ground (a new line started where it was clicked); on a road line, a wall tied along it; on a tied
//! line or its road, the line started or ended there. The rules that grey them are the core's; here
//! they are run, each as the Item panel's own button runs it.

use super::lines::{NewLine, current, edit};
use super::point_box::BoxField;
use super::state::{Editor, Tool};
use rc2k_core::stage_edit::commands::Cmd;
use rc2k_core::stage_edit::favourites::Clicked;
use rc2k_core::stage_edit::line_menu::{self, Chosen};
use rc2k_core::stage_edit::line_tool;
use rc2k_core::stage_edit::lines::Spec;
use std::collections::BTreeSet;

/// The lines, the line being edited and its chosen points, as the core's rules take them.
fn chosen(editor: &Editor) -> Chosen<'_> {
    Chosen {
        lines: editor.session.lines(),
        current: editor.lines.current,
        points: &editor.lines.selected,
    }
}

/// Whether `cmd` is one of this module's.
pub(super) fn is_own(cmd: Cmd) -> bool {
    line_menu::ON_POINT.contains(&cmd) && cmd != Cmd::PointBox
        || matches!(
            cmd,
            Cmd::TakeLineAway
                | Cmd::SelectWholeLine
                | Cmd::WallAlongRoad
                | Cmd::TieStartHere
                | Cmd::TieEndHere
        )
}

/// Why `cmd` (one of this module's) cannot be run now, or `None`.
pub(super) fn why_not(editor: &Editor, cmd: Cmd) -> Option<String> {
    if editor.tool != Tool::Line {
        return Some("the Lines tool (4) with a line chosen".to_owned());
    }
    line_menu::why_not(cmd, &chosen(editor))
}

/// What `cmd` is called now, when that is not the table's label: a switch that is on says it takes
/// it off; on the ground, a new line is started where it was clicked.
pub(super) fn label(editor: &Editor, cmd: Cmd, clicked: Clicked) -> Option<String> {
    if editor.tool != Tool::Line {
        return None;
    }
    if clicked == Clicked::Ground
        && editor.lines.menu_place.is_some()
        && let Some(label) = line_menu::ground_label(cmd)
    {
        return Some(label.to_owned());
    }
    line_menu::label_now(cmd, &chosen(editor)).map(str::to_owned)
}

/// The one chosen point of the line being edited.
fn one_point(editor: &Editor) -> Option<usize> {
    let mut points = editor.lines.selected.iter();
    match (points.next(), points.next()) {
        (Some(&k), None) => Some(k),
        _ => None,
    }
}

/// Makes `cmd` (one of this module's) happen; a command that cannot be run says why.
pub(super) fn run(editor: &mut Editor, cmd: Cmd) {
    if let Some(why) = why_not(editor, cmd) {
        editor.refuse(format!("{}: {why}", cmd.label()));
        return;
    }
    let on = line_menu::is_on(cmd, &chosen(editor));
    let (Some(line), k) = (current(editor).cloned(), one_point(editor)) else {
        return;
    };
    if let Some((junction, side)) = line_menu::junction_of(cmd) {
        if let Some(k) = k {
            super::point_box::place(editor, line.id, k, junction, side);
        }
        return;
    }
    if let Some(end) = line_menu::route_end_of(cmd) {
        if let Some(k) = k {
            edit(editor, |l, _| line_tool::set_route_end(l, k, end, !on));
        }
        return;
    }
    match (cmd, line.spec, k) {
        (Cmd::PointSplit, _, _) => {
            edit(editor, |l, s| line_tool::set_split(l, s, !on));
        }
        (Cmd::SideRoadHere, Spec::Road(road), Some(k)) => {
            super::lines::start_side_road(editor, &line, road, k);
        }
        (Cmd::SectionHere, Spec::Road(road), Some(k)) => {
            super::lines::start_section_here(editor, &line, road, k);
        }
        (Cmd::BendRadius, _, _) => {
            editor.lines.point_box.focus = Some(BoxField::Radius);
        }
        (Cmd::DeletePoints, _, _) => super::lines::delete_selected(editor),
        (Cmd::TakeLineAway, _, _) => super::lines::remove_current(editor),
        (Cmd::WallAlongRoad, _, _) => {
            let place = editor.lines.menu_place;
            super::lines_tie_ui::wall_along(editor, line.id, place);
        }
        (Cmd::TieStartHere | Cmd::TieEndHere, _, _) => {
            let place = editor.lines.menu_place;
            super::lines_tie_ui::end_here(editor, line.id, place, cmd == Cmd::TieEndHere);
        }
        (Cmd::SelectWholeLine, _, _) => {
            editor.lines.selected = (0..line.points.len()).collect::<BTreeSet<usize>>();
            editor.message = format!(
                "the {} of {} chosen",
                super::words::count(line.points.len(), "point"),
                line.label()
            );
        }
        _ => {}
    }
}

/// A command that starts a new line: from the ground's menu, where it was clicked; else the next
/// click starts it.
pub(super) fn start(editor: &mut Editor, kind: NewLine) {
    editor.tool = Tool::Line;
    if editor.lines.menu_place.is_some() {
        super::lines::start_from_menu(editor, kind);
    } else {
        super::lines::hold_new(editor, kind);
    }
}
