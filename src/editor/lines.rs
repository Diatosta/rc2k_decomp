//! The Lines tool: lines of points laid on the ground that a fence or a row of objects (poles) is
//! built along. A click on the ground adds a point to the line being edited (or starts a line), a
//! click on the line's curve puts a point into it, a drag moves points, Delete takes them away, a
//! box chooses them. Nothing is built while editing: Apply builds the line's faces, which replace
//! the ones it made before (one step to undo). The rules are `rc2k_core::stage_edit::lines`; this
//! is the tool's state, its mouse work, its drawing and its part of the panel.

use super::panel::{Screen, along, game_place, outline, said, units_text};
use super::state::{Editor, Tool};
use super::texture_pick::PickTarget;
use super::value_field::{Field, Format, Scale};
use crate::platform::ffi::imgui::ui::{MouseButton, StyleColor, TabItemFlags, TreeNodeFlags, Ui};
use rc2k_core::race::extended_course::Extras;
use rc2k_core::stage_edit::build::TWO_SIDED;
use rc2k_core::stage_edit::commands::Cmd;
use rc2k_core::stage_edit::handle::{self, Axis};
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::image::{Point, UNIT, is_drawn};
use rc2k_core::stage_edit::item_tabs::{self, Chosen as TabChosen, Kind as TabKind, Tab, Tabs};
use rc2k_core::stage_edit::line_tool::{self, Dragged, ReachSide, corner_of, snapping};
use rc2k_core::stage_edit::lines::{
    Ground, Line, LinePoint, Made, Poles, Spec, Wall, WallPreset, in_world_box, resample, runs,
    wall_follow,
};
use rc2k_core::stage_edit::lines_follow::CornerGraph;
use rc2k_core::stage_edit::lines_limits::{
    clamp_height, clamp_offset, clamp_reach, clamp_spacing, clamp_thickness,
};
use rc2k_core::stage_edit::look::Look;
use rc2k_core::stage_edit::new_stage::{self, HEIGHT};
use rc2k_core::stage_edit::objects;
use rc2k_core::stage_edit::pick::pick;
use rc2k_core::stage_edit::road_apply;
use rc2k_core::stage_edit::road_carry;
use rc2k_core::stage_edit::road_ford::{BANKS, BOTTOMS, DEPTHS, Ford};
use rc2k_core::stage_edit::road_gates;
use rc2k_core::stage_edit::road_height;
use rc2k_core::stage_edit::road_line::{self, Road};
use rc2k_core::stage_edit::road_looks::{self, Textures};
use rc2k_core::stage_edit::road_over::{Fade, Fades};
use rc2k_core::stage_edit::road_sections::{
    GROUNDS, KERBS, RoadSection, SIDEWALKS, SideWalk, Sides,
};
use rc2k_core::stage_edit::selection::{Combine, Rect};
use rc2k_core::stage_edit::stream::{self as stream_rules, RoadRef, Stream};
use std::collections::BTreeSet;
use std::sync::Arc;

/// How near the mouse must be to a point, or a curve, to take it, in pixels at the standard font
/// size.
const REACH: f32 = 11.0;
/// The fewest pixels a press on a point must move to be a drag.
const LEAST_DRAG: f32 = 4.0;
/// The colours: the line being edited, the others, a chosen point, the faces kept after hand edits.
const CURRENT: [f32; 4] = [1.0, 0.85, 0.2, 1.0];
const OTHER: [f32; 4] = [0.55, 0.85, 1.0, 1.0];
/// The dark edge drawn under the lines not being edited, so that they stand out over a light
/// scene or reference picture as well as a dark one.
const OUTLINE: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
/// How much wider the dark edge is than the line, in pixels at the base font size.
const OUTLINE_EXTRA: f32 = 3.0;
const CHOSEN: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const FLAGGED: [f32; 4] = [1.0, 0.15, 0.15, 1.0];
const WARNING: [f32; 4] = [1.0, 0.75, 0.25, 1.0];
/// The colour of a "Pick..." button while it waits for a texture, and the name of the layer's one.
const PICKING: [f32; 4] = [0.65, 0.5, 0.1, 1.0];
/// The mark of a point that starts a section of the road.
const SECTION: [f32; 4] = [1.0, 0.45, 0.9, 1.0];
/// A fence line that snaps to the ground's corners: its points and the way along the ground's edges.
/// The colour of a point that makes a ford.
const FORD: [f32; 4] = [0.3, 0.6, 1.0, 1.0];
const SNAPPED: [f32; 4] = [0.25, 0.9, 1.0, 1.0];

/// A press on a point that may become a drag of the chosen points.
#[derive(Clone, Debug)]
pub struct PointDrag {
    /// The points moved with their places (millimetres) when the press began.
    pub points: Vec<(usize, [i32; 2])>,
    /// Where the ground was under the mouse when it began (millimetres).
    pub start: [i32; 2],
    /// The window's pixels where it began.
    pub from: [f32; 2],
    /// How far the mouse has taken them (millimetres).
    pub offset: [i32; 2],
    /// The mouse has moved far enough to be a drag.
    pub moving: bool,
    /// A drag with Alt or Ctrl held moves the points up and down instead (their heights).
    pub vertical: Option<Vertical>,
}

/// A drag of the chosen points' heights.
#[derive(Clone, Debug)]
pub struct Vertical {
    /// The points moved with the height each is shown at (millimetres) when the press began.
    pub heights: Vec<(usize, i32)>,
    /// The place the up axis goes through, and where along it the mouse was when it began (metres).
    pub origin: [f64; 3],
    pub start: f64,
    /// How far the mouse has taken them (metres).
    pub lift: f64,
}

/// What the next click that starts a line starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NewLine {
    /// A wall line (a fence, a wall, stands or a tree wall).
    #[default]
    Walls,
    /// A line of poles (objects along it).
    Poles,
    /// The stage's road line.
    Road,
    /// A stream: a channel cut into the ground and laid with water.
    Stream,
}

/// The tool's state.
#[derive(Default)]
pub struct LineTool {
    /// The line being edited.
    pub current: Option<u32>,
    /// Its points that are chosen (by place in the line).
    pub selected: BTreeSet<usize>,
    pub drag: Option<PointDrag>,
    /// The G grab of the chosen points.
    pub grab: Option<super::line_grab::LineGrab>,
    /// What the next click that starts a line starts.
    pub next: NewLine,
    /// Whether the player chose what the next click starts: until then a stage with no road line
    /// has the road as the thing to start.
    pub kind_chosen: bool,
    /// The roads worked out for the lines tied to them, and the drag of a handle.
    pub tie: super::lines_tie_ui::TieTool,
    /// The side-on height strip's handle being dragged.
    pub strip: super::height_strip::StripState,
    /// What the editor offers for a refusal about heights.
    pub offers: super::height_offer::OfferCache,
    /// The ground, as the course was when it was found.
    ground: Option<(u32, Arc<Ground>)>,
    /// The ground's corners and edges for a line that snaps to them: the course's revision and the
    /// line's number it was found for.
    graph: Option<(u32, u32, Arc<CornerGraph>)>,
    /// The height typed for a point, in metres.
    pub height: f64,
    /// The road line's preview (before Apply): switch and what was built.
    pub preview: super::road_preview::Preview,
    /// The road builds that run on a thread of their own.
    pub jobs: super::road_job::RoadJobs,
    /// The info records of the road line's three textures, by texture number, read where the
    /// course is at hand (`note_records`).
    records: Vec<(u16, [u8; 0x80])>,
    /// The textures whose record could not be read (told once, not tried again every frame).
    unreadable_records: Vec<u16>,
    /// The wall presets' panel.
    pub presets: super::wall_presets::PresetPanel,
    /// The box of the chosen road point's fields and the junction palette.
    pub point_box: super::point_box::PointBox,
    /// The Item panel's tab for each kind of line.
    pub tabs: Tabs,
}

/// The road line's textures' records kept, for `apply_road` and the panel's note. Run with the
/// race at hand, every frame (a read of three small records).
pub(super) fn note_records(race: &crate::race::owner::Race, editor: &mut Editor) {
    // The textures of every road line of the stage (its looks and those of its sections).
    let wanted =
        road_looks::road_textures(
            road_lines(editor)
                .into_iter()
                .filter_map(|l| match &l.spec {
                    Spec::Road(road) => Some((road, &l.points[..])),
                    _ => None,
                }),
        );
    if wanted.is_empty() {
        return;
    }
    let known = |editor: &Editor, t: &u16| {
        editor.lines.records.iter().any(|(n, _)| n == t)
            || editor.lines.unreadable_records.contains(t)
    };
    if wanted.iter().all(|t| known(editor, t))
        && editor.lines.records.iter().all(|(n, _)| wanted.contains(n))
    {
        return;
    }
    let mut records = Vec::new();
    for t in wanted {
        if editor.lines.unreadable_records.contains(&t) {
            continue;
        }
        match super::run::template_record(race, editor, t) {
            Ok(record) => records.push((t, record)),
            Err(why) => {
                editor.message = format!(
                    "the record of texture {t} cannot be read, so its picture is laid as if it were not mapped from the world: {why}"
                );
                crate::program_log::log(&format!("editor: {}", editor.message));
                editor.lines.unreadable_records.push(t);
            }
        }
    }
    editor.lines.records = records;
}

/// Whether the picture of texture `texture` is laid from the world's x and z (as far as the record
/// is known).
fn world_mapped(editor: &Editor, texture: u16) -> bool {
    road_looks::world_mapped(&editor.lines.records, texture)
}

/// The ground of the course as the editor holds it: the faces drawn that are not taken away or
/// made by a line (a line stands on the ground it was not part of). Found again after an edit.
pub(super) fn ground_of(editor: &mut Editor) -> Arc<Ground> {
    if let Some((revision, ground)) = &editor.lines.ground
        && *revision == editor.course_revision
    {
        return ground.clone();
    }
    let ground = Arc::new(
        Ground::new(&editor.image, |f| !editor.session.is_removed(f)).with_floor(level_of(editor)),
    );
    editor.lines.ground = Some((editor.course_revision, ground.clone()));
    ground
}

/// The stage's road lines: the main road and the secondary roads.
pub(super) fn road_lines(editor: &Editor) -> Vec<&Line> {
    road_apply::road_lines(editor.session.lines())
}

/// Whether the tool works on the road line's plane: the line being edited is the road line, or a
/// road line is what the next click starts.
pub(super) fn road_mode(editor: &Editor) -> bool {
    match editor.lines.current {
        Some(id) => editor
            .session
            .line(id)
            .is_some_and(|l| matches!(l.spec, Spec::Road(_))),
        None => editor.lines.next == NewLine::Road,
    }
}

/// The height of the plane a line's points stand on where the course has no ground under them: the
/// level of a stage made flat, else 0.
fn level_of(editor: &Editor) -> f64 {
    if new_stage::made_here(&editor.image) {
        f64::from(HEIGHT)
    } else {
        0.0
    }
}

/// Makes line `id` the line being edited, no points chosen.
pub(super) fn choose_line(editor: &mut Editor, id: u32) {
    if editor.lines.current != Some(id) {
        editor.lines.current = Some(id);
        editor.lines.selected.clear();
    }
    if let Some(l) = editor.session.line(id) {
        editor.message = format!("{} chosen", l.label());
    }
}

/// Points `n` to `last` (from 1; `n` alone when none) of the line being edited chosen alone (the remote's probe).
#[cfg(feature = "remote")]
pub(super) fn probe_choose_point(editor: &mut Editor, n: usize, last: Option<usize>) -> String {
    let Some(line) = current(editor) else {
        return "no line is being edited".to_owned();
    };
    let last = last.unwrap_or(n);
    if n == 0 || n > last || last > line.points.len() {
        return format!("points {n} to {last} are not on the line");
    }
    editor.lines.selected = (n - 1..last).collect();
    if n == last {
        format!("point {n} chosen")
    } else {
        format!("points {n} to {last} chosen")
    }
}

/// A button of the Item panel pressed by the remote: `reverse` (Reverse the race direction), `section` (Start a section here, at the
/// chosen point), `forget` (Forget these), `sides-differ` (the Sides differ box of the chosen point's section) or `pick TARGET` (a Pick... button, TARGET in kebab-case as `PickTarget::by_name`) or `give N`
/// (texture N clicked in the browser).
#[cfg(feature = "remote")]
pub(super) fn probe_button(editor: &mut Editor, what: &str) -> String {
    if what == "section" {
        let (Some(line), Some(&k)) = (current(editor), editor.lines.selected.iter().next()) else {
            return "choose a point of a road line first".to_owned();
        };
        let Spec::Road(road) = line.spec else {
            return "the line is not a road".to_owned();
        };
        let now = line_tool::section_in_force(line, road, k);
        edit(editor, |l, _| {
            if let Some(p) = l.points.get_mut(k) {
                p.section = Some(now);
            }
        });
        return format!("section started at point {}", k + 1);
    }
    // The kind the next click starts: `next walls | poles | road | stream`.
    if let Some(kind) = what.strip_prefix("next ") {
        let cmd = match kind {
            "walls" => Cmd::StartWalls,
            "poles" => Cmd::StartPoles,
            "road" => Cmd::StartRoad,
            "stream" => Cmd::StartStream,
            _ => return "next walls | poles | road | stream".to_owned(),
        };
        super::commands::run(editor, cmd);
        return editor.message.clone();
    }
    if what == "reverse" {
        super::commands::run(editor, Cmd::ReverseLine);
        return editor.message.clone();
    }
    // `join N` joins the line being edited with line N by the ends that meet; `join-end N` by its
    // chosen end point.
    if let Some(n) = what.strip_prefix("join-end ") {
        match n.trim().parse() {
            Ok(id) => super::lines_join_ui::join_with(editor, id, true),
            Err(_) => return "join-end LINE".to_owned(),
        }
        return editor.message.clone();
    }
    if let Some(n) = what.strip_prefix("join ") {
        match n.trim().parse() {
            Ok(id) => super::lines_join_ui::join_with(editor, id, false),
            Err(_) => return "join LINE".to_owned(),
        }
        return editor.message.clone();
    }
    if what == "join" {
        super::commands::run(editor, Cmd::JoinLines);
        return editor.message.clone();
    }
    if what == "forget" {
        forget_carried(editor);
        return editor.message.clone();
    }
    if what == "sides-differ" {
        let (Some(line), Some(&k)) = (current(editor), editor.lines.selected.iter().next()) else {
            return "choose a point of a road line first".to_owned();
        };
        let Some(section) = line.points.get(k).and_then(|p| p.section) else {
            return "no section starts at the chosen point".to_owned();
        };
        let differ = !section.sides_differ();
        edit(editor, |l, _| {
            if let Some(s) = l.points.get_mut(k).and_then(|p| p.section.as_mut()) {
                s.set_sides_differ(differ);
            }
        });
        return format!("sides differ: {differ}");
    }
    if what == "sidewalks-both" {
        let (Some(line), Some(&k)) = (current(editor), editor.lines.selected.iter().next()) else {
            return "choose a point of a road line first".to_owned();
        };
        let Some(section) = line.points.get(k).and_then(|p| p.section) else {
            return "no section starts at the chosen point".to_owned();
        };
        let first = line_tool::first_sidewalk(&section, Sides::Both);
        let pictures = if first {
            default_sidewalk_pictures(editor)
        } else {
            None
        };
        edit(editor, |l, _| {
            if let Some(s) = l.points.get_mut(k).and_then(|p| p.section.as_mut()) {
                line_tool::set_sidewalks(s, Sides::Both, first, pictures);
            }
        });
        return "sidewalks on both sides".to_owned();
    }
    // A click on texture number N in the browser, while a Pick... button waits.
    if let Some(n) = what
        .strip_prefix("give ")
        .and_then(|w| w.parse::<u16>().ok())
    {
        return if editor.texture_pick.give(n) {
            format!("texture {n} given")
        } else {
            "no Pick... button is waiting".to_owned()
        };
    }
    match what.strip_prefix("pick ").and_then(PickTarget::by_name) {
        Some(target) => {
            editor.texture_pick.toggle(target);
            editor.panels.browser = true;
            format!("picking for {}", target.label())
        }
        None => format!("no such button: {what}"),
    }
}

/// The line being edited.
pub(super) fn current(editor: &Editor) -> Option<&Line> {
    editor.session.line(editor.lines.current?)
}

/// Whether a face of the course may be cut by line `line` (and so carry a wall bit for it): a face of
/// the stage's file that is drawn and not taken away, or taken away by the line itself.
fn cuttable<'a>(editor: &'a Editor, line: &Line) -> impl Fn(u32) -> bool + 'a {
    line_tool::cuttable(&editor.image, &editor.session, line)
}

/// The corners and edges of the ground line `line` may snap to, found again after an edit.
pub(super) fn graph_of(editor: &mut Editor, line: &Line) -> Arc<CornerGraph> {
    if let Some((revision, id, graph)) = &editor.lines.graph
        && *revision == editor.course_revision
        && *id == line.id
    {
        return graph.clone();
    }
    let graph = Arc::new(CornerGraph::new(&editor.image, &cuttable(editor, line)));
    editor.lines.graph = Some((editor.course_revision, line.id, graph.clone()));
    graph
}

/// Makes the lines `after` (one step).
pub(super) fn set_lines(editor: &mut Editor, after: Vec<Line>) {
    let did = editor.session.set_lines(&mut editor.image, after);
    said(editor, did, "");
}

/// Changes the line being edited with `change` (one step); its points are given to `change`
/// with the chosen ones' numbers.
pub(super) fn edit(editor: &mut Editor, change: impl FnOnce(&mut Line, &mut BTreeSet<usize>)) {
    let Some(id) = editor.lines.current else {
        return;
    };
    let mut lines = editor.session.lines().to_vec();
    let Some(line) = lines.iter_mut().find(|l| l.id == id) else {
        return;
    };
    let mut selected = std::mem::take(&mut editor.lines.selected);
    change(line, &mut selected);
    editor.lines.selected = selected;
    set_lines(editor, lines);
}

/// The ground place under a place of the game's screen, in whole millimetres.
pub(super) fn ground_click(editor: &Editor, screen: &Screen, at: [f32; 2]) -> Option<[i32; 2]> {
    let ray = screen.projection.ray(game_place(screen, at))?;
    if road_mode(editor) {
        // The road's stage is flat and the road may be laid anywhere on its plane, beyond the
        // ground it has before the line is applied.
        return line_tool::on_plane(ray.origin, ray.direction, f64::from(HEIGHT));
    }
    let hits = pick(&editor.image, &ray, |f| {
        !editor.session.is_removed(f)
            && !editor.view_hidden.contains(&f)
            && editor
                .image
                .faces
                .get(f as usize)
                .is_some_and(|b| is_drawn(b) && b[0] & TWO_SIDED == 0)
    });
    let hit = hits.first()?;
    let place = along(&ray, hit.distance);
    Some([
        in_world_box(line_tool::millimetres(place[0])),
        in_world_box(line_tool::millimetres(place[2])),
    ])
}

/// The window's pixels of a point of a line (on the ground, or at its fixed height).
pub(super) fn on_window(screen: &Screen, ground: &Ground, p: &LinePoint) -> Option<[f32; 2]> {
    screen.on_window(world(ground, p, 0.0))
}

pub(super) use line_tool::world;

/// The points of a line as they are shown: the chosen ones moved by the drag in progress.
pub(super) fn shown_points(editor: &Editor, line: &Line) -> Vec<LinePoint> {
    if let Some(grab) = editor.lines.grab.as_ref().filter(|g| g.line == line.id) {
        let lift = grab.lift();
        return line_tool::shown_points(
            &line.points,
            &Dragged {
                points: &grab.points,
                offset: grab.offset_mm(),
                heights: (lift != 0.0).then_some((&grab.heights[..], lift)),
            },
        );
    }
    match &editor.lines.drag {
        Some(drag) if drag.moving && Some(line.id) == editor.lines.current => {
            line_tool::shown_points(
                &line.points,
                &Dragged {
                    points: &drag.points,
                    offset: drag.offset,
                    heights: drag.vertical.as_ref().map(|up| (&up.heights[..], up.lift)),
                },
            )
        }
        _ => line.points.clone(),
    }
}

/// The ground and the drawing, once a frame while the tool is up.
pub(super) fn frame(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    if editor.tool != Tool::Line {
        return;
    }
    // A stage with no road yet starts with the road: it is what has to be drawn first.
    if !editor.lines.kind_chosen
        && editor.lines.current.is_none()
        && editor.lines.next == NewLine::Walls
        && road_unavailable(editor).is_none()
        && road_lines(editor).is_empty()
    {
        editor.lines.next = NewLine::Road;
    }
    let ground = ground_of(editor);
    // The faces kept after hand edits are flagged in red (each outline takes the draw list itself).
    for o in editor
        .session
        .lines()
        .iter()
        .flat_map(|l| l.owned.iter().filter(|o| o.kept))
    {
        if let Some(bytes) = editor.image.faces.get(o.face as usize) {
            outline(ui, screen, editor, bytes, FLAGGED);
        }
    }
    // The line being edited, when it snaps to the ground's corners: where its points go and the way
    // it follows the ground's edges, as Apply would build it.
    let followed = current(editor).cloned().and_then(|l| {
        let fence = snapping(&l)?;
        let shown = Line {
            points: shown_points(editor, &l),
            ..l.clone()
        };
        let graph = graph_of(editor, &l);
        Some(wall_follow(&shown, &fence, &graph))
    });
    let list = ui.get_background_draw_list();
    let scale = ui.current_font_size() / 13.0;
    for line in editor.session.lines() {
        let mine = Some(line.id) == editor.lines.current;
        let colour = if mine { CURRENT } else { OTHER };
        let shown = Line {
            points: shown_points(editor, line),
            ..line.clone()
        };
        let follow = followed.as_ref().filter(|_| mine);
        if let Some(follow) = follow {
            for pair in follow.places.windows(2) {
                // Along an edge between two corners: the snapped colour; elsewhere the line's own.
                let tone = if pair[0].0.is_some() && pair[1].0.is_some() {
                    SNAPPED
                } else {
                    colour
                };
                let mut last: Option<Point> = None;
                for p in resample(&[pair[0].1, pair[1].1], line_tool::DRAWN_STEP) {
                    let here = line_tool::draped(&ground, p);
                    if let Some(before) = last
                        && let Some((a, b)) = screen.segment(before, here)
                    {
                        list.add_line(a, b, tone).thickness(2.0 * scale).build();
                    }
                    last = Some(here);
                }
            }
        }
        // A stretch of the line with no ground edges near it (or a point with no corner in reach):
        // ringed in red, as Apply refuses it.
        if let Some(follow) = follow {
            for r in &follow.refused {
                let (mut last, mut ring): (Option<Point>, Vec<[f64; 2]>) = (None, Vec::new());
                if r.first == r.last {
                    let c = 1.5;
                    ring.extend([
                        [r.from[0] - c, r.from[1] - c],
                        [r.from[0] + c, r.from[1] - c],
                        [r.from[0] + c, r.from[1] + c],
                        [r.from[0] - c, r.from[1] + c],
                        [r.from[0] - c, r.from[1] - c],
                    ]);
                } else {
                    ring = resample(&[r.from, r.to], line_tool::DRAWN_STEP);
                }
                for p in ring {
                    let here = line_tool::draped(&ground, p);
                    if let Some(before) = last
                        && let Some((a, b)) = screen.segment(before, here)
                    {
                        list.add_line(a, b, FLAGGED).thickness(5.0 * scale).build();
                    }
                    last = Some(here);
                }
            }
        }
        // A line with gaps (a tied line is cut at the road's junctions and fords) is drawn run by run.
        let paths: Vec<Vec<[f64; 2]>> = if follow.is_some() {
            Vec::new()
        } else {
            let step = line_tool::drawn_step(shown.path_length());
            runs(&shown)
                .iter()
                .filter(|run| run.points.len() >= 2)
                .map(|run| run.path(step))
                .collect()
        };
        for path in &paths {
            let mut last: Option<Point> = None;
            for p in path {
                let here = line_tool::draped(&ground, *p);
                if let Some(before) = last
                    && let Some((a, b)) = screen.segment(before, here)
                {
                    if !mine {
                        list.add_line(a, b, OUTLINE)
                            .thickness((2.0 + OUTLINE_EXTRA) * scale)
                            .build();
                    }
                    list.add_line(a, b, colour).thickness(2.0 * scale).build();
                }
                last = Some(here);
            }
        }
        let r = ui.current_font_size() * 0.35;
        // A tied line's points are the road's: what is shown of it is its handles.
        let points: &[LinePoint] = if line.tie.is_some() {
            &[]
        } else {
            &shown.points
        };
        for (k, p) in points.iter().enumerate() {
            let spot = match follow.and_then(|f| f.points.get(k).copied().flatten()) {
                Some([x, z]) => LinePoint {
                    x: (x * 1000.0).round() as i32,
                    z: (z * 1000.0).round() as i32,
                    ..*p
                },
                None => *p,
            };
            let Some(at) = screen.on_window(world(&ground, &spot, 0.15)) else {
                continue;
            };
            let chosen = mine && editor.lines.selected.contains(&k);
            let on_corner = follow.is_some_and(|f| f.points.get(k).is_some_and(Option::is_some));
            let tone = if chosen {
                CHOSEN
            } else if on_corner {
                SNAPPED
            } else {
                colour
            };
            if !mine {
                list.add_rect([at[0] - r, at[1] - r], [at[0] + r, at[1] + r], OUTLINE)
                    .thickness(2.0 + OUTLINE_EXTRA)
                    .build();
            }
            list.add_rect([at[0] - r, at[1] - r], [at[0] + r, at[1] + r], tone)
                .filled(chosen)
                .thickness(2.0)
                .build();
            // A point that starts a section of the road has a diamond round it, and says what the
            // sidewalks are from there.
            if let Some(section) = p.section {
                let d = r * 2.0;
                list.add_polyline(
                    vec![
                        [at[0], at[1] - d],
                        [at[0] + d, at[1]],
                        [at[0], at[1] + d],
                        [at[0] - d, at[1]],
                    ],
                    SECTION,
                )
                .closed(true)
                .thickness(2.0 * scale)
                .build();
                if mine {
                    list.add_text(
                        [at[0] + r * 1.4, at[1] + r * 1.4],
                        SECTION,
                        format!("section, sidewalks: {}", section.sidewalks.sides.name()),
                    );
                }
            }
            // A point that makes a ford has a circle round it.
            if let Some(ford) = p.ford {
                list.add_circle(at, r * 2.2, FORD)
                    .thickness(2.0 * scale)
                    .build();
                if mine {
                    list.add_text(
                        [at[0] + r * 1.4, at[1] + r * 3.2],
                        FORD,
                        format!("ford {:.1} m deep", f64::from(ford.depth) / 1000.0),
                    );
                }
            }
            // A point that fixes its height stands on a stem from the ground, with the height named.
            if let Some(h) = p.height {
                let below = world(&ground, &LinePoint { height: None, ..*p }, 0.15);
                if let Some(foot) = screen.on_window(below) {
                    list.add_line(foot, at, tone).thickness(scale).build();
                }
                if mine {
                    list.add_text(
                        [at[0] + r * 1.4, at[1] - r * 3.6],
                        tone,
                        format!("{:.1} m", f64::from(h) / 1000.0),
                    );
                }
            }
            if mine {
                list.add_text(
                    [at[0] + r * 1.4, at[1] - r * 2.0],
                    tone,
                    (k + 1).to_string(),
                );
            }
        }
        if !line.is_built() {
            if let Some(at) = shown
                .points
                .first()
                .and_then(|p| on_window(screen, &ground, p))
            {
                list.add_text(
                    [at[0] + r * 1.4, at[1] + r],
                    WARNING,
                    format!("{} (not applied)", line.label()),
                );
            }
        } else if let Some(at) = shown
            .points
            .first()
            .and_then(|p| on_window(screen, &ground, p))
        {
            let label = [at[0] + r * 1.4, at[1] + r];
            if !mine {
                list.add_text([label[0] + 1.0, label[1] + 1.0], OUTLINE, line.label());
            }
            list.add_text(label, colour, line.label());
        }
    }
    // The handles take the draw list themselves.
    drop(list);
    super::line_grab::draw(ui, screen, editor);
    super::lines_tie_ui::draw(ui, screen, editor);
    super::height_offer::window(ui, editor);
}

/// The window's pixels the mouse must be within to take a point or a curve.
fn reach(ui_size: f32) -> f32 {
    REACH * ui_size / 13.0
}

/// A press of the left button with the tool up: on one of the chosen line's points it begins a
/// drag of the chosen points (a press that does not move chooses the point). `true` when it took
/// the press (else the press begins a box).
pub(super) fn press(
    editor: &mut Editor,
    screen: &Screen,
    at: [f32; 2],
    font: f32,
    shift: bool,
    up: bool,
) -> bool {
    if super::lines_tie_ui::press(editor, screen, at, font) {
        return true;
    }
    let ground = ground_of(editor);
    let nearest = |line: &Line| -> Option<usize> {
        let places = line
            .points
            .iter()
            .enumerate()
            .filter_map(|(k, p)| Some((k, on_window(screen, &ground, p)?)));
        line_tool::nearest_within(places, at, reach(font))
    };
    // A point of the line being edited first; else a point of any other line chooses that line.
    let mut found = current(editor)
        .filter(|l| l.tie.is_none())
        .and_then(|l| Some((l.clone(), nearest(l)?)));
    if found.is_none() {
        found = editor
            .session
            .lines()
            .iter()
            .filter(|l| l.tie.is_none() && Some(l.id) != editor.lines.current)
            .find_map(|l| Some((l.clone(), nearest(l)?)));
        if let Some((line, _)) = &found {
            choose_line(editor, line.id);
        }
    }
    let Some((line, k)) = found else {
        return false;
    };
    line_tool::press_point(&mut editor.lines.selected, k, shift);
    let start = ground_click(editor, screen, at).unwrap_or([line.points[k].x, line.points[k].z]);
    let vertical = up
        .then(|| vertical_start(editor, screen, &ground, &line, at))
        .flatten();
    editor.lines.drag = Some(PointDrag {
        points: editor
            .lines
            .selected
            .iter()
            .filter_map(|&j| Some((j, [line.points.get(j)?.x, line.points.get(j)?.z])))
            .collect(),
        start,
        from: at,
        offset: [0, 0],
        moving: false,
        vertical,
    });
    true
}

/// The heights the chosen points are shown at, and where along the up axis through them the mouse
/// is: the start of a drag of their heights. `None` where the line of sight runs along the axis.
fn vertical_start(
    editor: &Editor,
    screen: &Screen,
    ground: &Ground,
    line: &Line,
    at: [f32; 2],
) -> Option<Vertical> {
    let unit = f64::from(UNIT);
    let heights: Vec<(usize, i32)> = editor
        .lines
        .selected
        .iter()
        .filter_map(|&k| {
            let y = world(ground, line.points.get(k)?, 0.0)[1];
            Some((k, (f64::from(y) / unit * 1000.0).round() as i32))
        })
        .collect();
    let first = line.points.get(*editor.lines.selected.iter().next()?)?;
    let [x, y, z] = world(ground, first, 0.0).map(|v| f64::from(v) / unit);
    let origin = [x, y, z];
    let ray = screen.projection.ray(game_place(screen, at))?;
    let start = handle::along_axis(&ray, origin, Axis::Y)?;
    Some(Vertical {
        heights,
        origin,
        start,
        lift: 0.0,
    })
}

/// The mouse moved with a press on a point: the chosen points follow it.
pub(super) fn follow(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    if editor.lines.tie.drag.is_some() {
        super::lines_tie_ui::follow(editor, screen, at);
        return;
    }
    let Some(mut drag) = editor.lines.drag.take() else {
        return;
    };
    let far = (at[0] - drag.from[0])
        .abs()
        .max((at[1] - drag.from[1]).abs());
    if far >= LEAST_DRAG {
        drag.moving = true;
    }
    if drag.moving
        && let Some(up) = drag.vertical.as_mut()
    {
        if let Some(now) = screen
            .projection
            .ray(game_place(screen, at))
            .and_then(|ray| handle::along_axis(&ray, up.origin, Axis::Y))
        {
            up.lift = now - up.start;
        }
    } else if drag.moving
        && let Some(now) = ground_click(editor, screen, at)
    {
        drag.offset = [now[0] - drag.start[0], now[1] - drag.start[1]];
    }
    editor.lines.drag = Some(drag);
}

/// The button was let go: the points are where the mouse took them (one step), or the press was a
/// click that chose a point.
pub(super) fn release(editor: &mut Editor) {
    if editor.lines.tie.drag.is_some() {
        super::lines_tie_ui::release(editor);
        return;
    }
    let Some(drag) = editor.lines.drag.take() else {
        return;
    };
    if let Some(up) = drag.vertical.as_ref().filter(|_| drag.moving) {
        let mm = (up.lift * 1000.0).round();
        if mm == 0.0 {
            return;
        }
        let count = up.heights.len();
        let road = road_mode(editor);
        if current(editor).is_some_and(|l| matches!(l.spec, Spec::Stream(_))) {
            editor.refuse(
                "not raised: a stream's water follows the ground, its points have no height",
            );
            return;
        }
        edit(editor, |line, _| {
            line_tool::raise_points(line, &up.heights, up.lift, road);
        });
        editor.message = line_tool::raised_message(&super::words::count(count, "point"), up.lift);
        return;
    }
    if !drag.moving || drag.offset == [0, 0] {
        return;
    }
    let count = drag.points.len();
    let snap = current(editor)
        .cloned()
        .and_then(|l| snapping(&l).map(|f| (graph_of(editor, &l), f)));
    edit(editor, |line, _| {
        let snap = snap.as_ref().map(|(graph, fence)| (&**graph, fence));
        line_tool::move_points(line, &drag.points, drag.offset, snap);
    });
    editor.message = format!(
        "{} moved (Apply builds the line again)",
        super::words::count(count, "point")
    );
}

/// The drag is given up.
pub(super) fn cancel(editor: &mut Editor) {
    if super::lines_tie_ui::cancel(editor) {
        editor.message = "move cancelled".to_owned();
    }
    if editor.lines.drag.take().is_some() {
        editor.message = "move cancelled".to_owned();
    }
}

/// A click on the ground with the tool up: a point is put into the line's curve where it was
/// clicked on it, or added at the line's end; with no line being edited it starts one.
pub(super) fn click(editor: &mut Editor, screen: &Screen, at: [f32; 2], font: f32) {
    let Some(place) = ground_click(editor, screen, at) else {
        editor.refuse("not put: no face there, click the ground");
        return;
    };
    if choose_line_by_curve(editor, screen, place, font) {
        return;
    }
    if let Some(tie) = current(editor).and_then(|l| l.tie) {
        editor.refuse(format!(
            "not put: this line is tied to road line {}, its points are worked out from the road: drag its green handles, or untie it first",
            tie.road
        ));
        return;
    }
    let metres = [f64::from(place[0]) / 1000.0, f64::from(place[1]) / 1000.0];
    let mut point = LinePoint::new(place[0], place[1]);
    if let Some(line) = current(editor).cloned()
        && let Some(fence) = snapping(&line)
        && let Some([x, z]) = corner_of(&graph_of(editor, &line), &fence, place)
    {
        point = LinePoint::new(x, z);
    }
    if let Some(line) = current(editor) {
        // Near the curve: the point goes into it, there.
        let wide = screen
            .projection
            .units_for_pixels(
                world(&ground_of_ref(editor), &point, 0.0),
                f64::from(reach(font)),
            )
            .unwrap_or(1.0);
        let inside = line_tool::place_in_line(&line.points, metres, wide);
        let mut said = String::new();
        edit(editor, |line, selected| {
            said = line_tool::put_point(line, selected, point, inside);
        });
        editor.message = said;
        if inside.is_none() {
            super::lines_tie_ui::ask_if_beside(editor);
        }
        return;
    }
    let id = line_tool::next_id(editor.session.lines());
    let mut took_wall = None;
    let spec = match editor.lines.next {
        NewLine::Road => match road_spec(editor) {
            Ok(spec) => spec,
            Err(why) => {
                editor.refuse(why);
                return;
            }
        },
        NewLine::Poles => Spec::Poles(Poles {
            kind: editor.objects.kind.unwrap_or(0),
            ..Poles::default()
        }),
        NewLine::Stream => Spec::Stream(new_stream(editor)),
        NewLine::Walls => {
            let (wall, took) = new_wall(editor);
            took_wall = took;
            Spec::Wall(wall)
        }
    };
    let mut line = Line::new(id, spec);
    if let Some(fence) = snapping(&line) {
        let graph = graph_of(editor, &line);
        if let Some([x, z]) = corner_of(&graph, &fence, place) {
            point = LinePoint::new(x, z);
        }
    }
    line.points.push(point);
    let mut lines = editor.session.lines().to_vec();
    lines.push(line);
    editor.lines.current = Some(id);
    editor.lines.selected = BTreeSet::from([0]);
    set_lines(editor, lines);
    editor.message = match took_wall {
        Some(took) => format!("a new line started, {took}: click the ground for its next points"),
        None => "a new line started: click the ground for its next points".to_owned(),
    };
}

/// A click on the curve of a line other than the one being edited (and not on the edited line's
/// own curve) chooses that line. `true` when it did.
fn choose_line_by_curve(editor: &mut Editor, screen: &Screen, place: [i32; 2], font: f32) -> bool {
    let metres = [f64::from(place[0]) / 1000.0, f64::from(place[1]) / 1000.0];
    let point = LinePoint::new(place[0], place[1]);
    let wide = screen
        .projection
        .units_for_pixels(
            world(&ground_of_ref(editor), &point, 0.0),
            f64::from(reach(font)),
        )
        .unwrap_or(1.0);
    let found =
        line_tool::line_by_curve(editor.session.lines(), editor.lines.current, metres, wide);
    match found {
        Some(id) => {
            choose_line(editor, id);
            true
        }
        None => false,
    }
}

/// Why a road line cannot be started on this stage, when it cannot (the road kind is greyed out
/// with it).
pub(super) fn road_unavailable(editor: &Editor) -> Option<&'static str> {
    if !new_stage::made_here(&editor.image) {
        return Some(
            "road lines are for a stage made with New stage, which they rebuild whole; \
             this stage is the game's or a copy of one, so lay fences and poles on it, or make a new stage",
        );
    }
    None
}

/// The settings a new road line starts with: the looks of the stage's road, its verge and its
/// ground. Refused, with the reason: a stage the editor did not make from nothing (the road line
/// rebuilds the whole stage), a stage that has its road line already.
fn road_spec(editor: &Editor) -> Result<Spec, String> {
    if let Some(why) = road_unavailable(editor) {
        return Err(format!("not started: {why}"));
    }
    Ok(Spec::Road(line_tool::new_road(
        &editor.image,
        editor.session.lines(),
    )))
}

/// The ground of the cache, for a read (the frame makes it).
pub(super) fn ground_of_ref(editor: &Editor) -> Arc<Ground> {
    editor
        .lines
        .ground
        .as_ref()
        .map(|g| g.1.clone())
        .unwrap_or_else(|| Arc::new(Ground::new(&editor.image, |_| false)))
}

/// A box from `from` to `to` (the window's pixels) over the line's points chooses them.
pub(super) fn box_select(
    editor: &mut Editor,
    screen: &Screen,
    from: [f32; 2],
    to: [f32; 2],
    combine: Combine,
) {
    let ground = ground_of(editor);
    let rect = Rect::between(game_place(screen, from), game_place(screen, to));
    let inside = |line: &Line| -> Vec<u32> {
        line.points
            .iter()
            .enumerate()
            .filter_map(|(k, p)| {
                let at = screen.projection.project(world(&ground, p, 0.0))?;
                rect.contains(at).then_some(k as u32)
            })
            .collect()
    };
    let mut took = current(editor).map(&inside).unwrap_or_default();
    if took.is_empty() {
        // Nothing of the line being edited is in the box: the first line with points there is chosen.
        let other = editor
            .session
            .lines()
            .iter()
            .filter(|l| Some(l.id) != editor.lines.current)
            .find_map(|l| Some((l.id, inside(l))).filter(|(_, t)| !t.is_empty()));
        if let Some((id, points)) = other {
            choose_line(editor, id);
            took = points;
        }
    }
    if current(editor).is_none() {
        editor.message = "no line to choose points of: click the ground to start one".to_owned();
        return;
    }
    let chosen: BTreeSet<u32> = editor.lines.selected.iter().map(|&k| k as u32).collect();
    editor.lines.selected = combine
        .apply(&chosen, &took)
        .into_iter()
        .map(|k| k as usize)
        .collect();
    editor.message = format!(
        "box: {} chosen",
        super::words::count(editor.lines.selected.len(), "point")
    );
}

/// Delete: the chosen points are taken away; a line left with none goes.
pub(super) fn delete_selected(editor: &mut Editor) {
    if editor.lines.selected.is_empty() {
        editor.message = "choose points first (click one, or drag a box over some)".to_owned();
        return;
    }
    if current(editor).is_some_and(|l| l.tie.is_some()) {
        editor.refuse("not taken away: the line is tied to a road, its points are worked out from it: untie it first");
        return;
    }
    let count = editor.lines.selected.len();
    let id = editor.lines.current;
    edit(editor, line_tool::remove_points);
    if let Some(line) = id.and_then(|id| editor.session.line(id))
        && line.points.is_empty()
        && line.owned.is_empty()
    {
        remove_current(editor);
    }
    editor.message = format!(
        "{} taken away (Apply builds the line again)",
        super::words::count(count, "point")
    );
}

/// The line being edited is taken away, with what it made.
fn remove_current(editor: &mut Editor) {
    let Some(id) = editor.lines.current.take() else {
        return;
    };
    editor.lines.selected.clear();
    let was_main = editor
        .session
        .line(id)
        .is_some_and(|l| matches!(l.spec, Spec::Road(r) if r.main));
    let did = editor.session.remove_line(&mut editor.image, id);
    let kept = did.as_ref().map_or(0, |d| d.kept.len());
    said(editor, did.map(|d| d.changed), "");
    if kept > 0 {
        editor.message = format!(
            "the line is gone with what it made, except {kept} face(s) you edited, which stay"
        );
    }
    // A stage whose main road line is gone has the first road line left for its main road.
    if was_main && let Some(next) = road_lines(editor).first().map(|l| (l.id, l.label())) {
        set_main(editor, next.0);
        editor.message = format!("the main road is gone: {} is the main road now", next.1);
    }
}

/// Escape: what is going on is given up, else the points chosen are let go, else the tool is.
pub(super) fn escape(editor: &mut Editor) {
    if super::line_grab::cancel(editor) {
        // The grab is given back.
    } else if editor.lines.drag.is_some() {
        cancel(editor);
    } else if !editor.lines.selected.is_empty() {
        editor.lines.selected.clear();
        editor.message = "points let go (Escape again leaves the tool)".to_owned();
    } else if editor.lines.current.is_some() {
        editor.lines.current = None;
        editor.message = "no line chosen (Escape again leaves the tool)".to_owned();
    } else {
        editor.tool = Tool::Move;
    }
}

/// What a line made of poles needs from the game's objects: the record of its marker and the
/// tables (a slot, pictures) the stage needs to draw the kind.
fn pole_record(
    editor: &Editor,
    poles: &Poles,
) -> Result<(rc2k_core::stage_edit::image::FaceBytes, Extras, Vec<String>), String> {
    let entry = editor
        .objects
        .catalogue
        .entry(poles.kind)
        .cloned()
        .ok_or_else(|| {
            format!(
                "object {} is not known (the game's objects are read when the tool's panel is up: {})",
                poles.kind,
                editor
                    .objects
                    .catalogue
                    .progress()
                    .unwrap_or_else(|| "none has that kind".to_owned())
            )
        })?;
    let prefs = super::objects::stage_prefs(editor)
        .ok_or_else(|| "the stage's settings are not known".to_owned())?;
    let face = editor
        .image
        .faces
        .iter()
        .position(is_drawn)
        .ok_or_else(|| "the course has no drawn face".to_owned())?;
    let plan = objects::plan(
        &editor.image,
        &prefs,
        &entry.choice,
        &entry.skins,
        &entry.places,
        [0; 3],
        0,
        face as u32,
    )
    .map_err(|e| e.0)?;
    let record = plan
        .face
        .marker
        .ok_or_else(|| "the object has no record".to_owned())?;
    Ok((record, plan.tables, plan.notes))
}

/// What line `id` makes on the ground as the editor holds it: its faces (and the ground it cuts,
/// the objects it stands), the tables its objects need, and what is to be told.
pub(super) fn build_made(editor: &Editor, id: u32) -> Result<(Made, Extras, Vec<String>), String> {
    let line = editor
        .session
        .line(id)
        .cloned()
        .ok_or_else(|| format!("line {id} is not there"))?;
    let (made, tables, mut notes) = match line.spec {
        Spec::Wall(f) => (
            line_tool::wall_made(&editor.image, &editor.session, &line, &f)?,
            Extras::default(),
            Vec::new(),
        ),
        Spec::Poles(p) => {
            let (record, tables, notes) = pole_record(editor, &p)?;
            let made = line_tool::poles_made(&editor.image, &editor.session, &line, &p, &record)?;
            (made, tables, notes)
        }
        Spec::Stream(t) => {
            let worked = super::lines_tie_ui::roads_for_stream(editor)?;
            let roads: Vec<RoadRef<'_>> = worked
                .iter()
                .map(|(label, road)| RoadRef {
                    label: label.clone(),
                    road,
                })
                .collect();
            let made = line_tool::stream_made(&editor.image, &editor.session, &line, &t, &roads)?;
            (made, Extras::default(), Vec::new())
        }
        Spec::Road(_) => return Err(line_tool::ROAD_BUILDS_A_STAGE.to_owned()),
    };
    notes.extend(made.notes.iter().cloned());
    Ok((made, tables, notes))
}

/// Apply: line `id` is built again from its points and settings (one step). A refusal rings the
/// line's points in the view.
pub(super) fn apply(editor: &mut Editor, id: u32) {
    let refusals = editor.status.refusals;
    apply_built(editor, id);
    // A refusal that names its place is marked there; one that does not rings the line's points.
    if editor.status.refusals != refusals
        && editor.status.place.is_none()
        && let Some(points) = editor.session.line(id).map(|l| l.points.clone())
    {
        let ground = ground_of(editor);
        let places = points.iter().map(|p| world(&ground, p, 0.15)).collect();
        super::status::ring(editor, places);
    }
}

fn apply_built(editor: &mut Editor, id: u32) {
    if super::host_edits::takes_faces(editor) {
        // A mode that takes the faces tools add lays what the line builds as entries of its document.
        super::host_edits::apply_line(editor, id);
        return;
    }
    if editor.host_edits_refused() {
        return;
    }
    let Some(line) = editor.session.line(id).cloned() else {
        return;
    };
    if matches!(line.spec, Spec::Road(_)) {
        apply_road(editor, &line);
        return;
    }
    let (made, tables, notes) = match build_made(editor, id) {
        Ok(built) => built,
        Err(why) => {
            editor.refuse(format!("not applied: {why}"));
            return;
        }
    };
    match editor
        .session
        .apply_line(&mut editor.image, id, &made, &tables)
    {
        Ok(applied) => {
            let message = line_tool::built_message(&line.label(), &applied, &notes);
            said(editor, Some(applied.changed), "");
            editor.refusal = None;
            editor.message = message;
        }
        Err(why) => editor.refuse(format!("not applied: {}", why.0)),
    }
}

/// The lines the road line's Apply left to build again, now that the new course is the editor's:
/// each is applied as the player's Apply would, and what is told is the last one's say plus the count.
pub(super) fn reapply(editor: &mut Editor) {
    if editor.rebase.is_some() || editor.reapply_lines.is_empty() {
        return;
    }
    let ids = std::mem::take(&mut editor.reapply_lines);
    let before = editor.message.clone();
    for &id in &ids {
        apply(editor, id);
    }
    if editor.refusal.is_none() {
        editor.message = format!("{before} ({} line(s) built again)", ids.len());
    }
}

/// Apply of the road line: the stage is made again from the line (the road, verges and ground, the
/// route, the cameras; the map picture is written with the stage when it is saved). The editor goes
/// on from the new course with the lines kept, and the history of edits starts again (a rebuilt stage
/// has no step to undo to). The other lines stood on the ground it replaces: they are applied again
/// on the new ground once the editor holds the new course (`reapply`).
fn apply_road(editor: &mut Editor, line: &Line) {
    let label = line.label();
    // The kinds of the textures numbered after the stage's own (a game stage's edit list has some).
    let listed: Vec<u32> = if matches!(editor.target, super::state::Target::Edits) {
        editor
            .session
            .list()
            .textures
            .iter()
            .map(|t| t.kind)
            .collect()
    } else {
        Vec::new()
    };
    // The posts of the gates, with the tables the stage needs to draw them.
    let gates = if road_apply::needs_gate_kit(editor.session.lines(), line.id) {
        match gate_kit(editor) {
            Ok(kit) => Some(kit),
            Err(why) => {
                editor.refuse(format!("not applied: the gates' posts: {why}"));
                return;
            }
        }
    } else {
        None
    };
    let mut textures = Textures {
        records: &editor.lines.records,
        base: &editor.base_table,
        extras: &mut editor.extras.textures,
        listed: &listed,
    };
    let plan = match road_apply::plan(
        &editor.image,
        &editor.session,
        &mut textures,
        line.id,
        editor.laid_reference.is_some(),
        gates.as_ref().map(|(kit, _)| kit.clone()),
    ) {
        Ok(plan) => plan,
        Err(why) => {
            editor.refuse(format!("not applied: {why}"));
            return;
        }
    };
    // The roads are built on a thread of their own (a very long road takes a while, and may be
    // cancelled): the first time here starts the build and waits for it; when it is done the
    // apply is asked again and finds it.
    let inputs = plan.inputs();
    let output = match editor.lines.jobs.take_apply(&inputs) {
        Some(Ok(output)) => output,
        Some(Err(why)) => {
            editor.refuse_at(format!("not applied: {}", why.0), why.1);
            return;
        }
        None => {
            editor
                .lines
                .jobs
                .start(inputs, super::road_job::Purpose::Apply(line.id));
            return;
        }
    };
    // What the last Apply laid, which hand work is told from.
    let stored = match editor
        .laid_reference
        .as_deref()
        .map(CourseImage::parse_file)
    {
        Some(Ok((image, _))) => Some(image),
        Some(Err(why)) => {
            editor.refuse(format!(
                "not applied: the record of what the roads laid last time (lines.laid beside the stage's lines) cannot be read: {}",
                why.0
            ));
            return;
        }
        None => None,
    };
    let before_failed = output.before_failed;
    let laid = road_apply::lay_from(
        &editor.image,
        &editor.session,
        plan,
        output.built,
        output.before,
        stored,
    );
    // The stage as it is now, to give back when the Apply is undone.
    let snapshot = match snapshot_of(editor) {
        Ok(snapshot) => snapshot,
        Err(why) => {
            editor.refuse(format!("not applied: {why}"));
            return;
        }
    };
    let finished = editor.extras_to_save().and_then(|mut extras| {
        if let Some((_, tables)) = &gates {
            merge_tables(&mut extras, tables);
        }
        road_apply::finish(&laid, editor.session.lines(), editor.stage, &extras, &label)
    });
    let finished = match finished {
        Ok(finished) => finished,
        Err(why) => {
            editor.refuse(format!("not applied: {why}"));
            return;
        }
    };
    editor.lines.preview.set_place(None);
    let dropped = editor.apply_history.applied(snapshot);
    super::panel::sync_timeline(editor);
    editor
        .modes
        .timeline
        .made(rc2k_core::stage_edit::timeline::Owner::Apply);
    editor.message = format!(
        "{}{}",
        road_apply::message(&label, &laid, &finished),
        dropped.note(editor.apply_history.budget())
    );
    if let Some(why) = before_failed {
        editor.message.push_str(&format!(
            " (the roads as they were could not be built, so hand work was told without them and may include what the roads laid: {why})"
        ));
    }
    editor.rebase = Some(finished.file);
    editor.road_work_unsaved = true;
    editor.rebase_lines = finished.side;
    editor.keep_message = true;
    editor.carry_notes = laid.carried.unplaced;
    editor.carry_count = laid.carried.unplaced_count;
    editor.carry_stuck = laid.carried.stuck;
    editor.build_notes = laid.built.notes;
    // A junction laid by claims may look wrong at the corner: each is in the Messages window too,
    // and the stage still saves.
    for note in &editor.build_notes {
        editor.status.noted(&format!("Warning: {note}"));
    }
    let claimed = editor
        .build_notes
        .iter()
        .filter(|n| n.contains("laid by claims"))
        .count();
    if claimed > 0 {
        editor.message.push_str(&format!(
            " - WARNING: {claimed} junction(s) laid by claims, not as a curved hub (see the Lines panel and the Messages window)"
        ));
    }
    editor.reapply_lines = finished.others;
    editor.refusal = None;
}

/// The posts of the gates (`road_gates`) as the stage can stand them: their records, with the slots
/// of the stage's table of objects that hold their kinds, and the tables (a slot, pictures) the
/// stage still needs to draw them.
fn gate_kit(editor: &Editor) -> Result<(road_gates::GateKit, Extras), String> {
    let kinds = [road_gates::START_POST, road_gates::SPLIT_POST];
    let entries = super::objects::entries_of(editor.stage, &kinds)?;
    let mut prefs = super::objects::stage_prefs(editor)
        .ok_or_else(|| "the stage's settings are not known".to_owned())?;
    let face = editor
        .image
        .faces
        .iter()
        .position(is_drawn)
        .ok_or_else(|| "the course has no drawn face".to_owned())?;
    let mut tables = Extras::default();
    let mut records = Vec::new();
    for entry in &entries {
        let plan = objects::plan(
            &editor.image,
            &prefs,
            &entry.choice,
            &entry.skins,
            &entry.places,
            [0; 3],
            0,
            face as u32,
        )
        .map_err(|e| e.0)?;
        records.push(
            plan.face
                .marker
                .ok_or_else(|| "the object has no record".to_owned())?,
        );
        // The next post knows the slot and the pictures this one takes.
        prefs
            .add_objects(&plan.tables)
            .map_err(|e| e.0.to_owned())?;
        merge_tables(&mut tables, &plan.tables);
    }
    let [start, split] = records[..] else {
        return Err("the posts' records are not two".to_owned());
    };
    Ok((road_gates::GateKit { start, split }, tables))
}

/// The tables `from` has laid over `into`'s: what `into` has stays.
fn merge_tables(into: &mut Extras, from: &Extras) {
    for &(slot, kind) in &from.object_slots {
        if !into.object_slots.iter().any(|&(s, _)| s == slot) {
            into.object_slots.push((slot, kind));
        }
    }
    for &(kind, picture) in &from.skins {
        if !into.skins.iter().any(|&(k, _)| k == kind) {
            into.skins.push((kind, picture));
        }
    }
    for &picture in &from.pictures {
        if !into.pictures.contains(&picture) {
            into.pictures.push(picture);
        }
    }
}

/// The hand work the last Apply could not place is forgotten: what was kept where it was is taken
/// out of the stage (one step), and the list is cleared.
fn forget_carried(editor: &mut Editor) {
    if editor.host_edits_refused() {
        return;
    }
    let carried = road_carry::Carried {
        stuck: std::mem::take(&mut editor.carry_stuck),
        ..road_carry::Carried::default()
    };
    let faces = carried.stuck_faces(&editor.image, &road_apply::hand_work(&editor.session));
    editor.carry_notes.clear();
    editor.carry_count = 0;
    if faces.is_empty() {
        editor.message = "the list of hand work not placed is cleared".to_owned();
        return;
    }
    let count = faces.len();
    let did = editor.session.set_removed(&mut editor.image, &faces, true);
    let taken = did.is_some();
    said(editor, did, "nothing to take out");
    if taken {
        editor.message = format!(
            "{count} piece(s) of hand work not placed taken out of the stage (the list is cleared; Ctrl+Z puts the faces back, not the list)"
        );
    }
}

/// The stage as it is now, the way a Save would write it.
fn snapshot_of(editor: &Editor) -> Result<super::state::ApplySnapshot, String> {
    let file = super::panel::course_file(editor)?;
    let lines = rc2k_core::stage_edit::line_sidecar::make(
        &editor.image,
        editor.session.list(),
        &editor.extras_to_save()?,
        &file,
    )
    .map_err(|e| e.0)?
    .map(|side| side.with_laid(editor.laid_reference.clone()));
    Ok(super::state::ApplySnapshot { file, lines })
}

/// The editor goes on from `snapshot`, a stage as it was (the road line's Apply undone or redone).
fn go_to(editor: &mut Editor, snapshot: super::state::ApplySnapshot, message: &str) {
    editor.rebase = Some(snapshot.file);
    editor.road_work_unsaved = true;
    editor.rebase_lines = snapshot.lines;
    editor.reapply_lines.clear();
    editor.carry_notes.clear();
    editor.carry_count = 0;
    editor.carry_stuck.clear();
    editor.build_notes.clear();
    editor.keep_message = true;
    editor.refusal = None;
    editor.message = message.to_owned();
}

/// The stage could not be kept for the other history, so an Apply is neither taken back nor done
/// again: both histories stay as they are and the player is told why.
fn history_refused(editor: &mut Editor, what: &str, why: &str) {
    let line = format!(
        "the road line's Apply is not {what}: the stage as it is now cannot be kept ({why})"
    );
    crate::program_log::log(&format!("editor: {line}"));
    editor.message = line;
}

/// Undo when the session has no step left: the road line's Apply before it, if there is one, is taken
/// back (the stage as it was, with all its edits). False where there is none. When the stage as it
/// is now cannot be kept for Ctrl+Y, nothing is taken back and no history is lost.
pub(super) fn undo_apply(editor: &mut Editor) -> bool {
    if editor.rebase.is_some() || editor.apply_history.undoable() == 0 {
        return false;
    }
    let now = match snapshot_of(editor) {
        Ok(now) => now,
        Err(why) => {
            history_refused(editor, "taken back", &why);
            return true;
        }
    };
    let Some((before, dropped)) = editor.apply_history.undo(now) else {
        return false;
    };
    let message = format!(
        "undone: the road line's Apply; the stage is as it was (Ctrl+Y does it again){}",
        dropped.note(editor.apply_history.budget())
    );
    go_to(editor, before, &message);
    true
}

/// Redo when the session has no step to redo: the road line's Apply taken back is done again. When
/// the stage as it is now cannot be kept for Ctrl+Z, nothing is done again and no history is lost.
pub(super) fn redo_apply(editor: &mut Editor) -> bool {
    if editor.rebase.is_some()
        || editor.session.steps() != 0
        || editor.apply_history.redoable() == 0
    {
        return false;
    }
    let now = match snapshot_of(editor) {
        Ok(now) => now,
        Err(why) => {
            history_refused(editor, "done again", &why);
            return true;
        }
    };
    let Some((after, dropped)) = editor.apply_history.redo(now) else {
        return false;
    };
    let message = format!(
        "done again: the road line's Apply (Ctrl+Z takes it back){}",
        dropped.note(editor.apply_history.budget())
    );
    go_to(editor, after, &message);
    true
}

/// Whether the Lines tool is up with a fence as the line being edited.
pub(super) fn fence_is_edited(editor: &Editor) -> bool {
    editor.tool == Tool::Line && matches!(current(editor).map(|l| l.spec), Some(Spec::Wall(_)))
}

/// A texture clicked in the browser while the Lines tool is up and a fence is the line being edited:
/// it becomes the fence's picture (as it would for faces). False when no fence is being edited, so the
/// click goes where it goes otherwise.
pub(super) fn put_texture_on_fence(editor: &mut Editor, texture: u16) -> bool {
    if editor.tool != Tool::Line {
        return false;
    }
    let Some(Spec::Wall(fence)) = current(editor).map(|l| l.spec) else {
        return false;
    };
    if fence.thickness > 0 {
        // A block has a picture for its sides and one for its top: each is chosen in its own picker.
        editor.message = format!(
            "texture {texture} chosen: use it for the fence's Sides or its Top (the buttons below)"
        );
        return true;
    }
    edit(editor, |l, _| {
        l.spec = Spec::Wall(Wall { texture, ..fence });
    });
    true
}

/// The tool's own part of the Item panel: the kind the next click starts and the buttons that make a
/// line from faces or list the lines.
fn options_head(ui: &Ui, editor: &mut Editor) {
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "Click the ground to add points; Apply (Enter) builds the line.",
            "Click the ground: a point of the line being edited (the first click starts a line). Click the \
             curve: a point goes into it. Drag a point to move it, Shift+click chooses several, a drag \
             over empty ground is a box, Delete takes chosen points away, Escape lets go. Nothing is \
             built until Apply (Enter): it replaces what the line made before. A wall line is a fence, a \
             wall, stands or a tree wall (the buttons below once there is a line). Click a point or the \
             curve of any line in the view, or its row in the outliner (F4), to choose that line.",
        );
    }
    let road_off = road_unavailable(editor);
    if road_off.is_some() && editor.lines.next == NewLine::Road {
        // A kind that cannot be started is not the one the next click starts.
        editor.lines.next = NewLine::Walls;
    }
    // The kinds a click can start break onto lines where the panel is narrow.
    let mut flow = super::flow::Flow::of_window(ui);
    flow.next_label(ui, "The next click starts:");
    ui.text("The next click starts:");
    for (kind, name) in [(NewLine::Walls, "walls"), (NewLine::Poles, "poles")] {
        flow.next_label(ui, name);
        if ui.radio_button_bool(name, editor.lines.next == kind) {
            editor.lines.kind_chosen = true;
            editor.lines.next = kind;
        }
    }
    flow.next_label(ui, "streams");
    if ui.radio_button_bool("streams", editor.lines.next == NewLine::Stream) {
        editor.lines.kind_chosen = true;
        editor.lines.next = NewLine::Stream;
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "A stream is a channel cut into the ground along the line and laid with water, as the game's streams are: its banks, bed and the water's picture are set once the line is there. Where it meets a road, the road needs a ford.",
        );
    }
    flow.next_label(ui, "the road");
    let chose = super::greyed::unless(ui, road_off, || {
        ui.radio_button_bool("the road", editor.lines.next == NewLine::Road)
    });
    if chose {
        editor.lines.kind_chosen = true;
        editor.lines.next = NewLine::Road;
    }
    if ui.button("Wall line from the picked faces' corners") {
        wall_from_faces(editor);
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Select faces first (the Move tool: a wall's faces, or the ground's). A new wall line is made \
             through their corners at the foot, in order from one end of them to the other; its points are \
             then yours to move, add or take away.",
        );
    }
    let lines = editor.session.lines().len();
    if lines == 0 {
        ui.text_disabled("No lines yet.");
    } else {
        if ui.button(format!(
            "{} in the outliner (F4)",
            super::words::count(lines, "line")
        )) {
            editor
                .outliner
                .show(rc2k_core::stage_edit::outline::GroupId::Lines);
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "The outliner lists every line: a click chooses one and takes the camera to it, the eye hides what it made.",
            );
        }
    }
}

/// Whether a line of poles is what the Lines tool is on: the line being edited is one, or none is
/// and the next click starts one.
pub(super) fn poles_up(editor: &Editor) -> bool {
    match current(editor) {
        Some(line) => matches!(line.spec, Spec::Poles(_)),
        None => editor.lines.next == NewLine::Poles,
    }
}

/// The tool's part of the Item panel when no line is being edited: the tool's own part, and the look
/// of the next wall (chosen before its first click, whatever lines the stage has). With a line the
/// panel shows the line's tabs (`tabs`).
pub(super) fn options(ui: &Ui, editor: &mut Editor) {
    options_head(ui, editor);
    if current(editor).is_some() {
        return;
    }
    if editor.lines.next == NewLine::Walls {
        {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text_disabled("Click the ground to start a wall; choose its look below.");
        }
        super::wall_presets::section(ui, editor, None);
    }
}

/// The kind of line `spec` is, as the tabs have it.
fn tab_kind(spec: &Spec) -> TabKind {
    match spec {
        Spec::Wall(_) => TabKind::Wall,
        Spec::Poles(_) => TabKind::Poles,
        Spec::Road(_) => TabKind::Road,
        Spec::Stream(_) => TabKind::Stream,
    }
}

/// The tabs of the line being edited in the Item panel, pinned under the action row: the chosen
/// points (Point), the section that starts at the chosen point, the line's own settings and the ford
/// at the point for a road; Point, Look, Wall and Along the road for a wall. The tab chosen is kept
/// for the kind of line. `tail` is the rest of the panel (a mod's sections, the stage), drawn at the
/// end of the line's own settings tab. False when no line is being edited (nothing is drawn).
pub(super) fn tabs(ui: &Ui, editor: &mut Editor, tail: &mut dyn FnMut(&Ui, &mut Editor)) -> bool {
    let Some(line) = current(editor).cloned() else {
        editor.lines.tabs.forget_drawn();
        return false;
    };
    let kind = tab_kind(&line.spec);
    let road = kind == TabKind::Road;
    let chosen: Vec<usize> = editor.lines.selected.iter().copied().collect();
    // A tied wall's points follow the road it is tied to: they are not the player's to move.
    let own_points = road || line.tie.is_none();
    let one = match chosen.as_slice() {
        [k] if road => line.points.get(*k),
        _ => None,
    };
    let facts = TabChosen {
        points: !chosen.is_empty() && own_points,
        section: one.is_some_and(|p| p.section.is_some()),
        ford: one.is_some_and(|p| p.ford.is_some()),
    };
    let available = item_tabs::tabs(kind, facts);
    let Some(plan) = editor.lines.tabs.plan(kind, &available) else {
        return false;
    };
    let mut clicked = None;
    let _id = ui.push_id("line tabs");
    if let Some(_bar) = ui.tab_bar("##line_tabs") {
        for &tab in &available {
            let flags = if plan.put_up && tab == plan.shown {
                TabItemFlags::SET_SELECTED
            } else {
                TabItemFlags::NONE
            };
            if let Some(_item) = ui.tab_item_with_flags(tab.label(), None, flags) {
                // The tab that is up is the one the player chose, unless the line put another up.
                if tab != plan.shown && !plan.put_up {
                    clicked = Some(tab);
                }
                ui.child_window("item body")
                    .size([0.0, 0.0])
                    .build(ui, || tab_body(ui, editor, &line, kind, tab, tail));
            }
        }
    }
    if let Some(tab) = clicked {
        editor.lines.tabs.chose(kind, tab);
    }
    true
}

/// The contents of one tab of the line being edited.
fn tab_body(
    ui: &Ui,
    editor: &mut Editor,
    line: &Line,
    kind: TabKind,
    tab: Tab,
    tail: &mut dyn FnMut(&Ui, &mut Editor),
) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    match (tab, line.spec) {
        (Tab::Point, _) => points_options(ui, editor, line),
        (Tab::Section, Spec::Road(road)) => {
            if let [k] = editor.lines.selected.iter().copied().collect::<Vec<_>>()[..] {
                section_options(ui, editor, line, road, k);
            }
        }
        (Tab::Ford, _) => {
            if let [k] = editor.lines.selected.iter().copied().collect::<Vec<_>>()[..] {
                ford_options(ui, editor, line, k);
            }
        }
        (Tab::Look, Spec::Wall(wall)) => wall_look(ui, editor, wall),
        (Tab::Along, _) => {
            // A wall or a row of poles beside a road is most often tied to it: the way to is at the top.
            super::lines_tie_ui::tie_buttons(ui, editor, line);
            super::lines_tie_ui::options(ui, editor, line);
        }
        (Tab::Line | Tab::Wall | Tab::Poles | Tab::Stream, spec) => {
            if ui.collapsing_header("Tool: Lines###tool", TreeNodeFlags::DEFAULT_OPEN) {
                options_head(ui, editor);
            }
            ui.separator();
            match spec {
                Spec::Road(road) => road_options(ui, editor, line, road),
                Spec::Wall(wall) => wall_customised(ui, editor, wall),
                Spec::Poles(poles) => pole_options(ui, editor, poles),
                Spec::Stream(stream) => stream_options(ui, editor, stream),
            }
            if kind != TabKind::Road {
                let hand = editor.session.edited_by_hand(&editor.image, line);
                ui.text(format!(
                    "Faces made: {} ({} edited by hand, flagged red)",
                    line.owned.len(),
                    hand.len()
                ));
            }
            tail(ui, editor);
        }
        // A tab the line's kind does not have is not drawn.
        _ => {}
    }
}

/// The line being edited and its chosen points, for the Item panel's header.
pub(super) fn header_text(editor: &Editor) -> Option<String> {
    let line = current(editor)?;
    let points = line.points.len();
    let chosen: Vec<usize> = editor.lines.selected.iter().copied().collect();
    let chosen = match chosen.as_slice() {
        [] => "no point chosen".to_owned(),
        [only] => format!("point {} of {points}", only + 1),
        many => format!("{} of {points} points chosen", many.len()),
    };
    let built = if line.is_built() {
        ""
    } else {
        " (not applied)"
    };
    Some(format!("{}{built}: {chosen}", line.label()))
}

/// The Lines tool's action row, pinned at the top of the Item panel: Apply and taking the line away,
/// with what is wrong with the line (or that it is not applied) under them.
pub(super) fn actions(ui: &Ui, editor: &mut Editor) {
    let Some(line) = current(editor).cloned() else {
        return;
    };
    let _id = ui.push_id("line actions");
    if ui.button("Apply (Enter)") {
        apply(editor, line.id);
    }
    ui.same_line();
    if ui.button("Take the line away") {
        remove_current(editor);
    }
    super::lines_join_ui::buttons(ui, editor, &line);
    // The status keeps a place of two lines, so that nothing below it moves when it changes; the
    // whole of a longer text is in its hover.
    let (colour, text) = match line.problem() {
        Some(why) => (Some(WARNING), why),
        None if !line.is_built() => (
            Some(WARNING),
            "Not applied: the faces are of older points or settings.".to_owned(),
        ),
        None => (None, "Applied.".to_owned()),
    };
    let height = ui.text_line_height_with_spacing() * STATUS_LINES;
    ui.child_window("##line_status")
        .size([0.0, height])
        .build(ui, || {
            let _wrap = ui.push_text_wrap_pos(0.0);
            match colour {
                Some(colour) => ui.text_colored(colour, &text),
                None => ui.text_disabled(&text),
            }
            if ui.is_window_hovered() {
                super::hint::tip(ui, &text);
            }
        });
}

/// The lines the Item panel's status under Apply has room for.
const STATUS_LINES: f32 = 2.0;

/// Makes road line `id` the stage's main road and every other road line a secondary road (one step).
fn set_main(editor: &mut Editor, id: u32) {
    let mut lines = editor.session.lines().to_vec();
    line_tool::set_main(&mut lines, id);
    set_lines(editor, lines);
}

/// Why the race direction of the line being edited cannot be reversed, if it cannot.
pub(super) fn why_not_reversed(editor: &Editor) -> Option<String> {
    let Some(id) = editor.lines.current else {
        return Some("no line is chosen".to_owned());
    };
    let line = editor.session.lines().iter().find(|l| l.id == id)?;
    line_tool::why_not_reversed(line).or_else(|| editor.details.why_not_reversed())
}

/// Reverses the race direction of the main road being edited (one step): its last point becomes
/// its first.
pub(super) fn reverse_current(editor: &mut Editor) {
    if let Some(why) = why_not_reversed(editor) {
        editor.message = format!("the race direction is not reversed: {why}");
        return;
    }
    let mut refused = None;
    edit(editor, |line, selected| match line_tool::reverse(line) {
        // The numbers of the chosen points are the other way round now.
        Ok(()) => selected.clear(),
        Err(why) => refused = Some(why),
    });
    if let Some(why) = refused {
        editor.refuse(format!("the line is not reversed: {why}"));
    }
}

/// A number of metres typed in place, taken when the field is left; `Some` when it was.
pub(super) fn metres_field(ui: &Ui, label: &str, millimetres: i32) -> Option<i32> {
    let mut typed = f64::from(millimetres) / 1000.0;
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    if let Ok(field) = ui.input_double_config(label).try_display_format("%.3f") {
        field.build(&mut typed);
    }
    ui.is_item_deactivated_after_edit()
        .then(|| line_tool::typed_millimetres(typed))
}

/// The look of a wall line: the quick way, a look chosen by its picture (the settings by hand are in
/// the Wall tab).
fn wall_look(ui: &Ui, editor: &mut Editor, fence: Wall) {
    super::wall_presets::section(ui, editor, Some(fence));
    if fence.texture == 0 {
        ui.text_colored(
            WARNING,
            "This wall has no picture yet. Choose a look above, or pick the wall to copy (Move tool, its faces) and press \
             \"Take the layers from the picked wall\", or press a \
             \"Pick...\" button in the Wall tab and click a texture in the Textures window.",
        );
    }
}

/// The wall line's settings by hand.
fn wall_customised(ui: &Ui, editor: &mut Editor, fence: Wall) {
    ui.text("Kind:");
    let trees = tree_textures(editor);
    for preset in WallPreset::ALL {
        ui.same_line();
        let is = fence.with_preset(preset, &trees).is_ok_and(|w| w == fence);
        if ui.radio_button_bool(format!("{}##preset", preset.label()), is) {
            use_preset(editor, preset);
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                match preset {
                    WallPreset::Fence => "A thin fence: one face seen from both sides, 1.5 m high.",
                    WallPreset::Wall => {
                        "A wall: a solid block 2 m high and 0.4 m thick, centred on the line."
                    }
                    WallPreset::Stands => {
                        "Stands: a tall thick block (3 m high, 4 m thick) standing to the right of the line."
                    }
                    WallPreset::TreeWall => {
                        "A tree wall: layers of the Trees list piled up like the game's tree walls."
                    }
                },
            );
        }
    }
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled("The picture, solid and snap stay when the kind changes.");
    }
    let thick = fence.thickness > 0;
    let sides = if thick { "Sides" } else { "Picture" };
    {
        let _id = ui.push_id("fence sides");
        look_picker(
            ui,
            editor,
            PickTarget::FenceSides,
            sides,
            "none chosen",
            Look {
                texture: fence.texture,
                ..Look::default()
            },
            |editor, look| {
                edit(editor, |l, _| {
                    l.spec = Spec::Wall(Wall {
                        texture: look.texture,
                        ..fence
                    });
                });
            },
        );
    }
    if thick {
        let _id = ui.push_id("fence top");
        look_picker(
            ui,
            editor,
            PickTarget::FenceTop,
            "Top",
            "like the sides",
            Look {
                texture: fence.top_texture,
                ..Look::default()
            },
            |editor, look| {
                edit(editor, |l, _| {
                    l.spec = Spec::Wall(Wall {
                        top_texture: look.texture,
                        ..fence
                    });
                });
            },
        );
        let _off = ui.begin_disabled_with_cond(fence.top_texture == 0);
        if ui.button("Top like the sides") {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(Wall {
                    top_texture: 0,
                    ..fence
                });
            });
        }
    }
    if let Some(mm) = metres_field(ui, "Height (m)##fenceh", fence.height) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall {
                height: clamp_height(mm),
                ..fence
            });
        });
    }
    fence_bands(ui, editor, fence);
    super::wall_presets::pattern_ui(ui, editor, fence);
    if let Some(mm) = metres_field(ui, "Post spacing (m)##fences", fence.spacing) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall {
                spacing: clamp_spacing(mm),
                ..fence
            });
        });
    }
    if let Some(mm) = metres_field(ui, "Thickness (m)##fencet", fence.thickness) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall {
                thickness: clamp_thickness(mm),
                ..fence
            });
        });
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, super::tool_ui::THICKNESS_HELP);
    }
    if thick && let Some(stands) = super::tool_ui::stands_ui(ui, fence.stands, false) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall { stands, ..fence });
        });
    }
    let mut solid = fence.solid;
    if ui.checkbox("Solid: the car meets a wall", &mut solid) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall { solid, ..fence });
        });
    }
    let mut snap = fence.snap;
    if ui.checkbox("Snap to the ground's corners", &mut snap) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall { snap, ..fence });
        });
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Each point goes to the nearest corner of the ground within the reach, and between two \
             points the wall always follows the ground's edges (the way nearest the line you drew, \
             inside the reach each side of it), so that it cuts no face. Shown in blue before \
             Apply; a stretch with no edges near it is ringed in red and Apply refuses it. Off, \
             the wall is a straight line that cuts the ground faces it crosses.",
        );
    }
    if fence.snap
        && let Some(mm) = metres_field(ui, "Reach (m)##fencer", fence.reach)
    {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall {
                reach: clamp_reach(mm),
                ..fence
            });
        });
    }
}

/// The stage's textures of the Trees list, the chosen texture first when it is one: the layers of a
/// tree wall.
fn tree_textures(editor: &Editor) -> Vec<u16> {
    line_tool::trees_first(&editor.texture_table(), editor.chosen_texture)
}

/// The wall being edited is made as `preset` says (one step); a tree wall takes its layers from the
/// stage's textures of the Trees list, the chosen texture first when it is one.
fn use_preset(editor: &mut Editor, preset: WallPreset) {
    let Some(Spec::Wall(wall)) = current(editor).map(|l| l.spec) else {
        return;
    };
    let trees = tree_textures(editor);
    match wall.with_preset(preset, &trees) {
        Ok(now) => {
            edit(editor, |l, _| l.spec = Spec::Wall(now));
            editor.message = format!("the wall is made as {}", preset.label().to_lowercase());
        }
        Err(why) => editor.refuse(format!("not changed: {}", why.0)),
    }
}

/// The wall of the faces picked (the first one that is an upright wall), made into the settings a
/// wall line is given: its height, picture and layers, as a thin wall. `base` keeps the rest.
fn wall_taken_from(editor: &Editor, faces: &[u32], base: Wall) -> Option<Wall> {
    use rc2k_core::stage_edit::build::bands_of_wall;
    let found = faces
        .iter()
        .find_map(|&f| bands_of_wall(&editor.image, &editor.users, f).ok())?;
    Some(line_tool::wall_taken_from(&found, base))
}

/// The faces picked that are drawn and not taken away.
pub(super) fn picked_faces(editor: &Editor) -> Vec<u32> {
    line_tool::standing_faces(
        &editor.image,
        &editor.session,
        editor.selected.iter().copied(),
    )
}

/// The settings of a new wall line: the look of the wall whose faces are picked when there is one
/// (said in the second part), else the chosen picture or the new faces' picture.
fn new_wall(editor: &Editor) -> (Wall, Option<String>) {
    let plain = Wall {
        texture: editor.chosen_texture.unwrap_or(editor.new_look.texture),
        ..Wall::default()
    };
    match wall_taken_from(editor, &picked_faces(editor), plain) {
        Some(taken) => (taken, Some("it has the look of the picked wall".to_owned())),
        None => match super::wall_presets::remembered_on(editor, plain) {
            Some((laid, said)) => (laid, Some(said)),
            None => (plain, None),
        },
    }
}

/// A new wall line through the corners, at the foot, of the faces selected: in order along a
/// wall's foot, or through the lowest corner of each place of other faces.
pub(super) fn wall_from_faces(editor: &mut Editor) {
    let faces = picked_faces(editor);
    if faces.is_empty() {
        editor.refuse("no line made: select faces first (a wall's faces, or the ground's)");
        return;
    }
    // In order along a wall's foot, or through the lowest corner of each place of other faces.
    let run = rc2k_core::stage_edit::build::wall_foot_line(&editor.image, &faces)
        .unwrap_or_else(|| line_tool::feet_run(&editor.image, &faces, |n| editor.shown(n)));
    let id = line_tool::next_id(editor.session.lines());
    let (wall, took) = new_wall(editor);
    let line = match line_tool::line_through(id, wall, &run) {
        Ok(line) => line,
        Err(why) => {
            editor.refuse(why);
            return;
        }
    };
    let message = line_tool::line_through_message(&line, faces.len(), took.as_deref());
    let mut lines = editor.session.lines().to_vec();
    lines.push(line);
    editor.lines.current = Some(id);
    editor.lines.selected.clear();
    set_lines(editor, lines);
    editor.refusal = None;
    editor.message = message;
}

fn pole_options(ui: &Ui, editor: &mut Editor, poles: Poles) {
    editor.objects.catalogue.step();
    if let Some(progress) = editor.objects.catalogue.progress() {
        ui.text(progress);
    }
    ui.text(match editor.objects.catalogue.entry(poles.kind) {
        Some(entry) => format!("Object: {}", entry.name()),
        None if poles.kind == 0 => "Object: none chosen".to_owned(),
        None => format!("Object: {}", poles.kind),
    });
    if let Some(kind) = editor.objects.kind.filter(|&k| k != poles.kind)
        && ui.button(format!("Use object {kind} (chosen in the Objects window)"))
    {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles { kind, ..poles });
        });
    }
    if let Some(mm) = metres_field(ui, "Spacing (m)##polesp", poles.spacing) {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles {
                spacing: clamp_spacing(mm),
                ..poles
            });
        });
    }
    if let Some(mm) = metres_field(ui, "Offset to the left (m)##poleso", poles.offset) {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles {
                offset: clamp_offset(mm),
                ..poles
            });
        });
    }
    let mut turn = poles.turn;
    ui.set_next_item_width(ui.current_font_size() * 8.0);
    if ui.slider("Turn (degrees)##polest", -180, 180, &mut turn) {
        edit(editor, |l, _| l.spec = Spec::Poles(Poles { turn, ..poles }));
    }
    let mut across = poles.across;
    if ui.checkbox("Faces across the line", &mut across) {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles { across, ..poles });
        });
    }
    ui.separator();
    super::objects_ui::item_part(ui, editor);
}

/// The settings of a new stream line: the water's picture starts from one of the stage's own water
/// textures, if it has one.
fn new_stream(editor: &Editor) -> Stream {
    Stream {
        water: Look {
            kind: 4,
            texture: super::browser::water_texture(editor).unwrap_or(0),
            ..Look::default()
        },
        ..Stream::default()
    }
}

/// The settings of a stream line: the widths, the water's depth below the ground and the pictures.
fn stream_options(ui: &Ui, editor: &mut Editor, stream: Stream) {
    super::hint::note(
        ui,
        "A channel is cut along the line and laid with water.",
        "The channel is cut into the ground along the line and laid as the game's streams are: the water is flat at its level with a water picture over it, the bed below is wet for the wheels (splash, sound, slowing), and the banks rise from the water's edge to the ground. The water lies under the lowest ground beside it by the sink and follows the ground along the line; the channel closes to the ground at both ends. Where the line comes near a road, the road needs a ford there (the stream stops short of the ford's banks); a road with none refuses the stream, naming the place.",
    );
    let set = |editor: &mut Editor, change: &dyn Fn(&mut Stream)| {
        edit(editor, |l, _| {
            if let Spec::Stream(mut s) = l.spec {
                change(&mut s);
                l.spec = Spec::Stream(s);
            }
        });
    };
    let clamp =
        |mm: i32, range: &std::ops::RangeInclusive<i32>| mm.clamp(*range.start(), *range.end());
    if let Some(mm) = metres_field(ui, "Water width (m)##streamwidth", stream.width) {
        set(editor, &|s| s.width = clamp(mm, &stream_rules::WIDTHS));
    }
    if let Some(mm) = metres_field(ui, "Depth of the bed (m)##streamdepth", stream.depth) {
        set(editor, &|s| s.depth = clamp(mm, &stream_rules::DEPTHS));
    }
    if let Some(mm) = metres_field(ui, "Bank each side (m)##streambank", stream.bank) {
        set(editor, &|s| s.bank = clamp(mm, &stream_rules::BANKS));
    }
    if let Some(mm) = metres_field(ui, "Water below the ground (m)##streamsink", stream.sink) {
        set(editor, &|s| s.sink = clamp(mm, &stream_rules::SINKS));
    }
    {
        let _id = ui.push_id("stream water");
        look_picker(
            ui,
            editor,
            PickTarget::StreamWater,
            "Water",
            "none chosen",
            stream.water,
            |editor, look| set(editor, &|s| s.water = look),
        );
    }
    {
        let _id = ui.push_id("stream bed");
        look_picker(
            ui,
            editor,
            PickTarget::StreamBed,
            "Bed and banks",
            "the ground's own",
            stream.bed,
            |editor, look| set(editor, &|s| s.bed = look),
        );
        if stream.bed.texture != 0 && ui.button("Use the ground's own picture") {
            set(editor, &|s| s.bed = Look::default());
        }
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(format!(
        "Width {} to {} m, depth {} to {} m, bank {} to {} m, sink {} to {} m.",
        f64::from(*stream_rules::WIDTHS.start()) / 1000.0,
        f64::from(*stream_rules::WIDTHS.end()) / 1000.0,
        f64::from(*stream_rules::DEPTHS.start()) / 1000.0,
        f64::from(*stream_rules::DEPTHS.end()) / 1000.0,
        f64::from(*stream_rules::BANKS.start()) / 1000.0,
        f64::from(*stream_rules::BANKS.end()) / 1000.0,
        f64::from(*stream_rules::SINKS.start()) / 1000.0,
        f64::from(*stream_rules::SINKS.end()) / 1000.0,
    ));
}

/// The settings of the road line: the three looks, the widths and the spacing of the splits.
fn road_options(ui: &Ui, editor: &mut Editor, line: &Line, road: Road) {
    if road.main {
        {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text("Main road: the stage's route, timed places, cameras and map are its.");
        }
        let why = super::commands::why_not(editor, Cmd::ReverseLine);
        let off = ui.begin_disabled_with_cond(why.is_some());
        if ui.button("Reverse the race direction##roadreverse") {
            super::commands::run(editor, Cmd::ReverseLine);
        }
        drop(off);
        if ui.is_item_hovered() {
            match &why {
                Some(why) => super::hint::tip(ui, format!("Not now: {why}")),
                None => super::hint::tip(
                    ui,
                    "Turns the main road round: its last point becomes its first, so the start and the finish swap. The splits, checkpoints, cameras and route follow when the road is applied again; sections swap their sides and mirror their picture turns, and the kerb radii, fords, heights and gaps go with their points.",
                ),
            }
        }
    } else {
        {
            let _wrap = ui.push_text_wrap_pos(0.0);
            super::hint::note(
                ui,
                "A secondary road: no route; it makes junctions where it meets a road.",
                "A secondary road: laid beside the main road with no route. Where it meets the main road (or another \
                 secondary road, or crosses it) a junction is made: the road faces are joined with no step or seam, \
                 and kerbs come down to nothing there. A secondary road ends on another by having its last point on \
                 that road. Junctions need an angle of 40 degrees or more and a level road close to the stage's flat ground.",
            );
        }
        if ui.button("Make this the main road##roadmain") {
            set_main(editor, line.id);
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "The stage has one main road (its route, timed places, cameras, map and the computer drivers' line); the road that is now the main one becomes secondary.",
            );
        }
    }
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "Apply makes the whole stage again around the road line.",
            "The road line is the middle of the stage's road. Apply makes the whole stage again from it, keeping what was done by hand and \
             undoable with Ctrl+Z: the road, its verges and the flat ground beside them, the route (a run-up before the first \
             point, the start line there, splits, the finish line at the last point, a run-out), the \
             replay cameras and the route's map. Bends need a radius of at least the road's half width \
             plus the verge (and a little more); two parts of the road need room for both.",
        );
    }
    ui.checkbox(
        "Preview before Apply##roadpreview",
        &mut editor.lines.preview.on,
    );
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "A see-through shaded picture of the road, its kerbs and sidewalks, the verges and the ground beside them, as Apply would make them; it follows the line when a point is let go.",
        );
    }
    if editor.lines.preview.on
        && !line.is_built()
        && let Some(why) = editor.lines.preview.problem()
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            WARNING,
            format!("The preview shows the last road that could be made; the road as it is now cannot: {why}"),
        );
        super::problem_spot::button(ui, editor, "problem_road");
    }
    if editor.lines.preview.on
        && let Some(progress) = editor.lines.jobs.preview_progress()
    {
        ui.text(format!(
            "The preview is being built: {:.0}% (it goes on while you work)",
            progress * 100.0
        ));
    }
    if editor.apply_history.dropped() > 0 {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            WARNING,
            format!(
                "Undo history: {} Apply(s) can be taken back; {} older stage(s) were let go to keep it within {} MB.",
                editor.apply_history.undoable(),
                editor.apply_history.dropped(),
                editor.apply_history.budget() >> 20
            ),
        );
    }
    if editor.carry_count > 0 {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            WARNING,
            format!(
                "{} piece(s) of hand work the last Apply could not place in the new stage ({} kept where they were)",
                editor.carry_count,
                editor.carry_stuck.len()
            ),
        );
        if ui.collapsing_header("The hand work not placed", TreeNodeFlags::empty()) {
            for note in &editor.carry_notes {
                ui.text_colored(WARNING, format!("- {note}"));
            }
        }
        if ui.button("Forget these") {
            forget_carried(editor);
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Takes out of the stage the hand work kept where it was, and clears this list (one step: Ctrl+Z puts the faces back)",
            );
        }
    }
    if !editor.build_notes.is_empty() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            WARNING,
            format!(
                "Warning: {} note(s) about junctions (one laid by claims, not as a curved hub, may look wrong at its corner; the stage still saves):",
                editor.build_notes.len()
            ),
        );
        for note in &editor.build_notes {
            ui.text_colored(WARNING, format!("- {note}"));
        }
    }
    let metres = line.path_length();
    if line.points.len() >= 2 {
        if road.main {
            ui.text(format!(
                "Between the start and the finish: {metres:.0} m, about {} checkpoints",
                (metres / 8.0).round()
            ));
        } else {
            ui.text(format!("Length: {metres:.0} m"));
        }
    }
    if world_mapped(editor, road.road.texture) {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "The road's picture is laid from the world: Apply gives it a texture of its own.",
            "The road's picture is laid from the world's x and z, so it would turn with the road's \
             direction: Apply gives the road a texture of its own with the same picture, laid along \
             the road.",
        );
    }
    if ui.button("Take the looks from the stage as it is now")
        && let Some((r, v, g)) = new_stage::looks_of_three(&editor.image)
    {
        // The stage's own picture over the verge and its fade come with the verge's look.
        let over = new_stage::verge_over_of(&editor.image, v);
        edit(editor, |l, _| {
            let verge = Look {
                second_texture: over.map_or(0, |(texture, _)| texture),
                ..v
            };
            l.spec = Spec::Road(Road {
                road: r,
                verge,
                ground: g,
                fades: Fades {
                    verge: over.map_or(road.fades.verge, |(_, fade)| fade),
                    ..road.fades
                },
                ..road
            });
        });
    }
    road_bands(ui, editor, road);
    for (label, mm, id) in [
        ("Road half width (m)##roadh", road.half_width, 0),
        ("Verge width (m)##roadv", road.verge_width, 1),
        ("Splits every (m)##roads", road.split_every, 2),
    ] {
        // A secondary road has no route, so no splits.
        if id == 2 && !road.main {
            continue;
        }
        if let Some(mm) = metres_field(ui, label, mm) {
            edit(editor, |l, _| {
                let mut now = road;
                match id {
                    0 => now.half_width = mm,
                    1 => now.verge_width = mm,
                    _ => now.split_every = mm,
                }
                l.spec = Spec::Road(now);
            });
        }
    }
    // The posts at the start line, the splits and the finish line are the main road's.
    if road.main {
        let mut gates = road.gates;
        if ui.checkbox(
            "Gates: posts at the start, splits and finish##roadgates",
            &mut gates,
        ) {
            edit(editor, |l, _| l.spec = Spec::Road(Road { gates, ..road }));
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Apply stands the game's own posts each side of the road at the start line, at every split and at the finish line, as its stages have them. They are the road line's: Apply puts them again where the timed places are; one you move or take away stays as you left it.",
            );
        }
    }
}

/// The looks of a road line by band: under each band's header its texture, its picture over with the
/// fade, and the turn of its picture, in one table of labels and widgets.
fn road_bands(ui: &Ui, editor: &mut Editor, road: Road) {
    use super::lines_over_ui::{band, texture_row, turn_row};
    use rc2k_core::stage_edit::road_looks::Strip;
    let _id = ui.push_id("line bands");
    type SetLook = fn(Road, Look) -> Road;
    type SetOver = fn(Road, Look, Fade) -> Road;
    struct Band {
        title: &'static str,
        pick: PickTarget,
        over: PickTarget,
        look: Look,
        fade: Fade,
        turn: Option<Strip>,
        set: SetLook,
        set_over: SetOver,
    }
    let bands = [
        Band {
            title: "Road",
            pick: PickTarget::LineRoad,
            over: PickTarget::LineRoadOver,
            look: road.road,
            fade: road.fades.road,
            turn: None,
            set: |r, look| Road { road: look, ..r },
            set_over: |r, look, fade| Road {
                road: look,
                fades: Fades {
                    road: fade,
                    ..r.fades
                },
                ..r
            },
        },
        Band {
            title: "Verge",
            pick: PickTarget::LineVerge,
            over: PickTarget::LineVergeOver,
            look: road.verge,
            fade: road.fades.verge,
            turn: Some(Strip::Verge),
            set: |r, look| Road { verge: look, ..r },
            set_over: |r, look, fade| Road {
                verge: look,
                fades: Fades {
                    verge: fade,
                    ..r.fades
                },
                ..r
            },
        },
        Band {
            title: "Ground",
            pick: PickTarget::LineGround,
            over: PickTarget::LineGroundOver,
            look: road.ground,
            fade: road.fades.ground,
            turn: Some(Strip::Ground),
            set: |r, look| Road { ground: look, ..r },
            set_over: |r, look, fade| Road {
                ground: look,
                fades: Fades {
                    ground: fade,
                    ..r.fades
                },
                ..r
            },
        },
    ];
    let turn = |ui: &Ui, editor: &mut Editor, label: &str, strip: Strip| {
        if let Some(turn) = turn_row(ui, label, strip, road.turns.of(strip), "roadturn") {
            edit(editor, |l, _| {
                l.spec = Spec::Road(Road {
                    turns: road.turns.with(strip, turn),
                    ..road
                });
            });
        }
    };
    for (n, b) in bands.iter().enumerate() {
        // The sidewalk's pictures are the sections' (the line's turns for them are what a section
        // starts with): its band sits between the verge and the ground.
        if n == 2
            && let Some(_table) = band(ui, "line", "Sidewalk")
        {
            turn(ui, editor, "Top turn", Strip::Sidewalk);
            turn(ui, editor, "Kerb turn", Strip::Kerb);
        }
        let Some(_table) = band(ui, "line", b.title) else {
            continue;
        };
        texture_row(
            ui,
            editor,
            b.pick,
            "Texture",
            b.look,
            |editor, look| edit(editor, |l, _| l.spec = Spec::Road((b.set)(road, look))),
            || false,
        );
        if let Some((look, fade)) =
            super::lines_over_ui::over_rows(ui, editor, b.over, b.title, b.look, b.fade)
        {
            edit(editor, |l, _| {
                l.spec = Spec::Road((b.set_over)(road, look, fade));
            });
        }
        if let Some(strip) = b.turn {
            turn(ui, editor, "Picture turn", strip);
        }
    }
}

/// What a section's panel changes in the section: the editor and the change to make.
type SetSection<'a> = &'a dyn Fn(&mut Editor, &dyn Fn(&mut RoadSection));

/// The looks of a section by band (the sidewalk's is `sidewalk_band`): under each band's header its
/// texture, its picture over with the fade, and the turn of its picture.
fn section_bands(
    ui: &Ui,
    editor: &mut Editor,
    section: &RoadSection,
    ground_over: bool,
    set: SetSection,
) {
    use super::lines_over_ui::{band, fade_rows, over_rows, texture_row, turn_row};
    use rc2k_core::stage_edit::road_looks::Strip;
    let _id = ui.push_id("section bands");
    if let Some(_table) = band(ui, "section", "Road") {
        texture_row(
            ui,
            editor,
            PickTarget::SectionRoad,
            "Texture",
            section.road,
            |editor, look| set(editor, &|s| s.road = look),
            || false,
        );
        if let Some((look, fade)) = over_rows(
            ui,
            editor,
            PickTarget::SectionRoadOver,
            "Road",
            section.road,
            section.fades.road,
        ) {
            set(editor, &|s| (s.road, s.fades.road) = (look, fade));
        }
    }
    let turn = |ui: &Ui, editor: &mut Editor, strip: Strip| {
        if let Some(turn) = turn_row(
            ui,
            "Picture turn",
            strip,
            section.turns.of(strip),
            "secturn",
        ) {
            set(editor, &|s| s.turns = s.turns.with(strip, turn));
        }
    };
    if let Some(_table) = band(ui, "section", "Verge") {
        texture_row(
            ui,
            editor,
            PickTarget::SectionVerge,
            "Texture",
            section.verge,
            |editor, look| set(editor, &|s| s.verge = look),
            || false,
        );
        if let Some((look, fade)) = over_rows(
            ui,
            editor,
            PickTarget::SectionVergeOver,
            "Verge",
            section.verge,
            section.fades.verge,
        ) {
            set(editor, &|s| (s.verge, s.fades.verge) = (look, fade));
        }
        turn(ui, editor, Strip::Verge);
    }
    // The section sets no ground picture (the line's is the ground's): its fade and turn are here.
    if let Some(_table) = band(ui, "section", "Ground") {
        // The fade is of the picture over the ground, which the line's ground look has or has not.
        if ground_over && let Some(fade) = fade_rows(ui, "Ground", section.fades.ground) {
            set(editor, &|s| s.fades.ground = fade);
        }
        turn(ui, editor, Strip::Ground);
    }
}

/// The sidewalk band of a section that has sidewalks: the box that lets the two sides differ, then
/// the rows of one sidewalk (of both sides) or of each side's own.
fn sidewalk_band(ui: &Ui, editor: &mut Editor, section: &RoadSection, set: SetSection) {
    use super::lines_over_ui::{band, row};
    let _id = ui.push_id("section sidewalk band");
    let Some(_table) = band(ui, "section", "Sidewalk") else {
        return;
    };
    row(ui, "Sides differ", || {
        let mut differ = section.sides_differ();
        if ui.checkbox("##differ", &mut differ) {
            set(editor, &|s| s.set_sides_differ(differ));
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Off: both sides have the one sidewalk. On: the right and the left side each have their own picture, fade, turns, kerb, width (the left starts as a copy of the right).",
            );
        }
    });
    if section.sides_differ() {
        for (side, title) in [(0, "Right side"), (1, "Left side")] {
            super::lines_over_ui::sub_row(ui, title);
            walk_rows(ui, editor, section, side, set);
        }
    } else {
        walk_rows(ui, editor, section, 0, set);
    }
}

/// The rows of the sidewalk of `side` of a section (0 the right; both sides' when they are alike):
/// the kerb's height and the width, the top's picture with its picture over, fade and turn, the
/// kerb's picture and turn, and the kerb's angle.
fn walk_rows(ui: &Ui, editor: &mut Editor, section: &RoadSection, side: usize, set: SetSection) {
    use super::lines_over_ui::{kerb_angle_row, over_rows, row, texture_row, turn_row};
    use rc2k_core::stage_edit::road_looks::Strip;
    let walk = section.walk(side);
    let _id = ui.push_id(side as i32);
    // The sides' own targets for the left's pictures.
    let (top, over, kerb) = if side == 1 {
        (
            PickTarget::SectionSidewalkLeft,
            PickTarget::SectionSidewalkOverLeft,
            PickTarget::SectionKerbLeft,
        )
    } else {
        (
            PickTarget::SectionSidewalk,
            PickTarget::SectionSidewalkOver,
            PickTarget::SectionKerb,
        )
    };
    let change = |editor: &mut Editor, f: &dyn Fn(&mut SideWalk)| {
        set(editor, &|s| {
            let mut w = s.walk(side);
            f(&mut w);
            s.set_walk(side, w);
        });
    };
    for (label, value, id) in [
        ("Kerb height (m)", walk.kerb, 0),
        ("Width (m)", walk.width, 1),
    ] {
        row(ui, label, || {
            if let Some(mm) = metres_field(ui, &format!("##sidewalk{id}"), value) {
                change(editor, &|w| {
                    if id == 0 {
                        w.kerb = mm;
                    } else {
                        w.width = mm;
                    }
                });
            }
        });
    }
    texture_row(
        ui,
        editor,
        top,
        "Top texture",
        walk.look,
        |editor, look| change(editor, &|w| w.look = look),
        || false,
    );
    if let Some((look, fade)) = over_rows(ui, editor, over, "Sidewalk", walk.look, walk.fade) {
        change(editor, &|w| (w.look, w.fade) = (look, fade));
    }
    if let Some(turn) = turn_row(ui, "Top turn", Strip::Sidewalk, walk.turn, "secturn") {
        change(editor, &|w| w.turn = turn);
    }
    if texture_row(
        ui,
        editor,
        kerb,
        "Kerb texture",
        walk.kerb_look.unwrap_or(Look {
            texture: 0,
            ..walk.look
        }),
        |editor, look| change(editor, &|w| w.kerb_look = Some(look)),
        || {
            walk.kerb_look.is_some() && {
                ui.same_line();
                ui.button("As the top")
            }
        },
    ) {
        change(editor, &|w| w.kerb_look = None);
    }
    if let Some(turn) = turn_row(ui, "Kerb turn", Strip::Kerb, walk.kerb_turn, "secturn") {
        change(editor, &|w| w.kerb_turn = turn);
    }
    if let Some(angle) = kerb_angle_row(ui, walk.kerb_angle) {
        change(editor, &|w| w.kerb_angle = angle);
    }
}

/// The "Pick..." button of the place `name`: it arms the texture browser (the next texture clicked
/// there is given to the place) and is lit while it waits. True when it was pressed.
fn pick_button(ui: &Ui, editor: &Editor, target: PickTarget, label: &str) -> bool {
    let waiting = editor.texture_pick.armed() == Some(target);
    let _lit = waiting.then(|| ui.push_style_color(StyleColor::Button, PICKING));
    let pressed = ui.button(if waiting { "Picking... (Esc)" } else { label });
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Then click a texture in the Textures window: it goes here (Escape gives up).",
        );
    }
    pressed
}

/// A look's picture, its texture number and the button that picks its texture in the browser. `none`
/// says what texture 0 is.
pub(super) fn look_picker(
    ui: &Ui,
    editor: &mut Editor,
    target: PickTarget,
    name: &str,
    none: &str,
    look: rc2k_core::stage_edit::look::Look,
    mut set: impl FnMut(&mut Editor, rc2k_core::stage_edit::look::Look),
) {
    look_thumb(ui, editor, look.texture);
    ui.same_line();
    ui.group(|| {
        ui.text(if look.texture == 0 {
            format!("{name}: {none}")
        } else {
            format!("{name}: texture {}", look.texture)
        });
        if pick_button(ui, editor, target, "Pick...") {
            editor.texture_pick.toggle(target);
            editor.panels.browser = true;
            // The water pictures come from the water list.
            if matches!(target, PickTarget::FordWater | PickTarget::StreamWater) {
                editor.browser.show_water();
            }
        }
    });
    take_picked(editor, target, look, &mut set);
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    texture_number(ui, editor, "Texture number##look", look, &mut set);
}

/// A look's picture, the button that picks its texture in the browser (with `extra` beside it) and
/// its texture number, as the cell of a band's row: no name of its own, the row has it. True when
/// the button `extra` draws was pressed.
pub(super) fn look_cell(
    ui: &Ui,
    editor: &mut Editor,
    target: PickTarget,
    look: rc2k_core::stage_edit::look::Look,
    mut set: impl FnMut(&mut Editor, rc2k_core::stage_edit::look::Look),
    extra: impl FnOnce() -> bool,
) -> bool {
    look_thumb(ui, editor, look.texture);
    ui.same_line();
    let mut pressed = false;
    ui.group(|| {
        if pick_button(ui, editor, target, "Pick...") {
            editor.texture_pick.toggle(target);
            editor.panels.browser = true;
        }
        pressed = extra();
        ui.set_next_item_width(ui.current_font_size() * 6.0);
        texture_number(ui, editor, "##look", look, &mut set);
    });
    take_picked(editor, target, look, &mut set);
    pressed
}

/// The picture of texture `texture` as a small square (an empty one when it has none to show).
fn look_thumb(ui: &Ui, editor: &Editor, texture: u16) {
    let table = editor.texture_table();
    let side = ui.current_font_size() * 2.5;
    match super::browser::id_of_texture(editor, &table, texture)
        .as_ref()
        .map(super::thumbs::look)
    {
        Some(super::thumbs::Look::Ready {
            page,
            top_left,
            bottom_right,
        }) => ui
            .image_config(page, [side, side])
            .uv0(top_left)
            .uv1(bottom_right)
            .build(),
        _ => ui.dummy([side, side]),
    }
}

/// Gives `set` the texture clicked in the browser for the armed place `target`, if one was.
fn take_picked(
    editor: &mut Editor,
    target: PickTarget,
    look: rc2k_core::stage_edit::look::Look,
    set: &mut impl FnMut(&mut Editor, rc2k_core::stage_edit::look::Look),
) {
    if let Some(texture) = editor.texture_pick.take(target) {
        set(
            editor,
            rc2k_core::stage_edit::look::Look { texture, ..look },
        );
    }
}

/// The field of a look's texture number: the number typed is given to `set` when the field is left,
/// if the stage's list has that texture.
fn texture_number(
    ui: &Ui,
    editor: &mut Editor,
    label: &str,
    look: rc2k_core::stage_edit::look::Look,
    set: &mut impl FnMut(&mut Editor, rc2k_core::stage_edit::look::Look),
) {
    let mut number = i32::from(look.texture);
    ui.input_int(label, &mut number);
    if ui.is_item_deactivated_after_edit() {
        let table = editor.texture_table();
        match line_tool::listed_texture(&table, number) {
            Some(texture) => set(
                editor,
                rc2k_core::stage_edit::look::Look { texture, ..look },
            ),
            None => editor.refuse(format!(
                "not changed: the stage's list has no texture {number}"
            )),
        }
    }
}

fn points_options(ui: &Ui, editor: &mut Editor, line: &Line) {
    let chosen: Vec<usize> = editor.lines.selected.iter().copied().collect();
    if chosen.is_empty() {
        ui.text_disabled("No point chosen.");
        return;
    }
    let first = line.points.get(chosen[0]).copied();
    ui.text(format!(
        "{} chosen{}",
        super::words::count(chosen.len(), "point"),
        first
            .filter(|_| chosen.len() == 1)
            .map(|p| format!(": {}", units_text(world(&ground_of_ref(editor), &p, 0.0))))
            .unwrap_or_default()
    ));
    let road = matches!(line.spec, Spec::Road(_));
    // A road line always curves smoothly: Corners and Curves apply to the other kinds of line.
    if !road {
        if ui.button("Corners") {
            edit(editor, |l, s| line_tool::set_smooth(l, s, false));
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Make the chosen points corners: the line runs straight into and out of each. A wall that snaps to the ground's corners always runs straight along ground edges.",
            );
        }
        ui.same_line();
        if ui.button("Curves") {
            edit(editor, |l, s| line_tool::set_smooth(l, s, true));
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Make the chosen points curves: the line bends smoothly through each (a wall that snaps to the ground's corners keeps to the ground's edges instead).",
            );
        }
        ui.same_line();
    }
    if let Spec::Road(settings) = line.spec {
        bend_radius_options(ui, editor, line, &settings, &chosen);
        junction_corner_options(ui, editor, line, &chosen);
        if settings.main {
            split_option(ui, editor, line, &chosen);
        }
        if chosen.len() == 1 && ui.button("Point box (F2)##openbox") {
            super::commands::run(editor, Cmd::PointBox);
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Opens the little box beside the point in the view with its height, bend radius, kerb radius and road width. Folded, it lets clicks through to the road.",
            );
        }
        super::point_box::junction_row(ui, editor);
    }
    if matches!(line.spec, Spec::Stream(_)) {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled("The water follows the ground: a stream's points have no height.");
        return;
    }
    let none_fixed = chosen
        .iter()
        .all(|&k| line.points.get(k).is_none_or(|p| p.height.is_none()));
    let release = super::greyed::unless(
        ui,
        none_fixed.then_some("no chosen point has a height fixed"),
        || {
            ui.button(if road {
                "Clear height"
            } else {
                "Follow the ground"
            })
        },
    );
    if !none_fixed && ui.is_item_hovered() {
        super::hint::tip(
            ui,
            if road {
                "Let the chosen points' heights go: the road's height is worked out again."
            } else {
                "Let the chosen points' fixed heights go: they stand on the ground again (the wall's foot follows the ground's height there)."
            },
        );
    }
    if release {
        edit(editor, |l, s| line_tool::set_height(l, s, None));
    }
    let mut typed = if let Some(h) = first.and_then(|p| p.height) {
        f64::from(h) / 1000.0
    } else {
        editor.lines.height
    };
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    if let Ok(field) = ui
        .input_double_config("Fixed height (m)##pointh")
        .try_display_format("%.3f")
    {
        field.build(&mut typed);
    }
    editor.lines.height = typed;
    if ui.is_item_deactivated_after_edit() {
        let mm = line_tool::typed_millimetres(typed);
        edit(editor, |l, s| line_tool::set_height(l, s, Some(mm)));
    }
    if ui.is_mouse_clicked(MouseButton::Right) && ui.is_item_hovered() {
        editor.lines.height = 0.0;
    }
    if road {
        bump_options(ui, editor, line, &chosen);
        super::height_strip::strip(ui, editor, line);
    }
    if let (Spec::Road(settings), [k]) = (line.spec, chosen.as_slice()) {
        side_road_options(ui, editor, line, settings, *k);
        // A section or a ford that is there has its own tab; here is where one is made.
        if line.points.get(*k).is_some_and(|p| p.section.is_none()) {
            start_section(ui, editor, line, settings, *k);
        }
        if line.points.get(*k).is_some_and(|p| p.ford.is_none()) {
            make_ford(ui, editor, *k);
        }
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    if road {
        super::hint::note(
            ui,
            "Alt+drag or Ctrl+drag a chosen point raises or lowers it.",
            "Alt+drag or Ctrl+drag a chosen point raises or lowers it (a drag over the ground moves it \
             along). A point with a height fixes the road's height there (metres, the stage's flat \
             ground is 10); the road climbs smoothly between them, no steeper than 20%, and is level \
             at each. The first and last point are at the flat ground unless fixed; a point with no \
             height follows the ones around it.",
        );
    } else {
        ui.text_disabled("Alt+drag or Ctrl+drag a chosen point raises or lowers it.");
    }
}

/// The bend radius of the chosen points of a road line: a point with a radius is rounded by an arc of
/// that radius that touches both straight legs; 0 is none.
fn bend_radius_options(ui: &Ui, editor: &mut Editor, line: &Line, road: &Road, chosen: &[usize]) {
    let first = chosen.first().and_then(|&k| line.points.get(k)).copied();
    let least = road_line::least_radius(road);
    let radius = first
        .and_then(|p| p.radius)
        .map_or(0.0, |r| f64::from(r) / 1000.0);
    ui.new_line();
    // Between none and the least the radius rests at the least: a smaller radius is refused.
    let rest = |m: f64| f64::from(line_tool::slider_rest(m as f32, least as f32));
    ui.set_next_item_width(ui.current_font_size() * 14.0);
    let scale = Scale::Slider {
        low: 0.0,
        high: SLIDER_MOST_RADIUS,
    };
    let field = Field::new(
        "Bend radius (0 none)##pointradius",
        scale,
        Format::metres(1),
    )
    .tip("The radius of the arc that rounds the corner at the point (0 is none).")
    .rest(&rest);
    if let Some(metres) = field.finished(ui, radius) {
        let mm = line_tool::typed_radius(metres);
        edit(editor, |l, s| line_tool::set_radius(l, s, mm));
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        format!(
            "A bend radius rounds the corner at the point (0 is none; the least is {least:.1} m)."
        ),
        format!(
            "To make a corner give the point a bend radius: the road runs straight to the bend and \
         round an arc of that radius, then straight on (0 is none; the slider goes to \
         {SLIDER_MOST_RADIUS:.0} m, a typed number further). The least radius is {least:.1} m for this \
         road (its half width and {:.0} m): inside a tighter bend than the verge and the ground \
         fit the verge and the ground end where the ground of the two legs meets. The straight legs \
         each side of the point need room for the arc.",
            road_line::CORNER_EDGE
        ),
    );
}

/// The square junction corner of the chosen points of a road line: the road runs straight to the
/// point and meets there at a square corner (a T when a side road starts there); the kerb radius
/// rounds the corner's inside. On a side road's first point the radius rounds the corners at its
/// mouth.
fn junction_corner_options(ui: &Ui, editor: &mut Editor, line: &Line, chosen: &[usize]) {
    if let ([k], Spec::Road(road)) = (chosen, line.spec)
        && !road.main
        && (*k == 0 || *k + 1 == line.points.len())
    {
        end_kerb_option(ui, editor, line, road, *k);
        return;
    }
    let first = chosen.first().and_then(|&k| line.points.get(k)).copied();
    let mut on = first.is_some_and(|p| p.corner.is_some());
    let mut kerb = first
        .and_then(|p| p.corner)
        .map_or(0.0, |r| f64::from(r) / 1000.0);
    ui.new_line();
    let mut changed = false;
    if ui.checkbox("Square junction corner##pointcorner", &mut on) {
        changed = true;
    }
    if on {
        ui.same_line();
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        if let Ok(field) = ui
            .input_double_config("Kerb radius (m, 0 none)##pointcornerkerb")
            .try_display_format("%.1f")
        {
            field.build(&mut kerb);
        }
        changed |= ui.is_item_deactivated_after_edit();
    }
    if changed {
        let mm = line_tool::typed_kerb(kerb);
        edit(editor, |l, s| line_tool::set_corner(l, s, on, mm));
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        "Square corner: laid as a T; the kerb radius rounds its inside.",
        "A square junction corner is laid as a T, not a curve: the road runs straight to the point \
         (for as far as the corner reaches, which is about the road's half width, its verge, the \
         kerb radius and a few metres; the drawn curve is made straight there and blended into \
         the rest, and a point nearer than that is refused with how far to move it) \
         and meets there with a square outer corner (the route alone takes a small arc, so cars \
         can drive it). The bend radius rule does not apply at such a point. The kerb radius rounds \
         the corner's inside (0 for none); on the first point of a side road it rounds the corners \
         at the side road's mouth (each corner of the junction takes the radius of the road that \
         starts or ends there; between the main road's own legs, the corner's). Two side roads \
         starting at one point, one each side, make a crossroads, and so does a road drawn across another. Every wedge between two roads \
         at the point needs at least 40 degrees.",
    );
}

/// The kerb radius of an end of a secondary road: where the road starts or ends on another road its
/// mouth is a hub with kerbs of this radius (the junction palette's 3 m until it is set).
fn end_kerb_option(ui: &Ui, editor: &mut Editor, line: &Line, road: Road, k: usize) {
    let mm = line_tool::kerb_field(line, &road, k).unwrap_or_default();
    let mut kerb = f64::from(mm) / 1000.0;
    ui.new_line();
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    if let Ok(field) = ui
        .input_double_config("Kerb radius (m, 0 none)##endkerb")
        .try_display_format("%.1f")
    {
        field.build(&mut kerb);
    }
    if ui.is_item_deactivated_after_edit() {
        let mm = line_tool::typed_kerb(kerb);
        edit(editor, |l, s| line_tool::set_corner(l, s, true, mm));
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        "Where this end meets another road its kerbs have this radius.",
        "Where the road starts or ends on another road its mouth is a junction with rounded kerbs \
         of this radius (3 m until set; 0 leaves the corners sharp). It does nothing at an end that \
         is on no road. The roads must meet at 40 degrees or more.",
    );
}

/// "Split here": the chosen points of the main road are timed places (splits) of the stage, besides
/// the ones the road's spacing makes.
/// How the chosen points' fixed heights act on the road: a bump (it eases back to the height the
/// road would have without it, over a reach each side) or a slope to the next point that fixes one.
fn bump_options(ui: &Ui, editor: &mut Editor, line: &Line, chosen: &[usize]) {
    let fixed = |k: &&usize| line.points.get(**k).is_some_and(|p| p.height.is_some());
    let Some(&first) = chosen.iter().find(fixed) else {
        return;
    };
    let p = line.points[first];
    let mut slope = !p.bump;
    ui.new_line();
    if ui.checkbox("Part of the road's long slope##pointslope", &mut slope) {
        edit(editor, |l, s| line_tool::set_bump(l, s, !slope));
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "On: the road runs smoothly through this height to the next points that fix one (the \
             line's ends are at the flat ground). Off: a bump here only: the height eases back to \
             what the road would have without it, over the reach each side.",
        );
    }
    if slope {
        return;
    }
    for (label, side, mm) in [
        (
            "Reach before (m)##bumpbefore",
            ReachSide::Before,
            p.reach_before,
        ),
        (
            "Reach after (m)##bumpafter",
            ReachSide::After,
            p.reach_after,
        ),
    ] {
        let mm = mm.unwrap_or(road_height::DEFAULT_REACH);
        if let Some(mm) = metres_field(ui, label, mm) {
            let mm = line_tool::typed_reach(f64::from(mm) / 1000.0);
            edit(editor, |l, s| line_tool::set_reach(l, s, side, mm));
        }
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        "Chosen points next to each other that are bumps make one raised stretch.",
        "A bump's height eases back to the height the road would have without it over its reach \
         before and after it, so the road beyond is as it was. Points next to each other that \
         are all bumps make one stretch: the road runs smoothly between them and eases back at its \
         ends (the first point's reach before, the last point's after). Where two stretches' reaches \
         meet the road runs smoothly from one to the other. A junction needs the road within half \
         a metre of the flat ground, so keep a bump's reach off it.",
    );
}

fn split_option(ui: &Ui, editor: &mut Editor, line: &Line, chosen: &[usize]) {
    let inner = |k: &&usize| **k > 0 && **k + 1 < line.points.len();
    let mut on = chosen
        .iter()
        .find(inner)
        .is_some_and(|&k| line.points[k].split);
    let none = chosen.iter().find(inner).is_none();
    ui.new_line();
    let toggled = super::greyed::unless(
        ui,
        none.then_some(
            "the start and the finish are timed places already: choose a point between them",
        ),
        || ui.checkbox("Split here##pointsplit", &mut on),
    );
    if toggled {
        edit(editor, |l, s| line_tool::set_split(l, s, on));
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        "A split is a timed place of the stage.",
        format!(
            "A split placed on a point is a timed place of the stage, kept besides the splits the road's spacing makes (\"Splits every\"). The spacing fills the road between them: a spaced split nearer than {:.0} m to a placed one is left out. A placed split nearer than {:.0} m to the start, the finish or another placed split is refused, with the metres to move it. A stage has at most {} timed places (the start, the splits and the finish).",
            f64::from(road_line::LEAST_SPLIT) / 1000.0,
            f64::from(road_line::LEAST_SPLIT) / 1000.0,
            rc2k_core::stage_edit::new_stage::MOST_TIMED
        ),
    );
}

use rc2k_core::stage_edit::line_tool::SLIDER_MOST_RADIUS;

/// The pictures a new sidewalk starts with: the stage's textures of the kerb's face, the sidewalk's
/// top and the grass over it, brought in from a game stage that has them when the stage has not.
fn default_sidewalk_pictures(editor: &mut Editor) -> Option<line_tool::SidewalkPictures> {
    use rc2k_core::stage_edit::road_sections::{
        KERB_KIND, OVER_FROM, PICTURES_FROM, SIDEWALK_KIND,
    };
    let slot_of = |editor: &Editor, kind: u32| {
        editor
            .texture_table()
            .iter()
            .skip(1)
            .position(|&k| k == kind)
            .and_then(|p| u16::try_from(p + 1).ok())
    };
    let (from, kerb_from, top_from) = PICTURES_FROM;
    for (kind, source) in [(KERB_KIND, kerb_from), (SIDEWALK_KIND, top_from)] {
        if slot_of(editor, kind).is_none() {
            super::run::add_texture(editor, from, source as u32);
        }
    }
    // The grass over the sidewalk: its kind is the game stage's table's, found there.
    let over_kind = match super::load::stage_prefs_file(from) {
        Ok(prefs) => prefs
            .texture_kinds()
            .get(OVER_FROM)
            .copied()
            .filter(|&kind| kind != 0),
        Err(why) => {
            // The sidewalk is made without the grass over it, and the player is told.
            editor.refuse(format!(
                "the grass over the sidewalk is left out: the settings of stage {from} cannot be read ({why:?}; see rc2k.log)"
            ));
            None
        }
    };
    let over = over_kind.and_then(|kind| {
        if slot_of(editor, kind).is_none() {
            super::run::add_texture(editor, from, OVER_FROM as u32);
        }
        slot_of(editor, kind)
    });
    Some(line_tool::SidewalkPictures {
        kerb: slot_of(editor, KERB_KIND)?,
        top: slot_of(editor, SIDEWALK_KIND)?,
        over,
    })
}

/// The choice of how the picture of `strip` is turned against the road, as wide as the cell it is
/// in: the new turn when one is chosen.
pub(super) fn turn_combo(
    ui: &Ui,
    strip: rc2k_core::stage_edit::road_looks::Strip,
    now: rc2k_core::stage_edit::road_looks::PictureTurn,
    id: &str,
) -> Option<rc2k_core::stage_edit::road_looks::PictureTurn> {
    use rc2k_core::stage_edit::road_looks::PictureTurn;
    let names = PictureTurn::ALL.map(PictureTurn::name);
    let mut at = PictureTurn::ALL.iter().position(|t| *t == now).unwrap_or(0);
    let name = strip.name();
    ui.set_next_item_width(-1.0);
    let chosen = ui.combo_simple_string(format!("##{id}{name}"), &mut at, &names);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            format!(
                "How the {name}'s picture lies against the road: along (as the game's own stages lay it, its edge on the road's side), across (turned a quarter), or either one mirrored along the road."
            ),
        );
    }
    chosen.then(|| PictureTurn::ALL[at])
}

/// The button that starts a section at the chosen point of a road line (it begins as what is in
/// force there), with a note that none starts there.
fn start_section(ui: &Ui, editor: &mut Editor, line: &Line, road: Road, k: usize) {
    ui.separator();
    super::hint::note(
        ui,
        "No section starts at this point.",
        "No section starts at this point: the road is as the point before it (or the line) has it.",
    );
    if ui.button("Start a section here") {
        let now = line_tool::section_in_force(line, road, k);
        edit(editor, |l, _| {
            if let Some(p) = l.points.get_mut(k) {
                p.section = Some(now);
            }
        });
    }
}

/// The section that starts at the chosen point of a road line (the Section tab): its looks, widths
/// and sidewalks, and the button that takes it away.
fn section_options(ui: &Ui, editor: &mut Editor, line: &Line, road: Road, k: usize) {
    let Some(section) = line.points.get(k).and_then(|p| p.section) else {
        return;
    };
    ui.text(format!("Section from point {}", k + 1));
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "From here the road has these looks, widths and sidewalks.",
            "From here the road has these looks, widths and sidewalks until the next section. The widths and the sidewalks ease in over a short run, the looks change in one cut across the road; a kerb starts and ends with a ramp.",
        );
    }
    let set = move |editor: &mut Editor, change: &dyn Fn(&mut RoadSection)| {
        edit(editor, |l, _| {
            if let Some(s) = l.points.get_mut(k).and_then(|p| p.section.as_mut()) {
                change(s);
            }
        });
    };
    section_bands(ui, editor, &section, road.ground.second_texture != 0, &set);
    if let Some(mm) = metres_field(ui, "Road half width (m)##secroadh", section.half_width) {
        set(editor, &|s| s.half_width = mm);
    }
    if let Some(mm) = metres_field(ui, "Verge width (m)##secroadv", section.verge_width) {
        set(editor, &|s| s.verge_width = mm);
    }
    if let Some(mm) = metres_field(
        ui,
        "Ground on the right (m)##secgroundr",
        section.ground_right,
    ) {
        set(editor, &|s| {
            s.ground_right = mm.clamp(*GROUNDS.start(), *GROUNDS.end());
        });
    }
    if let Some(mm) = metres_field(
        ui,
        "Ground on the left (m)##secgroundl",
        section.ground_left,
    ) {
        set(editor, &|s| {
            s.ground_left = mm.clamp(*GROUNDS.start(), *GROUNDS.end());
        });
    }
    super::hint::note(
        ui,
        format!(
            "Flat ground beside the verge: {} to {} m each side.",
            f64::from(*GROUNDS.start()) / 1000.0,
            f64::from(*GROUNDS.end()) / 1000.0
        ),
        format!(
            "The flat ground beside the verge, {} to {} m each side (as a driver sees the road; 0 is no ground there, the verge is the last of the road); it eases over the same run as the other widths.",
            f64::from(*GROUNDS.start()) / 1000.0,
            f64::from(*GROUNDS.end()) / 1000.0
        ),
    );
    ui.text("Sidewalks:");
    for sides in Sides::ALL {
        ui.same_line();
        if ui.radio_button_bool(
            format!("{}##secwalks{}", sides.name(), sides.name()),
            section.sidewalks.sides == sides,
        ) {
            // The first time a sidewalk is asked for, it gets the pictures Port Soderick's town has.
            let first = line_tool::first_sidewalk(&section, sides);
            let pictures = if first {
                default_sidewalk_pictures(editor)
            } else {
                None
            };
            set(editor, &|s| {
                line_tool::set_sidewalks(s, sides, first, pictures);
            });
        }
    }
    if section.sidewalks.sides != Sides::None {
        sidewalk_band(ui, editor, &section, &set);
        if section.verge_looks_like_sidewalk() {
            ui.text_colored(
                PICKING,
                "The verge has the sidewalk's picture, so it looks like a second sidewalk. Pick another picture for the verge (the section's Verge, grass for instance).",
            );
        }
        ui.text_disabled(format!(
            "The kerb is {} to {} m high, the sidewalk {} to {} m wide.",
            f64::from(*KERBS.start()) / 1000.0,
            f64::from(*KERBS.end()) / 1000.0,
            f64::from(*SIDEWALKS.start()) / 1000.0,
            f64::from(*SIDEWALKS.end()) / 1000.0
        ));
    }
    if editor.lines.preview.on
        && let Some(why) = editor.lines.preview.problem()
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(WARNING, format!("The road cannot be made as it is: {why}"));
        super::problem_spot::button(ui, editor, "problem_section");
    }
    if ui.button("Remove the section") {
        edit(editor, |l, _| {
            if let Some(p) = l.points.get_mut(k) {
                p.section = None;
            }
        });
    }
}

/// The button that starts a side road at the chosen point of a road line: a new secondary road line
/// whose first point is there (a point with a bend radius makes the side road start on the bend's
/// arc); the points clicked next lead away from it.
fn side_road_options(ui: &Ui, editor: &mut Editor, line: &Line, road: Road, k: usize) {
    ui.separator();
    if !ui.button("Start a side road here") {
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Starts a new secondary road at this point: click the ground for its next points. Where it meets this road a junction is made; at a point with a bend radius it starts on the middle of the bend's arc, a street corner; at a square junction corner it makes a T.",
            );
        }
        return;
    }
    let Some(point) = line.points.get(k) else {
        return;
    };
    let id = line_tool::next_id(editor.session.lines());
    let side = line_tool::side_road(id, road, point);
    let mut lines = editor.session.lines().to_vec();
    lines.push(side);
    editor.lines.current = Some(id);
    editor.lines.selected = BTreeSet::from([0]);
    set_lines(editor, lines);
    editor.message = format!(
        "side road {id} started at point {} of {}: click the ground for its next points",
        k + 1,
        line.label()
    );
}

/// The button that makes a ford at the chosen point of a road line (the road dips under water
/// there), with a note that none is there.
fn make_ford(ui: &Ui, editor: &mut Editor, k: usize) {
    ui.separator();
    super::hint::note(
        ui,
        "No ford at this point.",
        "A ford dips the road under flat water as the game's fords do: the bed flat for the bottom's length at the depth, eased over a ramp each side, the water at the road's level over the road, the verges and a bank. It is refused when too deep, too steep or uneven, on a junction, beside a sidewalk or too near the road's end.",
    );
    if ui.button("Make a ford here") {
        // The water's picture starts from one of the stage's own water textures, if it has one.
        let texture = super::browser::water_texture(editor).unwrap_or(0);
        let ford = Ford {
            water: Look {
                kind: 4,
                texture,
                ..Look::default()
            },
            ..Ford::default()
        };
        edit(editor, |l, _| {
            if let Some(p) = l.points.get_mut(k) {
                p.ford = Some(ford);
            }
        });
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "The road dips under water here, as the game's fords do: the road's bed goes down, flat water is laid at the road's level over it and the verges, and the faces under the water are wet for the wheels (the game's splash, sound and slowing). Not on a junction, a sidewalk or a steep road.",
        );
    }
}

/// The ford at the chosen point of a road line (the Ford tab): its length, depth, bank and water,
/// and the button that takes it away.
fn ford_options(ui: &Ui, editor: &mut Editor, line: &Line, k: usize) {
    let Some(ford) = line.points.get(k).and_then(|p| p.ford) else {
        return;
    };
    ui.text(format!("A ford at point {}:", k + 1));
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "The ford is centred on the point.",
            "The ford is centred on the point. The bed is flat for the bottom's length and eases up over a ramp each side; the water is laid at the road's level over the road, the verges and the bank.",
        );
    }
    let set = move |editor: &mut Editor, change: &dyn Fn(&mut Ford)| {
        edit(editor, |l, _| {
            if let Some(f) = l.points.get_mut(k).and_then(|p| p.ford.as_mut()) {
                change(f);
            }
        });
    };
    if let Some(mm) = metres_field(ui, "Bottom length (m)##fordbottom", ford.bottom) {
        set(editor, &|f| f.bottom = mm);
    }
    if let Some(mm) = metres_field(ui, "Depth (m)##forddepth", ford.depth) {
        set(editor, &|f| f.depth = mm);
    }
    if let Some(mm) = metres_field(ui, "Bank beyond the verge (m)##fordbank", ford.bank) {
        set(editor, &|f| f.bank = mm);
    }
    {
        let _id = ui.push_id("ford water");
        look_picker(
            ui,
            editor,
            PickTarget::FordWater,
            "Water",
            "none chosen",
            ford.water,
            |editor, look| {
                set(editor, &|f| f.water = look);
            },
        );
    }
    super::hint::note(
        ui,
        format!("The ramps are {:.1} m long here.", ford.ramp()),
        format!(
            "The bottom is {} to {} m long, the depth {} to {} m, the bank {} to {} m wide. The ramps are {:.1} m long here.",
            f64::from(*BOTTOMS.start()) / 1000.0,
            f64::from(*BOTTOMS.end()) / 1000.0,
            f64::from(*DEPTHS.start()) / 1000.0,
            f64::from(*DEPTHS.end()) / 1000.0,
            f64::from(*BANKS.start()) / 1000.0,
            f64::from(*BANKS.end()) / 1000.0,
            ford.ramp()
        ),
    );
    if ui.button("Remove the ford") {
        edit(editor, |l, _| {
            if let Some(p) = l.points.get_mut(k) {
                p.ford = None;
            }
        });
    }
}

/// A fence's bands above the first, one row each (height in metres, texture), and the button that
/// takes them from the wall selected in the course.
fn fence_bands(ui: &Ui, editor: &mut Editor, fence: Wall) {
    use rc2k_core::stage_edit::build::{MOST_BANDS, bands_of_wall};
    let used = fence.more_bands().len();
    ui.text(format!("Layers above the first: {used}"));
    for k in 0..used {
        let _id = ui.push_id(1000 + k as i32);
        let band = fence.more[k];
        if let Some(mm) = metres_field(ui, "high (m)", band.height) {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(line_tool::with_layer_height(fence, k, mm));
            });
        }
        let mut number = i32::from(band.texture);
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        ui.input_int("texture", &mut number);
        if ui.is_item_deactivated_after_edit() {
            let table = editor.texture_table();
            match line_tool::listed_texture(&table, number) {
                Some(t) => edit(editor, |l, _| {
                    l.spec = Spec::Wall(line_tool::with_layer_texture(fence, k, t));
                }),
                None => editor.refuse(format!(
                    "not changed: the stage's list has no texture {number}"
                )),
            }
        }
        if ui.button("Take this layer away") {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(line_tool::without_layer(fence, k));
            });
        }
    }
    {
        let _off = ui.begin_disabled_with_cond(used + 1 >= MOST_BANDS);
        if pick_button(ui, editor, PickTarget::WallLayer, "Add a layer: pick...") {
            editor.texture_pick.toggle(PickTarget::WallLayer);
            editor.panels.browser = true;
        }
        if let Some(texture) = editor.texture_pick.take(PickTarget::WallLayer) {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(line_tool::with_layer_added(fence, used, texture));
            });
        }
    }
    let wall = editor
        .selected
        .iter()
        .next()
        .copied()
        .or_else(|| editor.picked_face());
    let _off = ui.begin_disabled_with_cond(wall.is_none());
    if ui.button("Take the layers from the picked wall")
        && let Some(face) = wall
    {
        match bands_of_wall(&editor.image, &editor.users, face) {
            Ok(_) => {
                if let Some(now) = wall_taken_from(editor, &[face], fence) {
                    edit(editor, |l, _| l.spec = Spec::Wall(now));
                }
            }
            Err(why) => editor.refuse(format!("no layers taken: {why}")),
        }
    }
}
