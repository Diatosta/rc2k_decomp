//! The Lines tool: lines of points laid on the ground that a fence or a row of objects (poles) is
//! built along. A click on the ground adds a point to the line being edited (or starts a line), a
//! click on the line's curve puts a point into it, a drag moves points, Delete takes them away, a
//! box chooses them. Nothing is built while editing: Apply builds the line's faces, which replace
//! the ones it made before (one step to undo). The rules are `rc2k_core::stage_edit::lines`; this
//! is the tool's state, its mouse work, its drawing and its part of the panel; Apply and its history
//! (`apply`), the looks' rows (`looks`), the chosen points' rows (`points`) and the wall and pole
//! panels (`walls`) are in the files beside it.

use super::lines_over_ui::Change;
use super::panel::{Screen, along, game_place, outline, said, units_text};
use super::state::{Editor, Tool};
use super::texture_pick::PickTarget;
use super::value_field::{Field, Format, Scale};
use crate::platform::ffi::imgui::ui::{
    ItemHoveredFlags, MouseButton, StyleColor, TabItemFlags, TreeNodeFlags, Ui,
};
use rc2k_core::race::extended_course::Extras;
use rc2k_core::stage_edit::EditError;
use rc2k_core::stage_edit::build::TWO_SIDED;
use rc2k_core::stage_edit::build_status::{self, LineFacts, PreviewFacts, Status as BuildStatus};
use rc2k_core::stage_edit::commands::Cmd;
use rc2k_core::stage_edit::drawn_edges::{self, DrawnEdges};
use rc2k_core::stage_edit::favourites::Clicked;
use rc2k_core::stage_edit::handle::{self, Axis};
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::image::{Point, UNIT, is_drawn};
use rc2k_core::stage_edit::item_tabs::{self, Chosen as TabChosen, Kind as TabKind, Tab, Tabs};
use rc2k_core::stage_edit::junction_place;
use rc2k_core::stage_edit::land_ease::{self, EaseShape, LandFrom, SetLand, SideLand};
use rc2k_core::stage_edit::land_grain::{
    DEFAULT_LAND_STEP, LAND_REACHES, LAND_STEPS, default_land_reach, land_reach_in_force,
};
use rc2k_core::stage_edit::line_menu;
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
use rc2k_core::stage_edit::new_stage::{self, HEIGHT, RUN_OUT, RUN_UP, TILE};
use rc2k_core::stage_edit::objects;
use rc2k_core::stage_edit::pick::pick;
use rc2k_core::stage_edit::road_apply;
use rc2k_core::stage_edit::road_attach::{self, Renumber};
use rc2k_core::stage_edit::road_blend;
use rc2k_core::stage_edit::road_carry;
use rc2k_core::stage_edit::road_closed;
use rc2k_core::stage_edit::road_file::ReadNote;
use rc2k_core::stage_edit::road_ford::{BANKS, BOTTOMS, DEPTHS, Ford};
use rc2k_core::stage_edit::road_gates;
use rc2k_core::stage_edit::road_height;
use rc2k_core::stage_edit::road_line::{self, Road};
use rc2k_core::stage_edit::road_looks::{self, PictureTurn, Textures};
use rc2k_core::stage_edit::road_over::Band;
use rc2k_core::stage_edit::road_route::{RoadEnds, RouteEnd};
use rc2k_core::stage_edit::road_sections::{
    EASE, GROUNDS, KERBS, RoadSection, SIDEWALKS, SideWalk, Sides,
};
use rc2k_core::stage_edit::selection::{Combine, Rect};
use rc2k_core::stage_edit::stream::{self as stream_rules, Stream};
use rc2k_core::stage_edit::trouble::{Warning, Where};
use rc2k_core::stage_edit::wall_attach;
use std::collections::BTreeSet;
use std::sync::Arc;

mod apply;
mod looks;
mod points;
pub(super) mod wall_picture;
mod walls;

pub(super) use apply::*;
pub(super) use looks::*;
use points::*;
pub(super) use points::{start_section_here, start_side_road};
pub(super) use walls::*;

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
/// The share of its opacity a line has where it is the ground's line under a road's (and for a
/// height the road works out).
const FAINT: f32 = 0.45;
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
/// The main road's start line and finish line across the road.
const START_LINE: [f32; 4] = [0.3, 1.0, 0.35, 1.0];
const FINISH_LINE: [f32; 4] = [1.0, 0.3, 0.3, 1.0];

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

/// Laying the stage again from its lines alone (`apply::ask_bare`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Bare {
    #[default]
    Off,
    /// The question is up for road line `line`: what the stage would lose (`None`: it cannot be
    /// told, the stage has no record of what its lines laid).
    Asked {
        line: u32,
        lost: Option<Vec<String>>,
    },
    /// Road line N's Apply lays the stage from its lines alone.
    Laying(u32),
}

/// An Apply of a line that the builder refused: the line's check number when it was (the refusal
/// stands until the line changes) and why.
pub struct ApplyRefusal {
    line: u32,
    fingerprint: u32,
    why: String,
}

/// An Apply of line `id` that was refused for `why` is noted for the Item panel's bar, until the
/// line changes or an Apply starts.
pub(super) fn note_refused(editor: &mut Editor, id: u32, why: String) {
    if let Some(line) = editor.session.line(id) {
        editor.lines.refused = Some(ApplyRefusal {
            line: id,
            fingerprint: line.fingerprint(),
            why,
        });
    }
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
    /// A New line button is held: the next click on the view starts a line of kind `next` where it
    /// lands (it chooses no line or point there), until the line's first point is placed or
    /// Escape lets go.
    pub starting: bool,
    /// A point of a snapping wall was just put where no corner is within the wall's reach (the
    /// line, and its reach): told once for each line (`laid_told`).
    pub laid_here: Option<(u32, i32)>,
    pub laid_told: BTreeSet<u32>,
    /// Where on the ground the right click that opened the menu was (a line started from the
    /// menu starts there), in whole millimetres.
    pub menu_place: Option<[i32; 2]>,
    /// Whether the player chose what the next click starts: until then a stage with no road line
    /// has the road as the thing to start.
    pub kind_chosen: bool,
    /// The roads worked out for the lines tied to them, and the drag of a handle.
    pub tie: super::lines_tie_ui::TieTool,
    /// The side-on height strip's handle being dragged.
    pub strip: super::height_strip::StripState,
    /// The heights the road lines' unfixed points are worked out to.
    pub worked: super::worked::WorkedCache,
    /// What the editor offers for a refusal about heights.
    pub offers: super::height_offer::OfferCache,
    /// The roads offered to the ends of the line being edited, to attach them to.
    pub attach_offers: super::lines_attach_ui::OfferedRoads,
    /// The wall ends offered to the ends of the wall line being edited.
    pub end_offers: super::lines_attach_ui::OfferedEnds,
    /// The ground, as the course was when it was found.
    ground: Option<(u32, Arc<Ground>)>,
    /// The ground's corners and edges for a line that snaps to them: the course's revision and the
    /// line's number it was found for.
    graph: Option<(u32, u32, Arc<CornerGraph>)>,
    /// The height typed for a point, in metres.
    pub height: f64,
    /// The road line's preview (before Apply): switch and what was built.
    pub preview: super::road_preview::Preview,
    /// The last Apply that was refused after it was asked.
    pub refused: Option<ApplyRefusal>,
    /// The road builds that run on a thread of their own.
    pub jobs: super::road_job::RoadJobs,
    /// Laying the stage again from its lines alone: asked (the question shows what it leaves out),
    /// or under way for the road line named (its build runs as an Apply's).
    pub bare: Bare,
    /// The info records of the road line's three textures, by texture number, read where the
    /// course is at hand (`note_records`).
    records: Vec<(u16, [u8; 0x80])>,
    /// The textures whose record could not be read (told once, not tried again every frame).
    unreadable_records: Vec<u16>,
    /// The wall presets' panel.
    pub presets: super::wall_presets::PresetPanel,
    /// The column and layer chosen in the wall's picture (`wall_picture::chosen_cell`).
    pub wall_cell: (usize, usize),
    /// The road presets' panel.
    pub road_presets: super::road_presets::RoadPanel,
    /// The stream looks' panel.
    pub stream_presets: super::stream_looks::StreamPanel,
    /// The box of the chosen road point's fields and the junction palette.
    pub point_box: super::point_box::PointBox,
    /// The Item panel's tab for each kind of line.
    pub tabs: Tabs,
    /// What reading the lines found in an older shape (`road_file::ReadNote`), until the next save
    /// writes them in the new one and says so.
    pub old_shape: Vec<ReadNote>,
}

/// `notes` of what reading the lines file `file` found to tell, logged with the file's name: the
/// lines read in an older shape are kept for the next save, a retired key is passed over. What the
/// editor says of them at once (none: there were none): how many of each, and each line in an
/// older shape that let go of something.
pub(super) fn note_old_shape(
    editor: &mut Editor,
    file: &str,
    notes: Vec<ReadNote>,
) -> Option<String> {
    if notes.is_empty() {
        return None;
    }
    for note in &notes {
        crate::program_log::log(&format!("editor: {file}: {}", note.text()));
    }
    let (moved, notes): (Vec<ReadNote>, Vec<ReadNote>) =
        notes.into_iter().partition(ReadNote::settings_moved);
    let (shapes, retired): (Vec<ReadNote>, Vec<ReadNote>) =
        notes.into_iter().partition(ReadNote::older_shape);
    let mut said = Vec::new();
    if !shapes.is_empty() {
        said.push(format!(
            "{} road line(s) were saved in an older shape: their looks are read as each one's section 1 and the stage builds the same; the next save writes them in the new shape",
            shapes.len()
        ));
        said.extend(shapes.iter().filter(|n| n.let_go()).map(ReadNote::text));
    }
    if !retired.is_empty() {
        said.push(format!(
            "{} road line(s) have the retired key `land`: it is passed over (every stage's land is one surface with its roads) and the next save writes them without it",
            retired.len()
        ));
    }
    if !moved.is_empty() {
        said.push(format!(
            "{} road line(s) had the picture blend, kerb radius or junction blend on the line: they are each section's and each end's now, the same on every one, and the next save writes them so",
            moved.len()
        ));
    }
    editor.lines.old_shape.extend(shapes);
    editor.lines.old_shape.extend(moved);
    Some(said.join("; "))
}

/// What a save that wrote the lines says of those read in an older shape (none: there were none);
/// they are in the new shape from now on.
pub(super) fn old_shape_saved(editor: &mut Editor) -> Option<String> {
    if editor.lines.old_shape.is_empty() {
        return None;
    }
    let count = editor.lines.old_shape.len();
    editor.lines.old_shape.clear();
    Some(format!(
        "{count} road line(s) saved in an older shape were written in the new one"
    ))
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
                let note = format!(
                    "the record of texture {t} cannot be read, so its picture is laid as if it were not mapped from the world: {why}"
                );
                crate::program_log::log(&format!("editor: {note}"));
                // A texture the table lacks is told with the line that names it (`missing_textures`).
                if rc2k_core::stage_edit::check::texture_problem_of(&editor.texture_table(), t)
                    .is_none()
                {
                    editor.message = note;
                }
                editor.lines.unreadable_records.push(t);
            }
        }
    }
    editor.lines.records = records;
}

/// The edges drawn in the picture of `texture` as a road that lays it in the corner order `order`
/// shows it, or why they cannot be told (its record is not at hand, its picture cannot be read).
pub(super) fn road_edges(
    editor: &Editor,
    table: &[u32],
    texture: u16,
    order: u8,
) -> Result<DrawnEdges, String> {
    let kind = *table
        .get(usize::from(texture))
        .ok_or("the stage has no such texture")?;
    let (_, record) = (editor.lines.records.iter())
        .find(|(n, _)| *n == texture)
        .ok_or("its record cannot be read")?;
    let id = super::browser::id_of_texture(editor, table, texture)
        .ok_or("the stage has no such texture")?;
    super::thumbs::road_edges(&id, kind, record, order)
}

/// The drawn edges of the pictures of every road section that has none yet, measured and kept with
/// the section, with no step of undo (an Apply does it, and what it builds is told by them). A
/// warning for each picture that cannot be read: its road is laid as if no edge was drawn in it.
pub(super) fn settle_drawn_edges(editor: &mut Editor) -> Vec<Warning> {
    let mut lines = editor.session.lines().to_vec();
    let table = editor.texture_table();
    let (given, unread) = drawn_edges::fill(&mut lines, |texture, order| {
        road_edges(editor, &table, texture, order)
    });
    let told = unread
        .iter()
        .filter_map(|picture| {
            let line = lines.iter().find(|l| l.id == picture.line)?;
            let at = line.points.get(picture.point)?;
            let at = [at.x, at.z].map(|mm| f64::from(mm) / 1000.0);
            Some(Warning::new(
                Where::point(picture.point, at).on(line.id),
                format!(
                    "{}: the edges drawn in the picture of texture {}, from point {}, cannot be measured ({}), so the road is laid as if the picture had none; type them in the Road band (\"Edges drawn in the picture\")",
                    line.label(),
                    picture.texture,
                    picture.point + 1,
                    picture.why
                ),
            ))
        })
        .collect();
    if given {
        editor.session.restore_lines(lines);
    }
    told
}

/// Whether the picture of texture `texture` is laid from the world's x and z (as far as the record
/// is known).
pub(super) fn world_mapped(editor: &Editor, texture: u16) -> bool {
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
    editor.lines.starting = false;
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
/// (texture N clicked in the browser); a tied line's `tiego`, `tiefrom`, `tieto`, `tieround`
/// (`lines_tie_ui::probe`).
#[cfg(feature = "remote")]
pub(super) fn probe_button(editor: &mut Editor, what: &str) -> String {
    if let Some(done) = super::road_presets::probe(editor, what)
        .or_else(|| super::stream_looks::probe(editor, what))
        .or_else(|| super::wall_presets::probe(editor, what))
        .or_else(|| super::lines_attach_ui::probe(editor, what))
        .or_else(|| super::point_box::probe(editor, what))
        .or_else(|| super::lines_tie_ui::probe(editor, what))
    {
        return done;
    }
    // `wallway`: the way the wall line being edited takes over the ground's edges, as Apply would
    // build it: its length against the straight line through its places' ends, and the places.
    if what == "wallway" {
        let Some(line) = current(editor).cloned() else {
            return "no line is being edited".to_owned();
        };
        let Some(fence) = snapping(&line) else {
            return "the line is not a wall that snaps".to_owned();
        };
        let graph = graph_of(editor, &line);
        let way = wall_follow(&line, &fence, &graph);
        let places: Vec<[f64; 2]> = way.places.iter().map(|p| p.1).collect();
        let length: f64 = places
            .windows(2)
            .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
            .sum();
        let straight = match (places.first(), places.last()) {
            (Some(a), Some(b)) => ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt(),
            _ => 0.0,
        };
        let listed: Vec<String> = places
            .iter()
            .map(|p| format!("{:.2},{:.2}", p[0], p[1]))
            .collect();
        return format!(
            "{} places, {length:.2} m over the ground, {straight:.2} m end to end, {} refused: {}",
            places.len(),
            way.refused.len(),
            listed.join(" ")
        );
    }
    if what == "section" {
        let (Some(line), Some(&k)) = (current(editor), editor.lines.selected.iter().next()) else {
            return "choose a point of a road line first".to_owned();
        };
        let Spec::Road(road) = line.spec else {
            return "the line is not a road".to_owned();
        };
        if line.section_from(k).is_some() {
            return format!("a section starts at point {} already", k + 1);
        }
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
    // `land-face METRES [REACH]`: the size of the land's faces and how far past the roads' edges a
    // finer size reaches, in metres, on the main road being edited.
    if let Some(rest) = what.strip_prefix("land-face ") {
        let mut words = rest.split_whitespace().map(str::parse::<f64>);
        let (Some(Ok(face)), reach) = (words.next(), words.next()) else {
            return "land-face METRES [REACH]".to_owned();
        };
        let Some(Spec::Road(road)) = current(editor).map(|l| l.spec) else {
            return "edit the main road first".to_owned();
        };
        if !road.main {
            return "edit the main road first".to_owned();
        }
        let mm = (face * 1000.0).round() as i32;
        let reach_mm = match reach {
            Some(Ok(r)) => (r * 1000.0).round() as i32,
            Some(Err(_)) => return "land-face METRES [REACH]".to_owned(),
            None => land_reach_in_force(mm, road.land_reach),
        };
        if let Some(why) = rc2k_core::stage_edit::land_grain::Grain::problem(mm, reach_mm) {
            return why;
        }
        // A reach said is kept as said; one not said stays the size's default.
        let set = match reach {
            Some(_) => Some(reach_mm),
            None => road.land_reach,
        };
        edit(editor, |l, _| line_tool::set_land_grain(l, mm, set));
        return format!(
            "land faces {face} m, reaching {} m",
            f64::from(reach_mm) / 1000.0
        );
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
        let Some(section) = line.section_from(k) else {
            return "no section starts at the chosen point".to_owned();
        };
        let differ = !section.sides_differ();
        edit(editor, |l, _| {
            if let Some(s) = l.section_from_mut(k) {
                s.set_sides_differ(differ);
            }
        });
        return format!("sides differ: {differ}");
    }
    // "Lay the stage again from the lines" pressed (`relay`), and its question answered Lay again
    // (`relay-yes`): what it leaves out, or the Apply's message.
    if what == "relay" {
        let Some(id) = current(editor).map(|l| l.id) else {
            return "choose a road line first".to_owned();
        };
        apply::ask_bare(editor, id);
        return match &editor.lines.bare {
            Bare::Asked { lost: None, .. } => {
                "asked: no record of what the lines laid, hand work cannot be told".to_owned()
            }
            Bare::Asked {
                lost: Some(list), ..
            } => format!("asked: leaves out {}", list.join("; ")),
            _ => editor.message.clone(),
        };
    }
    if what == "relay-yes" {
        let Bare::Asked { line, .. } = editor.lines.bare.clone() else {
            return "no question is up".to_owned();
        };
        apply::lay_bare(editor, line);
        return editor.message.clone();
    }
    // The main road's "Road ends at its points" ticked or not.
    if let Some(on) = match what {
        "ends-on" => Some(true),
        "ends-off" => Some(false),
        _ => None,
    } {
        let Some(Spec::Road(road)) = current(editor).map(|l| l.spec) else {
            return "choose a road line first".to_owned();
        };
        if !road.main {
            return "the road's ends are the main road's setting".to_owned();
        }
        edit(editor, |l, _| line_tool::set_ends_at_points(l, on));
        return format!("ends at points: {on}");
    }
    // "Start line here" / "Finish line here" ticked (or not) for the chosen point.
    if let Some((end, on)) = match what {
        "start-here" => Some((RouteEnd::Start, true)),
        "start-off" => Some((RouteEnd::Start, false)),
        "finish-here" => Some((RouteEnd::Finish, true)),
        "finish-off" => Some((RouteEnd::Finish, false)),
        _ => None,
    } {
        let Some(&k) = editor.lines.selected.iter().next() else {
            return "choose a point of the main road first".to_owned();
        };
        edit(editor, |l, _| line_tool::set_route_end(l, k, end, on));
        return format!("{} at point {}: {on}", end.name(), k + 1);
    }
    if what == "sidewalks-both" {
        let (Some(line), Some(&k)) = (current(editor), editor.lines.selected.iter().next()) else {
            return "choose a point of a road line first".to_owned();
        };
        let Some(section) = line.section_from(k) else {
            return "no section starts at the chosen point".to_owned();
        };
        let first = line_tool::first_sidewalk(&section, Sides::Both);
        let pictures = if first {
            default_sidewalk_pictures(editor)
        } else {
            None
        };
        edit(editor, |l, _| {
            if let Some(s) = l.section_from_mut(k) {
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

/// What to tell when `line` names a texture its stage's table has no entry for (a line was
/// saved while the texture was not kept with the stage): the line, the point and the setting,
/// the texture, and the way out. The line is left as it is.
pub(super) fn missing_texture_of(editor: &Editor, line: &Line) -> Option<String> {
    line_tool::other_lines::missing_texture(&editor.texture_table(), line)
}

/// `missing_texture_of` for every line of the stage, as one text.
pub(super) fn missing_textures(editor: &Editor) -> Option<String> {
    let told: Vec<String> = editor
        .session
        .lines()
        .iter()
        .filter_map(|line| missing_texture_of(editor, line))
        .collect();
    (!told.is_empty()).then(|| {
        format!(
            "the stage's lines are kept as they are, but cannot be applied or saved as they stand: {}",
            told.join("; ")
        )
    })
}

/// Makes the lines `after` (one step). Whether they were taken: not where the change moves an
/// attached end or takes away a line one is attached to (refused with the reason).
pub(super) fn set_lines(editor: &mut Editor, after: Vec<Line>) -> bool {
    let before = editor.session.lines();
    if let Some(why) =
        road_attach::refusal(before, &after).or_else(|| wall_attach::refusal(before, &after))
    {
        editor.refuse(why);
        return false;
    }
    let held = wall_ends(&after);
    let did = editor.session.set_lines(&mut editor.image, after);
    said(editor, did, "");
    // A wall's end at a cut of a tied line that is gone with this change (its junction) is let go.
    let now = wall_ends(editor.session.lines());
    for (id, start) in held.iter().filter(|end| !now.contains(end)) {
        editor.status.noted(&format!(
            "Wall line {id}: its {} was attached at a gap that is gone, so it is let go where it is",
            if *start { "start" } else { "end" }
        ));
    }
    true
}

/// The attached wall ends of `lines`: the line's number and whether the end is its start.
fn wall_ends(lines: &[Line]) -> Vec<(u32, bool)> {
    lines
        .iter()
        .flat_map(|l| {
            wall_attach::attached(l)
                .into_iter()
                .map(|(k, _)| (l.id, k == 0))
        })
        .collect()
}

/// Changes the line being edited with `change` (one step); its points are given to `change`
/// with the chosen ones' numbers.
pub(super) fn edit(editor: &mut Editor, change: impl FnOnce(&mut Line, &mut BTreeSet<usize>)) {
    edit_taken(editor, change);
}

/// `edit`, for a change of places or heights that an attached end may refuse: whether it was taken.
/// When it was not, the reason has been said and must stay the message.
pub(super) fn edit_taken(
    editor: &mut Editor,
    change: impl FnOnce(&mut Line, &mut BTreeSet<usize>),
) -> bool {
    edit_points(editor, |line, selected| {
        change(line, selected);
        None
    })
}

/// `edit` for a change that may put points into the line, take some away or turn them round:
/// `change` says which it did, and the ends attached to the line keep to the same points of it
/// (`road_attach::renumber`). Whether the change was taken: when it was refused the reason has been
/// said, and the same points stay chosen.
pub(super) fn edit_points(
    editor: &mut Editor,
    change: impl FnOnce(&mut Line, &mut BTreeSet<usize>) -> Option<Renumber>,
) -> bool {
    let Some(id) = editor.lines.current else {
        return false;
    };
    let mut lines = editor.session.lines().to_vec();
    let Some(line) = lines.iter_mut().find(|l| l.id == id) else {
        return false;
    };
    let chosen = editor.lines.selected.clone();
    let mut selected = std::mem::take(&mut editor.lines.selected);
    let before = line.clone();
    let how = change(line, &mut selected);
    drawn_edges::forget_changed(&before, line);
    editor.lines.selected = selected;
    if let Some(how) = how {
        road_attach::renumber(&mut lines, id, &how);
    }
    let taken = set_lines(editor, lines);
    if !taken {
        editor.lines.selected = chosen;
    }
    taken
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
        editor.lines.starting = false;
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
        // A road line is drawn at the height it will be built at (its unfixed points at the
        // height the slope gives them), with the ground's own line faint beneath.
        let worked = editor.lines.worked.of(&shown);
        let lifted = editor.lines.worked.lifted(&shown);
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
        // A stretch of the line with no ground edges near it: ringed in red, as Apply refuses it.
        if let Some(follow) = follow {
            for r in &follow.refused {
                let mut last: Option<Point> = None;
                for p in resample(&[r.from, r.to], line_tool::DRAWN_STEP) {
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
        let ground_tone = [colour[0], colour[1], colour[2], colour[3] * FAINT];
        let mut last: Option<Point> = None;
        for &(at, height) in worked.iter().flat_map(|w| &w.curve) {
            let here = line_tool::raised(at, height);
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
        for path in &paths {
            let mut last: Option<Point> = None;
            for p in path {
                let here = line_tool::draped(&ground, *p);
                if worked.is_some() {
                    if let Some(before) = last
                        && let Some((a, b)) = screen.segment(before, here)
                    {
                        list.add_line(a, b, ground_tone).thickness(scale).build();
                    }
                    last = Some(here);
                    continue;
                }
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
            // The point's own height, else the road's at it.
            let own = p.height;
            let p = &lifted.points[k];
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
            // A free point (or one at another wall's end) is drawn in the line's own colour: it is not on a corner.
            let on_corner =
                !p.stays() && follow.is_some_and(|f| f.points.get(k).is_some_and(Option::is_some));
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
            if let Some(section) = line.section_from(k) {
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
            // A point up off the ground stands on a stem from it, with the height named: a point
            // that fixes its height in full, one the road's slope gives a height to faint.
            if let Some(h) = p.height {
                let tone = if own.is_some() {
                    tone
                } else {
                    [tone[0], tone[1], tone[2], tone[3] * FAINT]
                };
                let below = world(&ground, &LinePoint { height: None, ..*p }, 0.15);
                if let Some(foot) = screen.on_window(below) {
                    list.add_line(foot, at, tone).thickness(scale).build();
                }
                if mine {
                    list.add_text(
                        [at[0] + r * 1.4, at[1] - r * 3.6],
                        tone,
                        if own.is_some() {
                            format!("{:.1} m", f64::from(h) / 1000.0)
                        } else {
                            format!("{:.1} m (slope)", f64::from(h) / 1000.0)
                        },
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
        // The main road's start and finish lines across the road, where Apply lays them (or, on
        // the line being edited, why its line has no room for the route).
        match worked.as_ref().and_then(|w| w.route.as_ref()) {
            Some(Ok(route)) => {
                for (timed, tone, name) in [
                    (route.start, START_LINE, "start"),
                    (route.finish, FINISH_LINE, "finish"),
                ] {
                    let across = [-timed.along[1], timed.along[0]];
                    let end = |side: f64| {
                        line_tool::raised(
                            [
                                timed.at[0] + across[0] * timed.half_width * side,
                                timed.at[1] + across[1] * timed.half_width * side,
                            ],
                            timed.height,
                        )
                    };
                    if let Some((a, b)) = screen.segment(end(-1.0), end(1.0)) {
                        list.add_line(a, b, OUTLINE)
                            .thickness((3.0 + OUTLINE_EXTRA) * scale)
                            .build();
                        list.add_line(a, b, tone).thickness(3.0 * scale).build();
                        if mine {
                            list.add_text([b[0] + r, b[1] - r], tone, name);
                        }
                    }
                }
            }
            Some(Err(why)) if mine => {
                if let Some(at) = shown
                    .points
                    .first()
                    .and_then(|p| on_window(screen, &ground, p))
                {
                    list.add_text([at[0] + r * 1.4, at[1] + r * 3.0], FLAGGED, why);
                }
            }
            _ => {}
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
pub(super) fn reach(ui_size: f32) -> f32 {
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
    // A held New line button: the click starts the line there, whatever it lands on.
    if editor.lines.starting {
        return false;
    }
    if super::lines_tie_ui::press(editor, screen, at, font) {
        return true;
    }
    let ground = ground_of(editor);
    let nearest = |editor: &Editor, line: &Line| -> Option<usize> {
        // The points as they are drawn: at the heights the road works out for them.
        let line = editor.lines.worked.lifted(line);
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
        .and_then(|l| Some((l.clone(), nearest(editor, l)?)));
    if found.is_none() {
        found = editor
            .session
            .lines()
            .iter()
            .filter(|l| l.tie.is_none() && Some(l.id) != editor.lines.current)
            .find_map(|l| Some((l.clone(), nearest(editor, l)?)));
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
        .then(|| {
            vertical_start(
                editor,
                screen,
                &ground,
                &editor.lines.worked.lifted(&line),
                at,
            )
        })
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

/// Whether the mouse holds something of a line: its points, or a handle of a line tied to a road.
pub(super) fn dragging(editor: &Editor) -> bool {
    editor.lines.drag.is_some() || editor.lines.tie.drag.is_some()
}

/// The mouse moved with a press on a point: the chosen points follow it (a tied line's end handle
/// rounds to the step with `control` or the Snap switch).
pub(super) fn follow(editor: &mut Editor, screen: &Screen, at: [f32; 2], control: bool) {
    if editor.lines.tie.drag.is_some() {
        super::lines_tie_ui::follow(editor, screen, at, control);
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
        let raised = edit_taken(editor, |line, _| {
            line_tool::raise_points(line, &up.heights, up.lift, road);
        });
        if !raised {
            return;
        }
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
    let moved = edit_taken(editor, |line, _| {
        let snap = snap.as_ref().map(|(graph, fence)| (&**graph, fence));
        line_tool::move_points(line, &drag.points, drag.offset, snap);
    });
    if !moved {
        return;
    }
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
/// clicked on it, or added at the line's end; with no line being edited it starts one (a held New
/// line button starts one wherever the click lands, on another line's curve too).
///
/// With `free` (Alt held) a point of a wall that snaps to the ground's corners is left where it is
/// put (`LinePoint::free`): the stretches to and from it are laid as a wall that does not snap.
pub(super) fn click(editor: &mut Editor, screen: &Screen, at: [f32; 2], font: f32, free: bool) {
    let Some(place) = ground_click(editor, screen, at) else {
        editor.refuse("not put: no face there, click the ground");
        return;
    };
    if editor.lines.starting {
        editor.lines.current = None;
        start_line_at(editor, place, free);
        return;
    }
    if choose_line_by_curve(editor, screen, place, font) {
        return;
    }
    if let Some(tie) = current(editor).and_then(|l| l.tie) {
        editor.refuse(format!(
            "not put: this line is tied to road line {}, its points are worked out from the road: move its start or end by the green circles, by a point near an end, by G or by right-clicking the road, or untie it first",
            tie.road
        ));
        return;
    }
    let metres = [f64::from(place[0]) / 1000.0, f64::from(place[1]) / 1000.0];
    let mut point = LinePoint::new(place[0], place[1]);
    if let Some(line) = current(editor).cloned()
        && let Some(fence) = snapping(&line)
    {
        if free {
            point.free = true;
        } else if let Some([x, z]) = corner_of(&graph_of(editor, &line), &fence, place) {
            point = LinePoint::new(x, z);
        } else {
            editor.lines.laid_here = Some((line.id, fence.reach));
        }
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
        let put = edit_points(editor, |line, selected| {
            let place = inside.unwrap_or(line.points.len());
            said = line_tool::put_point(line, selected, point, inside);
            Some(Renumber::Inserted(place))
        });
        if !put {
            return;
        }
        editor.message = said;
        tell_laid_here(editor);
        if inside.is_none() {
            super::lines_tie_ui::ask_if_beside(editor);
        }
        return;
    }
    start_line_at(editor, place, free);
}

/// A point of a wall that snaps was put where no corner of the ground is within its reach: it is
/// laid on the ground there (the wall runs straight to it), said once for each line.
fn tell_laid_here(editor: &mut Editor) {
    let Some((id, reach)) = editor.lines.laid_here.take() else {
        return;
    };
    if editor.lines.laid_told.insert(id) {
        editor.message = format!(
            "{}; no corner of the ground within its reach ({:.1} m): it is laid where it is and the wall runs straight to it (said once)",
            editor.message,
            f64::from(reach) / 1000.0
        );
    }
}

/// A new line of the kind chosen to start next, its first point at `place` (whole millimetres): on
/// a corner of the ground near it for a wall that snaps, unless `free`.
fn start_line_at(editor: &mut Editor, place: [i32; 2], free: bool) {
    let mut point = LinePoint::new(place[0], place[1]);
    let id = editor.next_line_id();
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
        if free {
            point.free = true;
        } else if let Some([x, z]) = corner_of(&graph_of(editor, &line), &fence, place) {
            point = LinePoint::new(x, z);
        } else {
            editor.lines.laid_here = Some((id, fence.reach));
        }
    }
    line.points.push(point);
    let mut lines = editor.session.lines().to_vec();
    lines.push(line);
    editor.lines.current = Some(id);
    editor.lines.selected = BTreeSet::from([0]);
    editor.lines.starting = false;
    set_lines(editor, lines);
    let offer = junction_place::offer_for_start(editor.session.lines(), id);
    editor.message = match (took_wall, offer) {
        (Some(took), _) => {
            format!("a new line started, {took}: click the ground for its next points")
        }
        (None, Some(offer)) => format!(
            "a new road started {:.0} m from point {} of {}: click the ground for its next points, or make it a junction there (Item panel)",
            offer.away,
            offer.point + 1,
            editor
                .session
                .line(offer.road)
                .map_or_else(|| format!("road line {}", offer.road), Line::label)
        ),
        (None, None) => "a new line started: click the ground for its next points".to_owned(),
    };
    tell_laid_here(editor);
}

/// What a New line button is called and says it is for.
fn new_line_button(kind: NewLine) -> (&'static str, &'static str) {
    match kind {
        NewLine::Road => (
            "Road",
            "Starts a new road at the next click, beside another road too (the first road is the stage's main road).",
        ),
        NewLine::Walls => (
            "Wall",
            "Starts a new wall, fence or tree wall at the next click; choose its look below first.",
        ),
        NewLine::Poles => (
            "Poles",
            "Starts a new line of poles (objects along it) at the next click.",
        ),
        NewLine::Stream => (
            "Stream",
            "Starts a new stream at the next click: a channel cut into the ground and filled with water. Where it meets a road, the road needs a ford.",
        ),
    }
}

/// A New line button pressed: the line being edited is let go and the next click on the view starts
/// a line of `kind` where it lands, until its first point is placed or Escape lets go.
pub(super) fn hold_new(editor: &mut Editor, kind: NewLine) {
    if kind == NewLine::Road
        && let Some(why) = road_unavailable(editor)
    {
        editor.refuse(format!("no new road: {why}"));
        return;
    }
    editor.tool = Tool::Line;
    editor.lines.drag = None;
    editor.lines.current = None;
    editor.lines.selected.clear();
    editor.lines.kind_chosen = true;
    editor.lines.next = kind;
    editor.lines.starting = true;
    editor.message = format!(
        "new {}: click where it starts (Escape lets go)",
        new_line_button(kind).0.to_lowercase()
    );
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

/// What a right click in the Lines tool is on, for its menu: a point of a line (chosen as a left
/// click chooses it; the chosen points stay when it is among them), else a line's curve (that line
/// is chosen), else the ground (its place is kept: a line started from the menu starts there).
pub(super) fn menu_target(
    editor: &mut Editor,
    screen: &Screen,
    at: [f32; 2],
    font: f32,
) -> Clicked {
    editor.lines.menu_place = ground_click(editor, screen, at);
    let ground = ground_of(editor);
    let nearest = |editor: &Editor, line: &Line| -> Option<usize> {
        let line = editor.lines.worked.lifted(line);
        let places = line
            .points
            .iter()
            .enumerate()
            .filter_map(|(k, p)| Some((k, on_window(screen, &ground, p)?)));
        line_tool::nearest_within(places, at, reach(font))
    };
    // A point of the line being edited first, else a point of another line.
    let mut found = current(editor)
        .filter(|l| l.tie.is_none())
        .and_then(|l| Some((l.id, nearest(editor, l)?)));
    if found.is_none() {
        found = editor
            .session
            .lines()
            .iter()
            .filter(|l| l.tie.is_none() && Some(l.id) != editor.lines.current)
            .find_map(|l| Some((l.id, nearest(editor, l)?)));
    }
    let curve = match (found, editor.lines.menu_place) {
        (None, Some(place)) => {
            let metres = [f64::from(place[0]) / 1000.0, f64::from(place[1]) / 1000.0];
            let wide = screen
                .projection
                .units_for_pixels(
                    world(&ground, &LinePoint::new(place[0], place[1]), 0.0),
                    f64::from(reach(font)),
                )
                .unwrap_or(1.0);
            line_tool::line_by_curve(editor.session.lines(), None, metres, wide)
        }
        _ => None,
    };
    // (A click anywhere on the road of the tied line being edited is on that line: its menu starts
    // or ends the line there.)
    let on_own_road = found.is_none()
        && curve.is_none()
        && editor
            .lines
            .menu_place
            .is_some_and(|place| super::lines_tie_ui::on_own_road(editor, place));
    let clicked = line_menu::clicked(found.map(|f| f.1), curve.is_some() || on_own_road);
    if let Some((id, k)) = found {
        if Some(id) != editor.lines.current {
            choose_line(editor, id);
        }
        line_tool::press_point(&mut editor.lines.selected, k, false);
    } else if let Some(id) = curve
        && Some(id) != editor.lines.current
        // (The road of the tied line being edited keeps that line chosen: its menu starts or
        // ends the line there.)
        && current(editor).and_then(|l| l.tie).is_none_or(|t| t.road != id)
    {
        choose_line(editor, id);
    }
    clicked
}

/// A new line of kind `kind` started at the place the menu was opened on (none: the next click
/// starts it).
pub(super) fn start_from_menu(editor: &mut Editor, kind: NewLine) {
    editor.lines.next = kind;
    editor.lines.kind_chosen = true;
    let Some(place) = editor.lines.menu_place.take() else {
        editor.message = "click the ground to start the line".to_owned();
        return;
    };
    editor.lines.current = None;
    editor.lines.selected.clear();
    start_line_at(editor, place, false);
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
        // The points as they are drawn: at the heights the road works out for them.
        let line = editor.lines.worked.lifted(line);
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
        editor.refuse("not deleted: the line is tied to a road, its points are worked out from it: untie it first");
        return;
    }
    let count = editor.lines.selected.len();
    let id = editor.lines.current;
    let deleted = edit_points(editor, |line, selected| {
        let gone = selected.clone();
        line_tool::remove_points(line, selected);
        Some(Renumber::Removed(gone))
    });
    if !deleted {
        return;
    }
    if let Some(line) = id.and_then(|id| editor.session.line(id))
        && line.points.is_empty()
        && line.owned.is_empty()
    {
        remove_current(editor);
    }
    editor.message = format!(
        "{} deleted (Apply builds the line again)",
        super::words::count(count, "point")
    );
}

/// The line being edited is taken away, with what it made.
pub(super) fn remove_current(editor: &mut Editor) {
    let Some(id) = editor.lines.current.take() else {
        return;
    };
    editor.lines.selected.clear();
    let hosted = editor
        .session
        .lines()
        .iter()
        .any(|o| o.id != id && road_attach::ends(o).iter().any(|(_, a)| a.road == id));
    if hosted {
        editor.lines.current = Some(id);
        editor.refuse("not deleted: a road is attached to it, detach that road first");
        return;
    }
    if let Some(why) = wall_attach::host_refusal(editor.session.lines(), id) {
        editor.lines.current = Some(id);
        editor.refuse(format!("not deleted: {why}"));
        return;
    }
    let was_main = editor
        .session
        .line(id)
        .is_some_and(|l| matches!(l.spec, Spec::Road(r) if r.main));
    // A line that went round the corners leaves its mates to go round them whole.
    let mated = editor
        .session
        .line(id)
        .filter(|l| l.tie.is_some_and(|t| t.round))
        .map(|l| l.spec);
    let did = editor.session.remove_line(&mut editor.image, id);
    let gone = did.is_some();
    let kept = did.as_ref().map_or(0, |d| d.kept.len());
    said(editor, did.map(|d| d.changed), "");
    if kept > 0 {
        editor.message = format!(
            "the line is gone with what it made, except {kept} face(s) you edited, which stay"
        );
    } else if gone {
        editor.message = "the line is gone with what it made".to_owned();
    }
    if gone
        && let Some(spec) = mated
        && let Some(told) = super::lines_tie_ui::mates_follow(editor, &spec)
    {
        editor.message = format!("{}; {told}", editor.message);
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
    } else if editor.lines.drag.is_some() || editor.lines.tie.drag.is_some() {
        cancel(editor);
    } else if editor.lines.starting {
        editor.lines.starting = false;
        editor.message = "the new line is let go (Escape again leaves the tool)".to_owned();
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

/// The tool's own part of the Item panel's body: the buttons that make a line from faces or list the
/// lines.
fn options_head(ui: &Ui, editor: &mut Editor) {
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "Click the ground to add points; Apply (Enter) builds the line.",
            "Click the ground to add a point (the first click starts a line), or the curve to put a point into it. Drag a point to move it; Shift+click chooses several. Nothing is built until Apply (Enter). Click a line in the view or its row in the outliner (F4) to choose it.",
        );
    }
    if ui.button("Wall line from the picked faces") {
        wall_from_faces(editor);
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Makes a wall line through the corners of the faces you picked (Move tool), so you can move, add or delete its points.",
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
                "Lists every line: click one to choose it and fly to it; the eye hides what it made.",
            );
        }
    }
}

/// The Item panel's fixed row of the Lines tool: "New line:" and a button for each kind a new line
/// can be. The one pressed is held (lit) until the first point is placed; pressed again it is let
/// go. The buttons share the row's width, so the row is one row high at any width.
pub(super) fn new_line_row(ui: &Ui, editor: &mut Editor) {
    let road_off = road_unavailable(editor);
    if road_off.is_some() && editor.lines.next == NewLine::Road {
        // A kind that cannot be started is not the one the next click starts.
        editor.lines.next = NewLine::Walls;
    }
    let label = "New line:";
    ui.text(label);
    let kinds = [
        NewLine::Road,
        NewLine::Walls,
        NewLine::Poles,
        NewLine::Stream,
    ];
    let spacing = ui.clone_style().item_spacing()[0];
    let room = ui.content_region_avail()[0] - ui.calc_text_size(label)[0] - spacing;
    let each = (room - spacing * (kinds.len() as f32 - 1.0)) / kinds.len() as f32;
    for kind in kinds {
        let (name, purpose) = new_line_button(kind);
        let held = editor.lines.starting && editor.lines.next == kind;
        let off = if kind == NewLine::Road {
            road_off
        } else {
            None
        };
        ui.same_line();
        let pressed = super::greyed::unless(ui, off, || {
            let _lit = held.then(|| ui.push_style_color(StyleColor::Button, super::layout::LIT));
            ui.button_with_size(format!("{name}##new_line"), [each, 0.0])
        });
        if off.is_none() && ui.is_item_hovered() {
            super::hint::tip(ui, purpose);
        }
        if pressed && held {
            editor.lines.starting = false;
            editor.message = "the new line is let go".to_owned();
        } else if pressed {
            hold_new(editor, kind);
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
/// points (Point), the sections with every look (Section), what is the whole line's (Line) and the
/// ford at the point for a road; Point, Look, Wall and Along the road for a wall. The tab chosen is kept
/// for the kind of line. `tail` is the rest of the panel (a mod's sections, the stage), drawn at the
/// end of the line's own settings tab; `foot` is the room kept under the tabs for the panel's foot.
/// False when no line is being edited (nothing is drawn).
pub(super) fn tabs(
    ui: &Ui,
    editor: &mut Editor,
    tail: &mut dyn FnMut(&Ui, &mut Editor),
    foot: f32,
) -> bool {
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
                    .size([0.0, -foot])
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
        (Tab::Section, Spec::Road(road)) => sections_tab(ui, editor, line, road),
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
    Some(format!("{}: {chosen}", line.label()))
}

/// The build status of the line being edited, for the bar at the top of the Item panel.
pub(super) fn build_status(editor: &Editor) -> Option<BuildStatus> {
    let line = current(editor)?;
    let jobs = &editor.lines.jobs;
    let preview = &editor.lines.preview;
    let problem = line.problem();
    let refused = editor
        .lines
        .refused
        .as_ref()
        .filter(|r| r.line == line.id && r.fingerprint == line.fingerprint())
        .map(|r| r.why.as_str());
    // Only a road line has a preview.
    let preview_facts = (preview.on && matches!(line.spec, Spec::Road(_))).then(|| PreviewFacts {
        building: jobs.preview_progress(),
        problem: preview.problem(),
        current: preview.is_current(),
    });
    Some(build_status::line_status(LineFacts {
        begun: line.begun(),
        problem: problem.as_deref(),
        built: line.is_built(),
        applying: jobs.apply_progress().zip(jobs.apply_step()),
        refused,
        preview: preview_facts,
    }))
}

/// The Lines tool's action row, under the Item panel's header: Apply and Delete the line, greyed
/// while no line is chosen (the row is always there, so nothing under it moves).
pub(super) fn actions(ui: &Ui, editor: &mut Editor) {
    let line = current(editor).map(|l| l.id);
    let _id = ui.push_id("line actions");
    let _off = ui.begin_disabled_with_cond(line.is_none());
    let labels = ["Apply (Enter)", "Delete the line"];
    let widths = super::layout::row_widths(ui, &labels);
    if super::layout::row_button(ui, 0, widths[0], labels[0])
        && let Some(id) = line
    {
        apply(editor, id);
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, "Builds the chosen line (one undo step).");
    }
    if super::layout::row_button(ui, 1, widths[1], labels[1]) {
        remove_current(editor);
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, "Deletes the chosen line with what it made.");
    }
}

/// The Lines tool's part of the Item panel's foot, what comes and goes: the offer of a junction for
/// a road just started, the chosen line's attachments and joins, and the build warnings.
pub(super) fn foot(ui: &Ui, editor: &mut Editor) {
    junction_offer(ui, editor);
    let Some(line) = current(editor).cloned() else {
        return;
    };
    let _id = ui.push_id("line foot");
    super::lines_attach_ui::buttons(ui, editor, &line);
    super::lines_join_ui::buttons(ui, editor, &line);
    warnings_list(ui, editor);
}

/// The warnings of the last build, each with a button that puts the camera at its place (they are
/// ringed in the view in amber).
fn warnings_list(ui: &Ui, editor: &mut Editor) {
    if editor.build_warnings.is_empty() {
        return;
    }
    let header = format!(
        "{} warning(s) of the last build, ringed in the view",
        editor.build_warnings.len()
    );
    let mut show = None;
    let mut mend = None;
    if ui.collapsing_header(&header, TreeNodeFlags::DEFAULT_OPEN) {
        let mut list = |ui: &Ui| {
            let _wrap = ui.push_text_wrap_pos(0.0);
            for (n, warning) in editor.build_warnings.iter().enumerate() {
                let _id = ui.push_id(n as i32);
                ui.text_colored(WARNING, format!("- {}", warning.message));
                if ui.small_button("Show it") {
                    show = Some(warning.place);
                }
                // A road whose heights bend too sharply at a junction: what mends it is offered.
                if warning.place.height.is_some() {
                    ui.same_line();
                    if ui.small_button("Mend the heights") {
                        mend = Some(warning.place);
                    }
                }
            }
        };
        // The panel's foot scrolls when the list is longer than its share of the panel.
        list(ui);
    }
    if let Some(place) = show {
        super::problem_spot::look_at(editor, place);
    }
    if let Some(place) = mend {
        // The place becomes the marked one: the heights window offers its mending there.
        super::problem_spot::show_again(editor, place);
    }
}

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
    edit_points(editor, |line, selected| match line_tool::reverse(line) {
        // The numbers of the chosen points are the other way round now.
        Ok(()) => {
            selected.clear();
            Some(Renumber::Reversed)
        }
        Err(why) => {
            refused = Some(why);
            None
        }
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
        "A channel is cut into the ground along the line, with water in it and banks up to the ground. Where the line comes near a road, the road needs a ford there, or the stream must pass under it as a small bridge; otherwise the stream is refused, naming the place.",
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
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "How wide the water is, from bank to bank at the water's level.",
        );
    }
    if let Some(mm) = metres_field(ui, "Depth of the bed (m)##streamdepth", stream.depth) {
        set(editor, &|s| s.depth = clamp(mm, &stream_rules::DEPTHS));
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "How far the bed lies below the water. The wheels get wet there.",
        );
    }
    if let Some(mm) = metres_field(ui, "Bank each side (m)##streambank", stream.bank) {
        set(editor, &|s| s.bank = clamp(mm, &stream_rules::BANKS));
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "How wide each sloping bank is, from the water's edge up to the ground. 0 is an upright side.",
        );
    }
    if let Some(mm) = metres_field(ui, "Water below the ground (m)##streamsink", stream.sink) {
        set(editor, &|s| s.sink = clamp(mm, &stream_rules::SINKS));
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "How far the water lies under the lowest ground beside it.",
        );
    }
    super::stream_looks::whole_looks(ui, editor, stream);
    for part in rc2k_core::stage_edit::stream::StreamPart::ALL {
        super::stream_looks::part_rows(ui, editor, stream, part);
    }
    bridge_options(ui, editor, stream, &set);
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(format!(
        "Width {} to {} m, depth {} to {} m, bank {} to {} m, sink {} to {} m (a bank of 0 is an upright side).",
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

/// How a stream's panel changes the line being edited: the editor and the change made to its settings.
type StreamSetter<'a> = &'a dyn Fn(&mut Editor, &dyn Fn(&mut Stream));

/// The stream's bridge: whether it passes under the roads it crosses as a small bridge, how much room
/// it leaves under the road and its pictures.
fn bridge_options(ui: &Ui, editor: &mut Editor, stream: Stream, set: StreamSetter<'_>) {
    use rc2k_core::stage_edit::stream_bridge::{Bridge, HEADROOMS};
    let mut on = stream.bridge.is_some();
    if ui.checkbox("Pass under roads as a small bridge##streambridge", &mut on) {
        if on {
            if let Some(pictures) = looks::default_bridge_pictures(editor) {
                set(editor, &|s| {
                    s.bridge = Some(Bridge::with_pictures(pictures));
                });
            }
        } else {
            set(editor, &|s| s.bridge = None);
        }
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Lets the stream run under a road it crosses, through an arched stone bridge, instead of needing a ford. The road keeps its height; crossings must be square to a straight road, away from junctions and fords.",
        );
    }
    let Some(bridge) = stream.bridge else {
        return;
    };
    if let Some(mm) = metres_field(
        ui,
        "Headroom under the road (m)##bridgeheadroom",
        bridge.headroom,
    ) {
        set(editor, &|s| {
            if let Some(b) = &mut s.bridge {
                b.headroom = mm.clamp(*HEADROOMS.start(), *HEADROOMS.end());
            }
        });
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "How much clear height there is under the road at the bridge.",
        );
    }
    {
        let _id = ui.push_id("bridge arch");
        look_picker(
            ui,
            editor,
            PickTarget::BridgeArch,
            "Arch",
            "none chosen",
            bridge.arch,
            |editor, look| {
                set(editor, &|s| {
                    if let Some(b) = &mut s.bridge {
                        b.arch = look;
                    }
                });
            },
        );
    }
    {
        let _id = ui.push_id("bridge stone");
        look_picker(
            ui,
            editor,
            PickTarget::BridgeStone,
            "Stone",
            "none chosen",
            bridge.stone,
            |editor, look| {
                set(editor, &|s| {
                    if let Some(b) = &mut s.bridge {
                        b.stone = look;
                    }
                });
            },
        );
    }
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
                    "Turns the main road round: the start and the finish swap. Splits, checkpoints, cameras and route follow when you Apply again.",
                ),
            }
        }
        ends_option(ui, editor, road);
        land_grain_option(ui, editor, road);
    } else {
        {
            let _wrap = ui.push_text_wrap_pos(0.0);
            super::hint::note(
                ui,
                "A secondary road: no route; it makes junctions where it meets a road.",
                "A secondary road has no route. Where it meets or crosses another road a junction is made: the road faces join with no step or seam. To end on another road, put its last point on that road. Junctions need an angle of 40 degrees or more.",
            );
        }
        if ui.button("Make this the main road##roadmain") {
            set_main(editor, line.id);
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Makes this the stage's route road (route, timed places, cameras, map). The road that was main becomes secondary.",
            );
        }
    }
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "Apply makes the whole stage again around the road line.",
            "Apply makes the stage again around the road line: road, verges, ground, route, cameras and map. What you did by hand is kept, and Ctrl+Z undoes it. A bend needs a radius of at least the road's half width plus the verge.",
        );
    }
    ui.checkbox(
        "Preview before Apply##roadpreview",
        &mut editor.lines.preview.on,
    );
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Shows a see-through picture of what Apply would make, and follows the line when you let a point go.",
        );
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
                "Takes the hand work that could not be placed out of the stage and clears this list. Ctrl+Z puts it back.",
            );
        }
    }
    if !editor.build_notes.is_empty() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            WARNING,
            road_apply::junction_notes_heading(&editor.build_notes),
        );
        for note in &editor.build_notes {
            ui.text_colored(WARNING, format!("- {note}"));
        }
    }
    let metres = line.path_length();
    if line.points.len() >= 2 {
        if road.main {
            let _wrap = ui.push_text_wrap_pos(0.0);
            match editor.lines.worked.of(line).and_then(|w| w.route.clone()) {
                Some(Ok(route)) => ui.text(format!(
                    "Between the start and the finish: {:.0} m, {} checkpoints",
                    route.length, route.span
                )),
                Some(Err(why)) => ui.text_colored(FLAGGED, why),
                None => ui.text(format!("Length: {metres:.0} m")),
            }
        } else {
            ui.text(format!("Length: {metres:.0} m"));
        }
    }
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "The looks are in the Section tab: section 1 starts at point 1.",
            "Every look of the road (pictures, widths, sidewalks, ground, picture turns) belongs to a section; section 1 starts at point 1. This tab holds only what is the whole line's.",
        );
    }
    if ui.button("The looks of section 1##roadfirstlooks") {
        editor.lines.selected = BTreeSet::from([0]);
        editor.lines.tabs.chose(TabKind::Road, Tab::Section);
        // The tab bar is told again, so that the Section tab comes up even when the tabs stay.
        editor.lines.tabs.forget_drawn();
    }
    // A secondary road has no route, so no splits.
    if road.main {
        let typed = metres_field(ui, "Splits every (m)##roads", road.split_every);
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "How far apart the timed splits are along the road, from the start (at least 100 m). A split you place on a point is kept as well.",
            );
        }
        if let Some(mm) = typed {
            edit(editor, |l, _| {
                l.spec = Spec::Road(Road {
                    split_every: mm,
                    ..road
                });
            });
        }
    }
    // The posts at the start line, the splits and the finish line are the main road's.
    if road.main {
        let mut gates = road.gates;
        if ui.checkbox("Gate posts##roadgates", &mut gates) {
            edit(editor, |l, _| l.spec = Spec::Road(Road { gates, ..road }));
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Stands the game's posts either side of the road at the start, every split and the finish. A post you move or delete stays as you left it.",
            );
        }
        if ui.button("Lay the stage again from the lines##roadbare") {
            apply::ask_bare(editor, line.id);
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Lays the whole stage again from its road lines, as the first Apply did. Hand work since (sculpting, faces, objects, looks) is not kept; it asks first and lists what would be lost. Ctrl+Z takes it back.",
            );
        }
    }
}

/// "Road ends at its points": the main road ends at its line's first and last points with the
/// run-up and run-out inside the line, or (off, as a stage's road was before) goes on straight past
/// them.
fn ends_option(ui: &Ui, editor: &mut Editor, road: Road) {
    let mut at_points = road.ends == RoadEnds::AtPoints;
    if ui.checkbox("Road ends at its points##roadends", &mut at_points) {
        edit(editor, |l, _| line_tool::set_ends_at_points(l, at_points));
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            format!(
                "On: the road starts and ends at its first and last points, with the run-up (about {:.0} m) and run-out (about {:.0} m) inside the line, so the line must be long enough. Off: the start and finish lines sit on those points and the road runs straight on past them. Turning it off removes the start and finish marks.",
                RUN_UP as f64 * f64::from(TILE),
                RUN_OUT as f64 * f64::from(TILE)
            ),
        );
    }
}

/// "Land face size": how finely the stage's land is laid (16 m as before, or finer, for the Sculpt
/// tool to shape it finely), and how far past the roads' edges a finer size reaches.
fn land_grain_option(ui: &Ui, editor: &mut Editor, road: Road) {
    let names: Vec<String> = LAND_STEPS
        .iter()
        .map(|&mm| {
            if mm == DEFAULT_LAND_STEP {
                format!("{} m (as before)", mm / 1000)
            } else {
                format!("{} m", mm / 1000)
            }
        })
        .collect();
    let mut at = LAND_STEPS
        .iter()
        .position(|&mm| mm == road.land_step)
        .unwrap_or(0);
    ui.set_next_item_width(ui.current_font_size() * 10.0);
    if ui.combo_simple_string("Land face size##roadlandstep", &mut at, &names) {
        let mm = LAND_STEPS[at];
        edit(editor, |l, _| {
            line_tool::set_land_grain(l, mm, road.land_reach);
        });
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "How finely the land beside the roads is divided. Smaller faces let the Sculpt tool shape smaller bumps and dips, but make many more faces: Apply refuses a stage over the game's limits. 16 m is the original size.",
        );
    }
    if road.land_step != DEFAULT_LAND_STEP {
        let (low, high) = LAND_REACHES.into_inner();
        ui.set_next_item_width(ui.current_font_size() * 14.0);
        let reach_tip = format!(
            "How far out from the roads the finer faces reach; beyond it the land is laid as before. A shorter reach keeps a large stage within the game's limits. Unset it is {} m at this face size.",
            default_land_reach(road.land_step) / 1000
        );
        let reach = Field::new(
            "Finer land reach (m)##roadlandreach",
            Scale::Slider {
                low: f64::from(low) / 1000.0,
                high: f64::from(high) / 1000.0,
            },
            Format::metres(0),
        )
        .tip(&reach_tip);

        let shown = land_reach_in_force(road.land_step, road.land_reach);
        if let Some(metres) = reach.finished(ui, f64::from(shown) / 1000.0) {
            let mm = (metres * 1000.0).round() as i32;
            edit(editor, |l, _| {
                line_tool::set_land_grain(l, road.land_step, Some(mm));
            });
        }
        if road.land_reach.is_none() {
            ui.text_disabled(format!(
                "Not set: the default of {} m at this size is in force.",
                shown / 1000
            ));
        }
    }
}

/// The junctions offered to a road just started near a point of another road: the junction
/// palette's buttons for that point, the started road given up for the side roads the junction
/// makes (one step).
fn junction_offer(ui: &Ui, editor: &mut Editor) {
    let Some(new) = editor.lines.current else {
        return;
    };
    let Some(offer) = junction_place::offer_for_start(editor.session.lines(), new) else {
        return;
    };
    let host = editor
        .session
        .line(offer.road)
        .map_or_else(|| format!("road line {}", offer.road), Line::label);
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text(format!(
            "Started {:.0} m from point {} of {host}: make it a junction there?",
            offer.away,
            offer.point + 1
        ));
    }
    let mut flow = super::flow::Flow::of_window(ui);
    let mut chosen = None;
    for junction in [
        junction_place::Junction::T,
        junction_place::Junction::Fork,
        junction_place::Junction::Crossroads,
    ] {
        let reason = junction_place::refusal(
            editor.session.lines(),
            offer.road,
            offer.point,
            junction,
            offer.side,
        );
        flow.next_label(ui, junction.name());
        let pressed = super::greyed::unless(ui, reason.as_deref(), || {
            ui.button(format!("{}##offer_junction", junction.name()))
        });
        if reason.is_none() && ui.is_item_hovered() {
            super::hint::tip(
                ui,
                format!(
                    "Places a {} on point {} of {host}, its side road on the side you clicked, instead of this road (the Point tab's junction palette).",
                    junction.name(),
                    offer.point + 1
                ),
            );
        }
        if pressed {
            chosen = Some(junction);
        }
    }
    if let Some(junction) = chosen {
        // The started road is taken away in the same step the junction is placed in.
        let lines: Vec<Line> = editor
            .session
            .lines()
            .iter()
            .filter(|l| l.id != new)
            .cloned()
            .collect();
        super::point_box::place_among(editor, lines, offer.road, offer.point, junction, offer.side);
    }
}
