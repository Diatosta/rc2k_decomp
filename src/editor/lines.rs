//! The Lines tool: lines of points laid on the ground that a fence or a row of objects (poles) is
//! built along. A click on the ground adds a point to the line being edited (or starts a line), a
//! click on the line's curve puts a point into it, a drag moves points, Delete takes them away, a
//! box chooses them. Nothing is built while editing: Apply builds the line's faces, which replace
//! the ones it made before (one step to undo). The rules are `rc2k_core::stage_edit::lines`; this
//! is the tool's state, its mouse work, its drawing and its part of the panel.

use super::panel::{Screen, along, game_place, outline, said, units_text};
use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::{MouseButton, TreeNodeFlags, Ui};
use rc2k_core::race::extended_course::Extras;
use rc2k_core::stage_edit::build::TWO_SIDED;
use rc2k_core::stage_edit::default_lists::{DefaultList, Facts};
use rc2k_core::stage_edit::handle::{self, Axis};
use rc2k_core::stage_edit::image::{MARKER, Point, UNIT, dword, is_drawn};
use rc2k_core::stage_edit::lines::{
    Ground, Line, LinePoint, MOST_POINTS, Made, Poles, RoadMade, Spec, Wall, WallPreset,
    build_poles, build_wall, nearest_segment, resample, runs, wall_follow,
};
use rc2k_core::stage_edit::lines_follow::{CornerGraph, LEAST_REACH, MOST_REACH};
use rc2k_core::stage_edit::lines_tie::retie;
use rc2k_core::stage_edit::look::Look;
use rc2k_core::stage_edit::new_stage::{self, HEIGHT};
use rc2k_core::stage_edit::objects;
use rc2k_core::stage_edit::pick::pick;
use rc2k_core::stage_edit::placement::MAPPING_AT;
use rc2k_core::stage_edit::road_carry;
use rc2k_core::stage_edit::road_ford::{BANKS, BOTTOMS, DEPTHS, Ford};
use rc2k_core::stage_edit::road_line::{self, Road};
use rc2k_core::stage_edit::road_sections::{GROUNDS, KERBS, RoadSection, SIDEWALKS, Sides};
use rc2k_core::stage_edit::selection::{Combine, Rect};
use std::collections::{BTreeSet, HashSet};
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
/// The mark of a point that starts a section of the road.
const SECTION: [f32; 4] = [1.0, 0.45, 0.9, 1.0];
/// A fence line that snaps to the ground's corners: its points and the way along the ground's edges.
/// The colour of a point that makes a ford.
const FORD: [f32; 4] = [0.3, 0.6, 1.0, 1.0];
const SNAPPED: [f32; 4] = [0.25, 0.9, 1.0, 1.0];
/// How far apart the curve is drawn, in metres.
const DRAWN_STEP: f64 = 1.0;
/// The most samples of one line drawn.
const MOST_DRAWN: usize = 6000;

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

/// The tool's state.
#[derive(Default)]
pub struct LineTool {
    /// The line being edited.
    pub current: Option<u32>,
    /// Its points that are chosen (by place in the line).
    pub selected: BTreeSet<usize>,
    pub drag: Option<PointDrag>,
    /// Whether the next click that starts a line starts a line of poles (else a fence).
    pub poles: bool,
    /// Whether it starts the stage's road line (which wins over `poles`).
    pub road: bool,
    /// The roads worked out for the lines tied to them, and the drag of a handle.
    pub tie: super::lines_tie_ui::TieTool,
    /// The ground, as the course was when it was found.
    ground: Option<(u32, Arc<Ground>)>,
    /// The ground's corners and edges for a line that snaps to them: the course's revision and the
    /// line's number it was found for.
    graph: Option<(u32, u32, Arc<CornerGraph>)>,
    /// The height typed for a point, in metres.
    pub height: f64,
    /// The bend radius being dragged on its slider, in metres, until the button is let go.
    radius_drag: Option<f32>,
    /// The road line's preview (before Apply): switch and what was built.
    pub preview: super::road_preview::Preview,
    /// The info records of the road line's three textures, by texture number, read where the
    /// course is at hand (`note_records`).
    records: Vec<(u16, [u8; 0x80])>,
    /// The wall presets' panel.
    pub presets: super::wall_presets::PresetPanel,
}

/// The road line's textures' records kept, for `apply_road` and the panel's note. Run with the
/// race at hand, every frame (a read of three small records).
pub(super) fn note_records(race: &crate::race::owner::Race, editor: &mut Editor) {
    // The textures of every road line of the stage (its looks and those of its sections).
    let mut wanted: Vec<u16> = Vec::new();
    for l in road_lines(editor) {
        let Spec::Road(road) = l.spec else {
            continue;
        };
        let sections = l
            .points
            .iter()
            .filter_map(|p| p.section.map(|s| s.road.texture));
        for t in [road.road.texture, road.verge.texture, road.ground.texture]
            .into_iter()
            .chain(sections)
        {
            if !wanted.contains(&t) {
                wanted.push(t);
            }
        }
    }
    if wanted.is_empty() {
        return;
    }
    if wanted
        .iter()
        .all(|t| editor.lines.records.iter().any(|(n, _)| n == t))
        && editor.lines.records.len() == wanted.len()
    {
        return;
    }
    let mut records = Vec::new();
    for t in wanted {
        if let Ok(record) = super::run::template_record(race, editor, t) {
            records.push((t, record));
        }
    }
    editor.lines.records = records;
}

/// Whether the picture of texture `texture` is laid from the world's x and z (as far as the record
/// is known).
fn world_mapped(editor: &Editor, texture: u16) -> bool {
    editor
        .lines
        .records
        .iter()
        .find(|(n, _)| *n == texture)
        .is_some_and(|(_, r)| (r[MAPPING_AT] as i8) > 0)
}

/// `road` with a road picture laid from the world's x and z (which does not turn with the road)
/// replaced by a texture of the stage's own with the same picture laid by the face's corners, made
/// when it is not there already. The verge and the ground keep their pictures: they tile.
fn turned_road(editor: &mut Editor, road: Road) -> Road {
    Road {
        road: turned_look(editor, road.road),
        ..road
    }
}

/// `road` with its ground and verge laid from the world's x and z (`Road::from_above`), for a stage
/// with several roads: the faces a junction cuts the ground into then tile with the ones beside them.
fn laid_from_above(editor: &mut Editor, road: Road) -> Road {
    let ground = above_look(editor, road.ground);
    let verge = above_look(editor, road.verge);
    Road {
        from_above: Some((ground, verge)),
        ..road
    }
}

/// `look` with its picture laid from the world's x and z at about the scale it has on a face of a
/// road's ground (16 by 8 metres); a texture laid so already is as it is.
fn above_look(editor: &mut Editor, look: Look) -> Look {
    use rc2k_core::race::extended_course::{ExtraTexture, Traits};
    use rc2k_core::stage_edit::placement;
    let texture = look.texture;
    let Some(record) = editor
        .lines
        .records
        .iter()
        .find(|(n, _)| *n == texture)
        .map(|(_, r)| *r)
    else {
        return look;
    };
    if placement::pixels_per_metre(&record).is_some() {
        return look;
    }
    let at = |x: i32, z: i32| [x * UNIT, 0, z * UNIT];
    let corners = [at(0, 0), at(16, 0), at(0, 8), at(16, 8)];
    let Some(here) = placement::pixels_here(look.kind & 7, corners, &record) else {
        return look;
    };
    let record = Box::new(placement::with_mapping(
        record,
        placement::mapping_near(here).0,
    ));
    let Some(kind) = editor.texture_kind(usize::from(texture)) else {
        return look;
    };
    let index = editor
        .extras
        .textures
        .iter()
        .position(|t| t.kind == kind && t.record.as_deref() == Some(&*record))
        .unwrap_or_else(|| {
            editor.extras.textures.push(ExtraTexture {
                kind,
                record: Some(record),
                traits: Traits::default(),
            });
            editor.extras.textures.len() - 1
        });
    Look {
        texture: (index + rc2k_core::race::faces::BYTE_TEXTURES) as u16,
        ..look
    }
}

/// The points of a road line with the road looks of their sections turned as `turned_road` does.
fn turned_points(editor: &mut Editor, points: &[LinePoint]) -> Vec<LinePoint> {
    points
        .iter()
        .map(|p| LinePoint {
            section: p.section.map(|s| RoadSection {
                road: turned_look(editor, s.road),
                ..s
            }),
            ..*p
        })
        .collect()
}

/// `look` with its picture laid by the face's corners if it is laid from the world's x and z.
fn turned_look(editor: &mut Editor, look: Look) -> Look {
    use rc2k_core::race::extended_course::{ExtraTexture, Traits};
    let texture = look.texture;
    let Some((_, record)) = editor
        .lines
        .records
        .iter()
        .find(|(n, _)| *n == texture)
        .filter(|_| world_mapped(editor, texture))
    else {
        return look;
    };
    let mut record = Box::new(*record);
    record[MAPPING_AT] = 0;
    let Some(kind) = editor.texture_kind(usize::from(texture)) else {
        return look;
    };
    let at = editor
        .extras
        .textures
        .iter()
        .position(|t| t.kind == kind && t.record.as_deref() == Some(&*record))
        .unwrap_or_else(|| {
            editor.extras.textures.push(ExtraTexture {
                kind,
                record: Some(record),
                traits: Traits::default(),
            });
            editor.extras.textures.len() - 1
        });
    let number = (at + rc2k_core::race::faces::BYTE_TEXTURES) as u16;
    Look {
        texture: number,
        ..look
    }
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

/// The ground as line `line` finds it to build on: what the line cut is as it was before, and
/// what the line made stands aside.
fn ground_for(editor: &Editor, line: &Line) -> Ground {
    let replaced: HashSet<u32> = line.replaced.iter().copied().collect();
    let owned: HashSet<u32> = line.owned.iter().map(|o| o.face).collect();
    Ground::new(&editor.image, |f| {
        !owned.contains(&f) && (!editor.session.is_removed(f) || replaced.contains(&f))
    })
}

/// The stage's road lines: the main road and the secondary roads.
pub(super) fn road_lines(editor: &Editor) -> Vec<&Line> {
    editor
        .session
        .lines()
        .iter()
        .filter(|l| matches!(l.spec, Spec::Road(_)))
        .collect()
}

/// Whether the tool works on the road line's plane: the line being edited is the road line, or a
/// road line is what the next click starts.
fn road_mode(editor: &Editor) -> bool {
    match editor.lines.current {
        Some(id) => editor
            .session
            .line(id)
            .is_some_and(|l| matches!(l.spec, Spec::Road(_))),
        None => editor.lines.road,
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
fn choose_line(editor: &mut Editor, id: u32) {
    if editor.lines.current != Some(id) {
        editor.lines.current = Some(id);
        editor.lines.selected.clear();
    }
    if let Some(l) = editor.session.line(id) {
        editor.message = format!("{} chosen", l.label());
    }
}

/// The line being edited.
pub(super) fn current(editor: &Editor) -> Option<&Line> {
    editor.session.line(editor.lines.current?)
}

/// Whether a face of the course may be cut by line `line` (and so carry a wall bit for it): a face of
/// the stage's file that is drawn and not taken away, or taken away by the line itself.
fn cuttable<'a>(editor: &'a Editor, line: &Line) -> impl Fn(u32) -> bool + 'a {
    let replaced: HashSet<u32> = line.replaced.iter().copied().collect();
    let base = editor.session.base().faces;
    move |face: u32| {
        face < base
            && editor.image.faces.get(face as usize).is_some_and(is_drawn)
            && (!editor.session.is_removed(face) || replaced.contains(&face))
    }
}

/// The corners and edges of the ground line `line` may snap to, found again after an edit.
fn graph_of(editor: &mut Editor, line: &Line) -> Arc<CornerGraph> {
    if let Some((revision, id, graph)) = &editor.lines.graph
        && *revision == editor.course_revision
        && *id == line.id
    {
        return graph.clone();
    }
    let graph = Arc::new(CornerGraph::new(
        &editor.image,
        &editor.image.point_users(),
        &cuttable(editor, line),
    ));
    editor.lines.graph = Some((editor.course_revision, line.id, graph.clone()));
    graph
}

/// Line `line`'s fence settings when it is a fence that snaps to the ground's corners.
fn snapping(line: &Line) -> Option<Wall> {
    match line.spec {
        Spec::Wall(f) if f.snap => Some(f),
        _ => None,
    }
}

/// The place (millimetres) of the corner of the ground nearest to `at` within the fence's reach.
fn corner_of(graph: &CornerGraph, fence: &Wall, at: [i32; 2]) -> Option<[i32; 2]> {
    let metres = [f64::from(at[0]) / 1000.0, f64::from(at[1]) / 1000.0];
    let (_, c) = graph.corner_near(metres, f64::from(fence.reach) / 1000.0)?;
    Some([
        (c[0] * 1000.0).round() as i32,
        (c[1] * 1000.0).round() as i32,
    ])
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

fn fixed_point(mm: i32) -> i32 {
    (i64::from(mm) * i64::from(UNIT) / 1000) as i32
}

/// The ground place under a place of the game's screen, in whole millimetres.
pub(super) fn ground_click(editor: &Editor, screen: &Screen, at: [f32; 2]) -> Option<[i32; 2]> {
    let ray = screen.projection.ray(game_place(screen, at))?;
    if road_mode(editor) {
        // The road's stage is flat and the road may be laid anywhere on its plane, beyond the
        // ground it has before the line is applied.
        let t = (f64::from(HEIGHT) - ray.origin[1]) / ray.direction[1];
        if !t.is_finite() || t <= 0.0 {
            return None;
        }
        let mm = |v: f64| (v * 1000.0).round() as i32;
        return Some([
            mm(ray.origin[0] + ray.direction[0] * t),
            mm(ray.origin[2] + ray.direction[2] * t),
        ]);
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
    let mm = |v: i32| (i64::from(v) * 1000 / i64::from(UNIT)) as i32;
    Some([mm(place[0]), mm(place[2])])
}

/// The window's pixels of a point of a line (on the ground, or at its fixed height).
fn on_window(screen: &Screen, ground: &Ground, p: &LinePoint) -> Option<[f32; 2]> {
    screen.on_window(world(ground, p, 0.0))
}

pub(super) fn world(ground: &Ground, p: &LinePoint, lift: f64) -> Point {
    let [x, z] = p.metres();
    let y = p
        .height
        .map(|h| f64::from(h) / 1000.0)
        .or_else(|| ground.at(x, z).map(|g| g.0))
        .unwrap_or(ground.floor());
    let unit = f64::from(UNIT);
    [
        (x * unit).round() as i32,
        ((y + lift) * unit).round() as i32,
        (z * unit).round() as i32,
    ]
}

/// The points of a line as they are shown: the chosen ones moved by the drag in progress.
fn shown_points(editor: &Editor, line: &Line) -> Vec<LinePoint> {
    let mut points = line.points.clone();
    if let Some(drag) = &editor.lines.drag
        && drag.moving
        && Some(line.id) == editor.lines.current
    {
        for &(k, [x, z]) in &drag.points {
            if let Some(p) = points.get_mut(k) {
                p.x = x.saturating_add(drag.offset[0]);
                p.z = z.saturating_add(drag.offset[1]);
            }
        }
        if let Some(up) = &drag.vertical {
            for &(k, mm) in &up.heights {
                if let Some(p) = points.get_mut(k) {
                    p.height = Some(lifted(mm, up.lift));
                }
            }
        }
    }
    points
}

/// A height in millimetres lifted by `lift` metres.
fn lifted(mm: i32, lift: f64) -> i32 {
    (f64::from(mm) + lift * 1000.0)
        .round()
        .clamp(f64::from(i32::MIN / 2), f64::from(i32::MAX / 2)) as i32
}

/// The ground and the drawing, once a frame while the tool is up.
pub(super) fn frame(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    if editor.tool != Tool::Line {
        return;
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
                for p in resample(&[pair[0].1, pair[1].1], DRAWN_STEP) {
                    let here = draped(&ground, p);
                    if let Some(before) = last
                        && let Some((a, b)) = screen.segment(before, here)
                    {
                        list.add_line(a, b, tone).thickness(2.0 * scale).build();
                    }
                    last = Some(here);
                }
            }
        }
        // A line with gaps (a tied line is cut at the road's junctions and fords) is drawn run by run.
        let paths: Vec<Vec<[f64; 2]>> = if follow.is_some() {
            Vec::new()
        } else {
            let step = DRAWN_STEP.max(shown.path_length() / MOST_DRAWN as f64);
            runs(&shown)
                .iter()
                .filter(|run| run.points.len() >= 2)
                .map(|run| run.path(step))
                .collect()
        };
        for path in &paths {
            let mut last: Option<Point> = None;
            for p in path {
                let y = ground.at(p[0], p[1]).map_or_else(
                    || (ground.floor() * f64::from(UNIT)).round() as i32,
                    |g| (g.0 * f64::from(UNIT)).round() as i32,
                );
                let here = [
                    (p[0] * f64::from(UNIT)).round() as i32,
                    y.saturating_add(fixed_point(150)),
                    (p[1] * f64::from(UNIT)).round() as i32,
                ];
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
    super::lines_tie_ui::draw(ui, screen, editor);
}

/// The place `p` (metres) on the ground, a little above it, for drawing.
fn draped(ground: &Ground, p: [f64; 2]) -> Point {
    let y = ground.at(p[0], p[1]).map_or_else(
        || (ground.floor() * f64::from(UNIT)).round() as i32,
        |g| (g.0 * f64::from(UNIT)).round() as i32,
    );
    [
        (p[0] * f64::from(UNIT)).round() as i32,
        y.saturating_add(fixed_point(150)),
        (p[1] * f64::from(UNIT)).round() as i32,
    ]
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
        line.points
            .iter()
            .enumerate()
            .filter_map(|(k, p)| {
                let w = on_window(screen, &ground, p)?;
                let d = ((w[0] - at[0]).powi(2) + (w[1] - at[1]).powi(2)).sqrt();
                (d <= reach(font)).then_some((k, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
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
    if shift {
        if !editor.lines.selected.remove(&k) {
            editor.lines.selected.insert(k);
        }
    } else if !editor.lines.selected.contains(&k) {
        editor.lines.selected = BTreeSet::from([k]);
    }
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
        edit(editor, |line, _| {
            for &(k, from) in &up.heights {
                if let Some(p) = line.points.get_mut(k) {
                    let mut now = lifted(from, up.lift);
                    if road {
                        now = now.clamp(*road_line::HEIGHTS.start(), *road_line::HEIGHTS.end());
                    }
                    p.height = Some(now);
                }
            }
        });
        editor.message = format!(
            "{} {} {:.2} m (Apply builds the line again)",
            super::words::count(count, "point"),
            if up.lift > 0.0 {
                "raised by"
            } else {
                "lowered by"
            },
            up.lift.abs()
        );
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
        for &(k, [x, z]) in &drag.points {
            if let Some(p) = line.points.get_mut(k) {
                p.x = x.saturating_add(drag.offset[0]);
                p.z = z.saturating_add(drag.offset[1]);
                if let Some((graph, fence)) = &snap
                    && let Some([x, z]) = corner_of(graph, fence, [p.x, p.z])
                {
                    p.x = x;
                    p.z = z;
                }
            }
        }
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
        let inside = nearest_segment(&line.points, metres)
            .filter(|&(_, d)| d <= wide)
            .map(|(k, _)| k + 1);
        let count = line.points.len();
        edit(editor, |line, selected| {
            let k = inside.unwrap_or(count);
            line.points.insert(k, point);
            *selected = BTreeSet::from([k]);
        });
        editor.message = match inside {
            Some(k) => format!("point {} put into the line", k + 1),
            None => format!("point {} added at the line's end", count + 1),
        };
        return;
    }
    let id = editor
        .session
        .lines()
        .iter()
        .map(|l| l.id)
        .max()
        .unwrap_or(0)
        + 1;
    let mut took_wall = None;
    let spec = if editor.lines.road {
        match road_spec(editor) {
            Ok(spec) => spec,
            Err(why) => {
                editor.refuse(why);
                return;
            }
        }
    } else if editor.lines.poles {
        Spec::Poles(Poles {
            kind: editor.objects.kind.unwrap_or(0),
            ..Poles::default()
        })
    } else {
        let (wall, took) = new_wall(editor);
        took_wall = took;
        Spec::Wall(wall)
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
    let near = |l: &Line| nearest_segment(&l.points, metres).is_some_and(|(_, d)| d <= wide);
    if current(editor).is_some_and(near) {
        return false;
    }
    let found = editor
        .session
        .lines()
        .iter()
        .filter(|l| Some(l.id) != editor.lines.current)
        .filter_map(|l| Some((l.id, nearest_segment(&l.points, metres)?.1)))
        .filter(|&(_, d)| d <= wide)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id);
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
fn road_unavailable(editor: &Editor) -> Option<&'static str> {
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
    let mut road = Road::default();
    if let Some((r, v, g)) = new_stage::looks_of_three(&editor.image) {
        (road.road, road.verge, road.ground) = (r, v, g);
    }
    // The first road line of a stage is its main road, the next ones are secondary roads.
    road.main = !road_lines(editor)
        .iter()
        .any(|l| matches!(l.spec, Spec::Road(r) if r.main));
    Ok(Spec::Road(road))
}

/// The ground of the cache, for a read (the frame makes it).
fn ground_of_ref(editor: &Editor) -> Arc<Ground> {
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
    edit(editor, |line, selected| {
        let keep: Vec<LinePoint> = line
            .points
            .iter()
            .enumerate()
            .filter(|(k, _)| !selected.contains(k))
            .map(|(_, p)| *p)
            .collect();
        line.points = keep;
        selected.clear();
    });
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
    if editor.lines.drag.is_some() {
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
    let ground = ground_for(editor, &line);
    let (made, tables, mut notes) = match line.spec {
        Spec::Wall(f) => {
            let cuttable = cuttable(editor, &line);
            let named: HashSet<u32> = editor
                .image
                .faces
                .iter()
                .filter(|b| b[0] == MARKER)
                .map(|b| dword(b, 0x3C))
                .collect();
            build_wall(&line, &f, &ground, &editor.image, &cuttable, &named)
                .map(|m| (m, Extras::default(), Vec::new()))
                .map_err(|e| e.0)?
        }
        Spec::Poles(p) => {
            let (record, tables, notes) = pole_record(editor, &p)?;
            let made = build_poles(&line, &p, &ground, &editor.image, &record).map_err(|e| e.0)?;
            (made, tables, notes)
        }
        Spec::Road(_) => return Err("a road line builds a stage, not faces".to_owned()),
    };
    notes.extend(made.notes.iter().cloned());
    Ok((made, tables, notes))
}

/// Apply: line `id` is built again from its points and settings (one step). A refusal rings the
/// line's points in the view.
pub(super) fn apply(editor: &mut Editor, id: u32) {
    let refusals = editor.status.refusals;
    apply_built(editor, id);
    if editor.status.refusals != refusals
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
            said(editor, Some(applied.changed), "");
            editor.refusal = None;
            let kept = if applied.kept.is_empty() {
                String::new()
            } else {
                format!(
                    "; {} face(s) you edited by hand were kept and are flagged in red",
                    applied.kept.len()
                )
            };
            let notes = if notes.is_empty() {
                String::new()
            } else {
                format!("; {}", notes.join("; "))
            };
            editor.message = format!(
                "{} built: {} made, {} replaced{kept}{notes} (Ctrl+Z takes it back)",
                line.label(),
                applied.made,
                applied.replaced
            );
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
    if !new_stage::made_here(&editor.image) {
        editor.refuse(
            "not applied: a road line rebuilds a stage made with New stage, and this one is not",
        );
        return;
    }
    // The stage's roads are laid together (the main road, and the secondary roads joined to it):
    // a road line with no road yet (fewer than two points) waits, unless it is the one applied.
    let roads: Vec<Line> = road_lines(editor)
        .into_iter()
        .filter(|l| l.id == line.id || l.points.len() >= 2)
        .cloned()
        .collect();
    let waiting = road_lines(editor).len() - roads.len();
    let Some(main_line) = roads
        .iter()
        .find(|l| matches!(l.spec, Spec::Road(r) if r.main))
        .cloned()
    else {
        editor.refuse(
            "not applied: the stage has no main road: choose which road line is the main road",
        );
        return;
    };
    let Spec::Road(road) = main_line.spec else {
        return;
    };
    let several = roads.len() > 1;
    let now: Vec<(Line, Road)> = roads
        .iter()
        .filter_map(|l| {
            let Spec::Road(r) = l.spec else {
                return None;
            };
            let turned = Line {
                points: turned_points(editor, &l.points),
                ..l.clone()
            };
            let turned_r = turned_road(editor, r);
            let turned_r = if several {
                laid_from_above(editor, turned_r)
            } else {
                turned_r
            };
            Some((turned, turned_r))
        })
        .collect();
    let new_ground = if several {
        above_look(editor, road.ground)
    } else {
        road.ground
    };
    let for_build: Vec<(&Line, Road)> = now.iter().map(|(l, r)| (l, *r)).collect();
    let mut built = match road_line::build_stage(&for_build) {
        Ok(built) => built,
        Err(why) => {
            editor.refuse(format!("not applied: {}", why.0));
            return;
        }
    };
    // What the road lines made last time: the zero of what was sculpted and done by hand since. A
    // stage never made by a road line has the flat stage of its looks for it.
    let was: Vec<(Line, Road)> = roads
        .iter()
        .filter_map(|l| {
            let was = l.built_from.as_ref()?;
            let turned = Line {
                points: turned_points(editor, &was.points),
                ..l.clone()
            };
            Some((turned, turned_road(editor, was.road)))
        })
        .collect();
    let was_main = main_line.built_from.as_ref().map(|was| was.road);
    let before = if was_main.is_some() {
        let refs: Vec<(&Line, Road)> = was.iter().map(|(l, r)| (l, *r)).collect();
        road_line::build_stage(&refs).ok().map(|b| b.image)
    } else {
        None
    };
    let old_ground = was_main
        .map(|was| was.from_above.map_or(was.ground, |a| a.0))
        .or_else(|| new_stage::looks_of(&editor.image).map(|(_, ground)| ground));
    let reference = before.clone().or_else(|| flat_reference(&editor.image));
    // What is not the stage as the player left it: faces taken away (not those a line cut: the line
    // makes them again) and faces the lines made.
    let made_by_lines: HashSet<u32> = editor
        .session
        .lines()
        .iter()
        .flat_map(|l| l.owned.iter().map(|o| o.face))
        .collect();
    let cut: HashSet<u32> = editor
        .session
        .lines()
        .iter()
        .flat_map(|l| l.replaced.iter().copied())
        .collect();
    let skip =
        |f: u32| made_by_lines.contains(&f) || (editor.session.is_removed(f) && !cut.contains(&f));
    // The ground sculpted since the stage was made is laid over the new ground (the faces of the
    // road's ground look are the ground, whatever look the player gave them since; a road with the
    // ground's look for its road itself cannot be told apart from it, and is made flat).
    let sculpted = if road.ground == road.road {
        0
    } else {
        let ground_faces = match (&reference, old_ground) {
            (Some(reference), Some(old_ground)) => Some(road_carry::ground_faces(
                &editor.image,
                &skip,
                reference,
                old_ground,
            )),
            _ => None,
        };
        let is_old_ground = |f: u32| match &ground_faces {
            Some(faces) if !faces.is_empty() => faces.contains(&f),
            _ => editor.image.faces.get(f as usize).is_some_and(|face| {
                rc2k_core::stage_edit::look::Look::of(face) == old_ground.unwrap_or(road.ground)
            }),
        };
        rc2k_core::stage_edit::sculpt::carry_heights(
            &editor.image,
            &is_old_ground,
            before.as_ref(),
            &old_ground.unwrap_or(road.ground),
            &mut built.image,
            &new_ground,
            rc2k_core::stage_edit::new_stage::HEIGHT * UNIT,
        )
    };
    let carried = match (reference, old_ground) {
        (Some(reference), Some(old_ground)) => road_carry::carry_work(
            &editor.image,
            &skip,
            &reference,
            (old_ground, new_ground),
            &mut built.image,
        ),
        _ => road_carry::Carried {
            unfit: true,
            ..road_carry::Carried::default()
        },
    };
    // The stage as it is now, to give back when the Apply is undone.
    let snapshot = match snapshot_of(editor) {
        Ok(snapshot) => snapshot,
        Err(why) => {
            editor.refuse(format!("not applied: {why}"));
            return;
        }
    };
    let made = || -> Result<_, String> {
        let extras = editor.extras_to_save()?;
        let file = built.image.to_file(&extras).map_err(|e| e.0)?;
        if file.len() > rc2k_core::race::loading::FIRST_PART {
            return Err(format!(
                "{} makes a course of {} bytes, the game's room for a course is {}: shorten the road or space its bends out",
                line.label(),
                file.len(),
                rc2k_core::race::loading::FIRST_PART
            ));
        }
        let mut lines = editor.session.lines().to_vec();
        let others: Vec<u32> = lines
            .iter()
            .filter(|l| !matches!(l.spec, Spec::Road(_)))
            .map(|l| l.id)
            .collect();
        // The lines tied to a road are laid along it as it is now (cut at the junctions and fords).
        let worked = road_line::tie_roads(&for_build).map_err(|e| e.0)?;
        let mut told: Vec<String> = Vec::new();
        for l in &mut lines {
            let Some(tie) = l.tie else { continue };
            let Some(at) = now.iter().position(|(r, _)| r.id == tie.road) else {
                told.push(format!(
                    "{}: its road line is gone, it stays where it is",
                    l.label()
                ));
                continue;
            };
            let tied = retie(&tie, &worked[at], &l.label()).map_err(|e| e.0)?;
            l.points = tied.points;
            told.extend(tied.notes);
        }
        for l in &mut lines {
            l.owned.clear();
            l.replaced.clear();
            l.made_for = None;
            if let Spec::Road(r) = l.spec
                && roads.iter().any(|b| b.id == l.id)
            {
                l.made_for = Some(l.fingerprint());
                l.built_from = Some(RoadMade {
                    points: l.points.clone(),
                    road: r,
                });
            }
        }
        let mut list = rc2k_core::stage_edit::edits::EditList::new(editor.stage);
        list.lines = lines;
        let side = rc2k_core::stage_edit::line_sidecar::make(&built.image, &list, &extras, &file)
            .map_err(|e| e.0)?;
        Ok((file, side, others, told))
    };
    match made() {
        Ok((file, side, others, told)) => {
            editor.rebase = Some(file);
            editor.rebase_lines = side;
            editor.keep_message = true;
            editor.apply_undo.push(snapshot);
            editor.apply_redo.clear();
            super::panel::sync_timeline(editor);
            editor
                .modes
                .timeline
                .made(rc2k_core::stage_edit::timeline::Owner::Apply);
            editor.carry_notes.clone_from(&carried.unplaced);
            let note = if others.is_empty() {
                String::new()
            } else {
                format!(
                    "; the stage's other {} line(s) are applied again on the new ground",
                    others.len()
                )
            };
            let note = if waiting > 0 {
                format!("{note}; {waiting} road line(s) with no road yet were left out")
            } else {
                note
            };
            let tied = if told.is_empty() {
                String::new()
            } else {
                format!("; {}", told.join("; "))
            };
            let note = format!("{note}{tied}");
            editor.reapply_lines = others;
            editor.refusal = None;
            let sculpt = if sculpted == 0 {
                String::new()
            } else {
                format!("; {sculpted} point(s) of the sculpted ground carried over")
            };
            let kept = if carried.is_empty() {
                String::new()
            } else {
                format!("; {}", carried.summary())
            };
            editor.message = format!(
                "{} built: the stage is made again, {:.0} m between the start line and the finish line, {} checkpoints, {} split(s){note}{sculpt}{kept} (Ctrl+Z takes it back)",
                line.label(),
                built.length,
                built.span,
                built.splits
            );
        }
        Err(why) => editor.refuse(format!("not applied: {why}")),
    }
}

/// The flat stage a stage made with New stage was, found from the looks and the length of the stage
/// as it is: what the road line's first Apply tells hand work from.
fn flat_reference(
    image: &rc2k_core::stage_edit::image::CourseImage,
) -> Option<rc2k_core::stage_edit::image::CourseImage> {
    use rc2k_core::stage_edit::new_stage::{FlatSpec, RUN_OUT, RUN_UP};
    let (road, ground) = new_stage::looks_of(image)?;
    let route =
        rc2k_core::stage_edit::check::route(image, rc2k_core::stage_edit::image::CHAIN).len();
    let span = route.checked_sub(RUN_UP + RUN_OUT + 1)?;
    new_stage::flat(FlatSpec { road, ground, span }).ok()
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
    .map_err(|e| e.0)?;
    Ok(super::state::ApplySnapshot { file, lines })
}

/// The editor goes on from `snapshot`, a stage as it was (the road line's Apply undone or redone).
fn go_to(editor: &mut Editor, snapshot: super::state::ApplySnapshot, message: &str) {
    editor.rebase = Some(snapshot.file);
    editor.rebase_lines = snapshot.lines;
    editor.reapply_lines.clear();
    editor.carry_notes.clear();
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
    if editor.rebase.is_some() || editor.apply_undo.is_empty() {
        return false;
    }
    let now = match snapshot_of(editor) {
        Ok(now) => now,
        Err(why) => {
            history_refused(editor, "taken back", &why);
            return true;
        }
    };
    let Some(before) = editor.apply_undo.pop() else {
        return false;
    };
    editor.apply_redo.push(now);
    go_to(
        editor,
        before,
        "undone: the road line's Apply; the stage is as it was (Ctrl+Y does it again)",
    );
    true
}

/// Redo when the session has no step to redo: the road line's Apply taken back is done again. When
/// the stage as it is now cannot be kept for Ctrl+Z, nothing is done again and no history is lost.
pub(super) fn redo_apply(editor: &mut Editor) -> bool {
    if editor.rebase.is_some() || editor.session.steps() != 0 || editor.apply_redo.is_empty() {
        return false;
    }
    let now = match snapshot_of(editor) {
        Ok(now) => now,
        Err(why) => {
            history_refused(editor, "done again", &why);
            return true;
        }
    };
    let Some(after) = editor.apply_redo.pop() else {
        return false;
    };
    editor.apply_undo.push(now);
    go_to(
        editor,
        after,
        "redone: the road line's Apply (Ctrl+Z takes it back)",
    );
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

/// The tool's part of the Item panel.
pub(super) fn options(ui: &Ui, editor: &mut Editor) {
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
             curve of any line in the view, or its name in the list below, to choose that line.",
        );
    }
    let road_off = road_unavailable(editor);
    if road_off.is_some() {
        // A kind that cannot be started is not the one the next click starts.
        editor.lines.road = false;
    }
    ui.text("The next click starts:");
    ui.same_line();
    if ui.radio_button_bool("walls", !editor.lines.poles && !editor.lines.road) {
        editor.lines.poles = false;
        editor.lines.road = false;
    }
    ui.same_line();
    if ui.radio_button_bool("poles", editor.lines.poles && !editor.lines.road) {
        editor.lines.poles = true;
        editor.lines.road = false;
    }
    ui.same_line();
    let chose = super::greyed::unless(ui, road_off, || {
        ui.radio_button_bool("the road", editor.lines.road)
    });
    if chose {
        editor.lines.road = true;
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
    let ids: Vec<(u32, String, bool)> = editor
        .session
        .lines()
        .iter()
        .map(|l| (l.id, l.label(), l.is_built()))
        .collect();
    if ids.is_empty() {
        ui.text_disabled("No lines yet.");
        if !editor.lines.poles && !editor.lines.road {
            {
                let _wrap = ui.push_text_wrap_pos(0.0);
                ui.text_disabled("Click the ground to start a wall; choose its look below.");
            }
            super::wall_presets::section(ui, editor, None);
        }
    }
    for (id, label, built) in ids {
        let text = format!(
            "{label}{}##line{id}",
            if built { "" } else { " (not applied)" }
        );
        if ui
            .selectable_config(text)
            .selected(editor.lines.current == Some(id))
            .build()
        {
            editor.lines.current = Some(id);
            editor.lines.selected.clear();
        }
    }
    let Some(line) = current(editor).cloned() else {
        return;
    };
    ui.separator();
    let _id = ui.push_id("line");
    ui.text(format!(
        "{}: {}",
        line.label(),
        super::words::count(line.points.len(), "point")
    ));
    match line.spec {
        Spec::Wall(f) => wall_options(ui, editor, &line, f),
        Spec::Poles(p) => pole_options(ui, editor, &line, p),
        Spec::Road(r) => road_options(ui, editor, &line, r),
    }
    if !matches!(line.spec, Spec::Road(_)) {
        super::lines_tie_ui::options(ui, editor, &line);
    }
    if line.tie.is_none() {
        points_options(ui, editor, &line);
    }
    if !matches!(line.spec, Spec::Road(_)) {
        let hand = editor.session.edited_by_hand(&editor.image, &line);
        ui.text(format!(
            "Faces made: {} ({} edited by hand, flagged red)",
            line.owned.len(),
            hand.len()
        ));
    }
    if let Some(why) = line.problem() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(WARNING, why);
    } else if !line.is_built() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            WARNING,
            "Not applied: the faces are of older points or settings.",
        );
    }
    if ui.button("Apply (Enter)") {
        apply(editor, line.id);
    }
    ui.same_line();
    if ui.button("Take the line away") {
        remove_current(editor);
    }
}

/// Makes road line `id` the stage's main road and every other road line a secondary road (one step).
fn set_main(editor: &mut Editor, id: u32) {
    let mut lines = editor.session.lines().to_vec();
    for l in &mut lines {
        if let Spec::Road(r) = l.spec {
            l.spec = Spec::Road(Road {
                main: l.id == id,
                ..r
            });
        }
    }
    set_lines(editor, lines);
}

/// A number of metres typed in place, taken when the field is left; `Some` when it was.
pub(super) fn metres_field(ui: &Ui, label: &str, millimetres: i32) -> Option<i32> {
    let mut typed = f64::from(millimetres) / 1000.0;
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    if let Ok(field) = ui.input_double_config(label).try_display_format("%.3f") {
        field.build(&mut typed);
    }
    ui.is_item_deactivated_after_edit()
        .then(|| (typed * 1000.0).round().clamp(-1.0e9, 1.0e9) as i32)
}

fn wall_options(ui: &Ui, editor: &mut Editor, line: &Line, fence: Wall) {
    // The quick way first: a look chosen by its picture; the settings by hand are under Customise.
    super::wall_presets::section(ui, editor, Some(fence));
    if fence.texture == 0 {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            WARNING,
            "This wall has no picture yet. Choose a look above, or pick the wall to copy (Move tool, its faces) and press \
             \"Take the layers from the picked wall\", or click a texture in the Textures list and \
             press \"Use the chosen texture\".",
        );
    }
    if ui.collapsing_header(
        "Customise the wall (make, pictures, height, columns)",
        TreeNodeFlags::empty(),
    ) {
        wall_customised(ui, editor, line, fence);
    }
}

/// The wall line's settings by hand.
fn wall_customised(ui: &Ui, editor: &mut Editor, line: &Line, fence: Wall) {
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
                height: mm,
                ..fence
            });
        });
    }
    fence_bands(ui, editor, fence);
    super::wall_presets::pattern_ui(ui, editor, fence);
    if let Some(mm) = metres_field(ui, "Post spacing (m)##fences", fence.spacing) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall {
                spacing: mm,
                ..fence
            });
        });
    }
    if let Some(mm) = metres_field(ui, "Thickness (m)##fencet", fence.thickness) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall {
                thickness: mm.max(0),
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
             points the fence follows the ground's edges, so that it cuts no face. Shown in blue \
             before Apply.",
        );
    }
    if fence.snap
        && let Some(mm) = metres_field(ui, "Reach (m)##fencer", fence.reach)
    {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall {
                reach: mm.clamp(LEAST_REACH, MOST_REACH),
                ..fence
            });
        });
    }
    let _ = line;
}

/// The stage's textures of the Trees list, the chosen texture first when it is one: the layers of a
/// tree wall.
fn tree_textures(editor: &Editor) -> Vec<u16> {
    let table = editor.texture_table();
    let mut trees: Vec<u16> = table
        .iter()
        .enumerate()
        .skip(1)
        .filter(|&(_, &kind)| kind != 0 && DefaultList::Trees.has(kind, &Facts::default()))
        .map(|(n, _)| n as u16)
        .collect();
    if let Some(chosen) = editor.chosen_texture
        && let Some(at) = trees.iter().position(|&t| t == chosen)
    {
        trees.rotate_left(at);
    }
    trees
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
    use rc2k_core::stage_edit::lines::WallBand;
    let found = faces
        .iter()
        .find_map(|&f| bands_of_wall(&editor.image, &editor.users, f).ok())?;
    let mm = |m: f64| (m * 1000.0).round() as i32;
    let mut now = base;
    now.height = mm(found.height).max(1);
    now.texture = found.look.texture;
    // A wall of the game is a row of thin faces, never a block.
    now.thickness = 0;
    now.pattern = Default::default();
    now.more = [WallBand::default(); rc2k_core::stage_edit::lines::MORE_BANDS];
    for (slot, b) in now.more.iter_mut().zip(&found.more) {
        *slot = WallBand {
            height: mm(b.height).max(1),
            texture: b.texture,
        };
    }
    Some(now)
}

/// The faces picked that are drawn and not taken away.
fn picked_faces(editor: &Editor) -> Vec<u32> {
    editor
        .selected
        .iter()
        .copied()
        .filter(|&f| {
            !editor.session.is_removed(f)
                && editor.image.faces.get(f as usize).is_some_and(is_drawn)
        })
        .collect()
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
fn wall_from_faces(editor: &mut Editor) {
    let faces = picked_faces(editor);
    if faces.is_empty() {
        editor.refuse("no line made: select faces first (a wall's faces, or the ground's)");
        return;
    }
    let unit = f64::from(UNIT);
    let run =
        rc2k_core::stage_edit::build::wall_foot_line(&editor.image, &faces).unwrap_or_else(|| {
            // The lowest corner of each place is the foot.
            let mut feet: std::collections::BTreeMap<(i32, i32), i32> =
                std::collections::BTreeMap::new();
            for &f in &faces {
                let Some(bytes) = editor.image.faces.get(f as usize) else {
                    continue;
                };
                for n in editor.image.face_points(bytes) {
                    if let Some([x, y, z]) = editor.shown(n) {
                        let low = feet.entry((x, z)).or_insert(y);
                        *low = (*low).min(y);
                    }
                }
            }
            let corners: Vec<[f64; 2]> = feet
                .keys()
                .map(|&(x, z)| [f64::from(x) / unit, f64::from(z) / unit])
                .collect();
            rc2k_core::stage_edit::lines::run_through(&corners)
        });
    if run.len() < 2 {
        editor.refuse("no line made: the faces selected have no two corners in different places");
        return;
    }
    let id = editor
        .session
        .lines()
        .iter()
        .map(|l| l.id)
        .max()
        .unwrap_or(0)
        + 1;
    let (wall, took) = new_wall(editor);
    // The corners are the picked faces' own: the line runs straight between them (corners, not a
    // curve) and stays off the ground's edges, which would lead it round other corners.
    let wall = Wall {
        snap: false,
        ..wall
    };
    let mut line = Line::new(id, Spec::Wall(wall));
    line.points = run
        .iter()
        .map(|c| {
            let mut point = LinePoint::new(
                (c[0] * 1000.0).round() as i32,
                (c[1] * 1000.0).round() as i32,
            );
            point.smooth = false;
            point
        })
        .collect();
    if line.points.len() > MOST_POINTS {
        editor.refuse(format!(
            "no line made: {} corners, a line has {MOST_POINTS} points at most",
            line.points.len()
        ));
        return;
    }
    let count = line.points.len();
    let mut lines = editor.session.lines().to_vec();
    lines.push(line);
    editor.lines.current = Some(id);
    editor.lines.selected.clear();
    set_lines(editor, lines);
    editor.refusal = None;
    editor.message = format!(
        "wall line {id} made through {count} corner(s) of {} face(s), straight between them (Snap is off); {}",
        faces.len(),
        took.unwrap_or_else(|| "choose its picture, then Apply".to_owned())
    );
}

fn pole_options(ui: &Ui, editor: &mut Editor, line: &Line, poles: Poles) {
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
        && ui.button(format!("Use object {kind} (chosen below)"))
    {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles { kind, ..poles });
        });
    }
    if let Some(mm) = metres_field(ui, "Spacing (m)##polesp", poles.spacing) {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles {
                spacing: mm,
                ..poles
            });
        });
    }
    if let Some(mm) = metres_field(ui, "Offset to the left (m)##poleso", poles.offset) {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles {
                offset: mm,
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
    super::tool_ui::object_grid(ui, editor);
    let _ = line;
}

/// The settings of the road line: the three looks, the widths and the spacing of the splits.
fn road_options(ui: &Ui, editor: &mut Editor, line: &Line, road: Road) {
    if road.main {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text("Main road: the stage's route, timed places, cameras and map are its.");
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
    }
    if !editor.carry_notes.is_empty() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            WARNING,
            "Hand work the last Apply could not place in the new stage (kept as it was where it could be):",
        );
        for note in &editor.carry_notes {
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
        edit(editor, |l, _| {
            l.spec = Spec::Road(Road {
                road: r,
                verge: v,
                ground: g,
                ..road
            });
        });
    }
    type Set = fn(Road, rc2k_core::stage_edit::look::Look) -> Road;
    let pickers: [(&str, rc2k_core::stage_edit::look::Look, Set); 3] = [
        ("Road", road.road, |r, look| Road { road: look, ..r }),
        ("Verge", road.verge, |r, look| Road { verge: look, ..r }),
        ("Ground", road.ground, |r, look| Road { ground: look, ..r }),
    ];
    for (name, look, set) in pickers {
        let _id = ui.push_id(name);
        look_picker(ui, editor, name, "none chosen", look, |editor, look| {
            edit(editor, |l, _| l.spec = Spec::Road(set(road, look)));
        });
    }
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
}

/// A look's picture, its texture number and the button that gives it the chosen texture. `none` says
/// what texture 0 is.
pub(super) fn look_picker(
    ui: &Ui,
    editor: &mut Editor,
    name: &str,
    none: &str,
    look: rc2k_core::stage_edit::look::Look,
    mut set: impl FnMut(&mut Editor, rc2k_core::stage_edit::look::Look),
) {
    let table = editor.texture_table();
    let side = ui.current_font_size() * 2.5;
    match super::browser::id_of_texture(editor, &table, look.texture)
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
    ui.same_line();
    ui.group(|| {
        ui.text(if look.texture == 0 {
            format!("{name}: {none}")
        } else {
            format!("{name}: texture {}", look.texture)
        });
        let chosen = editor
            .chosen_texture
            .filter(|&t| t != 0)
            .or((editor.new_look.texture != 0).then_some(editor.new_look.texture));
        let none_chosen = chosen
            .is_none()
            .then_some("click a texture in Textures first");
        if super::greyed::unless(ui, none_chosen, || ui.button("Use the chosen texture"))
            && let Some(texture) = chosen
        {
            set(
                editor,
                rc2k_core::stage_edit::look::Look { texture, ..look },
            );
        }
    });
    let mut number = i32::from(look.texture);
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    ui.input_int("Texture number##look", &mut number);
    if ui.is_item_deactivated_after_edit() {
        let table = editor.texture_table();
        match u16::try_from(number)
            .ok()
            .filter(|&t| t != 0 && table.get(usize::from(t)).is_some_and(|&k| k != 0))
        {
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
            edit(editor, |l, s| {
                for &k in s.iter() {
                    if let Some(p) = l.points.get_mut(k) {
                        p.smooth = false;
                    }
                }
            });
        }
        ui.same_line();
        if ui.button("Curves") {
            edit(editor, |l, s| {
                for &k in s.iter() {
                    if let Some(p) = l.points.get_mut(k) {
                        p.smooth = true;
                    }
                }
            });
        }
        ui.same_line();
    }
    if let Spec::Road(settings) = line.spec {
        bend_radius_options(ui, editor, line, &settings, &chosen);
        junction_corner_options(ui, editor, line, &chosen);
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
    if release {
        edit(editor, |l, s| {
            for &k in s.iter() {
                if let Some(p) = l.points.get_mut(k) {
                    p.height = None;
                }
            }
        });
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
        let mm = (typed * 1000.0).round().clamp(-1.0e9, 1.0e9) as i32;
        edit(editor, |l, s| {
            for &k in s.iter() {
                if let Some(p) = l.points.get_mut(k) {
                    p.height = Some(mm);
                }
            }
        });
    }
    if ui.is_mouse_clicked(MouseButton::Right) && ui.is_item_hovered() {
        editor.lines.height = 0.0;
    }
    if let (Spec::Road(settings), [k]) = (line.spec, chosen.as_slice()) {
        side_road_options(ui, editor, line, settings, *k);
        section_options(ui, editor, line, settings, *k);
        ford_options(ui, editor, line, *k);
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
    let mut typed = first
        .and_then(|p| p.radius)
        .map_or(0.0, |r| f64::from(r) / 1000.0);
    ui.new_line();
    let mut changed = false;
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    if let Ok(field) = ui
        .input_double_config("Bend radius (m, 0 none)##pointradius")
        .try_display_format("%.1f")
    {
        field.build(&mut typed);
    }
    changed |= ui.is_item_deactivated_after_edit();
    let mut dragged = editor
        .lines
        .radius_drag
        .unwrap_or(typed.min(SLIDER_MOST_RADIUS) as f32);
    ui.set_next_item_width(ui.current_font_size() * 14.0);
    let moved = ui
        .slider_config("Drag##pointradiusslider", 0.0f32, SLIDER_MOST_RADIUS as f32)
        .try_display_format("%.1f m")
        .is_ok_and(|slider| slider.build(&mut dragged));
    if moved {
        // Between none and the least the slider rests at the least: a smaller radius is refused.
        let least = least as f32;
        if dragged > 0.0 && dragged < least {
            dragged = least;
        }
        editor.lines.radius_drag = Some(dragged);
    }
    if ui.is_item_deactivated_after_edit() {
        typed = f64::from(dragged);
        changed = true;
        editor.lines.radius_drag = None;
    }
    if changed {
        let mm = (typed * 1000.0).round().clamp(0.0, 1.0e9) as i32;
        edit(editor, |l, s| {
            for &k in s.iter() {
                if let Some(p) = l.points.get_mut(k) {
                    p.radius = (mm > 0).then_some(mm);
                    // A point is a bend or a square corner, not both.
                    if mm > 0 {
                        p.corner = None;
                    }
                }
            }
        });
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
         {SLIDER_MOST_RADIUS:.0} m, the field further). The least radius is {least:.1} m for this \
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
        let mm = (kerb.max(0.0) * 1000.0).round().min(1.0e9) as i32;
        edit(editor, |l, s| {
            for &k in s.iter() {
                if let Some(p) = l.points.get_mut(k) {
                    p.corner = on.then_some(mm);
                    if on {
                        p.radius = None;
                    }
                }
            }
        });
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

/// The most the bend radius slider reaches, in metres (the field takes more).
const SLIDER_MOST_RADIUS: f64 = 100.0;

/// The pictures a new sidewalk starts with: the stage's textures of the kerb's face and the
/// sidewalk's top (kerb first), brought in from a game stage that has them when the stage has not.
fn default_sidewalk_pictures(editor: &mut Editor) -> Option<(u16, u16)> {
    use rc2k_core::stage_edit::road_sections::{KERB_KIND, PICTURES_FROM, SIDEWALK_KIND};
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
    Some((slot_of(editor, KERB_KIND)?, slot_of(editor, SIDEWALK_KIND)?))
}

/// The section in force at point `k` of a road line: the last one that starts at or before it, else
/// the line's own settings.
fn section_in_force(line: &Line, road: Road, k: usize) -> RoadSection {
    line.points
        .iter()
        .take(k + 1)
        .rev()
        .find_map(|p| p.section)
        .unwrap_or_else(|| RoadSection::of_road(&road))
}

/// The chosen point's section of a road line: the button that starts one (from what is in force
/// there) or its looks, widths and sidewalks, and the button that takes it away.
fn section_options(ui: &Ui, editor: &mut Editor, line: &Line, road: Road, k: usize) {
    ui.separator();
    let Some(section) = line.points.get(k).and_then(|p| p.section) else {
        super::hint::note(
            ui,
            "No section starts at this point.",
            "No section starts at this point: the road is as the point before it (or the line) has it.",
        );
        if ui.button("Start a section here") {
            let now = section_in_force(line, road, k);
            edit(editor, |l, _| {
                if let Some(p) = l.points.get_mut(k) {
                    p.section = Some(now);
                }
            });
        }
        return;
    };
    ui.text(format!("A section starts at point {}:", k + 1));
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
    {
        let _id = ui.push_id("section road");
        look_picker(
            ui,
            editor,
            "Road",
            "none chosen",
            section.road,
            |editor, look| {
                set(editor, &|s| s.road = look);
            },
        );
    }
    {
        let _id = ui.push_id("section verge");
        look_picker(
            ui,
            editor,
            "Verge",
            "none chosen",
            section.verge,
            |editor, look| {
                set(editor, &|s| s.verge = look);
            },
        );
    }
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
            let first = sides != Sides::None && section.sidewalks.look.texture == 0;
            let pictures = if first {
                default_sidewalk_pictures(editor)
            } else {
                None
            };
            set(editor, &|s| {
                s.sidewalks.sides = sides;
                if first {
                    // Its picture runs along the road.
                    s.sidewalks.look.kind = 4;
                    if let Some((kerb, top)) = pictures {
                        s.sidewalks.look.texture = top;
                        s.sidewalks.kerb_look = Some(Look {
                            kind: 4,
                            texture: kerb,
                            ..Look::default()
                        });
                    }
                }
            });
        }
    }
    if section.sidewalks.sides != Sides::None {
        if let Some(mm) = metres_field(ui, "Kerb height (m)##seckerb", section.sidewalks.kerb) {
            set(editor, &|s| s.sidewalks.kerb = mm);
        }
        if let Some(mm) = metres_field(ui, "Sidewalk width (m)##secwalkw", section.sidewalks.width)
        {
            set(editor, &|s| s.sidewalks.width = mm);
        }
        {
            let _id = ui.push_id("section sidewalk");
            look_picker(
                ui,
                editor,
                "Sidewalk picture (the top)",
                "none chosen",
                section.sidewalks.look,
                |editor, look| {
                    set(editor, &|s| s.sidewalks.look = look);
                },
            );
        }
        {
            let _id = ui.push_id("section kerb");
            look_picker(
                ui,
                editor,
                "Kerb picture (the side)",
                "the sidewalk's",
                section.sidewalks.kerb_look.unwrap_or(Look {
                    texture: 0,
                    ..section.sidewalks.look
                }),
                |editor, look| {
                    set(editor, &|s| s.sidewalks.kerb_look = Some(look));
                },
            );
            if section.sidewalks.kerb_look.is_some() && ui.button("Kerb as the sidewalk's") {
                set(editor, &|s| s.sidewalks.kerb_look = None);
            }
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
    let id = editor
        .session
        .lines()
        .iter()
        .map(|l| l.id)
        .max()
        .unwrap_or(0)
        + 1;
    let mut side = Line::new(
        id,
        Spec::Road(Road {
            main: false,
            ..road
        }),
    );
    side.points.push(LinePoint::new(point.x, point.z));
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

/// The chosen point's ford of a road line: the button that makes one (the road dips under water
/// there) or its length, depth, bank and water, and the button that takes it away.
fn ford_options(ui: &Ui, editor: &mut Editor, line: &Line, k: usize) {
    ui.separator();
    let Some(ford) = line.points.get(k).and_then(|p| p.ford) else {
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
    use rc2k_core::stage_edit::lines::WallBand;
    let used = fence.more_bands().len();
    ui.text(format!("Layers above the first: {used}"));
    for k in 0..used {
        let _id = ui.push_id(1000 + k as i32);
        let band = fence.more[k];
        if let Some(mm) = metres_field(ui, "high (m)", band.height) {
            edit(editor, |l, _| {
                let mut now = fence;
                now.more[k].height = mm.max(1);
                l.spec = Spec::Wall(now);
            });
        }
        let mut number = i32::from(band.texture);
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        ui.input_int("texture", &mut number);
        if ui.is_item_deactivated_after_edit() {
            let table = editor.texture_table();
            match u16::try_from(number)
                .ok()
                .filter(|&t| t != 0 && table.get(usize::from(t)).is_some_and(|&kind| kind != 0))
            {
                Some(t) => edit(editor, |l, _| {
                    let mut now = fence;
                    now.more[k].texture = t;
                    l.spec = Spec::Wall(now);
                }),
                None => editor.refuse(format!(
                    "not changed: the stage's list has no texture {number}"
                )),
            }
        }
        if ui.button("Take this layer away") {
            edit(editor, |l, _| {
                let mut now = fence;
                for j in k..now.more.len() - 1 {
                    now.more[j] = now.more[j + 1];
                }
                let last = now.more.len() - 1;
                now.more[last] = WallBand::default();
                l.spec = Spec::Wall(now);
            });
        }
    }
    {
        let _off = ui.begin_disabled_with_cond(used + 1 >= MOST_BANDS);
        if ui.button("Add a layer (with the chosen texture)") {
            let texture = editor
                .chosen_texture
                .filter(|&t| t != 0)
                .unwrap_or(fence.texture);
            edit(editor, |l, _| {
                let mut now = fence;
                now.more[used] = WallBand {
                    height: 1000,
                    texture,
                };
                l.spec = Spec::Wall(now);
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
