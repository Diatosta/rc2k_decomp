//! The Lines tool's rules that need no window: where a line's points are shown and how they are
//! chosen, moved, raised, put in and taken away, the settings a new line starts with, what a line
//! builds on the stage as the editor holds it, and what the tool says. The program
//! (`rc2k_decomp::editor::lines`) reads the mouse, draws, and calls these.

use super::EditError;
use super::build::PickedBands;
use super::default_lists::{DefaultList, Facts};
use super::image::{CourseImage, FaceBytes, MARKER, Point, UNIT, dword, is_drawn};
use super::land_ease::{self, PointLand};
use super::lines::{
    Ground, Line, LinePoint, MORE_BANDS, MOST_POINTS, Made, Poles, Spec, Wall, WallBand,
    build_poles, build_wall, in_world_box, nearest_segment, run_through,
};
use super::lines_follow::CornerGraph;
use super::look::Look;
use super::new_stage;
use super::road_blend::PictureBlend;
use super::road_height;
use super::road_line::{self, Road};
use super::road_looks::{PictureTurn, Strip};
use super::road_over;
use super::road_route::{RoadEnds, RouteEnd};
use super::road_sections::{RoadSection, Sides};
use super::session::{Applied, Session};
use super::stream::{RoadRef, Stream, build_stream};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub mod other_lines;

/// Millimetres in a metre.
const MM: f64 = 1000.0;
/// How far above the ground a line's curve is drawn, in millimetres.
pub const DRAWN_ABOVE: i32 = 150;
/// How far apart the curve is drawn, in metres.
pub const DRAWN_STEP: f64 = 1.0;
/// The most samples of one line drawn.
pub const MOST_DRAWN: usize = 6000;
/// The most a length typed in metres is taken for, in millimetres.
const MOST_TYPED: f64 = 1.0e9;
/// The height a layer added to a wall starts with, in millimetres.
pub const NEW_LAYER: i32 = 1000;
/// The way a new sidewalk's pictures are laid: along the road.
const ALONG_THE_ROAD: u8 = 4;

/// The number a new line takes: one past the highest among `lines` and `held`, the numbers that
/// are still spoken for with no line of theirs (a mode's document keeps what a line made under
/// the line's number, so a new line with that number would take those entries for its own and
/// take them away at its first Apply). A file's lines are held to `lines::MOST_ID`, so this does
/// not run over.
pub fn next_id(lines: &[Line], held: impl IntoIterator<Item = u32>) -> u32 {
    lines
        .iter()
        .map(|l| l.id)
        .chain(held)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

/// Millimetres as the course's fixed-point units.
pub fn fixed_point(mm: i32) -> i32 {
    (i64::from(mm) * i64::from(UNIT) / 1000) as i32
}

/// The course's fixed-point units as whole millimetres.
pub fn millimetres(fixed: i32) -> i32 {
    (i64::from(fixed) * 1000 / i64::from(UNIT)) as i32
}

/// Metres typed in a field as millimetres.
pub fn typed_millimetres(metres: f64) -> i32 {
    (metres * MM).round().clamp(-MOST_TYPED, MOST_TYPED) as i32
}

/// A bend radius typed in metres as millimetres (none below 0).
pub fn typed_radius(metres: f64) -> i32 {
    (metres * MM).round().clamp(0.0, MOST_TYPED) as i32
}

/// A kerb radius typed in metres as millimetres (none below 0, the most a road's kerbs have above).
pub fn typed_kerb(metres: f64) -> i32 {
    let (least, most) = road_line::KERB_RADII.into_inner();
    (metres * MM)
        .round()
        .clamp(f64::from(least), f64::from(most)) as i32
}

/// A blend length typed in metres as millimetres (within `road_line::BLEND_LENGTHS`).
pub fn typed_blend(metres: f64) -> i32 {
    let (least, most) = road_line::BLEND_LENGTHS.into_inner();
    (metres * MM)
        .round()
        .clamp(f64::from(least), f64::from(most)) as i32
}

/// The most a bend or kerb radius slider reaches, in metres (the field takes more).
pub const SLIDER_MOST_RADIUS: f64 = 100.0;
/// The heights a height slider covers, in metres (the stage's flat ground is 10; the field takes more).
pub const SLIDER_HEIGHTS: (f64, f64) = (-20.0, 100.0);

/// The widths a road width slider covers, in metres: all the road can have.
pub fn slider_widths() -> (f64, f64) {
    let (least, most) = road_line::HALF_WIDTHS.into_inner();
    (f64::from(least) * 2.0 / MM, f64::from(most) * 2.0 / MM)
}

/// Where the bend radius slider rests when dragged to `dragged` metres on a road whose least radius
/// is `least`: between none and the least it rests at the least (a smaller radius is refused).
pub fn slider_rest(dragged: f32, least: f32) -> f32 {
    if dragged > 0.0 && dragged < least {
        least
    } else {
        dragged
    }
}

/// The step, in metres, the curve of a line `length` metres long is drawn with.
pub fn drawn_step(length: f64) -> f64 {
    DRAWN_STEP.max(length / MOST_DRAWN as f64)
}

/// A height in millimetres lifted by `lift` metres.
pub fn lifted(mm: i32, lift: f64) -> i32 {
    (f64::from(mm) + lift * MM)
        .round()
        .clamp(f64::from(i32::MIN / 2), f64::from(i32::MAX / 2)) as i32
}

/// The place of a point of a line in the course's units, `lift` metres above where it stands: at
/// its fixed height, else on the ground, else on the ground's floor.
pub fn world(ground: &Ground, p: &LinePoint, lift: f64) -> Point {
    let [x, z] = p.metres();
    let y = p
        .height
        .map(|h| f64::from(h) / MM)
        .or_else(|| ground.at(x, z).map(|g| g.0))
        .unwrap_or(ground.floor());
    let unit = f64::from(UNIT);
    [
        (x * unit).round() as i32,
        ((y + lift) * unit).round() as i32,
        (z * unit).round() as i32,
    ]
}

/// The place `p` (metres) on the ground, a little above it, for drawing.
pub fn draped(ground: &Ground, p: [f64; 2]) -> Point {
    let y = ground.at(p[0], p[1]).map_or_else(
        || (ground.floor() * f64::from(UNIT)).round() as i32,
        |g| (g.0 * f64::from(UNIT)).round() as i32,
    );
    [
        (p[0] * f64::from(UNIT)).round() as i32,
        y.saturating_add(fixed_point(DRAWN_ABOVE)),
        (p[1] * f64::from(UNIT)).round() as i32,
    ]
}

/// The place `p` (metres) at `height` metres, a little above it, for drawing.
pub fn raised(p: [f64; 2], height: f64) -> Point {
    [
        (p[0] * f64::from(UNIT)).round() as i32,
        ((height * f64::from(UNIT)).round() as i32).saturating_add(fixed_point(DRAWN_ABOVE)),
        (p[1] * f64::from(UNIT)).round() as i32,
    ]
}

/// Where a line of sight from `origin` along `direction` (metres) meets the level plane at
/// `height`, in whole millimetres; `None` when it looks away from it or along it.
pub fn on_plane(origin: [f64; 3], direction: [f64; 3], height: f64) -> Option<[i32; 2]> {
    let t = (height - origin[1]) / direction[1];
    if !t.is_finite() || t <= 0.0 {
        return None;
    }
    let mm = |v: f64| in_world_box((v * MM).round().clamp(-1.0e9, 1.0e9) as i32);
    Some([
        mm(origin[0] + direction[0] * t),
        mm(origin[2] + direction[2] * t),
    ])
}

/// Line `line`'s wall settings when it is a wall that snaps to the ground's corners.
pub fn snapping(line: &Line) -> Option<Wall> {
    match line.spec {
        Spec::Wall(f) if f.snap && line.tie.is_none() => Some(f),
        _ => None,
    }
}

/// The place (millimetres) of the corner of the ground nearest to `at` within the wall's reach.
pub fn corner_of(graph: &CornerGraph, wall: &Wall, at: [i32; 2]) -> Option<[i32; 2]> {
    let metres = [f64::from(at[0]) / MM, f64::from(at[1]) / MM];
    let (_, c) = graph.corner_near(metres, f64::from(wall.reach) / MM)?;
    Some([(c[0] * MM).round() as i32, (c[1] * MM).round() as i32])
}

/// The point (by its place in the line) whose place on the window, among `places`, is nearest to
/// `at` within `reach` pixels.
pub fn nearest_within(
    places: impl IntoIterator<Item = (usize, [f32; 2])>,
    at: [f32; 2],
    reach: f32,
) -> Option<usize> {
    places
        .into_iter()
        .filter_map(|(k, w)| {
            let d = ((w[0] - at[0]).powi(2) + (w[1] - at[1]).powi(2)).sqrt();
            (d <= reach).then_some((k, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// A press on point `k`: with Shift it is chosen or let go beside the others; without, it becomes
/// the only one chosen unless it is among the chosen already (which a drag then moves together).
pub fn press_point(selected: &mut BTreeSet<usize>, k: usize, shift: bool) {
    if shift {
        if !selected.remove(&k) {
            selected.insert(k);
        }
    } else if !selected.contains(&k) {
        *selected = BTreeSet::from([k]);
    }
}

/// A drag of points in progress: the points moved with their places (millimetres) when it began
/// and how far the mouse has taken them, or the heights (millimetres) they were shown at and the
/// lift in metres.
#[derive(Clone, Copy, Debug)]
pub struct Dragged<'a> {
    pub points: &'a [(usize, [i32; 2])],
    pub offset: [i32; 2],
    pub heights: Option<(&'a [(usize, i32)], f64)>,
}

/// `points` as they are shown while `drag` moves some of them.
pub fn shown_points(points: &[LinePoint], drag: &Dragged) -> Vec<LinePoint> {
    let mut points = points.to_vec();
    for &(k, [x, z]) in drag.points {
        if let Some(p) = points.get_mut(k) {
            p.x = in_world_box(x.saturating_add(drag.offset[0]));
            p.z = in_world_box(z.saturating_add(drag.offset[1]));
        }
    }
    if let Some((heights, lift)) = drag.heights {
        for &(k, mm) in heights {
            if let Some(p) = points.get_mut(k) {
                p.height = Some(lifted(mm, lift));
            }
        }
    }
    points
}

/// The points `moved` (each with the place it had) of `line` put `offset` further; on a wall that
/// snaps (`snap`: the ground's corners and the wall's settings) each goes to the corner near it,
/// but for a point the line leaves free.
pub fn move_points(
    line: &mut Line,
    moved: &[(usize, [i32; 2])],
    offset: [i32; 2],
    snap: Option<(&CornerGraph, &Wall)>,
) {
    for &(k, [x, z]) in moved {
        if let Some(p) = line.points.get_mut(k) {
            p.x = in_world_box(x.saturating_add(offset[0]));
            p.z = in_world_box(z.saturating_add(offset[1]));
            if let Some((graph, wall)) = snap
                && !p.free
                && let Some([x, z]) = corner_of(graph, wall, [p.x, p.z])
            {
                p.x = x;
                p.z = z;
            }
        }
    }
}

/// The points `chosen` of `line` snapped to the ground's corners (`snap`) or left free where they
/// are. A point snapped again goes to the corner near it (`graph`, the wall's settings), when one is
/// within the reach. Only a wall that snaps has points to free: refused for any other line.
pub fn snap_points(
    line: &mut Line,
    chosen: &BTreeSet<usize>,
    snap: bool,
    graph: &CornerGraph,
) -> Result<String, EditError> {
    let Some(wall) = snapping(line) else {
        return Err(EditError::new(
            "only a wall line that snaps to the ground's corners has points to snap or free (turn the wall's Snap on)",
        ));
    };
    let mut changed = 0;
    for &k in chosen {
        let Some(p) = line.points.get_mut(k) else {
            continue;
        };
        if p.free == !snap {
            continue;
        }
        p.free = !snap;
        changed += 1;
        if snap && let Some([x, z]) = corner_of(graph, &wall, [p.x, p.z]) {
            p.x = x;
            p.z = z;
        }
    }
    let counted = if changed == 1 {
        "1 point".to_owned()
    } else {
        format!("{changed} points")
    };
    Ok(if snap {
        format!("{counted} snapped to the ground's corners (Apply builds the line again)")
    } else {
        format!(
            "{counted} left free: laid as a wall that does not snap (Apply builds the line again)"
        )
    })
}

/// The points of `heights` (each with the height it was shown at, millimetres) fixed `lift` metres
/// higher; a road's points keep to the heights a road may have.
pub fn raise_points(line: &mut Line, heights: &[(usize, i32)], lift: f64, road: bool) {
    // A stream's water follows the ground: its points fix no height.
    if matches!(line.spec, Spec::Stream(_)) {
        return;
    }
    for &(k, from) in heights {
        if let Some(p) = line.points.get_mut(k) {
            let mut now = lifted(from, lift);
            if road {
                now = now.clamp(*road_line::HEIGHTS.start(), *road_line::HEIGHTS.end());
            }
            fix_height(p, now, road);
        }
    }
}

/// Point `p` fixes its height at `mm`: a road's point that had none starts as a bump (a point with
/// a height keeps its kind; the heights of other lines are not bumps).
fn fix_height(p: &mut LinePoint, mm: i32, road: bool) {
    p.bump |= road && p.height.is_none();
    p.height = Some(mm);
}

/// What is said when points (`counted`: their count in words, "2 points") were raised or lowered by
/// `lift` metres.
pub fn raised_message(counted: &str, lift: f64) -> String {
    format!(
        "{counted} {} {:.2} m (Apply builds the line again)",
        if lift > 0.0 {
            "raised by"
        } else {
            "lowered by"
        },
        lift.abs()
    )
}

/// Where in `points` a point clicked at `at` (metres) goes: after the segment's first point when the
/// click is within `wide` metres of the curve, else (`None`) at the line's end.
pub fn place_in_line(points: &[LinePoint], at: [f64; 2], wide: f64) -> Option<usize> {
    nearest_segment(points, at)
        .filter(|&(_, d)| d <= wide)
        .map(|(k, _)| k + 1)
}

/// `point` put into `line` at `inside` (its end when `None`) and made the one chosen; what is said.
pub fn put_point(
    line: &mut Line,
    selected: &mut BTreeSet<usize>,
    point: LinePoint,
    inside: Option<usize>,
) -> String {
    let count = line.points.len();
    let k = inside.unwrap_or(count);
    line.points.insert(k, point);
    if inside.is_some() {
        keep_stretch_height(line, k);
    }
    *selected = BTreeSet::from([k]);
    match inside {
        Some(k) => format!("point {} put into the line", k + 1),
        None => format!("point {} added at the line's end", count + 1),
    }
}

/// A point just put into a road line (at `k`) between two bump points takes the height the road has
/// there, as a bump of the same stretch: left free it would cut the stretch in two, and the road
/// would ease back to the ground between them.
fn keep_stretch_height(line: &mut Line, k: usize) {
    let Spec::Road(road) = line.spec else { return };
    let bump_at = |at: Option<usize>| {
        at.and_then(|i| line.points.get(i))
            .is_some_and(|p| p.height.is_some() && p.bump)
    };
    if !bump_at(k.checked_sub(1)) || !bump_at(Some(k + 1)) || line.points[k].height.is_some() {
        return;
    }
    if let Some(facts) = road_line::point_facts(line, &road, k) {
        let point = &mut line.points[k];
        point.height = Some(typed_millimetres(facts.height));
        point.bump = true;
    }
}

/// The line other than `current` whose curve is nearest to `at` (metres) within `wide`; none when
/// the current line's own curve is within it (the click is that line's).
pub fn line_by_curve(lines: &[Line], current: Option<u32>, at: [f64; 2], wide: f64) -> Option<u32> {
    let near = |l: &Line| nearest_segment(&l.points, at).is_some_and(|(_, d)| d <= wide);
    if lines
        .iter()
        .find(|l| Some(l.id) == current)
        .is_some_and(near)
    {
        return None;
    }
    lines
        .iter()
        .filter(|l| Some(l.id) != current)
        .filter_map(|l| Some((l.id, nearest_segment(&l.points, at)?.1)))
        .filter(|&(_, d)| d <= wide)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// The chosen points are taken out of `line`; none is chosen after.
pub fn remove_points(line: &mut Line, selected: &mut BTreeSet<usize>) {
    let keep: Vec<LinePoint> = line
        .points
        .iter()
        .enumerate()
        .filter(|(k, _)| !selected.contains(k))
        .map(|(_, p)| *p)
        .collect();
    line.points = keep;
    // A section at the new first point is the road's first section from now on.
    line.settle_first_section();
    selected.clear();
}

/// Each chosen point of `line` changed by `change`.
pub fn each_chosen(line: &mut Line, selected: &BTreeSet<usize>, change: impl Fn(&mut LinePoint)) {
    for &k in selected {
        if let Some(p) = line.points.get_mut(k) {
            change(p);
        }
    }
}

/// The chosen points are corners (`false`) or curve smoothly (`true`).
pub fn set_smooth(line: &mut Line, selected: &BTreeSet<usize>, smooth: bool) {
    each_chosen(line, selected, |p| p.smooth = smooth);
}

/// The chosen points' heights are fixed at `height` millimetres, or follow the ground (`None`).
pub fn set_height(line: &mut Line, selected: &BTreeSet<usize>, height: Option<i32>) {
    let road = matches!(line.spec, Spec::Road(_));
    // A stream's water follows the ground: its points fix no height.
    if height.is_some() && matches!(line.spec, Spec::Stream(_)) {
        return;
    }
    each_chosen(line, selected, |p| match height {
        Some(mm) => fix_height(p, mm, road),
        None => {
            p.height = None;
            p.bump = false;
            p.reach_before = None;
            p.reach_after = None;
        }
    });
}

/// The chosen points that fix a height are bumps (`true`: the height eases back over their reach)
/// or slope to the next point that fixes one.
pub fn set_bump(line: &mut Line, selected: &BTreeSet<usize>, bump: bool) {
    each_chosen(line, selected, |p| {
        if p.height.is_some() {
            p.bump = bump;
        }
    });
}

/// Which side of a bump a reach is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReachSide {
    Before,
    After,
}

/// The chosen points' bump reach on `side` is `mm` millimetres (the default one when it is that).
pub fn set_reach(line: &mut Line, selected: &BTreeSet<usize>, side: ReachSide, mm: i32) {
    let mm = mm.clamp(*road_height::REACHES.start(), *road_height::REACHES.end());
    let value = (mm != road_height::DEFAULT_REACH).then_some(mm);
    each_chosen(line, selected, |p| match side {
        ReachSide::Before => p.reach_before = value,
        ReachSide::After => p.reach_after = value,
    });
}

/// A reach typed in metres, in millimetres.
pub fn typed_reach(metres: f64) -> i32 {
    let (least, most) = road_height::REACHES.into_inner();
    (metres * 1000.0)
        .round()
        .clamp(f64::from(least), f64::from(most)) as i32
}

/// The chosen points of a road line bend with a radius of `mm` millimetres (0 is none). A point is
/// a bend or a square corner, not both.
pub fn set_radius(line: &mut Line, selected: &BTreeSet<usize>, mm: i32) {
    each_chosen(line, selected, |p| {
        p.radius = (mm > 0).then_some(mm);
        if mm > 0 {
            p.corner = None;
        }
    });
}

/// The chosen points of a road line are square junction corners with a kerb radius of `mm`
/// millimetres (`on`), or are not. A point is a bend or a square corner, not both.
pub fn set_corner(line: &mut Line, selected: &BTreeSet<usize>, on: bool, mm: i32) {
    each_chosen(line, selected, |p| {
        p.corner = on.then_some(mm);
        if on {
            p.radius = None;
        }
    });
}

/// The chosen points of a road line (its ends) ease into a junction over `mm` millimetres.
pub fn set_junction_blend(line: &mut Line, selected: &BTreeSet<usize>, mm: i32) {
    each_chosen(line, selected, |p| p.junction_blend = Some(mm));
}

/// The blend length, in millimetres, point `k` of road line `line` shows in its field if it is an
/// end of the line (its own, else the default every end has).
pub fn junction_blend_field(line: &Line, k: usize) -> Option<i32> {
    let ends = k == 0 || k + 1 == line.points.len();
    let p = line.points.get(k).filter(|_| ends)?;
    Some(p.junction_blend.unwrap_or(road_line::DEFAULT_BLEND_LENGTH))
}

/// Why a line that is not a road is not turned round.
const NOT_A_ROAD: &str = "only a road line has a direction to turn round";

/// Why the road line `line` cannot have its race direction reversed (`reverse`), if it cannot: only
/// the main road has a direction (the start, the finish, the route and the timed places are laid
/// along it).
pub fn why_not_reversed(line: &Line) -> Option<String> {
    let Spec::Road(road) = line.spec else {
        return Some(NOT_A_ROAD.to_owned());
    };
    if !road.main {
        return Some(
            "only the main road has a race direction (a secondary road has no start or finish)"
                .to_owned(),
        );
    }
    None
}

/// The section as a driver going the other way along the road has it: the ground and the sidewalk
/// on the left are on the right, and the pictures' turns are mirrored along the road so that they
/// lie the same way on the ground.
fn mirrored_section(mut s: RoadSection) -> RoadSection {
    std::mem::swap(&mut s.ground_left, &mut s.ground_right);
    s.swap_sides();
    s.sidewalks.sides = match s.sidewalks.sides {
        Sides::Left => Sides::Right,
        Sides::Right => Sides::Left,
        other => other,
    };
    s.turns = s.turns.reversed_along();
    if let Some(left) = &mut s.sidewalks.left {
        left.turn = left.turn.reversed_along();
        left.kerb_turn = left.kerb_turn.reversed_along();
    }
    s
}

/// The main road line with its race direction reversed: the same road, its first point the last,
/// so the start and the finish swap (the timed places, the checkpoints, the cameras and the route
/// follow when the road is applied again). A point keeps its height (and bump, its reach turned
/// round), bend, kerb radius, ford and split mark; a section, which holds from its point on, now
/// holds from the point at its far end, with its sides swapped and its pictures' turns mirrored
/// (the road's own looks before the first section take the place of what it had); a gap before a
/// point is now after it. Refused with the reason (`why_not_reversed`).
pub fn reverse(line: &mut Line) -> Result<(), String> {
    if let Some(why) = why_not_reversed(line) {
        return Err(why);
    }
    turn_round(line)
}

/// A road line with its points the other way round (`reverse` without the main road's rule: a
/// secondary road is turned round to be joined to another line).
pub(super) fn turn_round(line: &mut Line) -> Result<(), String> {
    let Spec::Road(mut road) = line.spec else {
        return Err(NOT_A_ROAD.to_owned());
    };
    let n = line.points.len();
    // The stretches of the road with their section, as (first point, last point, section): the
    // road's first section up to the next.
    let mut spans: Vec<(usize, usize, RoadSection)> = Vec::new();
    let mut from = 0;
    let mut current = road.first;
    for (k, p) in line.points.iter().enumerate().skip(1) {
        if let Some(section) = p.section {
            spans.push((from, k, current));
            from = k;
            current = section;
        }
    }
    spans.push((from, n.saturating_sub(1), current));
    let gaps: Vec<bool> = line.points.iter().map(|p| p.gap).collect();
    line.points.reverse();
    for p in &mut line.points {
        p.section = None;
        p.gap = false;
        // What was before a bump is after it, and the start line is where the finish was.
        std::mem::swap(&mut p.reach_before, &mut p.reach_after);
        p.route_end = p.route_end.map(RouteEnd::other);
    }
    for k in 1..n {
        line.points[n - k].gap = gaps[k];
    }
    // A section's picture blend is the one into it from the section before: turned round, the
    // blend at a change of sections is the one that was into the section after it.
    let blends: Vec<PictureBlend> = spans.iter().map(|s| s.2.blend).collect();
    let last_span = spans.len() - 1;
    for (k, (first, last, section)) in spans.into_iter().enumerate() {
        // A stretch with no length has no section to start (a section at the last point).
        if first != last {
            let blend = if k == last_span {
                PictureBlend::default()
            } else {
                blends[k + 1]
            };
            line.points[n - 1 - last].section = Some(RoadSection {
                blend,
                ..mirrored_section(section)
            });
        }
    }
    // The stretch that ended at the last point begins the line now: its section is the first.
    match line.points.first_mut().and_then(|p| p.section.take()) {
        Some(first) => road.first = first,
        None => {
            road.first = RoadSection {
                blend: PictureBlend::default(),
                ..mirrored_section(road.first)
            }
        }
    }
    line.spec = Spec::Road(road);
    Ok(())
}

/// The kerb radius, in millimetres, point `k` of road line `line` shows in its fields, if it has
/// one: a square corner's, and the one at either end of a secondary road, which is the radius of
/// the kerbs where the road meets another (the junction palette's until one is set).
pub fn kerb_field(line: &Line, road: &Road, k: usize) -> Option<i32> {
    let p = line.points.get(k)?;
    let ends = k == 0 || k + 1 == line.points.len();
    if ends && !road.main {
        Some(p.corner.unwrap_or(road_line::DEFAULT_KERB_RADIUS))
    } else {
        p.corner
    }
}

/// The chosen points of the main road are splits (`on`) or not: a timed place of the stage there,
/// besides the ones its spacing makes. The ends of a line are the start and the finish and take
/// none.
pub fn set_split(line: &mut Line, selected: &BTreeSet<usize>, on: bool) {
    let last = line.points.len().saturating_sub(1);
    let ends: BTreeSet<usize> = [0, last].into();
    let inner: BTreeSet<usize> = selected.difference(&ends).copied().collect();
    each_chosen(line, &inner, |p| {
        p.split = on;
        if on {
            p.route_end = None;
        }
    });
}

/// Point `k` of the main road is the start line or the finish line (`end`, `on`) or not. A road has
/// one of each: marking a point takes the mark off any other, and a split mark off the point.
pub fn set_route_end(line: &mut Line, k: usize, end: RouteEnd, on: bool) {
    if k >= line.points.len() {
        return;
    }
    for (n, p) in line.points.iter_mut().enumerate() {
        if n == k {
            if on {
                p.route_end = Some(end);
                p.split = false;
            } else if p.route_end == Some(end) {
                p.route_end = None;
            }
        } else if on && p.route_end == Some(end) {
            p.route_end = None;
        }
    }
}

/// Whether the main road's ends are at its points, with the run-up and run-out inside the line
/// (`on`), or past them. A road past its points has its start and finish on its first and last
/// points, so its start and finish marks are taken off.
pub fn set_ends_at_points(line: &mut Line, on: bool) {
    let Spec::Road(road) = line.spec else {
        return;
    };
    line.spec = Spec::Road(Road {
        ends: if on {
            RoadEnds::AtPoints
        } else {
            RoadEnds::PastPoints
        },
        ..road
    });
    if !on {
        for p in &mut line.points {
            p.route_end = None;
        }
    }
}

/// A road width typed in metres as the half width in millimetres the road can have (the least and
/// the most of `road_line::HALF_WIDTHS`).
pub fn typed_half_width(width_metres: f64) -> i32 {
    let half = (width_metres / 2.0 * MM).round();
    let (least, most) = road_line::HALF_WIDTHS.into_inner();
    half.clamp(f64::from(least), f64::from(most)) as i32
}

/// The road of line `line` (settings `road`) is `width_metres` wide from point `k` on: the section
/// that starts there takes the half width (one is started there, as the road is just before, when
/// none does).
pub fn set_road_width(line: &mut Line, road: Road, k: usize, width_metres: f64) {
    let half_width = typed_half_width(width_metres);
    change_section_from(line, road, k, |s| s.half_width = half_width);
}

/// The road of line `line` (settings `road`) has the picture of `strip` turned `turn` from point `k`
/// on, until a section further on says otherwise: the section that starts there takes the turn (one
/// is started there, as the road is just before, when none does).
pub fn set_picture_turn(line: &mut Line, road: Road, k: usize, strip: Strip, turn: PictureTurn) {
    change_section_from(line, road, k, |s| s.turns = s.turns.with(strip, turn));
}

/// The section that starts at point `k` of road line `line` (settings `road`) changed by `change`:
/// one is started there first, as the road is just before, when none does (the first point always
/// has the road's first section).
fn change_section_from(
    line: &mut Line,
    road: Road,
    k: usize,
    change: impl FnOnce(&mut RoadSection),
) {
    if k >= line.points.len() {
        return;
    }
    if line.section_from(k).is_none() {
        let now = section_in_force(line, road, k);
        line.points[k].section = Some(now);
    }
    if let Some(section) = line.section_from_mut(k) {
        change(section);
    }
}

/// The section in force at point `k` of a road line `line` whose settings are `road`: the last one
/// that starts at or before it, the road's first section at the least.
pub fn section_in_force(line: &Line, road: Road, k: usize) -> RoadSection {
    line.points
        .iter()
        .take(k + 1)
        .skip(1)
        .rev()
        .find_map(|p| p.section)
        .unwrap_or(road.first)
}

/// The pictures a new sidewalk starts with: the kerb's face, the sidewalk's top and the picture
/// laid over the top (all textures of the stage).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidewalkPictures {
    pub kerb: u16,
    pub top: u16,
    pub over: Option<u16>,
}

/// `section` given sidewalks on `sides`. The first time a sidewalk is asked for (`first`) its
/// picture runs along the road, and it takes `pictures` when the stage has them: with the picture
/// over the top, it fades in as Port Soderick's sidewalks' does.
pub fn set_sidewalks(
    section: &mut RoadSection,
    sides: Sides,
    first: bool,
    pictures: Option<SidewalkPictures>,
) {
    section.sidewalks.sides = sides;
    if first {
        section.sidewalks.look.kind = ALONG_THE_ROAD;
        if let Some(pictures) = pictures {
            section.sidewalks.look.texture = pictures.top;
            section.sidewalks.kerb_look = Some(Look {
                kind: ALONG_THE_ROAD,
                texture: pictures.kerb,
                ..Look::default()
            });
            if let Some(over) = pictures.over {
                section.sidewalks.look.second_texture = over;
                section.fades.sidewalk = road_over::SIDEWALK_FADE;
            }
        }
    }
}

/// Whether giving `section` sidewalks on `sides` is the first time it has any.
pub fn first_sidewalk(section: &RoadSection, sides: Sides) -> bool {
    sides != Sides::None && section.sidewalks.look.texture == 0
}

/// Road line `id` made the stage's main road and every other road line a secondary road. A road
/// that is no longer the main one gives up its split, start and finish marks (only the main road
/// has a route).
pub fn set_main(lines: &mut [Line], id: u32) {
    for l in lines {
        if let Spec::Road(r) = l.spec {
            l.spec = Spec::Road(Road {
                main: l.id == id,
                ..r
            });
            if l.id != id {
                for p in &mut l.points {
                    p.split = false;
                    p.route_end = None;
                }
            }
        }
    }
}

/// The settings a new road line starts with on the stage `image` that has `lines`: the looks of the
/// stage's road, its verge and its ground; the first road line of a stage is its main road, the
/// next ones are secondary roads.
pub fn new_road(image: &CourseImage, lines: &[Line]) -> Road {
    // A new road ends at its points: the road the player draws is the whole road.
    let mut road = Road {
        ends: RoadEnds::AtPoints,
        ..Road::default()
    };
    if let Some((r, v, g)) = new_stage::looks_of_three(image) {
        (road.first.road, road.first.verge, road.ground) = (r, v, g);
    }
    road.main = !lines
        .iter()
        .any(|l| matches!(l.spec, Spec::Road(r) if r.main));
    road
}

/// The size of the faces the stage's land is laid in (`mm`, one of `land_grain::LAND_STEPS`) and how
/// far past the roads' edges a finer size reaches (`reach_mm`, `None` for the size's default, within `land_grain::LAND_REACHES`), on
/// a road line (the main road's is the stage's).
pub fn set_land_grain(line: &mut Line, mm: i32, reach_mm: Option<i32>) {
    let Spec::Road(road) = line.spec else {
        return;
    };
    let (least, most) = super::land_grain::LAND_REACHES.into_inner();
    line.spec = Spec::Road(Road {
        land_step: mm,
        land_reach: reach_mm.map(|r| r.clamp(least, most)),
        ..road
    });
}

/// The chosen points set the land beside the road from them on: `change` is given each one's
/// settings (the defaults where it had none) to change.
pub fn change_land(line: &mut Line, selected: &BTreeSet<usize>, change: impl Fn(&mut PointLand)) {
    each_chosen(line, selected, |p| {
        let mut land = p.land.unwrap_or_default();
        change(&mut land);
        p.land = Some(land);
    });
}

/// The chosen points let their land settings go: they follow the points around them.
pub fn clear_land(line: &mut Line, selected: &BTreeSet<usize>) {
    each_chosen(line, selected, |p| p.land = None);
}

/// A land offset typed in metres, in millimetres.
pub fn typed_land_offset(metres: f64) -> i32 {
    let (least, most) = land_ease::OFFSETS.into_inner();
    (metres * 1000.0)
        .round()
        .clamp(f64::from(least), f64::from(most)) as i32
}

/// A new secondary road line `id` with the settings `road` leaving the road line `from` at its point
/// `k`: its first point is there and attached to it (`road_attach`: it stays on that point when the
/// point is moved and takes the road's height there), and has the section the road has at that
/// point, so that the side road looks as the road it leaves does where it leaves it (its own
/// sections change it further on).
pub fn side_road(id: u32, from: &Line, road: Road, k: usize) -> Option<Line> {
    let point = from.points.get(k)?;
    let mut side = Line::new(
        id,
        Spec::Road(Road {
            main: false,
            ..road
        }),
    );
    if let (Spec::Road(own), Some(section)) = (&mut side.spec, from.section_at(k)) {
        own.first = section;
    }
    side.points.push(LinePoint {
        attach: Some(super::road_attach::at_point(from.id, k)),
        ..LinePoint::new(point.x, point.z)
    });
    Some(side)
}

/// The texture number typed as `number`, when the stage's table (`table`, the kinds by number) has
/// such a texture.
pub fn listed_texture(table: &[u32], number: i32) -> Option<u16> {
    u16::try_from(number)
        .ok()
        .filter(|&t| t != 0 && table.get(usize::from(t)).is_some_and(|&kind| kind != 0))
}

/// The stage's textures of the Trees list (`table`: the kinds by number), the chosen texture first
/// when it is one: what a tree wall takes its layers from.
pub fn trees_first(table: &[u32], chosen: Option<u16>) -> Vec<u16> {
    let mut trees: Vec<u16> = table
        .iter()
        .enumerate()
        .skip(1)
        .filter(|&(_, &kind)| kind != 0 && DefaultList::Trees.has(kind, &Facts::default()))
        .map(|(n, _)| n as u16)
        .collect();
    if let Some(chosen) = chosen
        && let Some(at) = trees.iter().position(|&t| t == chosen)
    {
        trees.rotate_left(at);
    }
    trees
}

/// The wall `found` in the course made into the settings a wall line is given: its height, picture
/// and layers, as a thin wall (a wall of the game is a row of thin faces, never a block). `base`
/// keeps the rest.
pub fn wall_taken_from(found: &PickedBands, base: Wall) -> Wall {
    let mm = |m: f64| (m * MM).round() as i32;
    let mut now = base;
    now.height = mm(found.height).max(1);
    now.texture = found.look.texture;
    now.thickness = 0;
    now.pattern = Default::default();
    now.more = [WallBand::default(); MORE_BANDS];
    for (slot, b) in now.more.iter_mut().zip(&found.more) {
        *slot = WallBand {
            height: mm(b.height).max(1),
            texture: b.texture,
        };
    }
    now
}

/// `wall` with the height of its layer `k` above the first set to `mm` millimetres (at least 1).
pub fn with_layer_height(mut wall: Wall, k: usize, mm: i32) -> Wall {
    wall.more[k].height = super::lines_limits::clamp_band_height(mm);
    wall
}

/// `wall` with the texture of its layer `k` above the first set.
pub fn with_layer_texture(mut wall: Wall, k: usize, texture: u16) -> Wall {
    wall.more[k].texture = texture;
    wall
}

/// `wall` without its layer `k` above the first: the ones above it come down.
pub fn without_layer(mut wall: Wall, k: usize) -> Wall {
    for j in k..wall.more.len() - 1 {
        wall.more[j] = wall.more[j + 1];
    }
    let last = wall.more.len() - 1;
    wall.more[last] = WallBand::default();
    wall
}

/// `wall` with a layer added as its layer `used` above the first, `NEW_LAYER` high.
pub fn with_layer_added(mut wall: Wall, used: usize, texture: u16) -> Wall {
    wall.more[used] = WallBand {
        height: NEW_LAYER,
        texture,
    };
    wall
}

/// The faces among `picked` that are drawn and not taken away.
pub fn standing_faces(
    image: &CourseImage,
    session: &Session,
    picked: impl IntoIterator<Item = u32>,
) -> Vec<u32> {
    picked
        .into_iter()
        .filter(|&f| !session.is_removed(f) && image.faces.get(f as usize).is_some_and(is_drawn))
        .collect()
}

/// The way through the feet of `faces` that are not one wall: the lowest corner of each place (a
/// point is where `shown` has it), in the order `run_through` gives, in metres.
pub fn feet_run(
    image: &CourseImage,
    faces: &[u32],
    shown: impl Fn(u32) -> Option<Point>,
) -> Vec<[f64; 2]> {
    let unit = f64::from(UNIT);
    let mut feet: BTreeMap<(i32, i32), i32> = BTreeMap::new();
    for &f in faces {
        let Some(bytes) = image.faces.get(f as usize) else {
            continue;
        };
        for n in image.face_points(bytes) {
            if let Some([x, y, z]) = shown(n) {
                let low = feet.entry((x, z)).or_insert(y);
                *low = (*low).min(y);
            }
        }
    }
    let corners: Vec<[f64; 2]> = feet
        .keys()
        .map(|&(x, z)| [f64::from(x) / unit, f64::from(z) / unit])
        .collect();
    run_through(&corners)
}

/// Why no wall line is made through fewer than two corners.
pub const NO_TWO_CORNERS: &str =
    "no line made: the faces selected have no two corners in different places";

/// A new wall line `id` through the corners `run` (metres) of picked faces. The corners are the
/// faces' own: the line runs straight between them (corners, not a curve) and stays off the ground's
/// edges, which would lead it round other corners. Refused with the reason.
pub fn line_through(id: u32, wall: Wall, run: &[[f64; 2]]) -> Result<Line, String> {
    if run.len() < 2 {
        return Err(NO_TWO_CORNERS.to_owned());
    }
    let wall = Wall {
        snap: false,
        ..wall
    };
    let mut line = Line::new(id, Spec::Wall(wall));
    line.points = run
        .iter()
        .map(|c| {
            let mut point = LinePoint::new((c[0] * MM).round() as i32, (c[1] * MM).round() as i32);
            point.smooth = false;
            point
        })
        .collect();
    if line.points.len() > MOST_POINTS {
        return Err(format!(
            "no line made: {} corners, a line has {MOST_POINTS} points at most",
            line.points.len()
        ));
    }
    Ok(line)
}

/// What is said when wall line `line` was made through the corners of `faces` faces; `took` says
/// where its look came from when it was taken from a picked wall.
pub fn line_through_message(line: &Line, faces: usize, took: Option<&str>) -> String {
    format!(
        "wall line {} made through {} corner(s) of {faces} face(s), straight between them (Snap is off); {}",
        line.id,
        line.points.len(),
        took.unwrap_or("choose its picture, then Apply")
    )
}

/// The ground as line `line` finds it to build on: what the line cut is as it was before, what the
/// line made stands aside, and the tops of blocks are not ground (`lines::block_tops`).
pub fn ground_for(image: &CourseImage, session: &Session, line: &Line) -> Ground {
    let replaced: HashSet<u32> = line.replaced.iter().copied().collect();
    let owned: HashSet<u32> = line.owned.iter().map(|o| o.face).collect();
    let tops = super::lines::block_tops(image);
    Ground::new(image, |f| {
        !owned.contains(&f)
            && !tops.contains(&f)
            && (!session.is_removed(f) || replaced.contains(&f))
    })
}

/// Whether a face of the course may be cut by line `line` (and so carry a wall bit for it, or be
/// snapped to): a face of the stage's file that is drawn and not taken away, or taken away by the
/// line itself, and not the top of a block (`lines::block_tops`).
pub fn cuttable<'a>(
    image: &'a CourseImage,
    session: &'a Session,
    line: &Line,
) -> impl Fn(u32) -> bool + 'a {
    let replaced: HashSet<u32> = line.replaced.iter().copied().collect();
    let base = session.base().faces;
    let tops = super::lines::block_tops(image);
    move |face: u32| {
        face < base
            && !tops.contains(&face)
            && image.faces.get(face as usize).is_some_and(is_drawn)
            && (!session.is_removed(face) || replaced.contains(&face))
    }
}

/// What wall line `line` (its settings `wall`) makes on the stage as the editor holds it.
pub fn wall_made(
    image: &CourseImage,
    session: &Session,
    line: &Line,
    wall: &Wall,
) -> Result<Made, String> {
    let ground = ground_for(image, session, line);
    let cuttable = cuttable(image, session, line);
    let named: HashSet<u32> = image
        .faces
        .iter()
        .filter(|b| b[0] == MARKER)
        .map(|b| dword(b, 0x3C))
        .collect();
    build_wall(line, wall, &ground, image, &cuttable, &named).map_err(|e| e.0)
}

/// What stream line `line` (its settings `stream`) makes on the stage as the editor holds it: the
/// channel and the ground it takes away, with `roads` (the stage's roads) deciding where it may pass
/// a road.
pub fn stream_made(
    image: &CourseImage,
    session: &Session,
    line: &Line,
    stream: &Stream,
    roads: &[RoadRef<'_>],
) -> Result<Made, EditError> {
    let ground = ground_for(image, session, line);
    let cuttable = cuttable(image, session, line);
    let named: HashSet<u32> = image
        .faces
        .iter()
        .filter(|b| b[0] == MARKER)
        .map(|b| dword(b, 0x3C))
        .collect();
    build_stream(line, stream, &ground, image, &cuttable, &named, roads)
}

/// What line `line` of poles (its settings `poles`, its object's marker `record`) makes on the
/// stage as the editor holds it.
pub fn poles_made(
    image: &CourseImage,
    session: &Session,
    line: &Line,
    poles: &Poles,
    record: &FaceBytes,
) -> Result<Made, String> {
    let ground = ground_for(image, session, line);
    build_poles(line, poles, &ground, image, record).map_err(|e| e.0)
}

/// Why a road line is not built as faces.
pub const ROAD_BUILDS_A_STAGE: &str = "a road line builds a stage, not faces";

/// What is said when the line named `label` was built: what it made and replaced, the faces edited
/// by hand that were kept, and the builder's notes.
pub fn built_message(label: &str, applied: &Applied, notes: &[String]) -> String {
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
    format!(
        "{label} built: {} made, {} replaced{kept}{notes} (Ctrl+Z takes it back)",
        applied.made, applied.replaced
    )
}

#[cfg(test)]
mod tests {
    use super::super::edits::{Base, EditList};
    use super::super::line_sidecar::check_number;
    use super::super::lines::LineText;
    use super::super::lines_follow::MOST_REACH;
    use super::super::new_stage::FlatSpec;
    use super::super::wall_preset::{Slot, built_in};
    use super::*;
    use crate::race::extended_course::Extras;

    fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    /// A flat stage as New stage makes it.
    fn stage() -> (CourseImage, Session) {
        let image = new_stage::flat(FlatSpec {
            road: look(0x44),
            ground: look(0x57),
            span: 40,
        })
        .unwrap();
        let session = Session::new(EditList::new(3), Base::of(&image));
        (image, session)
    }

    #[test]
    fn a_point_put_between_two_bumps_takes_the_height_there() {
        let mut line = Line::new(1, Spec::Road(Road::default()));
        line.points = [0, 40_000, 120_000, 160_000]
            .iter()
            .map(|&x| LinePoint::new(x, 0))
            .collect();
        for k in [1, 2] {
            line.points[k].height = Some(6000);
            line.points[k].bump = true;
        }
        let Spec::Road(road) = line.spec else {
            unreachable!()
        };
        let mut chosen = BTreeSet::new();
        // Into the middle, between the two bump points: the stretch goes on through it.
        put_point(&mut line, &mut chosen, LinePoint::new(80_000, 0), Some(2));
        let facts = road_line::point_facts(&line, &road, 2).unwrap();
        assert_eq!(line.points[2].height, Some(typed_millimetres(facts.height)));
        assert!(line.points[2].bump);
        assert!(
            facts.height > 5.0,
            "the road stays up there: {}",
            facts.height
        );
        // At the line's end, or beside only one bump point, nothing is fixed.
        put_point(&mut line, &mut chosen, LinePoint::new(10_000, 0), Some(1));
        assert_eq!(line.points[1].height, None);
        assert_eq!(line.points[2].height, Some(6000));
        put_point(&mut line, &mut chosen, LinePoint::new(200_000, 0), None);
        assert_eq!(line.points.last().unwrap().height, None);
    }

    fn wall_line(wall: Wall, points: &[(i32, i32)]) -> Line {
        let mut line = Line::new(1, Spec::Wall(wall));
        line.points = points.iter().map(|&(x, z)| LinePoint::new(x, z)).collect();
        line
    }

    /// A wall that does not snap to the ground's corners.
    fn plain() -> Wall {
        Wall {
            texture: 0x50,
            snap: false,
            ..Wall::default()
        }
    }

    /// The numbers of what a line made: points, faces, faces cut, notes, and a check number of all.
    fn pin(made: &Made) -> (usize, usize, usize, usize, u32) {
        (
            made.points.len(),
            made.faces.len(),
            made.replaces.len(),
            made.notes.len(),
            // (The warnings are told beside what the line makes, not part of it.)
            // (Nor the picture corners of their own, nor a rest of their records, which these
            // faces do not have; nor which faces are pieces of the ground cut, the last field.)
            check_number(
                format!("{made:?}")
                    .split(", cut_from: ")
                    .next()
                    .map(|text| format!("{text} }}"))
                    .unwrap_or_default()
                    .replace(", warnings: []", "")
                    .replace(", rest: None, picture: None, over_picture: None", "")
                    .as_bytes(),
            ),
        )
    }

    /// Where the flat stage has ground beside its road, off the edges of its faces: a place past
    /// its start and to the side, in millimetres.
    fn beside() -> (i32, i32) {
        let [x, _, z] = new_stage::start_place();
        (millimetres(x) + 21_300, millimetres(z) + 13_700)
    }

    #[test]
    fn a_new_line_takes_the_next_number() {
        assert_eq!(next_id(&[], []), 1);
        let lines = [
            Line::new(4, Spec::Wall(plain())),
            Line::new(2, Spec::Wall(plain())),
        ];
        assert_eq!(next_id(&lines, []), 5);
    }

    #[test]
    fn a_new_line_never_takes_a_number_still_held() {
        // A line that is gone left what it made under its number: the number is not given again.
        assert_eq!(next_id(&[], [1]), 2);
        let lines = [Line::new(2, Spec::Wall(plain()))];
        assert_eq!(next_id(&lines, [1, 7]), 8);
        assert_eq!(next_id(&lines, [1]), 3);
        assert_eq!(next_id(&[], [u32::MAX]), u32::MAX);
    }

    #[test]
    fn lengths_are_converted_as_the_fields_take_them() {
        assert_eq!(fixed_point(1000), UNIT);
        assert_eq!(fixed_point(150), UNIT * 150 / 1000);
        assert_eq!(millimetres(UNIT), 1000);
        assert_eq!(millimetres(fixed_point(2500)), 2500);
        assert_eq!(typed_millimetres(1.2345), 1235);
        assert_eq!(typed_millimetres(-2.0), -2000);
        assert_eq!(typed_millimetres(1.0e12), 1_000_000_000);
        assert_eq!(typed_radius(-3.0), 0);
        assert_eq!(typed_radius(12.5), 12_500);
        assert_eq!(typed_kerb(-1.0), 0);
        assert_eq!(typed_kerb(2.25), 2250);
        assert_eq!(typed_kerb(1.0e12), 60_000);
        assert_eq!(lifted(1000, 0.5), 1500);
        assert_eq!(lifted(1000, -2.0), -1000);
        assert_eq!(lifted(i32::MAX, 1.0e9), i32::MAX / 2);
        assert_eq!(slider_rest(0.0, 6.0), 0.0);
        assert_eq!(slider_rest(2.0, 6.0), 6.0);
        assert_eq!(slider_rest(8.0, 6.0), 8.0);
        assert_eq!(drawn_step(100.0), DRAWN_STEP);
        assert_eq!(drawn_step(12_000.0), 2.0);
    }

    #[test]
    fn a_line_of_sight_meets_the_plane_ahead_of_it_only() {
        assert_eq!(
            on_plane([0.0, 20.0, 0.0], [1.0, -1.0, 0.5], 10.0),
            Some([10_000, 5000])
        );
        assert_eq!(on_plane([0.0, 20.0, 0.0], [1.0, 1.0, 0.0], 10.0), None);
        assert_eq!(on_plane([0.0, 20.0, 0.0], [1.0, 0.0, 0.0], 10.0), None);
    }

    #[test]
    fn a_point_stands_at_its_height_or_on_the_ground_or_the_floor() {
        let (image, _) = stage();
        let ground = Ground::new(&image, |_| true).with_floor(3.0);
        let (x, z) = beside();
        let on = LinePoint::new(x, z);
        let level = new_stage::HEIGHT * UNIT;
        assert_eq!(world(&ground, &on, 0.0)[1], level);
        assert_eq!(world(&ground, &on, 0.5)[1], level + UNIT / 2);
        let mut fixed = on;
        fixed.height = Some(12_500);
        assert_eq!(world(&ground, &fixed, 0.0)[1], fixed_point(12_500));
        let off = LinePoint::new(-9_000_000, 0);
        assert_eq!(world(&ground, &off, 0.0)[1], 3 * UNIT);
        let at = [f64::from(x) / 1000.0, f64::from(z) / 1000.0];
        assert_eq!(draped(&ground, at)[1], level + fixed_point(DRAWN_ABOVE));
        assert_eq!(
            draped(&ground, [-9000.0, 0.0])[1],
            3 * UNIT + fixed_point(DRAWN_ABOVE)
        );
    }

    #[test]
    fn a_press_chooses_and_shift_adds_or_lets_go() {
        let mut chosen = BTreeSet::from([1, 2]);
        press_point(&mut chosen, 2, false);
        assert_eq!(chosen, BTreeSet::from([1, 2]), "kept: a drag moves both");
        press_point(&mut chosen, 5, false);
        assert_eq!(chosen, BTreeSet::from([5]));
        press_point(&mut chosen, 3, true);
        assert_eq!(chosen, BTreeSet::from([3, 5]));
        press_point(&mut chosen, 5, true);
        assert_eq!(chosen, BTreeSet::from([3]));
        let places = [(0, [10.0, 10.0]), (1, [14.0, 10.0]), (2, [40.0, 40.0])];
        assert_eq!(nearest_within(places, [13.0, 10.0], 5.0), Some(1));
        assert_eq!(nearest_within(places, [25.0, 25.0], 5.0), None);
    }

    #[test]
    fn a_height_fixed_starts_as_a_bump_and_a_slope_stays_one() {
        let mut line = wall_line(plain(), &[(0, 0), (1000, 0), (2000, 0)]);
        let all: BTreeSet<usize> = [0, 1, 2].into();
        // The height of a wall is not a bump.
        set_height(&mut line, &all, Some(12_000));
        assert!(line.points.iter().all(|p| !p.bump));
        line.spec = Spec::Road(Road::default());
        line.points.iter_mut().for_each(|p| p.height = None);
        set_height(&mut line, &all, Some(12_000));
        assert!(
            line.points
                .iter()
                .all(|p| p.bump && p.height == Some(12_000))
        );
        set_bump(&mut line, &[1].into(), false);
        set_height(&mut line, &all, Some(13_000));
        assert_eq!(
            line.points.iter().map(|p| p.bump).collect::<Vec<_>>(),
            [true, false, true]
        );
        // A height raised (the grab) is fixed the same way: a point that had none is a bump.
        let mut raised = wall_line(plain(), &[(0, 0), (1000, 0)]);
        raise_points(&mut raised, &[(0, 10_000), (1, 10_000)], 2.0, true);
        assert!(raised.points.iter().all(|p| p.bump));
        // A bump is only for a point with a height; letting the height go lets the rest go.
        set_bump(&mut line, &all, true);
        set_reach(&mut line, &[0].into(), ReachSide::After, 45_000);
        set_reach(
            &mut line,
            &[0].into(),
            ReachSide::Before,
            road_height::DEFAULT_REACH,
        );
        assert_eq!(
            (line.points[0].reach_before, line.points[0].reach_after),
            (None, Some(45_000))
        );
        set_reach(&mut line, &[0].into(), ReachSide::After, 1);
        assert_eq!(
            line.points[0].reach_after,
            Some(*road_height::REACHES.start())
        );
        set_height(&mut line, &all, None);
        assert!(
            line.points
                .iter()
                .all(|p| !p.bump && p.reach_after.is_none())
        );
        set_bump(&mut line, &all, true);
        assert!(line.points.iter().all(|p| !p.bump));
        assert_eq!(typed_reach(0.0), *road_height::REACHES.start());
        assert_eq!(typed_reach(12.5), 12_500);
    }

    #[test]
    fn points_dragged_are_shown_moved_and_then_are() {
        let mut line = wall_line(plain(), &[(0, 0), (1000, 0), (2000, 0)]);
        let moved = [(1usize, [1000, 0]), (9, [0, 0])];
        let heights = [(2usize, 500)];
        let shown = shown_points(
            &line.points,
            &Dragged {
                points: &moved,
                offset: [10, -20],
                heights: Some((&heights, 1.5)),
            },
        );
        assert_eq!((shown[1].x, shown[1].z), (1010, -20));
        assert_eq!(shown[2].height, Some(2000));
        assert_eq!(shown[0], line.points[0]);
        move_points(&mut line, &moved, [10, -20], None);
        assert_eq!((line.points[1].x, line.points[1].z), (1010, -20));
        raise_points(&mut line, &heights, 1.5, false);
        assert_eq!(line.points[2].height, Some(2000));
        // A road's points keep to the heights a road may have.
        raise_points(&mut line, &heights, 1.0e6, true);
        assert_eq!(line.points[2].height, Some(*road_line::HEIGHTS.end()));
        raise_points(&mut line, &heights, 1.0e7, false);
        assert_eq!(line.points[2].height, Some(i32::MAX / 2));
        assert_eq!(
            raised_message("2 points", 1.5),
            "2 points raised by 1.50 m (Apply builds the line again)"
        );
        assert_eq!(
            raised_message("1 point", -0.25),
            "1 point lowered by 0.25 m (Apply builds the line again)"
        );
    }

    #[test]
    fn a_point_of_a_snapping_wall_goes_to_the_corner_within_its_reach() {
        let (image, session) = stage();
        let wall = Wall {
            snap: true,
            reach: MOST_REACH,
            ..plain()
        };
        let (x, z) = beside();
        let mut line = wall_line(wall, &[(x, z)]);
        assert_eq!(snapping(&line), Some(wall));
        assert_eq!(snapping(&wall_line(plain(), &[])), None);
        let graph = CornerGraph::new(&image, &cuttable(&image, &session, &line));
        let corner = corner_of(&graph, &wall, [x + 700, z - 400]).expect("a corner near");
        // The corner found is one of the stage's points.
        assert!(
            image
                .points
                .iter()
                .any(|p| { millimetres(p[0]) == corner[0] && millimetres(p[2]) == corner[1] })
        );
        let far = Wall { reach: 1, ..wall };
        assert_eq!(corner_of(&graph, &far, [x + 700, z - 400]), None);
        move_points(
            &mut line,
            &[(0, [x, z])],
            [700, -400],
            Some((&graph, &wall)),
        );
        assert_eq!([line.points[0].x, line.points[0].z], corner);
        move_points(&mut line, &[(0, [x, z])], [700, -400], Some((&graph, &far)));
        assert_eq!([line.points[0].x, line.points[0].z], [x + 700, z - 400]);
    }

    #[test]
    fn a_free_point_of_a_snapping_wall_stays_where_it_is_put_and_snaps_again_when_asked() {
        let (image, session) = stage();
        let wall = Wall {
            snap: true,
            reach: MOST_REACH,
            ..plain()
        };
        let (x, z) = beside();
        let mut line = wall_line(wall, &[(x, z), (x + 9000, z)]);
        let graph = CornerGraph::new(&image, &cuttable(&image, &session, &line));
        let first = BTreeSet::from([0]);
        assert_eq!(
            snap_points(&mut line, &first, false, &graph).unwrap(),
            "1 point left free: laid as a wall that does not snap (Apply builds the line again)"
        );
        assert!(line.points[0].free && !line.points[1].free);
        // A free point is moved where it is put, not to a corner.
        move_points(
            &mut line,
            &[(0, [x, z])],
            [700, -400],
            Some((&graph, &wall)),
        );
        assert_eq!([line.points[0].x, line.points[0].z], [x + 700, z - 400]);
        // Snapped again, it goes to the corner near it; one already snapped is not counted.
        let corner = corner_of(&graph, &wall, [x + 700, z - 400]).expect("a corner near");
        let both = BTreeSet::from([0, 1]);
        assert_eq!(
            snap_points(&mut line, &both, true, &graph).unwrap(),
            "1 point snapped to the ground's corners (Apply builds the line again)"
        );
        assert!(!line.points[0].free);
        assert_eq!([line.points[0].x, line.points[0].z], corner);
        // A wall that does not snap has no points to free.
        let mut loose = wall_line(plain(), &[(x, z)]);
        assert!(snap_points(&mut loose, &first, false, &graph).is_err());
        assert!(!loose.points[0].free);
    }

    #[test]
    fn a_click_near_the_curve_puts_the_point_into_it_and_elsewhere_at_the_end() {
        let mut line = wall_line(plain(), &[(0, 0), (10_000, 0), (20_000, 0)]);
        for p in &mut line.points {
            p.smooth = false;
        }
        assert_eq!(place_in_line(&line.points, [14.0, 0.3], 0.5), Some(2));
        assert_eq!(place_in_line(&line.points, [14.0, 3.0], 0.5), None);
        assert_eq!(place_in_line(&[], [0.0, 0.0], 0.5), None);
        let mut chosen = BTreeSet::from([0]);
        let said = put_point(&mut line, &mut chosen, LinePoint::new(14_000, 300), Some(2));
        assert_eq!(said, "point 3 put into the line");
        assert_eq!(
            (line.points[2].x, chosen.clone()),
            (14_000, BTreeSet::from([2]))
        );
        let said = put_point(&mut line, &mut chosen, LinePoint::new(30_000, 0), None);
        assert_eq!(said, "point 5 added at the line's end");
        assert_eq!((line.points[4].x, chosen), (30_000, BTreeSet::from([4])));
    }

    #[test]
    fn a_click_on_another_lines_curve_chooses_it_unless_it_is_on_the_current_lines() {
        let a = wall_line(plain(), &[(0, 0), (10_000, 0)]);
        let mut b = wall_line(plain(), &[(0, 2000), (10_000, 2000)]);
        b.id = 2;
        let mut c = wall_line(plain(), &[(0, 2600), (10_000, 2600)]);
        c.id = 3;
        let lines = [a, b, c];
        assert_eq!(line_by_curve(&lines, Some(1), [5.0, 2.2], 0.5), Some(2));
        assert_eq!(line_by_curve(&lines, Some(1), [5.0, 2.4], 0.5), Some(3));
        assert_eq!(
            line_by_curve(&lines, Some(1), [5.0, 0.2], 3.0),
            None,
            "its own curve"
        );
        assert_eq!(line_by_curve(&lines, Some(1), [5.0, 9.0], 0.5), None);
        assert_eq!(line_by_curve(&lines, None, [5.0, 0.2], 0.5), Some(1));
    }

    #[test]
    fn the_chosen_points_are_taken_away_or_changed() {
        let mut line = wall_line(plain(), &[(0, 0), (1, 0), (2, 0), (3, 0)]);
        let mut chosen = BTreeSet::from([1, 3, 9]);
        set_smooth(&mut line, &chosen, false);
        assert_eq!(
            line.points.iter().map(|p| p.smooth).collect::<Vec<_>>(),
            vec![true, false, true, false]
        );
        set_height(&mut line, &chosen, Some(700));
        assert_eq!(line.points[1].height, Some(700));
        assert_eq!(line.points[0].height, None);
        set_height(&mut line, &chosen, None);
        assert_eq!(line.points[1].height, None);
        set_corner(&mut line, &chosen, true, 0);
        assert_eq!(line.points[1].corner, Some(0));
        set_radius(&mut line, &chosen, 9000);
        assert_eq!(
            (line.points[1].radius, line.points[1].corner),
            (Some(9000), None)
        );
        set_corner(&mut line, &chosen, true, 1500);
        assert_eq!(
            (line.points[3].radius, line.points[3].corner),
            (None, Some(1500))
        );
        set_radius(&mut line, &chosen, 0);
        assert_eq!(
            (line.points[3].radius, line.points[3].corner),
            (None, Some(1500))
        );
        set_corner(&mut line, &chosen, false, 1500);
        assert_eq!(line.points[3].corner, None);
        remove_points(&mut line, &mut chosen);
        assert_eq!(
            line.points.iter().map(|p| p.x).collect::<Vec<_>>(),
            vec![0, 2]
        );
        assert!(chosen.is_empty());
    }

    #[test]
    fn the_section_in_force_is_the_last_started_and_a_first_sidewalk_takes_its_pictures() {
        let road = Road {
            first: RoadSection {
                road: look(1),
                verge: look(2),
                ..RoadSection::default()
            },
            ground: look(3),
            ..Road::default()
        };
        let mut line = Line::new(1, Spec::Road(road));
        line.points = (0..4).map(|k| LinePoint::new(k * 1000, 0)).collect();
        let own = road.first;
        assert_eq!(section_in_force(&line, road, 3), own);
        let town = RoadSection {
            half_width: own.half_width + 500,
            ..own
        };
        line.points[1].section = Some(town);
        assert_eq!(section_in_force(&line, road, 0), own);
        assert_eq!(section_in_force(&line, road, 1), town);
        assert_eq!(section_in_force(&line, road, 3), town);
        let mut section = own;
        assert!(!first_sidewalk(&section, Sides::None));
        assert!(first_sidewalk(&section, Sides::Both));
        set_sidewalks(
            &mut section,
            Sides::Both,
            true,
            Some(SidewalkPictures {
                kerb: 7,
                top: 8,
                over: Some(9),
            }),
        );
        assert_eq!(section.sidewalks.sides, Sides::Both);
        // The picture over the top comes with Port Soderick's fade, and the kerb with its angle.
        assert_eq!(section.sidewalks.look.second_texture, 9);
        assert_eq!(section.fades.sidewalk, road_over::SIDEWALK_FADE);
        assert_eq!(section.sidewalks.kerb_angle, road_over::DEFAULT_KERB_ANGLE);
        assert_eq!(
            (section.sidewalks.look.kind, section.sidewalks.look.texture),
            (4, 8)
        );
        assert_eq!(
            section.sidewalks.kerb_look.map(|l| (l.kind, l.texture)),
            Some((4, 7))
        );
        assert!(!first_sidewalk(&section, Sides::Left));
        set_sidewalks(&mut section, Sides::Left, false, None);
        assert_eq!(
            (section.sidewalks.sides, section.sidewalks.look.texture),
            (Sides::Left, 8)
        );
        // The stage has no pictures for it: the way they are laid is set, the picture is not.
        let mut bare = own;
        set_sidewalks(&mut bare, Sides::Right, true, None);
        assert_eq!(
            (bare.sidewalks.look.kind, bare.sidewalks.look.texture),
            (4, 0)
        );
        assert_eq!(bare.sidewalks.kerb_look, None);
    }

    #[test]
    fn the_first_road_line_is_the_main_road_and_one_is_at_a_time() {
        let (image, _) = stage();
        let first = new_road(&image, &[]);
        assert!(first.main);
        assert_eq!((first.first.road, first.ground), (look(0x44), look(0x57)));
        let mut lines = vec![
            Line::new(1, Spec::Road(first)),
            Line::new(2, Spec::Wall(plain())),
        ];
        let second = new_road(&image, &lines);
        assert!(!second.main);
        let mut host = Line::new(1, Spec::Road(first));
        host.points = (0..5).map(|_| LinePoint::new(5, 6)).collect();
        let side = side_road(3, &host, first, 4).unwrap();
        assert!(matches!(side.spec, Spec::Road(r) if !r.main && r.first.road == first.first.road));
        assert_eq!(
            side.points,
            vec![LinePoint {
                attach: Some(crate::stage_edit::road_attach::at_point(1, 4)),
                ..LinePoint::new(5, 6)
            }]
        );
        lines.push(side);
        set_main(&mut lines, 3);
        let mains: Vec<bool> = lines
            .iter()
            .filter_map(|l| match l.spec {
                Spec::Road(r) => Some(r.main),
                _ => None,
            })
            .collect();
        assert_eq!(mains, vec![false, true]);
        assert!(matches!(lines[1].spec, Spec::Wall(_)));
    }

    #[test]
    fn only_the_main_road_has_split_marks() {
        let (image, _) = stage();
        let mut road = new_road(&image, &[]);
        road.main = true;
        let mut a = Line::new(1, Spec::Road(road));
        let mut b = Line::new(
            2,
            Spec::Road(Road {
                main: false,
                ..road
            }),
        );
        for l in [&mut a, &mut b] {
            l.points = vec![LinePoint::new(0, 0), LinePoint::new(50_000, 0)];
            l.points[1].split = true;
        }
        // A mark on a secondary road is refused with its point.
        let why = b.problem().unwrap();
        assert!(
            why.contains("point 2") && why.contains("only the main road has splits"),
            "{why}"
        );
        assert!(a.problem().is_none_or(|w| !w.contains("split")));
        // The road made secondary gives up its marks.
        let mut lines = vec![a, b];
        lines[1].points[1].split = false;
        set_main(&mut lines, 2);
        assert!(!lines[0].points[1].split);
        assert!(lines[0].problem().is_none_or(|w| !w.contains("split")));
    }

    #[test]
    fn a_texture_typed_must_be_in_the_stages_list() {
        let table = [0, 5, 0, 7];
        assert_eq!(listed_texture(&table, 1), Some(1));
        assert_eq!(listed_texture(&table, 3), Some(3));
        assert_eq!(listed_texture(&table, 0), None);
        assert_eq!(listed_texture(&table, 2), None, "no kind");
        assert_eq!(listed_texture(&table, 4), None);
        assert_eq!(listed_texture(&table, -1), None);
        assert_eq!(listed_texture(&table, 70_000), None);
    }

    #[test]
    fn a_walls_layers_are_set_added_and_taken_away() {
        let wall = with_layer_added(with_layer_added(plain(), 0, 9), 1, 10);
        assert_eq!(
            wall.more[0],
            WallBand {
                height: NEW_LAYER,
                texture: 9
            }
        );
        let wall = with_layer_height(wall, 1, 0);
        assert_eq!(wall.more[1].height, 1);
        let wall = with_layer_texture(wall, 1, 11);
        assert_eq!(wall.more[1].texture, 11);
        let wall = without_layer(wall, 0);
        assert_eq!(
            wall.more[0],
            WallBand {
                height: 1,
                texture: 11
            }
        );
        assert_eq!(wall.more[1], WallBand::default());
        assert_eq!(wall.more[MORE_BANDS - 1], WallBand::default());
        let found = PickedBands {
            look: look(0x33),
            height: 2.5,
            more: vec![super::super::thick_wall::Band {
                height: 0.0001,
                texture: 0x34,
            }],
            cut: false,
            faces: Vec::new(),
            foot: [0, 1],
        };
        let base = Wall {
            thickness: 400,
            solid: false,
            more: wall.more,
            ..plain()
        };
        let taken = wall_taken_from(&found, base);
        assert_eq!(
            (taken.height, taken.texture, taken.thickness),
            (2500, 0x33, 0)
        );
        assert_eq!(
            taken.more[0],
            WallBand {
                height: 1,
                texture: 0x34
            }
        );
        assert_eq!(taken.more[1], WallBand::default());
        assert!(!taken.solid, "the rest is the base's");
    }

    #[test]
    fn a_line_through_corners_is_straight_between_them_with_snap_off() {
        let wall = Wall {
            snap: true,
            ..plain()
        };
        let line = line_through(4, wall, &[[1.0, 2.0], [3.0004, 2.0]]).unwrap();
        assert!(matches!(line.spec, Spec::Wall(w) if !w.snap && w.texture == 0x50));
        assert_eq!(
            line.points
                .iter()
                .map(|p| (p.x, p.z, p.smooth))
                .collect::<Vec<_>>(),
            vec![(1000, 2000, false), (3000, 2000, false)]
        );
        assert_eq!(
            line_through(4, wall, &[[1.0, 2.0]]).err().unwrap(),
            NO_TWO_CORNERS
        );
        let many = vec![[0.0, 0.0]; MOST_POINTS + 1];
        assert_eq!(
            line_through(4, wall, &many).err().unwrap(),
            format!(
                "no line made: {} corners, a line has {MOST_POINTS} points at most",
                MOST_POINTS + 1
            )
        );
        assert_eq!(
            line_through_message(&line, 3, None),
            "wall line 4 made through 2 corner(s) of 3 face(s), straight between them (Snap is off); choose its picture, then Apply"
        );
        assert!(
            line_through_message(&line, 3, Some("it has the look of the picked wall"))
                .ends_with("; it has the look of the picked wall")
        );
    }

    #[test]
    fn the_feet_of_picked_faces_are_the_lowest_corner_of_each_place() {
        let image = super::super::image::tests::straight(2, 0, 0);
        let (first, second) = (image.faces[0], image.faces[1]);
        let _ = (first, second);
        // The second face's points are shown 3 units lower at one corner: the place is one foot.
        let run = feet_run(&image, &[0, 1, 99], |n| {
            image.points.get(n as usize).copied()
        });
        let mut places: Vec<(i64, i64)> = run
            .iter()
            .map(|c| {
                (
                    (c[0] * 1000.0).round() as i64,
                    (c[1] * 1000.0).round() as i64,
                )
            })
            .collect();
        places.sort_unstable();
        places.dedup();
        // Two quads side by side share two corners: six places.
        assert_eq!((run.len(), places.len()), (6, 6));
        assert!(feet_run(&image, &[0], |_| None).is_empty());
    }

    #[test]
    fn the_trees_of_the_stage_come_with_the_chosen_one_first() {
        let kinds: Vec<u32> = (1..4000u32)
            .filter(|&k| DefaultList::Trees.has(k, &Facts::default()))
            .take(3)
            .collect();
        assert_eq!(kinds.len(), 3, "the Trees list has kinds");
        let other = (1..4000u32)
            .find(|&k| !DefaultList::Trees.has(k, &Facts::default()))
            .unwrap();
        let table = [kinds[0], kinds[0], other, kinds[1], 0, kinds[2]];
        assert_eq!(
            trees_first(&table, None),
            vec![1, 3, 5],
            "slot 0 is no texture"
        );
        assert_eq!(trees_first(&table, Some(3)), vec![3, 5, 1]);
        assert_eq!(trees_first(&table, Some(2)), vec![1, 3, 5], "not a tree");
    }

    #[test]
    fn faces_taken_away_or_not_drawn_are_not_standing() {
        let (mut image, mut session) = stage();
        let drawn: Vec<u32> = image
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| is_drawn(f))
            .map(|(n, _)| n as u32)
            .take(2)
            .collect();
        let marker = image.faces.iter().position(|f| f[0] == MARKER).unwrap() as u32;
        session.remove(&mut image, drawn[1]).unwrap();
        assert_eq!(
            standing_faces(&image, &session, [drawn[0], drawn[1], marker, u32::MAX]),
            vec![drawn[0]]
        );
    }

    #[test]
    fn a_line_builds_on_the_ground_without_what_it_made_and_with_what_it_cut() {
        let (mut image, mut session) = stage();
        let (x, z) = beside();
        let ground = Ground::new(&image, |_| true);
        let (_, under) = ground
            .at(f64::from(x) / 1000.0, f64::from(z) / 1000.0)
            .expect("ground beside the road");
        session.remove(&mut image, under).unwrap();
        let mut line = wall_line(plain(), &[(x, z), (x + 9000, z + 500)]);
        let at = |line: &Line| {
            ground_for(&image, &session, line)
                .at(f64::from(x) / 1000.0, f64::from(z) / 1000.0)
                .map(|g| g.1)
        };
        assert!(session.is_removed(under));
        assert_eq!(at(&line), None, "deleted by hand");
        assert!(!cuttable(&image, &session, &line)(under));
        line.replaced.push(under);
        assert_eq!(at(&line), Some(under), "cut by the line itself");
        assert!(cuttable(&image, &session, &line)(under));
        assert!(!cuttable(&image, &session, &line)(session.base().faces));
        let marker = image.faces.iter().position(|f| f[0] == MARKER).unwrap() as u32;
        assert!(!cuttable(&image, &session, &line)(marker));
    }

    #[test]
    fn a_plain_wall_is_built_as_it_was() {
        let (image, session) = stage();
        let (x, z) = beside();
        let line = wall_line(
            plain(),
            &[(x, z), (x + 9000, z + 500), (x + 15_000, z + 6000)],
        );
        let made = wall_made(&image, &session, &line, &plain()).unwrap();
        assert_eq!(pin(&made), (45, 67, 3, 0, 1_729_446_383));
    }

    #[test]
    fn a_wall_of_a_preset_with_columns_is_built_as_it_was() {
        let (image, session) = stage();
        let (x, z) = beside();
        // The first of the game's looks that lays more than one column of pictures.
        let preset = built_in()
            .into_iter()
            .map(|b| b.preset)
            .find(|p| p.layers.iter().any(|l| l.columns.len() > 1))
            .expect("a preset with columns");
        let mut table = vec![Slot::game(0)];
        for picture in preset.pictures() {
            table.push(Slot {
                record: picture.record,
                ..Slot::game(picture.kind().unwrap())
            });
        }
        let wall = preset.laid_on(plain(), &table).unwrap();
        assert!(wall.pattern.count() > 1);
        let line = wall_line(wall, &[(x, z), (x + 9000, z + 500), (x + 15_000, z + 6000)]);
        let made = wall_made(&image, &session, &line, &wall).unwrap();
        assert_eq!(pin(&made), (45, 66, 3, 0, 327_000_401));
    }

    #[test]
    fn a_thick_solid_wall_and_a_snapped_wall_are_built_as_they_were() {
        let (image, session) = stage();
        let (x, z) = beside();
        let block = Wall {
            thickness: 400,
            ..plain()
        };
        let line = wall_line(block, &[(x, z), (x + 9000, z + 500)]);
        let made = wall_made(&image, &session, &line, &block).unwrap();
        // The block's foot cut along its ring (the car meets the block at its faces).
        assert_eq!(pin(&made), (25, 39, 2, 0, 1_348_215_578));
        let snapped = Wall {
            snap: true,
            reach: MOST_REACH,
            ..plain()
        };
        let line = wall_line(snapped, &[(x + 300, z - 200), (x + 17_000, z + 8300)]);
        let made = wall_made(&image, &session, &line, &snapped).unwrap();
        // A snapped wall follows the ground's edges (nothing cut; the faces beside them are laid again).
        assert_eq!(pin(&made), (8, 8, 5, 0, 13_581_527));
    }

    /// What taking lines away must give back: the course's own faces, pictures and points as
    /// they were, and nothing taken away.
    fn same_ground(image: &CourseImage, session: &Session, original: &CourseImage) {
        let removed: Vec<u32> = (0..image.faces.len() as u32)
            .filter(|&f| session.is_removed(f))
            .collect();
        assert_eq!(removed, Vec::<u32>::new(), "faces still deleted");
        assert_eq!(image.faces, original.faces);
        assert_eq!(image.pictures, original.pictures);
        assert_eq!(image.points[..original.points.len()], original.points[..]);
    }

    /// Three solid walls on a flat stage, applied: the first two cross, the third is beside them.
    fn three_walls() -> (CourseImage, Session, CourseImage) {
        let (mut image, mut session) = stage();
        let original = image.clone();
        let (x, z) = beside();
        let block = Wall {
            thickness: 400,
            ..plain()
        };
        let lines = [
            [(x, z), (x + 9000, z + 500)],
            [(x + 4000, z - 3000), (x + 5000, z + 4000)],
            [(x + 1000, z + 6000), (x + 9000, z + 6500)],
        ];
        let lines: Vec<Line> = lines
            .iter()
            .zip(1..)
            .map(|(points, id)| {
                let mut l = wall_line(block, points);
                l.id = id;
                l
            })
            .collect();
        session.set_lines(&mut image, lines).unwrap();
        for id in 1..=3 {
            let line = session.line(id).unwrap().clone();
            let made = wall_made(&image, &session, &line, &block).unwrap();
            session
                .apply_line(&mut image, id, &made, &Extras::default())
                .unwrap();
        }
        (image, session, original)
    }

    #[test]
    fn walls_taken_away_in_any_order_give_the_ground_back() {
        let orders = [
            [1, 2, 3],
            [1, 3, 2],
            [2, 1, 3],
            [2, 3, 1],
            [3, 1, 2],
            [3, 2, 1],
        ];
        for order in orders {
            let (mut image, mut session, original) = three_walls();
            assert!(
                session
                    .lines()
                    .iter()
                    .filter(|l| !l.replaced.is_empty())
                    .count()
                    >= 2,
                "the walls cut ground"
            );
            for id in order {
                session.remove_line(&mut image, id).unwrap();
            }
            same_ground(&image, &session, &original);
        }
    }

    #[test]
    fn taking_a_wall_away_is_undone_and_done_again() {
        let (mut image, mut session, original) = three_walls();
        let cut = session.line(1).unwrap().replaced.clone();
        assert!(!cut.is_empty());
        let built = image.clone();
        session.remove_line(&mut image, 1).unwrap();
        assert!(cut.iter().all(|&f| !session.is_removed(f)));
        session.undo(&mut image).unwrap();
        assert_eq!(image.faces, built.faces);
        assert!(cut.iter().all(|&f| session.is_removed(f)));
        assert_eq!(session.line(1).unwrap().replaced, cut);
        session.redo(&mut image).unwrap();
        assert!(cut.iter().all(|&f| !session.is_removed(f)));
        for id in [2, 3] {
            session.remove_line(&mut image, id).unwrap();
        }
        same_ground(&image, &session, &original);
    }

    #[test]
    fn a_wall_taken_away_after_its_ground_was_edited_keeps_the_hand_work_and_leaves_no_hole() {
        let (mut image, mut session, _) = three_walls();
        let line = session.line(1).unwrap().clone();
        let piece = line.owned.iter().find(|o| o.of.is_some()).unwrap();
        let (face, of) = (piece.face, piece.of.unwrap());
        let siblings: Vec<u32> = line
            .owned
            .iter()
            .filter(|o| o.of == Some(of))
            .map(|o| o.face)
            .collect();
        // A picture put on one piece by hand.
        session
            .change_looks(&mut image, &[face], |look| Look {
                texture: look.texture ^ 1,
                ..look
            })
            .unwrap();
        let record = image.faces[face as usize];
        let other = line.replaced.iter().copied().find(|&f| f != of).unwrap();
        let gone = session.remove_line(&mut image, 1).unwrap();
        assert_eq!(gone.kept.len(), 1, "the piece edited by hand is named");
        // The face the edited piece came from stays away, all its pieces stay (the edited one as
        // edited); the other faces it cut come back.
        assert!(session.is_removed(of));
        assert!(!session.is_removed(other));
        let left: Vec<FaceBytes> = image.faces[session.base().faces as usize..].to_vec();
        assert!(left.contains(&record));
        assert!(left.len() >= siblings.len());
        assert!(session.lines().iter().all(|l| l.id != 1));
    }

    #[test]
    fn a_wall_moved_off_ground_edited_by_hand_leaves_that_ground_as_it_was() {
        let (mut image, mut session, _) = three_walls();
        let line = session.line(3).unwrap().clone();
        let piece = line.owned.iter().find(|o| o.of.is_some()).unwrap();
        let (face, of) = (piece.face, piece.of.unwrap());
        session
            .change_looks(&mut image, &[face], |look| Look {
                texture: look.texture ^ 1,
                ..look
            })
            .unwrap();
        let mut moved = line.clone();
        for p in &mut moved.points {
            p.z += 30_000;
        }
        session
            .set_lines(
                &mut image,
                vec![
                    session.line(1).unwrap().clone(),
                    session.line(2).unwrap().clone(),
                    moved.clone(),
                ],
            )
            .unwrap();
        let block = Wall {
            thickness: 400,
            ..plain()
        };
        let made = wall_made(&image, &session, &moved, &block).unwrap();
        assert!(!made.replaces.contains(&of));
        session
            .apply_line(&mut image, 3, &made, &Extras::default())
            .unwrap();
        // The face stays away under its pieces, which stay (plain faces of the line now).
        assert!(session.is_removed(of));
        let now = session.line(3).unwrap();
        assert!(now.owned.iter().all(|o| o.of != Some(of)));
        assert!(now.owned.iter().any(|o| o.kept));
        let added = session.base().faces..u32::MAX;
        assert_eq!(&LineText::of(now).into_line(added).unwrap(), now);
    }

    #[test]
    fn pieces_are_named_in_the_lines_file() {
        let (_, session, _) = three_walls();
        let line = session.line(1).unwrap();
        assert!(line.owned.iter().any(|o| o.of.is_some()));
        let added = session.base().faces..u32::MAX;
        let back = LineText::of(line).into_line(added.clone()).unwrap();
        assert_eq!(&back, line);
        let mut text = LineText::of(line);
        text.pieces[0].1 = u32::MAX - 1;
        assert!(
            text.into_line(added.clone()).is_err(),
            "a piece of a face not cut"
        );
        let mut text = LineText::of(line);
        text.pieces.push(text.pieces[0]);
        assert!(
            text.into_line(added.clone()).is_err(),
            "a piece named twice"
        );
        let mut text = LineText::of(line);
        text.pieces.push((5, line.replaced[0]));
        assert!(text.into_line(added).is_err(), "a piece not owned");
    }

    #[test]
    fn poles_stand_along_the_line_as_they_did() {
        let (image, session) = stage();
        let (x, z) = beside();
        let poles = Poles {
            kind: 5,
            ..Poles::default()
        };
        let mut line = Line::new(2, Spec::Poles(poles));
        line.points = vec![LinePoint::new(x, z), LinePoint::new(x + 30_000, z + 2000)];
        let mut record = [0u8; super::super::image::FACE];
        record[0] = MARKER;
        record[1] = 5;
        let made = poles_made(&image, &session, &line, &poles, &record).unwrap();
        assert_eq!(pin(&made), (2, 2, 0, 0, 2_829_341_066));
    }

    #[test]
    fn what_a_built_line_says() {
        let applied = Applied {
            changed: super::super::session::Changed::Face {
                face: 0,
                removed: false,
            },
            made: 12,
            replaced: 3,
            kept: Vec::new(),
        };
        assert_eq!(
            built_message("wall line 2", &applied, &[]),
            "wall line 2 built: 12 made, 3 replaced (Ctrl+Z takes it back)"
        );
        let kept = Applied {
            kept: vec![4, 5],
            ..applied
        };
        assert_eq!(
            built_message("wall line 2", &kept, &["a".to_owned(), "b".to_owned()]),
            "wall line 2 built: 12 made, 3 replaced; 2 face(s) you edited by hand were kept and are flagged in red; a; b (Ctrl+Z takes it back)"
        );
    }

    #[test]
    fn a_typed_road_width_is_kept_to_what_a_road_can_be_and_starts_a_section() {
        assert_eq!(typed_half_width(8.0), 4000);
        assert_eq!(typed_half_width(1.0), 500);
        assert_eq!(typed_half_width(0.4), 500);
        assert_eq!(typed_half_width(500.0), 10_000);
        let road = Road::default();
        let mut line = Line::new(1, Spec::Road(road));
        line.points = (0..3).map(|i| LinePoint::new(i * 40_000, 0)).collect();
        set_road_width(&mut line, road, 1, 12.0);
        assert_eq!(line.points[1].section.map(|s| s.half_width), Some(6000));
        assert!(line.points[0].section.is_none() && line.points[2].section.is_none());
        // A second change edits the section that starts there.
        set_road_width(&mut line, road, 1, 6.0);
        assert_eq!(line.points[1].section.map(|s| s.half_width), Some(3000));
    }

    #[test]
    fn a_picture_turn_set_at_a_point_starts_a_section_there_and_each_strip_has_its_own() {
        let road = Road::default();
        let mut line = Line::new(1, Spec::Road(road));
        line.points = (0..3).map(|i| LinePoint::new(i * 40_000, 0)).collect();
        set_picture_turn(&mut line, road, 1, Strip::Verge, PictureTurn::Across);
        set_picture_turn(
            &mut line,
            road,
            1,
            Strip::Ground,
            PictureTurn::AlongMirrored,
        );
        let turns = line.points[1].section.map(|s| s.turns).expect("a section");
        assert_eq!(turns.verge, PictureTurn::Across);
        assert_eq!(turns.ground, PictureTurn::AlongMirrored);
        assert_eq!(turns.sidewalk, PictureTurn::Along);
        // The section is the road as it was just before; the other points have none.
        assert_eq!(
            line.points[1].section.map(|s| s.half_width),
            Some(road.first.half_width)
        );
        assert!(line.points[0].section.is_none() && line.points[2].section.is_none());
        // Back to along is a turn like the others (the section stays).
        set_picture_turn(&mut line, road, 1, Strip::Verge, PictureTurn::Along);
        assert_eq!(
            line.points[1].section.map(|s| s.turns.verge),
            Some(PictureTurn::Along)
        );
    }

    #[test]
    fn the_ends_of_a_secondary_road_show_a_kerb_radius_and_the_main_roads_do_not() {
        let mut side = Line::new(
            2,
            Spec::Road(Road {
                main: false,
                ..Road::default()
            }),
        );
        side.points = vec![
            LinePoint::new(0, 0),
            LinePoint::new(10_000, 0),
            LinePoint::new(20_000, 0),
        ];
        let road = Road {
            main: false,
            ..Road::default()
        };
        assert_eq!(
            kerb_field(&side, &road, 0),
            Some(super::super::junction_place::KERB_RADIUS)
        );
        assert_eq!(kerb_field(&side, &road, 1), None);
        side.points[2].corner = Some(0);
        assert_eq!(kerb_field(&side, &road, 2), Some(0));
        let main = Road { main: true, ..road };
        assert_eq!(kerb_field(&side, &main, 0), None);
    }

    /// A main road of four points with a section on the second and a split on the third.
    fn sectioned_main() -> Line {
        let mut line = Line::new(1, Spec::Road(Road::default()));
        line.points = [(0, 0), (10_000, 0), (20_000, 5_000), (30_000, 5_000)]
            .iter()
            .map(|&(x, z)| LinePoint::new(x, z))
            .collect();
        let mut town = Road::default().first;
        town.sidewalks.sides = Sides::Left;
        town.ground_left = 1000;
        town.ground_right = 6000;
        town.turns.sidewalk = PictureTurn::Across;
        line.points[1].section = Some(town);
        line.points[2].split = true;
        line.points[2].height = Some(1500);
        line.points[3].gap = true;
        line
    }

    #[test]
    fn reversing_the_race_direction_twice_is_the_identity() {
        let line = sectioned_main();
        let mut twice = line.clone();
        reverse(&mut twice).unwrap();
        assert_ne!(twice.points, line.points);
        reverse(&mut twice).unwrap();
        assert_eq!(twice.points, line.points);
        assert_eq!(twice.spec, line.spec);
        // And a road with no sections.
        let mut plain = sectioned_main();
        for p in &mut plain.points {
            p.section = None;
        }
        let mut twice = plain.clone();
        reverse(&mut twice).unwrap();
        reverse(&mut twice).unwrap();
        assert_eq!(twice.points, plain.points);
        assert_eq!(twice.spec, plain.spec);
    }

    #[test]
    fn reversing_swaps_the_start_and_the_finish_and_the_placed_splits_follow() {
        let line = sectioned_main();
        let mut r = line.clone();
        reverse(&mut r).unwrap();
        let at = |l: &Line| l.points.iter().map(|p| (p.x, p.z)).collect::<Vec<_>>();
        let mut want = at(&line);
        want.reverse();
        assert_eq!(at(&r), want);
        // The split on the third point is on the second; the fixed height went with it.
        assert!(r.points[1].split && r.points[1].height == Some(1500));
        assert!(!r.points[2].split);
        // The gap before the last point is now before the point that was before it.
        assert!(r.points[1].gap && !r.points[3].gap);
    }

    #[test]
    fn reversing_swaps_a_sections_sides_and_mirrors_its_turns() {
        let line = sectioned_main();
        let mut r = line.clone();
        reverse(&mut r).unwrap();
        // The section held from the second point to the end: now from the start to the third, the
        // road's first section.
        let Spec::Road(turned) = r.spec else {
            unreachable!()
        };
        let s = turned.first;
        assert_eq!(s.sidewalks.sides, Sides::Right);
        assert_eq!((s.ground_left, s.ground_right), (6000, 1000));
        assert_eq!(s.turns.sidewalk, PictureTurn::AcrossMirrored);
        // The stretch before it (the road's own) holds from the third point on, mirrored.
        let own = r.points[2].section.unwrap();
        assert_eq!(own.sidewalks.sides, Sides::None);
        assert_eq!(own.turns.verge, PictureTurn::AlongMirrored);
        assert!(
            r.points
                .iter()
                .enumerate()
                .all(|(k, p)| k == 2 || p.section.is_none())
        );
    }

    #[test]
    fn reversing_keeps_a_picture_blend_at_its_change_of_sections() {
        let mut line = sectioned_main();
        let blend = PictureBlend {
            on: true,
            length: 2500,
        };
        let mut section = line.points[1].section.unwrap();
        section.blend = blend;
        line.points[1].section = Some(section);
        let mut r = line.clone();
        reverse(&mut r).unwrap();
        // The change was into the section that started at the second point; turned round it is the
        // change into the road's own stretch, which now starts at the third point.
        let Spec::Road(turned) = r.spec else {
            unreachable!()
        };
        assert_eq!(turned.first.blend, PictureBlend::default());
        assert_eq!(r.points[2].section.unwrap().blend, blend);
        reverse(&mut r).unwrap();
        assert_eq!(r.points, line.points);
        assert_eq!(r.spec, line.spec);
    }

    #[test]
    fn reversing_swaps_the_per_side_sidewalk_blocks_and_mirrors_their_turns() {
        let mut line = sectioned_main();
        let mut section = line.points[1].section.unwrap();
        section.sidewalks.sides = Sides::Both;
        section.set_sides_differ(true);
        let mut left = section.walk(1);
        left.width = 3000;
        left.turn = PictureTurn::Across;
        section.set_walk(1, left);
        let right = section.walk(0);
        line.points[1].section = Some(section);
        let mut r = line.clone();
        reverse(&mut r).unwrap();
        let Spec::Road(turned) = r.spec else {
            unreachable!()
        };
        let s = turned.first;
        // The old left is the right now (its turn mirrored) and the old right the left.
        assert_eq!(s.walk(0).width, 3000);
        assert_eq!(s.walk(0).turn, PictureTurn::AcrossMirrored);
        assert_eq!(s.walk(1).width, right.width);
        assert_eq!(s.walk(1).turn, right.turn.reversed_along());
        assert!(s.sides_differ());
        reverse(&mut r).unwrap();
        assert_eq!(r.points, line.points);
        assert_eq!(r.spec, line.spec);
    }

    #[test]
    fn only_the_main_road_has_a_race_direction() {
        let mut line = sectioned_main();
        line.spec = Spec::Road(Road {
            main: false,
            ..Road::default()
        });
        assert!(why_not_reversed(&line).is_some());
        assert!(reverse(&mut line).is_err());
        assert!(why_not_reversed(&sectioned_main()).is_none());
    }

    #[test]
    fn a_road_has_one_start_and_one_finish_mark_and_turning_it_round_swaps_them() {
        let mut line = Line::new(1, Spec::Road(Road::default()));
        line.points = (0..6).map(|k| LinePoint::new(k * 100_000, 0)).collect();
        line.points[2].split = true;
        set_ends_at_points(&mut line, true);
        set_route_end(&mut line, 2, RouteEnd::Start, true);
        assert_eq!(line.points[2].route_end, Some(RouteEnd::Start));
        assert!(!line.points[2].split, "a start is not a split too");
        set_route_end(&mut line, 1, RouteEnd::Start, true);
        assert_eq!(line.points[2].route_end, None, "one start on a road");
        set_route_end(&mut line, 4, RouteEnd::Finish, true);
        reverse(&mut line).unwrap();
        assert_eq!(line.points[4].route_end, Some(RouteEnd::Finish));
        assert_eq!(line.points[1].route_end, Some(RouteEnd::Start));
        // A split marked on the start takes the start's mark off; a road past its points has none.
        set_split(&mut line, &[1].into(), true);
        assert_eq!(line.points[1].route_end, None);
        set_ends_at_points(&mut line, false);
        assert!(line.points.iter().all(|p| p.route_end.is_none()));
    }
}
