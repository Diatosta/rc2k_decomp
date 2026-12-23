//! A road line's end attached to another road line, from the Lines tool: the buttons of the Item
//! panel (attach, the anchor point and the way from it, detach). The rules are
//! `rc2k_core::stage_edit::road_attach`.

use super::lines::{metres_field, set_lines};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::lines::{Line, Spec};
use rc2k_core::stage_edit::road_attach::{self, Attach};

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

/// The Item panel's attach rows of a road line: for each end, what it is attached to (with the
/// way along that road and Detach) or a button for each road near it.
pub(super) fn buttons(ui: &Ui, editor: &mut Editor, line: &Line) {
    if !matches!(line.spec, Spec::Road(_)) || line.points.len() < 2 {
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
/// being edited attached to the nearest road offered, or to ROAD), `detach start|end`, or `height M`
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
    match words.as_slice() {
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
