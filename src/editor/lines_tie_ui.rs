//! The Lines tool's lines tied to a road: the roads worked out for them, the "Along the road" part
//! of the panel, the handles on the road (the start, the end and the distance from the road's
//! edge) and their drag. The rules are `rc2k_core::stage_edit::lines_tie`.

use super::lines::{current, edit, ground_click, ground_of, set_lines, world};
use super::panel::Screen;
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{Condition, Ui, WindowFlags};
use rc2k_core::stage_edit::lines::{Line, LinePoint, Spec};
use rc2k_core::stage_edit::lines_tie::{
    MOST_DISTANCE, Tie, TieSide, lies_along, mates, retie, retie_mates,
};
use rc2k_core::stage_edit::new_stage;
use rc2k_core::stage_edit::road_line::{Road, RoadSide, TieRoad, tie_roads};
use std::sync::Arc;

/// The colours of the handles and of what is being dragged.
const HANDLE: [f32; 4] = [0.4, 1.0, 0.5, 1.0];
const DRAGGED: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
/// The distance a line is tied at when it has no points to take it from, in millimetres.
const FIRST_DISTANCE: i32 = 4000;
/// How near the mouse must be to a handle to take it, in pixels at the standard font size.
const REACH: f32 = 12.0;
/// A tied line's handle that is being dragged, with the tie as the drag has it so far.
#[derive(Clone, Copy, Debug)]
pub struct TieDrag {
    handle: Handle,
    now: Tie,
    /// The line whose tie is dragged: only that line is tied by the drag.
    line: u32,
    /// Taken by G: it follows the mouse with no button held, a click keeps it.
    by_key: bool,
}

/// How far along the road from where a dragged handle was it looks for the place under the mouse,
/// in metres: the handle stays by the way it was at and does not leap to where the road comes by
/// again.
const DRAG_REACH: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handle {
    Start,
    End,
    Distance,
}

/// The stage's roads worked out for tied lines: the road line's number and its road each.
type Worked = Arc<Vec<(u32, TieRoad)>>;

/// What the Lines tool keeps for the lines tied to roads.
#[derive(Default)]
pub struct TieTool {
    /// The stage's roads worked out, with the check number of the road lines they were worked out
    /// from (found again when a road line changes).
    roads: Option<(u64, Result<Worked, String>)>,
    pub drag: Option<TieDrag>,
    /// The question "Along Road line 1?" being asked of the wall or pole line just given its second
    /// point.
    asking: Option<Ask>,
}

/// The question whether a new line goes along a road: the line, its two points as they were
/// asked about (the question goes when they change) and the road.
#[derive(Clone, Copy, Debug)]
struct Ask {
    line: u32,
    points: [(i32, i32); 2],
    road: u32,
}

/// The road lines as they were last applied (or as they are, when never applied and fit to be):
/// what the ground of the stage is made from, which a line stands on.
fn road_set(editor: &Editor) -> Vec<(Line, Road)> {
    editor
        .session
        .lines()
        .iter()
        .filter_map(|l| {
            let Spec::Road(r) = l.spec else {
                return None;
            };
            match &l.built_from {
                Some(was) => Some((
                    Line {
                        points: was.points.clone(),
                        ..l.clone()
                    },
                    was.road,
                )),
                None => (l.points.len() >= 2).then(|| (l.clone(), r)),
            }
        })
        .collect()
}

/// The stage's roads worked out for tied lines, as `(road line's number, road)`.
pub(super) fn roads(editor: &mut Editor) -> Result<Worked, String> {
    let set = road_set(editor);
    let told = editor.session.junctions();
    let key = told.iter().fold(
        set.iter().fold(0u64, |h, (l, _)| {
            h.wrapping_mul(1_000_003)
                .wrapping_add(u64::from(l.fingerprint()) ^ (u64::from(l.id) << 32))
        }),
        |h, o| {
            h.wrapping_mul(1_000_003).wrapping_add(
                (u64::from(o.at.road) << 40)
                    ^ (u64::from(o.at.way_mm as u32) << 8)
                    ^ u64::from(o.runs_through),
            )
        },
    );
    if let Some((was, found)) = &editor.lines.tie.roads
        && *was == key
    {
        return found.clone();
    }
    let found = if set.is_empty() {
        Err("the stage has no road line with a road to tie to".to_owned())
    } else {
        let list: Vec<(&Line, Road)> = set.iter().map(|(l, r)| (l, *r)).collect();
        tie_roads(&list, editor.session.junctions())
            .map(|worked| {
                Arc::new(
                    set.iter()
                        .map(|(l, _)| l.id)
                        .zip(worked)
                        .collect::<Vec<_>>(),
                )
            })
            .map_err(|e| e.0)
    };
    editor.lines.tie.roads = Some((key, found.clone()));
    found
}

/// The stage's roads worked out for a stream to meet, each with its name (none when the stage has no
/// road line): refused, with the reason, when they cannot be worked out.
pub(super) fn roads_for_stream(editor: &Editor) -> Result<Vec<(String, TieRoad)>, String> {
    let set = road_set(editor);
    if set.is_empty() {
        return Ok(Vec::new());
    }
    let list: Vec<(&Line, Road)> = set.iter().map(|(l, r)| (l, *r)).collect();
    let worked = tie_roads(&list, editor.session.junctions()).map_err(|e| {
        format!(
            "the stage's roads cannot be worked out for the stream: {}",
            e.0
        )
    })?;
    Ok(set.iter().map(|(l, _)| l.label()).zip(worked).collect())
}

/// Whether the lines can be tied to a road in this stage (a stage made with New stage that has a
/// road line with points).
pub(super) fn available(editor: &Editor) -> bool {
    new_stage::made_here(&editor.image)
        && editor
            .session
            .lines()
            .iter()
            .any(|l| matches!(l.spec, Spec::Road(_)) && l.points.len() >= 2)
}

/// A tie for line `line` to road line `road`, taken from where the line is when it has points
/// (the road's way nearest its first and last point, the side and the distance of the first),
/// else along the whole road on its right.
fn first_tie(line: &Line, road_id: u32, road: &TieRoad) -> Tie {
    let whole = Tie::along_all(road_id, RoadSide::Right, road.length(), FIRST_DISTANCE);
    let (Some(first), Some(last)) = (line.points.first(), line.points.last()) else {
        return whole;
    };
    if line.points.len() < 2 {
        return whole;
    }
    let (a, side, away) = road.nearest(first.metres());
    let (b, _, _) = road.nearest(last.metres());
    let (from, to) = (a.min(b), a.max(b));
    let tie = Tie {
        road: road_id,
        side: side.into(),
        from: (from * 1000.0).round() as i32,
        to: (to * 1000.0).round() as i32,
        distance: ((away * 1000.0).round() as i32).clamp(0, MOST_DISTANCE),
        round: true,
    };
    if tie.problem("").is_some() {
        whole
    } else {
        tie
    }
}

/// A new wall line tied to road line `road_id` along the whole road, on the side of the road
/// `place` (a ground place in millimetres) is on, else on its right: one step.
pub(super) fn wall_along(editor: &mut Editor, road_id: u32, place: Option<[i32; 2]>) {
    let roads = match roads(editor) {
        Ok(roads) => roads,
        Err(why) => {
            editor.refuse(format!("no wall made: {why}"));
            return;
        }
    };
    let Some(road) = roads.iter().find(|r| r.0 == road_id).map(|r| &r.1) else {
        editor.refuse("no wall made: the road line has no road now");
        return;
    };
    let side = place.map_or(RoadSide::Right, |p| {
        road.nearest([f64::from(p[0]) / 1000.0, f64::from(p[1]) / 1000.0])
            .1
    });
    let id = editor.next_line_id();
    let (wall, took) = super::lines::new_wall(editor);
    let mut line = Line::new(id, Spec::Wall(wall));
    let tie = Tie::along_all(road_id, side, road.length(), FIRST_DISTANCE);
    let tied = match retie(
        &tie,
        road,
        &line.label(),
        &mates(editor.session.lines(), &line),
    ) {
        Ok(tied) => tied,
        Err(why) => {
            editor.refuse(format!("no wall made: {}", why.0));
            return;
        }
    };
    line.tie = Some(tie);
    line.points = tied.points;
    let label = line.label();
    let mut lines = editor.session.lines().to_vec();
    lines.push(line);
    editor.lines.current = Some(id);
    editor.lines.selected.clear();
    set_lines(editor, lines);
    editor.refusal = None;
    let mut said = vec![format!(
        "{label} made along {} on its {} (Apply builds it)",
        road_name(editor, road_id),
        side.label()
    )];
    said.extend(took);
    said.extend(tied.notes);
    editor.message = said.join("; ");
}

/// The line `line_id` is tied by `tie`: its points are worked out from the road, one step. What is
/// to be told (the cuts) is the message.
pub(super) fn set_tie(editor: &mut Editor, line_id: u32, tie: Tie) {
    let roads = match roads(editor) {
        Ok(roads) => roads,
        Err(why) => {
            editor.refuse(format!("not tied: {why}"));
            return;
        }
    };
    let Some(road) = roads.iter().find(|r| r.0 == tie.road).map(|r| &r.1) else {
        editor.refuse(format!("not tied: the stage has no road line {}", tie.road));
        return;
    };
    let Some(line) = editor.session.line(line_id).cloned() else {
        return;
    };
    match retie(
        &tie,
        road,
        &line.label(),
        &mates(editor.session.lines(), &line),
    ) {
        Ok(tied) => {
            let mut lines = editor.session.lines().to_vec();
            if let Some(l) = lines.iter_mut().find(|l| l.id == line_id) {
                l.tie = Some(tie);
                l.points = tied.points;
            }
            // The lines that meet this one at the junctions' corners end where it now has them.
            let (moved, failed) = retie_mates(&mut lines, &line.spec, |id| {
                roads.iter().find(|r| r.0 == id).map(|r| &r.1)
            });
            editor.lines.selected.clear();
            set_lines(editor, lines);
            editor.refusal = None;
            let mut said = vec![format!(
                "{} tied to the road (Apply builds it)",
                line.label()
            )];
            said.extend(tied.notes);
            let others: Vec<String> = moved
                .iter()
                .filter(|&&id| id != line_id)
                .map(|id| format!("line {id}"))
                .collect();
            if !others.is_empty() {
                said.push(format!(
                    "{} now meet(s) it at the corners (Apply builds them)",
                    others.join(", ")
                ));
            }
            said.extend(failed);
            editor.message = said.join("; ");
        }
        Err(why) => editor.refuse(format!("not tied: {}", why.0)),
    }
}

/// The lines of kind `spec` that go round the corners laid again for the ties as they are (after a
/// line of theirs was taken away), as one step when any changed: what is to be told, if anything.
pub(super) fn mates_follow(editor: &mut Editor, spec: &Spec) -> Option<String> {
    let roads = roads(editor).ok()?;
    let mut lines = editor.session.lines().to_vec();
    let (moved, failed) = retie_mates(&mut lines, spec, |id| {
        roads.iter().find(|r| r.0 == id).map(|r| &r.1)
    });
    if !moved.is_empty() {
        set_lines(editor, lines);
    }
    let mut said: Vec<String> = Vec::new();
    if !moved.is_empty() {
        let names: Vec<String> = moved.iter().map(|id| format!("line {id}")).collect();
        said.push(format!(
            "{} now go(es) round the corners it met (Apply builds them)",
            names.join(", ")
        ));
    }
    said.extend(failed);
    (!said.is_empty()).then(|| said.join("; "))
}

/// Where the three handles of a tied line are, as ground places in metres: the start, the end and
/// the middle (the distance from the road's edge), on the first of its sides.
fn handle_places(tie: &Tie, road: &TieRoad) -> [[f64; 2]; 3] {
    let from = f64::from(tie.from) / 1000.0;
    let to = (f64::from(tie.to) / 1000.0).min(road.length());
    let metres = f64::from(tie.distance) / 1000.0;
    [from, to, (from + to) / 2.0].map(|way| road.place(tie.side.handles(), way, metres))
}

/// The tie of the line being edited with the road it is tied to, when it is tied and the road is
/// there.
fn tied_current(editor: &mut Editor) -> Option<(Line, Tie, Worked)> {
    let line = current(editor)?.clone();
    let tie = line.tie?;
    let roads = roads(editor).ok()?;
    Some((line, tie, roads))
}

/// The handles of the line being edited, drawn.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    question(ui, editor);
    let Some((_, tie, roads)) = tied_current(editor) else {
        return;
    };
    let Some(road) = roads.iter().find(|r| r.0 == tie.road).map(|r| &r.1) else {
        return;
    };
    let ground = ground_of(editor);
    let shown = editor.lines.tie.drag.map_or(tie, |d| d.now);
    let list = ui.get_background_draw_list();
    let r = ui.current_font_size() * 0.5;
    let names = ["start", "end", "distance"];
    for (k, place) in handle_places(&shown, road).into_iter().enumerate() {
        let at = screen.on_window(world(
            &ground,
            &LinePoint::new(
                (place[0] * 1000.0).round() as i32,
                (place[1] * 1000.0).round() as i32,
            ),
            0.3,
        ));
        let Some(at) = at else { continue };
        let dragged = editor
            .lines
            .tie
            .drag
            .is_some_and(|d| d.handle as usize == k);
        let tone = if dragged { DRAGGED } else { HANDLE };
        list.add_circle(at, r, tone).thickness(2.5).build();
        list.add_text(
            [at[0] + r * 1.4, at[1] - r],
            tone,
            match k {
                2 => format!(
                    "{} {:.1} m from the road's edge",
                    names[k],
                    f64::from(shown.distance) / 1000.0
                ),
                0 => format!("{} {:.0} m", names[k], f64::from(shown.from) / 1000.0),
                _ => format!("{} {:.0} m", names[k], f64::from(shown.to) / 1000.0),
            },
        );
    }
}

/// A press of the left button on a handle of the line being edited begins a drag of it. `true`
/// when it took the press.
pub(super) fn press(editor: &mut Editor, screen: &Screen, at: [f32; 2], font: f32) -> bool {
    let Some((_, tie, roads)) = tied_current(editor) else {
        return false;
    };
    let Some(road) = roads.iter().find(|r| r.0 == tie.road).map(|r| &r.1) else {
        return false;
    };
    let ground = ground_of(editor);
    let reach = REACH * font / 13.0;
    let near = handle_places(&tie, road)
        .into_iter()
        .enumerate()
        .filter_map(|(k, place)| {
            let w = screen.on_window(world(
                &ground,
                &LinePoint::new(
                    (place[0] * 1000.0).round() as i32,
                    (place[1] * 1000.0).round() as i32,
                ),
                0.3,
            ))?;
            let d = ((w[0] - at[0]).powi(2) + (w[1] - at[1]).powi(2)).sqrt();
            (d <= reach).then_some((k, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k);
    let Some(k) = near else {
        return false;
    };
    let handle = [Handle::Start, Handle::End, Handle::Distance][k];
    let Some(line) = editor.lines.current else {
        return false;
    };
    editor.lines.tie.drag = Some(TieDrag {
        handle,
        now: tie,
        line,
        by_key: false,
    });
    true
}

/// G on a tied line: the end of the line nearer the mouse is taken (start or end), to be put along
/// the road by moving the mouse and kept by a click. `false` when the line being edited is not tied.
pub(super) fn grab_end(editor: &mut Editor, screen: &Screen, at: [f32; 2]) -> bool {
    let Some((line, tie, roads)) = tied_current(editor) else {
        return false;
    };
    let Some(road) = roads.iter().find(|r| r.0 == tie.road).map(|r| &r.1) else {
        editor.refuse(format!(
            "{} is tied to road line {}, which has no road now",
            line.label(),
            tie.road
        ));
        return true;
    };
    let ground = ground_of(editor);
    let on_window = |place: [f64; 2]| {
        screen.on_window(world(
            &ground,
            &LinePoint::new(
                (place[0] * 1000.0).round() as i32,
                (place[1] * 1000.0).round() as i32,
            ),
            0.3,
        ))
    };
    let [start, end, _] = handle_places(&tie, road);
    let far = |p: Option<[f32; 2]>| {
        p.map_or(f32::INFINITY, |w| {
            (w[0] - at[0]).powi(2) + (w[1] - at[1]).powi(2)
        })
    };
    let handle = if far(on_window(start)) <= far(on_window(end)) {
        Handle::Start
    } else {
        Handle::End
    };
    editor.lines.tie.drag = Some(TieDrag {
        handle,
        now: tie,
        line: line.id,
        by_key: true,
    });
    editor.message = format!(
        "the line's {} follows the mouse along the road: click to keep it, right-click or Escape to give it back",
        if handle == Handle::Start {
            "start"
        } else {
            "end"
        }
    );
    true
}

/// Whether a handle was taken by G (it follows the mouse with no button held).
pub(super) fn grabbed(editor: &Editor) -> bool {
    editor.lines.tie.drag.is_some_and(|d| d.by_key)
}

/// The mouse moved with a handle held: the tie follows the ground place under it.
pub(super) fn follow(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    let Some(mut drag) = editor.lines.tie.drag else {
        return;
    };
    let Some(place) = ground_click(editor, screen, at) else {
        return;
    };
    let Some(tie) = editor.session.line(drag.line).and_then(|l| l.tie) else {
        return;
    };
    let Ok(roads) = roads(editor) else {
        return;
    };
    let Some(road) = roads.iter().find(|r| r.0 == tie.road).map(|r| &r.1) else {
        return;
    };
    // Near where the handle was: a road that comes by again further on is not leapt to.
    let was = match drag.handle {
        Handle::Start => f64::from(drag.now.from),
        Handle::End => f64::from(drag.now.to),
        Handle::Distance => f64::from(drag.now.from + drag.now.to) / 2.0,
    } / 1000.0;
    let at = [f64::from(place[0]) / 1000.0, f64::from(place[1]) / 1000.0];
    let Some((way, side, away)) = road.nearest_along(at, was, DRAG_REACH) else {
        return;
    };
    let mm = |m: f64| (m * 1000.0).round() as i32;
    let least = rc2k_core::stage_edit::lines_tie::LEAST_PIECE;
    match drag.handle {
        Handle::Start => {
            let to = f64::from(tie.to) / 1000.0;
            drag.now.from = mm(way.clamp(0.0, (to - least).max(0.0)));
        }
        Handle::End => {
            let from = f64::from(tie.from) / 1000.0;
            drag.now.to = mm(way.clamp(from + least, road.length()));
        }
        Handle::Distance => {
            // Across the road the line stays on its own side, as near as the road's edge.
            drag.now.distance = if tie.side.takes(side) {
                mm(away).clamp(0, MOST_DISTANCE)
            } else {
                0
            };
        }
    }
    editor.lines.tie.drag = Some(drag);
}

/// The button was let go: the line is tied as the drag has it (one step).
pub(super) fn release(editor: &mut Editor) {
    let Some(drag) = editor.lines.tie.drag.take() else {
        return;
    };
    // Only the line the drag began on is tied by it.
    let Some(line) = editor.session.line(drag.line) else {
        return;
    };
    if line.tie == Some(drag.now) {
        return;
    }
    set_tie(editor, drag.line, drag.now);
}

/// The drag is given up.
pub(super) fn cancel(editor: &mut Editor) -> bool {
    editor.lines.tie.drag.take().is_some()
}

/// How a road line is named on the buttons that tie a line to it.
fn road_name(editor: &Editor, id: u32) -> String {
    editor
        .session
        .line(id)
        .map_or_else(|| format!("road line {id}"), Line::label)
}

/// The "Tie along the road" buttons at the top of the panel of an untied wall or pole line, one for
/// each road line: a click ties the line along that road, from where it is.
pub(super) fn tie_buttons(ui: &Ui, editor: &mut Editor, line: &Line) {
    if line.tie.is_some() || matches!(line.spec, Spec::Road(_)) || !available(editor) {
        return;
    }
    let Ok(roads) = roads(editor) else {
        return;
    };
    for (id, road) in roads.iter() {
        let label = road_name(editor, *id);
        if ui.button(format!("Tie along the road ({label})##tie{id}")) {
            set_tie(editor, line.id, first_tie(line, *id, road));
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Keeps the line beside this road: it is made again along the road whenever the road is applied again. Its points are then worked out, not yours.",
            );
        }
    }
}

/// A wall or pole line has just been given a second point: when both of its points lie beside a
/// road, the editor asks whether the line goes along it (`question`).
pub(super) fn ask_if_beside(editor: &mut Editor) {
    editor.lines.tie.asking = None;
    let Some(line) = current(editor) else {
        return;
    };
    if matches!(line.spec, Spec::Road(_)) || line.tie.is_some() || !available(editor) {
        return;
    }
    let [first, second] = line.points[..] else {
        return;
    };
    let id = line.id;
    let Ok(roads) = roads(editor) else {
        return;
    };
    let nearest = roads
        .iter()
        .filter_map(|(road, worked)| {
            Some((*road, lies_along(worked, first.metres(), second.metres())?))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    editor.lines.tie.asking = nearest.map(|(road, _)| Ask {
        line: id,
        points: [(first.x, first.z), (second.x, second.z)],
        road,
    });
}

/// The question "Along Road line 1?" of a line just given its second point beside a road: Yes ties
/// the line along the road (from where it is), No leaves it as it is. It goes when the line or its
/// points change.
fn question(ui: &Ui, editor: &mut Editor) {
    let Some(ask) = editor.lines.tie.asking else {
        return;
    };
    let line = current(editor).filter(|l| {
        l.id == ask.line
            && l.tie.is_none()
            && l.points.len() == 2
            && l.points
                .iter()
                .zip(ask.points)
                .all(|(p, (x, z))| (p.x, p.z) == (x, z))
    });
    let Some(line) = line.cloned() else {
        editor.lines.tie.asking = None;
        return;
    };
    let size = ui.current_font_size();
    let display = ui.io().display_size();
    let mut answer = None;
    ui.window("##tie_question")
        .flags(
            WindowFlags::NO_SAVED_SETTINGS
                | WindowFlags::ALWAYS_AUTO_RESIZE
                | WindowFlags::NO_COLLAPSE
                | WindowFlags::NO_TITLE_BAR,
        )
        .position(
            [display[0] * 0.5 - size * 8.0, display[1] * 0.45],
            Condition::Appearing,
        )
        .build(|| {
            ui.text(format!("Along {}?", road_name(editor, ask.road)));
            let wide = [size * 7.0, size * 1.8];
            if ui.button_with_size("Yes##tie_yes", wide) {
                answer = Some(true);
            }
            ui.same_line();
            if ui.button_with_size("No##tie_no", wide) {
                answer = Some(false);
            }
        });
    let Some(yes) = answer else {
        return;
    };
    editor.lines.tie.asking = None;
    if !yes {
        return;
    }
    let Ok(roads) = roads(editor) else {
        return;
    };
    if let Some(road) = roads.iter().find(|r| r.0 == ask.road).map(|r| &r.1) {
        set_tie(editor, line.id, first_tie(&line, ask.road, road));
    }
}

/// The "Along the road" part of the panel of a wall or a pole line: tie it to a road line, or say
/// what it is tied to and change that.
pub(super) fn options(ui: &Ui, editor: &mut Editor, line: &Line) {
    if !available(editor) {
        return;
    }
    ui.separator();
    ui.text("Along the road");
    let roads = match roads(editor) {
        Ok(roads) => roads,
        Err(why) => {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text_colored(
                [1.0, 0.75, 0.25, 1.0],
                format!("The roads cannot be worked out: {why}"),
            );
            return;
        }
    };
    let Some(tie) = line.tie else {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "Tie the line to a road line to keep it beside the road.",
            "A tied line stays beside its road: it is made again along the road whenever the road is applied again. Its points are worked out, not yours; the line is cut where another road meets it and at a ford.",
        );
        drop(_wrap);
        ui.text_disabled("The \"Tie along the road\" button at the top of the panel ties it.");
        return;
    };
    let road_label = editor
        .session
        .line(tie.road)
        .map_or_else(|| format!("road line {}", tie.road), Line::label);
    ui.text(format!("Tied to {road_label}"));
    let Some(road) = roads.iter().find(|r| r.0 == tie.road).map(|r| &r.1) else {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            [1.0, 0.75, 0.25, 1.0],
            "That road has no road now: untie the line, or tie it to another road.",
        );
        if ui.button("Untie (the points stay where they are)") {
            untie(editor, line.id);
        }
        return;
    };
    ui.text("Side of the road:");
    for side in TieSide::ALL {
        ui.same_line();
        if ui.radio_button_bool(format!("{}##tieside", side.label()), tie.side == side)
            && tie.side != side
        {
            set_tie(editor, line.id, Tie { side, ..tie });
        }
    }
    if let Some(mm) = super::lines::metres_field(ui, "From (m along the road)##tiefrom", tie.from) {
        set_tie(editor, line.id, Tie { from: mm, ..tie }.clamped());
    }
    if let Some(mm) = super::lines::metres_field(ui, "To (m along the road)##tieto", tie.to) {
        set_tie(editor, line.id, Tie { to: mm, ..tie }.clamped());
    }
    let whole = Tie {
        round: tie.round,
        ..Tie::along_all(tie.road, tie.side, road.length(), tie.distance)
    };
    if ui.button("Whole road##tiewhole") && (tie.from, tie.to) != (whole.from, whole.to) {
        set_tie(editor, line.id, whole);
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "The line goes along the whole road, from its start to its end.",
        );
    }
    if let Some(mm) =
        super::lines::metres_field(ui, "From the road's edge (m)##tiedist", tie.distance)
    {
        set_tie(
            editor,
            line.id,
            Tie {
                distance: mm,
                ..tie
            }
            .clamped(),
        );
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "How far the line is from the edge of the road, or from the outer edge of its sidewalk where it has one.",
        );
    }
    let mut round = tie.round;
    if ui.checkbox("Go round the corners##tieround", &mut round) {
        set_tie(editor, line.id, Tie { round, ..tie });
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "At a junction on its side the line follows each corner round to the road that leaves there, and meets a line of its kind tied to that road in the corner's middle. Off: it stops where each corner begins to turn.",
        );
    }
    ui.text_disabled(format!(
        "The road is {:.0} m long. Drag the green circles on the road to move the start, the end and the distance.",
        road.length()
    ));
    if ui.button("Untie (the points stay where they are)") {
        untie(editor, line.id);
    }
}

/// Line `id` is let go of its road: its points stay where they are, as a line of its own.
pub(super) fn untie(editor: &mut Editor, id: u32) {
    let was = editor.lines.current;
    editor.lines.current = Some(id);
    edit(editor, |l, selected| {
        l.tie = None;
        selected.clear();
    });
    editor.lines.current = was;
    editor.message = "the line is untied: its points stay where they are".to_owned();
}
