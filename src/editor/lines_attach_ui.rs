//! A line's end attached to another line, from the Lines tool: the buttons of the Item panel. A
//! road's end on another road (attach, the anchor point and the way from it, detach; the rules are
//! `rc2k_core::stage_edit::road_attach`), and a wall's end on another wall's end (attach, detach;
//! `rc2k_core::stage_edit::wall_attach`).

use super::lines::{metres_field, set_lines};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::lines::{Line, Spec};
use rc2k_core::stage_edit::road_attach::{self, Attach};
use rc2k_core::stage_edit::wall_attach::{self, AttachEnd};

/// The roads offered to the ends of the line being edited, kept while no line changes: finding
/// them works out every road's middle, far too much for every frame of a stage with many lines.
#[derive(Default)]
pub struct OfferedRoads {
    /// The lines the offers were found among, and the line they are for.
    lines: Vec<Line>,
    line: Option<Line>,
    /// The offers found so far, by the end's place in the line.
    ends: Vec<(usize, Vec<(Attach, f64)>)>,
}

impl OfferedRoads {
    /// The roads end `end` of `line` can be attached to among `lines` (`road_attach::offers`),
    /// found anew only when a line is not as it was.
    fn of(&mut self, lines: &[Line], line: &Line, end: usize) -> &[(Attach, f64)] {
        if self.line.as_ref() != Some(line) || self.lines != lines {
            self.lines = lines.to_vec();
            self.line = Some(line.clone());
            self.ends.clear();
        }
        let at = match self.ends.iter().position(|(e, _)| *e == end) {
            Some(at) => at,
            None => {
                self.ends.push((end, road_attach::offers(lines, line, end)));
                self.ends.len() - 1
            }
        };
        &self.ends[at].1
    }
}

/// The wall ends offered to the ends of the line being edited, kept while no line and nothing of the
/// ground changes: where a wall that snaps ends takes a look at the whole ground.
#[derive(Default)]
pub struct OfferedEnds {
    /// The course's revision, the lines the offers were found among, and the line they are for.
    revision: u32,
    lines: Vec<Line>,
    line: Option<u32>,
    /// The offers found so far, by the end's place in the line.
    ends: Vec<(usize, Vec<(AttachEnd, f64)>)>,
}

/// The wall ends end `end` of `line` can be attached to (`wall_attach::offers`), found anew only
/// when something changed.
fn offered_ends(editor: &mut Editor, line: &Line, end: usize) -> Vec<(AttachEnd, f64)> {
    let lines = editor.session.lines();
    let kept = &mut editor.lines.end_offers;
    if kept.revision != editor.course_revision || kept.line != Some(line.id) || kept.lines != lines
    {
        *kept = OfferedEnds {
            revision: editor.course_revision,
            lines: lines.to_vec(),
            line: Some(line.id),
            ends: Vec::new(),
        };
    }
    if let Some((_, found)) = kept.ends.iter().find(|(e, _)| *e == end) {
        return found.clone();
    }
    let (session, image) = (&editor.session, &editor.image);
    let found = wall_attach::offers(lines, line, end, &|l, k| session.laid_place(image, l, k));
    kept.ends.push((end, found.clone()));
    found
}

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
            "{label}: its {name} is attached to Road line {}, {:.1} m along it from its point {} (Apply builds the road again)",
            a.road,
            f64::from(a.from) / 1000.0,
            a.point + 1
        ),
        None => format!("{label}: its {name} is let go, where it is"),
    };
}

/// Attaches point `end` of wall line `id` to the wall end `to` (or lets it go with `None`), one step.
/// The session puts the point at that end in the same step. Refused with the reason where it cannot
/// be put there.
fn set_end(editor: &mut Editor, id: u32, end: usize, to: Option<AttachEnd>) {
    let mut lines = editor.session.lines().to_vec();
    let Some(line) = lines.iter_mut().find(|l| l.id == id) else {
        return;
    };
    let (label, name) = (line.label(), end_name(line, end));
    match to {
        Some(at) => {
            let Some(point) = line.points.get_mut(end) else {
                return;
            };
            point.attach_end = Some(at);
        }
        None => wall_attach::detach(line, end),
    }
    if to.is_some()
        && let Some(why) = lines
            .iter()
            .find(|l| l.id == id)
            .and_then(|l| wall_attach::fault(&lines, l))
    {
        editor.refuse(format!("not attached: {why}"));
        return;
    }
    if set_lines(editor, lines) {
        editor.message = match to {
            Some(at) => format!(
                "{label}: its {name} is attached to {} (Apply builds the line again)",
                at.label()
            ),
            None => format!("{label}: its {name} is let go, where it is"),
        };
    }
}

/// The Item panel's attach rows of a wall line: for each attached end, what it is attached to and
/// Detach; for a chosen end point, a button for each end of another wall line near it; and the lines
/// attached to this one, which stop it from being deleted.
fn wall_buttons(ui: &Ui, editor: &mut Editor, line: &Line) {
    if line.points.len() < 2 {
        return;
    }
    let last = line.points.len() - 1;
    for end in [0, last] {
        let name = end_name(line, end);
        let _id = ui.push_id(end as i32);
        if let Some(at) = line.points[end].attach_end {
            ui.text_wrapped(format!(
                "Its {name} is attached to {} (it stands where that end stands)",
                at.label()
            ));
            if ui.button("Detach") {
                set_end(editor, line.id, end, None);
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    "Lets the end go: it stays where it is, as a point of its own that can be moved again.",
                );
            }
            continue;
        }
        // (A tied line's ends are the tie's; a line being drawn has its last point chosen.)
        if line.tie.is_some() || !editor.lines.selected.contains(&end) {
            continue;
        }
        for (n, (at, away)) in offered_ends(editor, line, end).into_iter().enumerate() {
            if ui.button(format!("Attach the {name} to {}##attachend{n}", at.label())) {
                set_end(editor, line.id, end, Some(at));
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    format!(
                        "Puts the {name} exactly where {} stands ({away:.1} m from where it is now), with its foot at the same height, and keeps it there when that line, the road it is tied to or the ground changes. The point no longer snaps; the rest of the line does as before. Detach lets it go.",
                        at.label()
                    ),
                );
            }
        }
    }
    for (by, k, at) in wall_attach::attached_to(editor.session.lines(), line.id) {
        let Some(other) = editor.session.line(by) else {
            continue;
        };
        ui.text_wrapped(format!(
            "{}'s {} is attached to {}",
            other.label(),
            end_name(other, k),
            at.label()
        ));
    }
}

/// The Item panel's attach rows of the line being edited: a road's (`road_buttons`) or a wall's
/// (`wall_buttons`).
pub(super) fn buttons(ui: &Ui, editor: &mut Editor, line: &Line) {
    match line.spec {
        Spec::Road(_) => road_buttons(ui, editor, line),
        Spec::Wall(_) => wall_buttons(ui, editor, line),
        Spec::Poles(_) | Spec::Stream(_) => {}
    }
}

/// The Item panel's attach rows of a road line: for each end, what it is attached to (with the
/// way along that road and Detach) or a button for each road near it.
fn road_buttons(ui: &Ui, editor: &mut Editor, line: &Line) {
    if line.points.len() < 2 {
        return;
    }
    let last = line.points.len() - 1;
    for end in [0, last] {
        let name = end_name(line, end);
        let _id = ui.push_id(end as i32);
        if let Some(a) = line.points[end].attach {
            let host = editor
                .session
                .line(a.road)
                .map_or_else(|| format!("Road line {}", a.road), Line::label);
            ui.text_wrapped(format!(
                "Its {name} is attached to {host} (its height follows it)"
            ));
            let mut number = a.point as i32 + 1;
            ui.set_next_item_width(ui.current_font_size() * 7.0);
            if ui.input_int("Anchor point##attachpoint", &mut number) {
                // The end stays where it is: the way from the new point is worked out.
                match road_attach::with_point(editor.session.lines(), a, (number.max(1) - 1) as u32)
                {
                    Ok(moved) => set(editor, line.id, end, Some(moved)),
                    Err(why) => editor.refuse(why.0),
                }
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    "The point of the road the end is carried by: moving that point carries the end with it. Changing it keeps the end where it is.",
                );
            }
            if let Some(mm) = metres_field(ui, "Metres from the point##attachfrom", a.from) {
                set(editor, line.id, end, Some(Attach { from: mm, ..a }));
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    "How far along the road from its anchor point the end lies (negative: back from it). 0 is exactly on the point.",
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
        let near = editor
            .lines
            .attach_offers
            .of(editor.session.lines(), line, end)
            .to_vec();
        for (attach, away) in near {
            let road = attach.road;
            let host = editor
                .session
                .line(road)
                .map_or_else(|| format!("Road line {road}"), Line::label);
            if ui.button(format!("Attach the {name} to {host}##attach{road}")) {
                set(editor, line.id, end, Some(attach));
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    format!(
                        "Carries the {name} on the middle of {host}, {:.1} m along it from its point {} ({away:.1} m from where it is now): it follows that point when the road is moved or reshaped. Detach lets it go.",
                        f64::from(attach.from) / 1000.0,
                        attach.point + 1
                    ),
                );
            }
        }
    }
}

/// A button of the Item panel pressed by the remote: `attach start|end [ROAD]` (the end of the line
/// being edited attached to the nearest road offered, or to ROAD; a wall line's to the nearest wall
/// end offered, or to the Nth with `attach start|end N`, all listed by `attach-offers start|end`),
/// `detach start|end`, or `height M`
/// / `height clear` (the chosen points' fixed height, in metres, as the Item panel's field gives it; `height M slope` makes them part of the road's long slope, not bumps).
#[cfg(feature = "remote")]
pub(super) fn probe(editor: &mut Editor, what: &str) -> Option<String> {
    let words: Vec<&str> = what.split_whitespace().collect();
    let line = super::lines::current(editor)?.clone();
    let last = line.points.len().checked_sub(1)?;
    let end_of = |name: &str| match name {
        "start" => Some(0),
        "end" => Some(last),
        _ => None,
    };
    let wall = matches!(line.spec, Spec::Wall(_));
    match words.as_slice() {
        ["attach-offers", name] => {
            let near = offered_ends(editor, &line, end_of(name)?);
            let told: Vec<String> = near
                .iter()
                .map(|(at, away)| format!("{} ({away:.2} m)", at.label()))
                .collect();
            Some(format!("{} offered: {}", told.len(), told.join("; ")))
        }
        ["attach", name, rest @ ..] if wall => {
            let end = end_of(name)?;
            let near = offered_ends(editor, &line, end);
            let wanted = match rest.first() {
                Some(n) => n.parse::<usize>().ok()?.checked_sub(1)?,
                None => 0,
            };
            let Some(&(at, _)) = near.get(wanted) else {
                return Some("no wall end near that end to attach it to".to_owned());
            };
            set_end(editor, line.id, end, Some(at));
            Some(editor.message.clone())
        }
        ["detach", name] if wall => {
            let end = end_of(name)?;
            set_end(editor, line.id, end, None);
            Some(editor.message.clone())
        }
        ["attach", name, rest @ ..] => {
            let Some(end) = end_of(name) else {
                return Some("attach start|end [ROAD]".to_owned());
            };
            let near = road_attach::offers(editor.session.lines(), &line, end);
            let wanted: Option<u32> = rest.first().and_then(|r| r.parse().ok());
            let Some(&(attach, _)) = near.iter().find(|n| wanted.is_none_or(|w| w == n.0.road))
            else {
                return Some("no road near that end to attach it to".to_owned());
            };
            set(editor, line.id, end, Some(attach));
            Some(editor.message.clone())
        }
        ["detach", name] => {
            let Some(end) = end_of(name) else {
                return Some("detach start|end".to_owned());
            };
            set(editor, line.id, end, None);
            Some(editor.message.clone())
        }
        ["height", value, rest @ ..] => {
            let slope = rest.first() == Some(&"slope");
            let height = if *value == "clear" {
                None
            } else {
                Some(rc2k_core::stage_edit::line_tool::typed_millimetres(
                    value.parse().ok()?,
                ))
            };
            super::lines::edit(editor, |l, chosen| {
                rc2k_core::stage_edit::line_tool::set_height(l, chosen, height);
                if slope {
                    rc2k_core::stage_edit::line_tool::set_bump(l, chosen, false);
                }
            });
            Some(format!("height {value} set on the chosen points"))
        }
        _ => None,
    }
}
