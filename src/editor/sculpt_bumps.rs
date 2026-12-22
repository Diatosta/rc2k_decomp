//! The Sculpt tool's Bumps stroke: bumps laid over the ground in a box, in an outline drawn corner by
//! corner, under a brush, or in a band beside a road. What is drawn shows the bumps at once, before
//! they are applied: the settings (height, size, detail, seed, shape, the edge) can be changed while
//! they show, and Enter (or Apply bumps) makes them one step of the session, as a stroke is; Escape or
//! the right button drops them. The rules (the noise, the masks, which points may move) are
//! `rc2k_core::stage_edit::ground_bumps`.

use super::panel::{Screen, game_place};
use super::sculpt::{self, Mode};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{MouseButton, Ui};
use rc2k_core::stage_edit::ground_bumps::{
    self, BAND, Band, CLEARS, DETAILS, EDGES, HEIGHTS, Noise, Outline, SIZES, Shape, Sides,
};
use rc2k_core::stage_edit::handle;
use rc2k_core::stage_edit::image::Point;
use rc2k_core::stage_edit::lines::Line;
use rc2k_core::stage_edit::road_line::RoadSide;
use rc2k_core::stage_edit::sculpt as rules;
use std::collections::{BTreeMap, HashMap};

/// How near (in pixels) a click to an outline's first corner closes it.
const CLOSE_PIXELS: f32 = 12.0;
/// How far beyond a road's edge (metres) a click still picks that road.
const ROAD_PICK: f64 = 30.0;
/// A brush stroke stamps a circle every this share of the radius along the way the mouse went.
const STAMP_STEP: f64 = 0.25;
/// The least band a road's bumps lie in, in metres.
const LEAST_BAND: f64 = 2.0;
const LINE_COLOUR: [f32; 4] = [1.0, 0.85, 0.2, 0.95];
const SHOWN_COLOUR: [f32; 4] = [0.4, 0.9, 1.0, 0.95];
/// The segments of each side of a box or an outline drawn on the ground.
const SIDE_STEPS: usize = 24;

/// Where the bumps go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// A box dragged on the ground.
    #[default]
    Box,
    /// An outline clicked corner by corner.
    Outline,
    /// Under a brush held and swept.
    Brush,
    /// In a band beside a road.
    Road,
}

impl Place {
    pub const ALL: [Place; 4] = [Place::Box, Place::Outline, Place::Brush, Place::Road];

    pub fn name(self) -> &'static str {
        match self {
            Place::Box => "Box",
            Place::Outline => "Outline",
            Place::Brush => "Brush",
            Place::Road => "Along a road",
        }
    }
}

/// The settings the bumps shown were worked out with.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Settings {
    noise: Noise,
    edge: f64,
    clear: f64,
    band: Band,
}

/// What the bumps are laid in.
enum Mask {
    Area(Outline),
    /// The brush's points and the weight its strokes gave each.
    Brush(BTreeMap<u32, f64>),
    /// Beside a road (`None`: every road): each point's side of its nearest road and how far it lies
    /// beyond that road's built edge.
    Road {
        road: Option<u32>,
        beside: Vec<(u32, RoadSide, f64)>,
    },
}

/// The bumps shown, not yet applied.
struct Preview {
    mask: Mask,
    /// What they were worked out with (`None`: not yet).
    settings: Option<Settings>,
    base: HashMap<u32, Point>,
    now: HashMap<u32, Point>,
    /// The course's revision when they were last shown: another means the course has changed.
    revision: u32,
    points: usize,
}

/// What the mouse is drawing.
enum Drawing {
    /// A box from the place first pressed (metres) to the mouse.
    Box { from: [f64; 3], to: [f64; 3] },
    /// The corners clicked so far (metres).
    Outline(Vec<[f64; 3]>),
    /// The brush is held: where it last stamped.
    Painting { last: [f64; 2] },
}

/// The Bumps stroke's settings and what it is laying.
pub struct BumpsTool {
    pub place: Place,
    pub noise: Noise,
    /// How far in from the border of a box or an outline the bumps take to rise to their height.
    pub edge: f64,
    /// How far from the roads' built edge they take to rise to their height.
    pub clear: f64,
    pub band: Band,
    drawing: Option<Drawing>,
    preview: Option<Preview>,
}

impl Default for BumpsTool {
    fn default() -> Self {
        Self {
            place: Place::Box,
            noise: Noise::default(),
            edge: 10.0,
            clear: 4.0,
            band: Band::default(),
            drawing: None,
            preview: None,
        }
    }
}

impl BumpsTool {
    /// The point `point` as the bumps shown have it, if they move it.
    pub fn shown(&self, point: u32) -> Option<Point> {
        self.preview.as_ref()?.now.get(&point).copied()
    }

    /// The points the bumps shown move.
    pub fn moving(&self) -> impl Iterator<Item = u32> + '_ {
        self.preview.iter().flat_map(|p| p.now.keys().copied())
    }

    /// Whether the mouse's button is held for a box or the brush.
    pub fn is_dragging(&self) -> bool {
        matches!(
            self.drawing,
            Some(Drawing::Box { .. } | Drawing::Painting { .. })
        )
    }

    /// Everything not applied dropped: true when there was something.
    pub fn drop_all(&mut self) -> bool {
        let had = self.drawing.is_some() || self.preview.is_some();
        self.drawing = None;
        self.preview = None;
        had
    }

    fn settings(&self) -> Settings {
        Settings {
            noise: self.noise,
            edge: self.edge,
            clear: self.clear,
            band: self.band,
        }
    }
}

/// The ground goes back to how it is when the bumps shown are dropped.
fn dropped(editor: &mut Editor) -> bool {
    // Bumps shown over the course as it is: the tool's lookup still fits it once they go.
    let unchanged = editor
        .sculpt
        .bumps
        .preview
        .as_ref()
        .is_some_and(|p| p.revision == editor.course_revision);
    let shown = editor.sculpt.bumps.preview.is_some();
    let had = editor.sculpt.bumps.drop_all();
    if shown {
        editor.points_stale = true;
        editor.course_changed();
        if unchanged {
            editor.sculpt.still_fits(editor.course_revision);
        }
    }
    had
}

/// The tool or the stroke has changed: what was not applied goes.
pub(super) fn leave(editor: &mut Editor) {
    dropped(editor);
}

/// Whether bumps are shown over the course as it was when they were worked out (the tool's lookup
/// then still holds); bumps shown over a course that has changed since are dropped.
pub(super) fn holds(editor: &mut Editor) -> bool {
    let Some(preview) = &editor.sculpt.bumps.preview else {
        return false;
    };
    if preview.revision == editor.course_revision && preview.points == editor.image.points.len() {
        return true;
    }
    dropped(editor);
    editor.message = "the bumps not applied were dropped: the stage changed".to_owned();
    false
}

/// The bumps shown worked out again when their settings have changed.
pub(super) fn refresh(editor: &mut Editor) {
    let settings = editor.sculpt.bumps.settings();
    if editor
        .sculpt
        .bumps
        .preview
        .as_ref()
        .is_none_or(|p| p.settings == Some(settings))
    {
        return;
    }
    show(editor);
}

/// The bumps of the mask shown worked out from the settings, and shown.
fn show(editor: &mut Editor) {
    let settings = editor.sculpt.bumps.settings();
    let Some(cache) = editor.sculpt.cache() else {
        return;
    };
    let Some(preview) = editor.sculpt.bumps.preview.as_ref() else {
        return;
    };
    let points = &editor.image.points;
    let at = |p: u32| ground_bumps::plan_of(points[p as usize]);
    let clear = |p: u32| cache.kept.clear_weight(at(p), settings.clear);
    let weights: Vec<(u32, f64)> = match &preview.mask {
        Mask::Area(outline) => {
            let (lo, hi) = outline.bounds();
            cache
                .movable
                .iter()
                .filter(|&&p| {
                    let [x, z] = at(p);
                    (lo[0]..=hi[0]).contains(&x) && (lo[1]..=hi[1]).contains(&z)
                })
                .map(|&p| (p, outline.weight(at(p), settings.edge)))
                .filter(|&(_, w)| w > 0.0)
                .map(|(p, w)| (p, w * clear(p)))
                .collect()
        }
        Mask::Brush(stamped) => stamped.iter().map(|(&p, &w)| (p, w * clear(p))).collect(),
        Mask::Road { beside, .. } => beside
            .iter()
            .map(|&(p, side, beyond)| (p, settings.band.weight(side, beyond)))
            .filter(|&(_, w)| w > 0.0)
            .map(|(p, w)| (p, w * clear(p)))
            .collect(),
    };
    let mut now: HashMap<u32, Point> = ground_bumps::bumped(points, &weights, &settings.noise)
        .into_iter()
        .collect();
    // A point lying on an edge of another piece of ground follows that edge: no crack opens.
    let mut moved: Vec<u32> = now.keys().copied().collect();
    moved.sort_unstable();
    let mut shown = points.clone();
    for (&p, &to) in &now {
        shown[p as usize] = to;
    }
    now.extend(ground_bumps::join_seams(&shown, &cache.seams, &moved));
    let mut base: HashMap<u32, Point> = now.keys().map(|&p| (p, points[p as usize])).collect();
    sculpt::stand_objects(&editor.image, cache, &mut base, &mut now);
    editor.points_stale = true;
    editor.course_changed();
    let revision = editor.course_revision;
    let count = editor.image.points.len();
    if let Some(preview) = editor.sculpt.bumps.preview.as_mut() {
        preview.base = base;
        preview.now = now;
        preview.settings = Some(settings);
        preview.revision = revision;
        preview.points = count;
    }
}

/// New bumps shown in `mask` (those shown before, not applied, go).
fn start(editor: &mut Editor, mask: Mask) {
    editor.sculpt.bumps.preview = Some(Preview {
        mask,
        settings: None,
        base: HashMap::new(),
        now: HashMap::new(),
        revision: editor.course_revision,
        points: editor.image.points.len(),
    });
    show(editor);
    editor.refusal = None;
    let count = editor
        .sculpt
        .bumps
        .preview
        .as_ref()
        .map_or(0, |p| p.now.len());
    if matches!(
        editor.sculpt.bumps.preview.as_ref().map(|p| &p.mask),
        Some(Mask::Brush(_))
    ) {
        // The brush's first stamp is yet to come.
        editor.message = "painting bumps: sweep the circle over the ground".to_owned();
        return;
    }
    editor.message = if count == 0 {
        "the bumps move no point there: a place with ground that may move (see the Item panel)"
            .to_owned()
    } else {
        format!(
            "bumps shown on {}: Enter applies them, Escape drops them",
            super::words::count(count, "point")
        )
    };
}

/// The mouse's work while the stroke is up and no button is held: true when a press was taken.
pub(super) fn mouse(ui: &Ui, screen: &Screen, editor: &mut Editor) -> bool {
    if ui.is_mouse_clicked(MouseButton::Right) {
        return escape(editor);
    }
    if !ui.is_mouse_clicked(MouseButton::Left) {
        return false;
    }
    if let Some(why) = sculpt::cannot_sculpt(editor) {
        editor.refuse(format!("no bumps: {why}"));
        return true;
    }
    let Some(at) = editor.sculpt.hover else {
        editor.refuse("no bumps: click the ground");
        return true;
    };
    match editor.sculpt.bumps.place {
        Place::Box => {
            dropped(editor);
            editor.sculpt.bumps.drawing = Some(Drawing::Box { from: at, to: at });
        }
        Place::Outline => click_corner(ui, screen, editor, at),
        Place::Brush => {
            // A stroke adds to the brush's bumps shown; any other bumps shown go.
            if !matches!(
                editor.sculpt.bumps.preview.as_ref().map(|p| &p.mask),
                Some(Mask::Brush(_))
            ) {
                dropped(editor);
                start(editor, Mask::Brush(BTreeMap::new()));
            }
            editor.sculpt.bumps.drawing = Some(Drawing::Painting {
                last: [at[0], at[2]],
            });
            stamp(editor, [at[0], at[2]]);
        }
        Place::Road => pick_road(editor, [at[0], at[2]]),
    }
    true
}

/// A corner of the outline being drawn, or the outline closed when its first corner is clicked.
fn click_corner(ui: &Ui, screen: &Screen, editor: &mut Editor, at: [f64; 3]) {
    let closes = match &editor.sculpt.bumps.drawing {
        Some(Drawing::Outline(corners)) if corners.len() >= 3 => {
            let first = screen.on_window(corners[0].map(rules::fixed));
            let mouse = ui.mouse_pos();
            first.is_some_and(|f| {
                let (dx, dy) = (f[0] - mouse[0], f[1] - mouse[1]);
                dx * dx + dy * dy <= CLOSE_PIXELS * CLOSE_PIXELS
            })
        }
        _ => false,
    };
    if closes {
        close_outline(editor);
        return;
    }
    match &mut editor.sculpt.bumps.drawing {
        Some(Drawing::Outline(corners)) => corners.push(at),
        _ => {
            dropped(editor);
            editor.sculpt.bumps.drawing = Some(Drawing::Outline(vec![at]));
        }
    }
    editor.message =
        "outline: click the next corner; click the first corner or press Enter to close it"
            .to_owned();
}

/// The outline being drawn closed: its bumps are shown.
fn close_outline(editor: &mut Editor) {
    let Some(Drawing::Outline(corners)) = editor.sculpt.bumps.drawing.take() else {
        return;
    };
    match Outline::new(corners.iter().map(|c| [c[0], c[2]]).collect()) {
        Ok(outline) => start(editor, Mask::Area(outline)),
        Err(why) => {
            editor.sculpt.bumps.drawing = Some(Drawing::Outline(corners));
            editor.refuse(format!("no bumps: {why}"));
        }
    }
}

/// The road nearest a click (and every road, with `None`): the bumps beside it are shown.
fn pick_road(editor: &mut Editor, at: [f64; 2]) {
    let roads = match super::lines_tie_ui::roads(editor) {
        Ok(roads) => roads,
        Err(why) => {
            editor.refuse(format!("no bumps along a road: {why}"));
            return;
        }
    };
    let nearest = roads
        .iter()
        .map(|(id, road)| (*id, road.nearest_built(at).2))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    match nearest {
        Some((id, beyond)) if beyond <= ROAD_PICK => along(editor, Some(id)),
        _ => editor.refuse(format!(
            "no bumps along a road: click on a road or beside it (none within {ROAD_PICK:.0} m of its edge)"
        )),
    }
}

/// The bumps beside road line `road` (`None`: every road) shown.
fn along(editor: &mut Editor, road: Option<u32>) {
    if let Some(why) = sculpt::cannot_sculpt(editor) {
        editor.refuse(format!("no bumps: {why}"));
        return;
    }
    let roads = match super::lines_tie_ui::roads(editor) {
        Ok(roads) => roads,
        Err(why) => {
            editor.refuse(format!("no bumps along a road: {why}"));
            return;
        }
    };
    let chosen: Vec<_> = roads
        .iter()
        .filter(|(id, _)| road.is_none_or(|r| r == *id))
        .map(|(_, r)| r)
        .collect();
    let Some(cache) = editor.sculpt.cache() else {
        return;
    };
    let beside: Vec<(u32, RoadSide, f64)> = cache
        .movable
        .iter()
        .filter_map(|&p| {
            let at = ground_bumps::plan_of(editor.image.points[p as usize]);
            ground_bumps::beside(&chosen, at).map(|(side, beyond)| (p, side, beyond))
        })
        .filter(|&(_, _, beyond)| beyond <= *BAND.end())
        .collect();
    dropped(editor);
    start(editor, Mask::Road { road, beside });
}

/// A stamp of the brush at `at` (metres) added to the bumps shown.
fn stamp(editor: &mut Editor, at: [f64; 2]) {
    let radius = rules::fixed(f64::from(editor.sculpt.radius));
    let Some(cache) = editor.sculpt.cache() else {
        return;
    };
    let found = cache.index.within(
        &editor.image.points,
        [rules::fixed(at[0]), rules::fixed(at[1])],
        radius,
    );
    if let Some(Preview {
        mask: Mask::Brush(weights),
        ..
    }) = editor.sculpt.bumps.preview.as_mut()
    {
        ground_bumps::stamp(weights, &found, radius);
    }
    show(editor);
}

/// The held button goes on: the box follows the mouse, the brush stamps along the way it went.
pub(super) fn follow(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    let mouse = ui.mouse_pos();
    editor.sculpt.hover = sculpt::ground_under(editor, screen, mouse);
    let ray = screen.projection.ray(game_place(screen, mouse));
    let hover = editor.sculpt.hover.map(|h| [h[0], h[2]]);
    let step = f64::from(editor.sculpt.radius) * STAMP_STEP;
    let way = match &mut editor.sculpt.bumps.drawing {
        Some(Drawing::Box { from, to }) => {
            // Over the level plane the box began on, so the box goes on where there is no ground.
            if let Some(on) =
                ray.and_then(|r| handle::on_plane(&r, [0.0, from[1], 0.0], [0.0, 1.0, 0.0]))
            {
                *to = on;
            }
            None
        }
        Some(Drawing::Painting { last }) => hover.and_then(|at| {
            let (dx, dz) = (at[0] - last[0], at[1] - last[1]);
            let from = *last;
            ((dx * dx + dz * dz).sqrt() >= step).then(|| {
                *last = at;
                (from, at)
            })
        }),
        _ => None,
    };
    // The brush stamps every step of the way the mouse went since the last stamp.
    if let Some((from, to)) = way {
        let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
        let stamps = ((dx * dx + dz * dz).sqrt() / step).ceil().max(1.0) as usize;
        for k in 1..=stamps {
            let share = k as f64 / stamps as f64;
            stamp(editor, [from[0] + dx * share, from[1] + dz * share]);
        }
    }
}

/// The held button let go: a box's bumps are shown; a brush's stay shown.
pub(super) fn release(editor: &mut Editor) {
    match editor.sculpt.bumps.drawing.take() {
        Some(Drawing::Box { from, to }) => {
            match Outline::boxed([from[0], from[2]], [to[0], to[2]]) {
                Ok(outline) => start(editor, Mask::Area(outline)),
                Err(why) => editor.refuse(format!("no bumps: {why} (drag a box over the ground)")),
            }
        }
        Some(Drawing::Painting { .. }) => {
            let count = editor
                .sculpt
                .bumps
                .preview
                .as_ref()
                .map_or(0, |p| p.now.len());
            editor.message = format!(
                "bumps shown on {}: paint on, or Enter applies them, Escape drops them",
                super::words::count(count, "point")
            );
        }
        other => editor.sculpt.bumps.drawing = other,
    }
}

/// The right button while the button is held: the box or the brush's bumps go.
pub(super) fn cancel(editor: &mut Editor) {
    if dropped(editor) {
        editor.message = "bumps dropped".to_owned();
    }
}

/// Escape: the outline being drawn or the bumps shown go. True when there was one.
pub(super) fn escape(editor: &mut Editor) -> bool {
    if editor.tool != super::state::Tool::Sculpt || editor.sculpt.mode != Mode::Bumps {
        return false;
    }
    if dropped(editor) {
        editor.message = "bumps dropped".to_owned();
        return true;
    }
    false
}

/// Enter: the outline being drawn is closed, or the bumps shown are applied.
pub(super) fn enter(editor: &mut Editor) {
    if matches!(editor.sculpt.bumps.drawing, Some(Drawing::Outline(_))) {
        close_outline(editor);
        return;
    }
    apply(editor);
}

/// The bumps shown made one step of the session.
fn apply(editor: &mut Editor) {
    if let Some(why) = sculpt::cannot_sculpt(editor) {
        editor.refuse(format!("no bumps: {why}"));
        return;
    }
    let Some(preview) = editor.sculpt.bumps.preview.take() else {
        editor.refuse(
            "no bumps to apply: drag a box, draw an outline, paint with the brush or click a road first",
        );
        return;
    };
    editor.points_stale = true;
    editor.course_changed();
    let targets: Vec<(u32, Point)> = preview
        .now
        .iter()
        .filter(|(p, at)| preview.base.get(p) != Some(at))
        .map(|(&p, &at)| (p, at))
        .collect();
    sculpt::commit(editor, targets, "bumped", "the bumps");
}

/// The box, the outline or the brush, as they are being drawn, and the border of the bumps shown.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    let tool = &editor.sculpt;
    let Some(cache) = tool.cache() else {
        return;
    };
    let on_ground = |a: [f64; 2], b: [f64; 2]| -> Vec<[f32; 2]> {
        (0..=SIDE_STEPS)
            .filter_map(|k| {
                let share = k as f64 / SIDE_STEPS as f64;
                let (x, z) = (a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share);
                let y = cache.ground.at(x, z).map_or(0.0, |(y, _)| y);
                screen.on_window([x, y, z].map(rules::fixed))
            })
            .collect()
    };
    let list = ui.get_background_draw_list();
    let path = |corners: &[[f64; 2]], closed: bool, colour: [f32; 4]| {
        let n = corners.len();
        let sides = if closed { n } else { n.saturating_sub(1) };
        for k in 0..sides {
            let line = on_ground(corners[k], corners[(k + 1) % n]);
            if line.len() > 1 {
                list.add_polyline(line, colour).thickness(2.0).build();
            }
        }
    };
    if let Some(Preview {
        mask: Mask::Area(outline),
        ..
    }) = &tool.bumps.preview
    {
        path(outline.corners(), true, SHOWN_COLOUR);
    }
    match &tool.bumps.drawing {
        Some(Drawing::Box { from, to }) => path(
            &[
                [from[0], from[2]],
                [to[0], from[2]],
                [to[0], to[2]],
                [from[0], to[2]],
            ],
            true,
            LINE_COLOUR,
        ),
        Some(Drawing::Outline(corners)) => {
            let mut plan: Vec<[f64; 2]> = corners.iter().map(|c| [c[0], c[2]]).collect();
            if let Some(h) = tool.hover
                && !ui.io().want_capture_mouse()
            {
                plan.push([h[0], h[2]]);
            }
            path(&plan, false, LINE_COLOUR);
            if let Some(first) = corners
                .first()
                .and_then(|c| screen.on_window(c.map(rules::fixed)))
            {
                list.add_circle(first, CLOSE_PIXELS, LINE_COLOUR)
                    .thickness(2.0)
                    .build();
            }
        }
        _ => {}
    }
    if tool.bumps.place == Place::Brush
        && let Some(h) = tool.hover
        && (tool.bumps.is_dragging() || !ui.io().want_capture_mouse())
    {
        let colour = if tool.bumps.is_dragging() {
            LINE_COLOUR
        } else {
            SHOWN_COLOUR
        };
        sculpt::ring(&list, screen, cache, h, f64::from(tool.radius), colour);
    }
}

/// The stroke's keys, in one line for the status bar.
pub(super) fn keys(editor: &Editor) -> &'static str {
    match editor.sculpt.bumps.place {
        Place::Box => {
            "Drag a box on the ground | Enter applies the bumps shown | Esc or right button drops them | Ctrl+wheel moves the camera | Ctrl+Z undo | F1 help"
        }
        Place::Outline => {
            "Click each corner | click the first corner or Enter closes the outline | Enter applies the bumps shown | Esc or right button drops them | Ctrl+Z undo | F1 help"
        }
        Place::Brush => {
            "Hold and sweep to paint the bumps | wheel sets the radius, Shift+wheel finer | Enter applies them | Esc or right button drops them | Ctrl+Z undo | F1 help"
        }
        Place::Road => {
            "Click a road for the bumps beside it | Enter applies them | Esc or right button drops them | Ctrl+wheel moves the camera | Ctrl+Z undo | F1 help"
        }
    }
}

/// The stroke's part of the Item panel.
pub(super) fn options(ui: &Ui, editor: &mut Editor) {
    let mut chosen_road = None;
    let mut apply_now = false;
    let mut drop_now = false;
    let reach_changed: bool;
    {
        let radius = &mut editor.sculpt.radius;
        let reach = &mut editor.sculpt.reach;
        let tool = &mut editor.sculpt.bumps;
        let mut place = Place::ALL
            .iter()
            .position(|&p| p == tool.place)
            .unwrap_or_default();
        if ui.combo_simple_string("Where##bumps", &mut place, &Place::ALL.map(Place::name)) {
            tool.place = Place::ALL[place];
            tool.drawing = None;
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Where the bumps go: a box or an outline you draw, a brush, or beside a road.",
            );
        }
        let mut shape = Shape::ALL
            .iter()
            .position(|&s| s == tool.noise.shape)
            .unwrap_or_default();
        if ui.combo_simple_string("Shape##bumps", &mut shape, &Shape::ALL.map(Shape::name)) {
            tool.noise.shape = Shape::ALL[shape];
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Rolling land goes up and down; mounds only rise; hollows only dip.",
            );
        }
        ui.slider(
            "Height (m)##bumps",
            *HEIGHTS.start(),
            *HEIGHTS.end(),
            &mut tool.noise.height,
        );
        if ui.is_item_hovered() {
            super::hint::tip(ui, "The most a place rises or falls.");
        }
        ui.slider(
            "Size (m)##bumps",
            *SIZES.start(),
            *SIZES.end(),
            &mut tool.noise.size,
        );
        if ui.is_item_hovered() {
            super::hint::tip(ui, "About how wide a bump is.");
        }
        let mut detail = i32::from(tool.noise.detail);
        if ui.slider(
            "Detail##bumps",
            i32::from(*DETAILS.start()),
            i32::from(*DETAILS.end()),
            &mut detail,
        ) {
            tool.noise.detail = detail.clamp(1, 4) as u8;
        }
        if ui.is_item_hovered() {
            super::hint::tip(ui, "Layers of smaller bumps laid on the first.");
        }
        let mut seed = tool.noise.seed as i32;
        ui.set_next_item_width(ui.current_font_size() * 8.0);
        if ui.input_int("Seed##bumps", &mut seed) {
            tool.noise.seed = seed as u32;
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Another seed makes other bumps; the same seed makes the same bumps everywhere.",
            );
        }
        ui.same_line();
        if ui.button("Next seed##bumps") {
            tool.noise.seed = tool.noise.seed.wrapping_add(1);
        }
        if ui.is_item_hovered() {
            super::hint::tip(ui, "Tries the next seed.");
        }
        match tool.place {
            Place::Box | Place::Outline => {
                ui.slider(
                    "Edge (m)##bumps",
                    *EDGES.start(),
                    *EDGES.end(),
                    &mut tool.edge,
                );
                if ui.is_item_hovered() {
                    super::hint::tip(
                        ui,
                        "The bumps rise from nothing at the border over this many metres, so there is no step.",
                    );
                }
            }
            Place::Brush => {
                ui.slider(
                    "Radius (m)##bumps",
                    *sculpt::RADIUS.start(),
                    *sculpt::RADIUS.end(),
                    radius,
                );
                if ui.is_item_hovered() {
                    super::hint::tip(ui, "The size of the brush circle.");
                }
            }
            Place::Road => {
                let mut side = Sides::ALL
                    .iter()
                    .position(|&s| s == tool.band.sides)
                    .unwrap_or_default();
                if ui.combo_simple_string("Side##bumps", &mut side, &Sides::ALL.map(Sides::name)) {
                    tool.band.sides = Sides::ALL[side];
                }
                if ui.is_item_hovered() {
                    super::hint::tip(ui, "Which side of the road gets the bumps.");
                }
                ui.slider(
                    "From (m beyond the edge)##bumps",
                    *BAND.start(),
                    *BAND.end() - LEAST_BAND,
                    &mut tool.band.from,
                );
                if ui.is_item_hovered() {
                    super::hint::tip(
                        ui,
                        "Where the band of bumps starts, in metres beyond the edge of what the road lays.",
                    );
                }
                ui.slider(
                    "To (m beyond the edge)##bumps",
                    *BAND.start() + LEAST_BAND,
                    *BAND.end(),
                    &mut tool.band.to,
                );
                if ui.is_item_hovered() {
                    super::hint::tip(
                        ui,
                        "Where the band of bumps ends, in metres beyond the edge of what the road lays.",
                    );
                }
                tool.band.to = tool.band.to.max(tool.band.from + LEAST_BAND);
                ui.slider(
                    "Edge (m)##bumps_band",
                    *EDGES.start(),
                    *EDGES.end(),
                    &mut tool.band.edge,
                );
                if ui.is_item_hovered() {
                    super::hint::tip(
                        ui,
                        "The bumps rise from nothing at the band's border over this many metres.",
                    );
                }
                if ui.button("Every road##bumps") {
                    chosen_road = Some(None);
                }
                if ui.is_item_hovered() {
                    super::hint::tip(ui, "Bumps the land beside every road.");
                }
            }
        }
        ui.slider(
            "Keep clear of the roads (m)##bumps",
            *CLEARS.start(),
            *CLEARS.end(),
            &mut tool.clear,
        );
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "The bumps come down to nothing this many metres from the roads.",
            );
        }
        // What may move changes: the bumps shown go (they were worked out on the other points).
        reach_changed = ui.checkbox(
            "Include the ground beyond the course##bumps",
            &mut reach.scenery,
        );
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Lets the bumps move the hills and banks beyond the course's edge too.",
            );
        }
        if tool.preview.is_some() {
            apply_now = ui.button("Apply bumps (Enter)##bumps");
            ui.same_line();
            drop_now = ui.button("Drop (Escape)##bumps");
        }
    }
    if reach_changed {
        dropped(editor);
    }
    if let Some(road) = chosen_road {
        along(editor, road);
    }
    if apply_now {
        apply(editor);
    } else if drop_now && dropped(editor) {
        editor.message = "bumps dropped".to_owned();
    }
    if let Some(road) = editor
        .sculpt
        .bumps
        .preview
        .as_ref()
        .and_then(|p| match p.mask {
            Mask::Road { road, .. } => Some(road),
            _ => None,
        })
    {
        let name = road.map_or_else(
            || "every road".to_owned(),
            |id| {
                editor
                    .session
                    .lines()
                    .iter()
                    .find(|l| l.id == id)
                    .map_or_else(|| format!("road line {id}"), Line::label)
            },
        );
        ui.text_disabled(format!("Beside {name}."));
    }
    match (
        editor.sculpt.eligible(),
        editor.sculpt.bumps.preview.as_ref(),
    ) {
        (_, Some(p)) => ui.text_disabled(format!(
            "The bumps shown move {}.",
            super::words::count(p.now.len(), "point")
        )),
        (Some(n), None) => ui.text_disabled(format!(
            "{} of the stage may move (the road, its verges and sidewalks, walls and fences keep theirs).",
            super::words::count(n, "point")
        )),
        (None, None) => ui.text_disabled("Looking at the ground ..."),
    }
}

/// A test driver's `editorbumps KEY VALUE ..`: the Sculpt tool's Bumps stroke up and its settings set
/// as the Item panel sets them; the answer says them and how many points the bumps shown move.
#[cfg(feature = "remote")]
pub(super) fn probe(editor: &mut Editor, words: &[String]) -> String {
    editor.tool = super::state::Tool::Sculpt;
    editor.sculpt.mode = Mode::Bumps;
    let number = |w: Option<&String>| -> Result<f64, String> {
        w.and_then(|w| w.parse::<f64>().ok())
            .ok_or_else(|| "a number expected".to_owned())
    };
    for pair in words.chunks(2) {
        let (key, value) = (pair[0].as_str(), pair.get(1));
        let tool = &mut editor.sculpt.bumps;
        let set = match key {
            "place" => match value.map(String::as_str) {
                Some("box") => Ok(Place::Box),
                Some("outline") => Ok(Place::Outline),
                Some("brush") => Ok(Place::Brush),
                Some("road") => Ok(Place::Road),
                _ => Err("box, outline, brush or road expected".to_owned()),
            }
            .map(|place| tool.place = place),
            "shape" => match value.map(String::as_str) {
                Some("rolling") => Ok(Shape::Rolling),
                Some("mounds") => Ok(Shape::Mounds),
                Some("hollows") => Ok(Shape::Hollows),
                _ => Err("rolling, mounds or hollows expected".to_owned()),
            }
            .map(|shape| tool.noise.shape = shape),
            "side" => match value.map(String::as_str) {
                Some("both") => Ok(Sides::Both),
                Some("left") => Ok(Sides::Left),
                Some("right") => Ok(Sides::Right),
                _ => Err("both, left or right expected".to_owned()),
            }
            .map(|sides| tool.band.sides = sides),
            "height" => {
                number(value).map(|v| tool.noise.height = v.clamp(*HEIGHTS.start(), *HEIGHTS.end()))
            }
            "size" => {
                number(value).map(|v| tool.noise.size = v.clamp(*SIZES.start(), *SIZES.end()))
            }
            "detail" => number(value).map(|v| tool.noise.detail = v.clamp(1.0, 4.0) as u8),
            "seed" => number(value).map(|v| tool.noise.seed = v as u32),
            "edge" => number(value).map(|v| tool.edge = v.clamp(*EDGES.start(), *EDGES.end())),
            "clear" => number(value).map(|v| tool.clear = v.clamp(*CLEARS.start(), *CLEARS.end())),
            "from" => number(value).map(|v| tool.band.from = v.clamp(*BAND.start(), *BAND.end())),
            "to" => number(value).map(|v| tool.band.to = v.clamp(*BAND.start(), *BAND.end())),
            "bandedge" => {
                number(value).map(|v| tool.band.edge = v.clamp(*EDGES.start(), *EDGES.end()))
            }
            "radius" => number(value).map(|v| {
                editor.sculpt.radius =
                    (v as f32).clamp(*sculpt::RADIUS.start(), *sculpt::RADIUS.end());
            }),
            other => Err(format!("{other}: no such setting")),
        };
        if let Err(why) = set {
            return format!("error: {key}: {why}");
        }
    }
    let tool = &editor.sculpt.bumps;
    format!(
        "place {:?}, {:?}, height {} m, size {} m, detail {}, seed {}, edge {} m, clear {} m, band {:?} {}..{} m (edge {} m); shown: {}",
        tool.place,
        tool.noise.shape,
        tool.noise.height,
        tool.noise.size,
        tool.noise.detail,
        tool.noise.seed,
        tool.edge,
        tool.clear,
        tool.band.sides,
        tool.band.from,
        tool.band.to,
        tool.band.edge,
        tool.preview.as_ref().map_or_else(
            || "nothing".to_owned(),
            |p| format!("{} point(s)", p.now.len())
        )
    )
}

/// What the way of placing bumps asks for: a short line and its explanation, for the Item panel's
/// fixed row.
pub(super) fn hint(editor: &Editor) -> (&'static str, &'static str) {
    match editor.sculpt.bumps.place {
        Place::Box => (
            "Drag a box over the ground.",
            "Press on the ground and drag a box: the bumps show in it, rising from nothing at its border over the Edge. Change the settings while they show; Enter applies them, Escape drops them.",
        ),
        Place::Outline => (
            "Click the corners of an outline.",
            "Click the ground at each corner; click the first corner again (or press Enter) to close the outline. The bumps show in it, rising from nothing at its border over the Edge; Enter applies them, Escape drops them.",
        ),
        Place::Brush => (
            "Hold the left button and paint the bumps.",
            "Hold the left button and sweep the circle over the ground: the bumps show where it went, fading out to its rim. Paint more strokes; Enter applies them all, Escape drops them.",
        ),
        Place::Road => (
            "Click a road to bump the land beside it.",
            "Click a road (or beside it) to show the bumps in a band beside it, From and To metres beyond the edge of what the road lays (its verges and sidewalks too), on one side or both; Every road takes all of them. Enter applies them, Escape drops them.",
        ),
    }
}
