//! Joining two lines of one kind into one, from the Lines tool: the command, the buttons of the
//! Item panel's action row, and what they tell. The rules are `rc2k_core::stage_edit::line_join`.

use super::lines::{choose_line, current};
use super::panel::said;
use super::state::Editor;
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::line_join::{self, Ends};
use rc2k_core::stage_edit::lines::Line;

/// Why the line being edited cannot be joined by the command, if it cannot: the command joins it
/// with the one line of its kind whose end meets one of its ends.
pub(super) fn why_not_joined(editor: &Editor) -> Option<String> {
    let line = current(editor)?;
    let lines = editor.session.lines();
    match line_join::partners(lines, line.id).as_slice() {
        [] => Some(format!(
            "no other {} line has an end within 1 m of an end of {} (choose the line to join in the Item panel)",
            kind_word(line),
            line.label()
        )),
        [only] => line_join::joined(lines, line.id, *only, None).err(),
        many => Some(format!(
            "{} lines meet {}: choose the one to join in the Item panel",
            many.len(),
            line.label()
        )),
    }
}

fn kind_word(line: &Line) -> &'static str {
    use rc2k_core::stage_edit::lines::Spec;
    match line.spec {
        Spec::Road(_) => "road",
        Spec::Wall(_) => "wall",
        Spec::Poles(_) => "pole",
        Spec::Stream(_) => "stream",
    }
}

/// Join: the line being edited with the one line that meets it (one step).
pub(super) fn join_current(editor: &mut Editor) {
    if let Some(why) = why_not_joined(editor) {
        editor.refuse(format!("the lines are not joined: {why}"));
        return;
    }
    let Some(line) = current(editor) else {
        return;
    };
    let partners = line_join::partners(editor.session.lines(), line.id);
    if let Some(&other) = partners.first() {
        join_with(editor, other, false);
    }
}

/// Joins the line being edited with line `other` (one step). With `by_chosen_end`, the end point
/// chosen on the line being edited and the nearer end of `other` are the ends welded (they may be
/// farther apart than lines that meet); otherwise the ends that meet are.
pub(super) fn join_with(editor: &mut Editor, other: u32, by_chosen_end: bool) {
    let Some(first) = editor.lines.current else {
        return;
    };
    let lines = editor.session.lines();
    let (Some(a), Some(b)) = (
        lines.iter().find(|l| l.id == first),
        lines.iter().find(|l| l.id == other),
    ) else {
        return;
    };
    let chosen: Vec<usize> = editor.lines.selected.iter().copied().collect();
    let ends: Option<Ends> = if by_chosen_end {
        line_join::chosen_end(a, &chosen).and_then(|end| line_join::ends_from_choice(a, end, b))
    } else {
        None
    };
    let (label_a, label_b) = (a.label(), b.label());
    let joined = match line_join::joined(lines, first, other, ends) {
        Ok(joined) => joined,
        Err(why) => {
            editor.refuse(format!("the lines are not joined: {why}"));
            return;
        }
    };
    let points = joined.line.points.len();
    let did = editor
        .session
        .join_lines(&mut editor.image, first, other, joined.line);
    let Some(did) = did else {
        return;
    };
    let kept = did.kept.len();
    said(editor, Some(did.changed), "");
    choose_line(editor, first);
    editor.lines.selected.clear();
    editor.message = format!(
        "{label_a} and {label_b} are joined: {points} points, line {first}{}{}. Apply it to build it",
        joined.note.map_or(String::new(), |n| format!(" ({n})")),
        if kept > 0 {
            format!("; {kept} face(s) you edited stay")
        } else {
            String::new()
        }
    );
}

/// The Item panel's join row: a button for each line of the kind that meets the line being edited,
/// and a list of the other lines of its kind to join with by the chosen end point.
pub(super) fn buttons(ui: &Ui, editor: &mut Editor, line: &Line) {
    let lines = editor.session.lines();
    let partners = line_join::partners(lines, line.id);
    let kind = kind_word(line);
    let others: Vec<(u32, String)> = lines
        .iter()
        .filter(|l| l.id != line.id && kind_word(l) == kind)
        .map(|l| (l.id, l.label()))
        .collect();
    if others.is_empty() {
        return;
    }
    let mut join: Option<(u32, bool)> = None;
    for &id in &partners {
        let label = lines
            .iter()
            .find(|l| l.id == id)
            .map_or_else(String::new, Line::label);
        let why = line_join::joined(lines, line.id, id, None).err();
        let off = ui.begin_disabled_with_cond(why.is_some());
        if ui.button(format!("Join with {label}##join{id}")) {
            join = Some((id, false));
        }
        drop(off);
        if ui.is_item_hovered() {
            match &why {
                Some(why) => super::hint::tip(ui, format!("Not now: {why}")),
                None => super::hint::tip(
                    ui,
                    format!(
                        "Makes {} and {label} one line: the points run on, the two meeting points are one, and each point keeps its settings. A road whose looks or widths differ gets a section at the weld. One step of undo.",
                        line.label()
                    ),
                ),
            }
        }
    }
    let mut at = 0;
    let mut names = vec!["Join with another line...".to_owned()];
    names.extend(others.iter().map(|o| o.1.clone()));
    ui.set_next_item_width(-1.0);
    if ui.combo_simple_string("##joinother", &mut at, &names) && at > 0 {
        join = Some((others[at - 1].0, true));
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Choose an end point of this line first, then the line to join: that end and the nearer end of the other (up to 20 m apart) are welded into one point. With no end chosen, only lines whose ends meet this line's are joined.",
        );
    }
    if let Some((id, by_end)) = join {
        join_with(editor, id, by_end);
    }
}
