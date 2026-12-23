//! The Sculpt tool: raise and lower the ground within a circle under the mouse, as Blender's
//! proportional edit does. The wheel sets the circle's radius (Shift: finer); how much of a stroke
//! a point takes follows a falloff curve by its distance from the centre. Three ways to stroke:
//! drag up or down (the ground follows the mouse's height), brush (hold the left button to raise,
//! Ctrl and the left button to lower) and flatten (hold to level the ground to the height first
//! clicked, or to a typed one). The points move in the scene as the stroke goes and are one step of
//! the session when the button is let go. The rules (curves, which points may move, which lie in
//! the circle) are `rc2k_core::stage_edit::sculpt`. A fourth stroke lays bumps over the ground
//! (`super::sculpt_bumps`).

use super::panel::{Screen, game_place};
use super::state::{Editor, Tool};
use crate::owners::Owners;
use crate::platform::ffi::imgui::ui::{DrawListMut, MouseButton, Ui};
use rc2k_core::math::portable;
use rc2k_core::race::faces::texture_of;
use rc2k_core::stage_edit::describe::{Class, classify, flatness};
use rc2k_core::stage_edit::ground_bumps::{self, Kept, Seams};
use rc2k_core::stage_edit::handle::{self, Axis};
use rc2k_core::stage_edit::image::{CourseImage, Point, UNIT, dword, is_drawn};
use rc2k_core::stage_edit::lines::Ground;
use rc2k_core::stage_edit::look::{is_object, object_ground};
use rc2k_core::stage_edit::pick::pick;
use rc2k_core::stage_edit::road_apply;
use rc2k_core::stage_edit::sculpt::{self, FULL, Falloff, Index, Reach};
use rc2k_program::editor::mode::HostEdits;
use std::collections::HashMap;
use std::time::Instant;

/// The radius the circle starts with, and the least and the most it has, in metres.
const FIRST_RADIUS: f32 = 30.0;
pub const RADIUS: std::ops::RangeInclusive<f32> = 1.0..=300.0;
/// How much a wheel notch changes the radius (a share), and with Shift.
const NOTCH: f32 = 1.15;
const FINE_NOTCH: f32 = 1.03;
/// The strength's range, and where it starts.
pub const STRENGTH: std::ops::RangeInclusive<f32> = 0.1..=3.0;
/// The brush's rise in metres a second at strength 1, and the flattening's share of the way to the
/// height a second.
const BRUSH_RATE: f64 = 3.0;
const FLATTEN_RATE: f64 = 3.0;
/// The longest a frame counts for the brush, in seconds.
const MOST_FRAME: f64 = 0.1;
/// A face stands flat enough to be what the circle is put on when this share of its normal is up.
const FLAT_ENOUGH: f64 = 0.3;
/// The ring's segments.
const RING: usize = 96;
const RING_COLOUR: [f32; 4] = [0.4, 0.9, 1.0, 0.95];
const STROKE_COLOUR: [f32; 4] = [1.0, 0.85, 0.2, 0.95];
const DOT_COLOUR: [f32; 3] = [1.0, 1.0, 1.0];

/// How a stroke works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Drag up or down: the ground follows the mouse's height.
    #[default]
    Drag,
    /// Hold to raise, Ctrl to lower.
    Brush,
    /// Hold to level the ground.
    Flatten,
    /// Lay bumps over the ground in a box, an outline, under a brush or beside a road.
    Bumps,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Drag, Mode::Brush, Mode::Flatten, Mode::Bumps];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Drag => "Drag up / down",
            Mode::Brush => "Brush",
            Mode::Flatten => "Flatten",
            Mode::Bumps => "Bumps",
        }
    }
}

/// What the points a stroke may move are made from: it is made again when the course changes.
pub(super) struct Cache {
    revision: u32,
    reach: Reach,
    /// Made for the Bumps stroke: the points are those the bumps may move.
    bumping: bool,
    pub(super) index: Index,
    pub(super) ground: Ground,
    /// How many points can move.
    eligible: usize,
    /// The points that can move, by number.
    pub(super) movable: Vec<u32>,
    /// What the bumps keep clear of: the edges of what the roads lay (empty but for the Bumps stroke).
    pub(super) kept: Kept,
    /// The edges of the ground's faces, where a point of another piece of ground may lie (empty but
    /// for the Bumps stroke).
    pub(super) seams: Seams,
    /// The objects standing on the course: the point each stands at and the ground face it stands on.
    objects: Vec<StandingObject>,
}

/// An object and the face under it.
struct StandingObject {
    point: u32,
    ground: u32,
    /// Its point is one of the ground's too (the stroke moves it as it moves the ground).
    on_ground_point: bool,
}

/// A stroke in progress: nothing is in the session until it ends.
struct Stroke {
    mode: Mode,
    lowering: bool,
    /// The middle of the circle (16.16); for a drag it stays, for a brush its x and z follow the mouse.
    centre: [i32; 3],
    /// The points of the circle with their weights (a drag's; fixed when it began).
    weights: Vec<(u32, u32)>,
    /// Where each point touched was, and where it is now.
    base: HashMap<u32, Point>,
    now: HashMap<u32, Point>,
    /// A drag: where along the vertical the mouse was when it began, and how far it has gone.
    start: f64,
    amount: f64,
    /// The height flattened to (16.16).
    target: i32,
    last_frame: Instant,
}

/// The Sculpt tool's settings and what it holds while it is up.
pub struct SculptTool {
    pub mode: Mode,
    pub falloff: Falloff,
    pub radius: f32,
    pub strength: f32,
    pub reach: Reach,
    /// Flatten to this height (metres) instead of the height first clicked.
    pub typed_height: Option<f32>,
    cache: Option<Cache>,
    stroke: Option<Stroke>,
    /// The ground under the mouse (metres), while the mouse is over the picture.
    pub(super) hover: Option<[f64; 3]>,
    /// The Bumps stroke's settings and what it is laying.
    pub bumps: super::sculpt_bumps::BumpsTool,
}

impl Default for SculptTool {
    fn default() -> Self {
        Self {
            mode: Mode::Drag,
            falloff: Falloff::Smooth,
            radius: FIRST_RADIUS,
            strength: 1.0,
            reach: Reach::default(),
            typed_height: None,
            cache: None,
            stroke: None,
            hover: None,
            bumps: super::sculpt_bumps::BumpsTool::default(),
        }
    }
}

impl SculptTool {
    /// The point `point` as the stroke in progress has it, if it moves.
    pub fn shown(&self, point: u32) -> Option<Point> {
        match &self.stroke {
            Some(stroke) => stroke.now.get(&point).copied(),
            None => self.bumps.shown(point),
        }
    }

    /// The points the stroke in progress (or the bumps shown before they are applied) moves.
    pub fn moving(&self) -> impl Iterator<Item = u32> + '_ {
        self.stroke
            .iter()
            .flat_map(|s| s.now.keys().copied())
            .chain(self.bumps.moving())
    }

    /// Whether a stroke is going on (the mouse's button held).
    pub fn is_stroking(&self) -> bool {
        self.stroke.is_some() || self.bumps.is_dragging()
    }

    /// A stroke given up (an undo, a redo or another tool came): the points go back where they were,
    /// and bumps not applied are dropped.
    pub fn give_up(&mut self) -> bool {
        let stroke = self.stroke.take().is_some();
        self.bumps.drop_all() || stroke
    }

    /// A new course is the editor's: nothing is known of the old one.
    pub fn reset(&mut self) {
        self.stroke = None;
        self.cache = None;
        self.hover = None;
        self.bumps.drop_all();
    }

    /// The lookup of the points that may move, while it fits the course.
    pub(super) fn cache(&self) -> Option<&Cache> {
        self.cache.as_ref()
    }

    /// The course is said to have changed (to show it again) at `revision` without its points or faces
    /// changing: the lookup still fits it.
    pub(super) fn still_fits(&mut self, revision: u32) {
        if let Some(cache) = self.cache.as_mut() {
            cache.revision = revision;
        }
    }

    /// How many points the course has that a stroke may move, once the tool has looked.
    pub fn eligible(&self) -> Option<usize> {
        self.cache.as_ref().map(|c| c.eligible)
    }

    fn radius_fixed(&self) -> i32 {
        sculpt::fixed(f64::from(self.radius))
    }
}

/// The tool's lookup of the points that may move, made again when the course changed (the faces'
/// classes need the race's tables). Called every frame while the tool is up.
pub(super) fn prepare(o: &Owners<'static>, editor: &mut Editor) {
    if editor.tool != Tool::Sculpt || editor.sculpt.mode != Mode::Bumps {
        super::sculpt_bumps::leave(editor);
    }
    if editor.tool != Tool::Sculpt || editor.sculpt.stroke.is_some() {
        return;
    }
    // Bumps shown before they are applied leave the course as it is: what was looked at holds.
    if super::sculpt_bumps::holds(editor) {
        super::sculpt_bumps::refresh(editor);
        return;
    }
    let bumping = editor.sculpt.mode == Mode::Bumps;
    let reach = if bumping {
        // Bumps never move the road or the walls.
        Reach {
            road: false,
            walls: false,
            ..editor.sculpt.reach
        }
    } else {
        editor.sculpt.reach
    };
    if editor.sculpt.cache.as_ref().is_some_and(|c| {
        c.revision == editor.course_revision && c.reach == reach && c.bumping == bumping
    }) {
        return;
    }
    let mut surfaces: HashMap<(u8, u16), Option<u8>> = HashMap::new();
    let classes: Vec<_> = editor
        .image
        .faces
        .iter()
        .map(|face| {
            let surface = if is_drawn(face) {
                *surfaces
                    .entry((face[0], texture_of(face)))
                    .or_insert_with(|| super::run::first_surface(o.race, face))
            } else {
                None
            };
            classify(&editor.image, face, surface)
        })
        .collect();
    let mut eligible = sculpt::eligible(
        &editor.image,
        &classes,
        &editor.users,
        |f| editor.session.is_removed(f),
        reach,
    );
    let mut kept = Kept::default();
    let mut seams = Seams::default();
    if bumping {
        // In a stage a road line made, only the road line's own ground: the points an Apply carries.
        let laid = editor
            .laid_reference
            .as_deref()
            .and_then(|bytes| CourseImage::parse_file(bytes).ok())
            .map(|(image, _)| image);
        let ground = road_apply::carried_ground(&editor.image, &editor.session, laid.as_ref());
        eligible = ground_bumps::movable(
            &editor.image,
            &editor.users,
            &eligible,
            ground.as_deref(),
            |f| editor.session.is_removed(f),
        );
        seams = Seams::new(&editor.image, |f| {
            !editor.session.is_removed(f)
                && match &ground {
                    Some(g) => g.get(f as usize).copied().unwrap_or(false),
                    None => matches!(
                        classes.get(f as usize),
                        Some(Class::Ground | Class::Scenery)
                    ),
                }
        });
        kept = Kept::new(&editor.image, |f| {
            !editor.session.is_removed(f)
                && match classes.get(f as usize) {
                    Some(Class::Road) => true,
                    Some(Class::Ground) => ground
                        .as_ref()
                        .is_some_and(|g| !g.get(f as usize).copied().unwrap_or(false)),
                    _ => false,
                }
        });
    }
    let ground = Ground::new(&editor.image, |f| {
        !editor.session.is_removed(f) && !editor.view_hidden.contains(&f)
    });
    let objects = editor
        .image
        .faces
        .iter()
        .enumerate()
        .filter(|(n, face)| is_object(face) && !editor.session.is_removed(*n as u32))
        .filter_map(|(_, face)| {
            let point = dword(face, 4);
            let ground = object_ground(face);
            let under = editor.image.faces.get(ground as usize)?;
            (is_drawn(under) && (point as usize) < editor.image.points.len()).then(|| {
                StandingObject {
                    point,
                    ground,
                    on_ground_point: eligible[point as usize],
                }
            })
        })
        .collect();
    let movable: Vec<u32> = (0..eligible.len() as u32)
        .filter(|&p| eligible[p as usize])
        .collect();
    editor.sculpt.cache = Some(Cache {
        revision: editor.course_revision,
        reach,
        bumping,
        index: Index::new(&editor.image.points, &eligible),
        ground,
        eligible: movable.len(),
        movable,
        kept,
        seams,
        objects,
    });
}

/// The ground under a place of the window, in metres: the nearest face that lies flat enough.
pub(super) fn ground_under(editor: &Editor, screen: &Screen, at: [f32; 2]) -> Option<[f64; 3]> {
    let ray = screen.projection.ray(game_place(screen, at))?;
    let hit = pick(&editor.image, &ray, |f| {
        !editor.session.is_removed(f)
            && !editor.view_hidden.contains(&f)
            && editor.image.faces.get(f as usize).is_some_and(is_drawn)
    })
    .into_iter()
    .find(|hit| {
        editor
            .image
            .faces
            .get(hit.face as usize)
            .and_then(|face| flatness(&editor.image, face))
            .is_some_and(|share| share > FLAT_ENOUGH)
    })?;
    Some(std::array::from_fn(|k| {
        ray.origin[k] + ray.direction[k] * hit.distance
    }))
}

/// The mouse's work while the tool is up, before the generic picking: the wheel sets the radius, the
/// left button begins a stroke. True when the press was taken.
pub(super) fn mouse(ui: &Ui, screen: &Screen, editor: &mut Editor) -> bool {
    let at = ui.mouse_pos();
    editor.sculpt.hover = ground_under(editor, screen, at);
    if !ui.io().key_ctrl() {
        let notches =
            rc2k_core::stage_edit::wheel::steps(&mut editor.wheel_sum, ui.io().mouse_wheel());
        if notches != 0 {
            let fine = ui.io().key_shift()
                || crate::input::held_keys::is_down(super::run::key::SHIFT)
                || crate::input::held_keys::is_down(super::run::key::RIGHT_SHIFT);
            let step = if fine { FINE_NOTCH } else { NOTCH };
            let radius = editor.sculpt.radius * step.powi(notches);
            editor.sculpt.radius = radius.clamp(*RADIUS.start(), *RADIUS.end());
            editor.message = format!("sculpt radius {:.1} m", editor.sculpt.radius);
        }
    }
    if editor.sculpt.mode == Mode::Bumps {
        return super::sculpt_bumps::mouse(ui, screen, editor);
    }
    if !ui.is_mouse_clicked(MouseButton::Left) {
        return false;
    }
    begin(ui, screen, editor);
    true
}

/// Why the ground cannot be sculpted now (the course a mod's program builds and that takes no moves,
/// a course still being made, the ground not yet looked at), the refusal's words after "not
/// sculpted: ".
pub(super) fn cannot_sculpt(editor: &Editor) -> Option<&'static str> {
    if editor.program.is_some() && !editor.mode_takes(HostEdits::MOVE_CORNERS) {
        Some(
            "a course a mod's program builds is changed by the mode's own entries, not by moving its points",
        )
    } else if editor.settling.is_some() {
        // A stroke is measured from the ground as it is shown: the last one's entries are not yet.
        Some("the course is still being made with the last edit, wait a moment")
    } else if editor.sculpt.cache.is_none() {
        Some("the ground is still being looked at, try again")
    } else {
        None
    }
}

/// A stroke begun at the mouse.
fn begin(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    if let Some(why) = cannot_sculpt(editor) {
        editor.refuse(format!("not sculpted: {why}"));
        return;
    }
    let Some(cache) = editor.sculpt.cache.as_ref() else {
        return;
    };
    let Some(at) = editor.sculpt.hover else {
        editor.refuse("not sculpted: click the ground");
        return;
    };
    let centre = at.map(sculpt::fixed);
    let radius = editor.sculpt.radius_fixed();
    let found = cache
        .index
        .within(&editor.image.points, [centre[0], centre[2]], radius);
    let weights = sculpt::weighted(&found, editor.sculpt.falloff, radius);
    if editor.mode_takes(HostEdits::MOVE_CORNERS)
        && weights.len() > rc2k_program::editor::calls::MOST_SCULPTED
    {
        editor.refuse(format!(
            "not sculpted: {} points lie within {:.1} m and a course a mod's program builds takes {} places in a stroke: a smaller circle",
            weights.len(),
            editor.sculpt.radius,
            rc2k_program::editor::calls::MOST_SCULPTED
        ));
        return;
    }
    if weights.is_empty() {
        editor.refuse(format!(
            "not sculpted: no point of the ground to move within {:.1} m ({} may move in the stage; Include the ground beyond the course, the road or the walls lets more)",
            editor.sculpt.radius,
            cache.eligible
        ));
        return;
    }
    let mode = editor.sculpt.mode;
    let start = if mode == Mode::Drag {
        let ray = screen.projection.ray(game_place(screen, ui.mouse_pos()));
        match ray.and_then(|r| handle::along_axis(&r, at, Axis::Y)) {
            Some(along) => along,
            None => {
                editor.refuse("not sculpted: the view looks straight along the vertical");
                return;
            }
        }
    } else {
        0.0
    };
    let target = editor
        .sculpt
        .typed_height
        .map_or(centre[1], |h| sculpt::fixed(f64::from(h)));
    editor.sculpt.stroke = Some(Stroke {
        mode,
        lowering: ui.io().key_ctrl(),
        centre,
        weights,
        base: HashMap::new(),
        now: HashMap::new(),
        start,
        amount: 0.0,
        target,
        last_frame: Instant::now(),
    });
    editor.refusal = None;
    follow(ui, screen, editor);
}

/// The stroke goes on to where the mouse is.
pub(super) fn follow(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    if editor.sculpt.bumps.is_dragging() {
        super::sculpt_bumps::follow(ui, screen, editor);
        return;
    }
    let strength = f64::from(editor.sculpt.strength);
    let falloff = editor.sculpt.falloff;
    let radius = editor.sculpt.radius_fixed();
    let Some(stroke) = editor.sculpt.stroke.as_mut() else {
        return;
    };
    let ray = screen.projection.ray(game_place(screen, ui.mouse_pos()));
    let now = Instant::now();
    let seconds = now
        .duration_since(stroke.last_frame)
        .as_secs_f64()
        .min(MOST_FRAME);
    stroke.last_frame = now;
    let points = &editor.image.points;
    match stroke.mode {
        Mode::Drag => {
            let origin = stroke.centre.map(|v| f64::from(v) / f64::from(UNIT));
            if let Some(along) = ray.and_then(|r| handle::along_axis(&r, origin, Axis::Y)) {
                stroke.amount = (along - stroke.start) * strength;
            }
            let by = i64::from(sculpt::fixed(stroke.amount));
            for &(point, weight) in &stroke.weights {
                let base = points[point as usize];
                let mut to = base;
                to[1] = sculpt::raised(base[1], weight, by);
                stroke.base.insert(point, base);
                stroke.now.insert(point, to);
            }
        }
        Mode::Brush | Mode::Flatten => {
            // The circle follows the mouse over the plane the stroke began on.
            let plane = f64::from(stroke.centre[1]) / f64::from(UNIT);
            if let Some(on) =
                ray.and_then(|r| handle::on_plane(&r, [0.0, plane, 0.0], [0.0, 1.0, 0.0]))
            {
                stroke.centre[0] = sculpt::fixed(on[0]);
                stroke.centre[2] = sculpt::fixed(on[2]);
            }
            let Some(cache) = editor.sculpt.cache.as_ref() else {
                return;
            };
            let found = cache
                .index
                .within(points, [stroke.centre[0], stroke.centre[2]], radius);
            let rate = sculpt::fixed(BRUSH_RATE * strength * seconds);
            let rate = i64::from(if stroke.lowering { -rate } else { rate });
            let share = (FLATTEN_RATE * strength * seconds * f64::from(FULL)) as u32;
            for (point, weight) in sculpt::weighted(&found, falloff, radius) {
                let base = points[point as usize];
                let here = stroke.now.get(&point).copied().unwrap_or(base);
                let mut to = here;
                to[1] = if stroke.mode == Mode::Brush {
                    sculpt::raised(here[1], weight, rate)
                } else {
                    sculpt::flattened(here[1], stroke.target, weight, share)
                };
                stroke.base.entry(point).or_insert(base);
                stroke.now.insert(point, to);
            }
        }
        // Bumps are laid by `super::sculpt_bumps`, never as a stroke.
        Mode::Bumps => {}
    }
    if let Some(cache) = editor.sculpt.cache.as_ref() {
        stand_objects(&editor.image, cache, &mut stroke.base, &mut stroke.now);
    }
    editor.points_stale = true;
    editor.course_changed();
}

/// The objects stand on the ground as it is now: each whose ground face has a point the stroke moved
/// rises or falls with that face (an object whose face did not move stays, and so does one whose own
/// point the stroke moved with the ground).
pub(super) fn stand_objects(
    image: &CourseImage,
    cache: &Cache,
    base: &mut HashMap<u32, Point>,
    now: &mut HashMap<u32, Point>,
) {
    for object in &cache.objects {
        if object.on_ground_point {
            continue;
        }
        let face = &image.faces[object.ground as usize];
        let corners = image.corner_numbers(face);
        if !corners.iter().any(|c| now.contains_key(c)) {
            continue;
        }
        let before: Vec<Point> = corners.iter().map(|&c| image.points[c as usize]).collect();
        let after: Vec<Point> = corners
            .iter()
            .map(|&c| now.get(&c).copied().unwrap_or(image.points[c as usize]))
            .collect();
        let at = image.points[object.point as usize];
        let Some(y) = sculpt::follow_ground(&before, &after, at) else {
            continue;
        };
        if y != at[1] {
            let mut to = at;
            to[1] = y;
            base.insert(object.point, at);
            now.insert(object.point, to);
        }
    }
}

/// The button is let go: the stroke is one step of the session.
pub(super) fn release(editor: &mut Editor) {
    if editor.sculpt.bumps.is_dragging() {
        super::sculpt_bumps::release(editor);
        return;
    }
    let Some(stroke) = editor.sculpt.stroke.take() else {
        return;
    };
    editor.points_stale = true;
    editor.course_changed();
    let targets: Vec<(u32, Point)> = stroke
        .now
        .iter()
        .filter(|(p, at)| stroke.base.get(p) != Some(at))
        .map(|(&p, &at)| (p, at))
        .collect();
    commit(editor, targets, "sculpted", "the stroke");
}

/// Points moved by a stroke (or bumps) made one step of the session: `done` is the message's verb
/// ("sculpted"), `what` names the edit for the undo hint.
pub(super) fn commit(editor: &mut Editor, mut targets: Vec<(u32, Point)>, done: &str, what: &str) {
    targets.sort_unstable_by_key(|&(p, _)| p);
    if targets.is_empty() {
        editor.message = format!("not {done}: {what} moved nothing");
        return;
    }
    if editor.mode_takes(HostEdits::MOVE_CORNERS) {
        let most = rc2k_program::editor::calls::MOST_SCULPTED;
        if targets.len() > most {
            editor.refuse(format!(
                "not {done}: {what} moves {} points and a course a mod's program builds takes {most} places in a step: a smaller area",
                targets.len()
            ));
            return;
        }
        // A mod's program builds the course: the stroke is entries of its document.
        super::host_edits::sculpted(editor, &targets);
        return;
    }
    let count = targets.len();
    match editor.session.move_points(&mut editor.image, &targets) {
        Ok(changed) => {
            super::panel::said(editor, Some(changed), "");
            editor.message = format!("{done} {count} point(s) (Ctrl+Z takes {what} back)");
        }
        Err(why) => editor.refuse(format!("not {done}: {}", why.0)),
    }
}

/// The stroke is given up with the right button: the ground goes back.
pub(super) fn cancel(editor: &mut Editor) {
    if editor.sculpt.bumps.is_dragging() {
        super::sculpt_bumps::cancel(editor);
        return;
    }
    if editor.sculpt.stroke.take().is_some() {
        editor.points_stale = true;
        editor.course_changed();
        editor.message = "stroke cancelled".to_owned();
    }
}

/// The circle on the ground, the points it moves, and the stroke's height.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    if editor.tool != Tool::Sculpt {
        return;
    }
    if editor.sculpt.mode == Mode::Bumps {
        super::sculpt_bumps::draw(ui, screen, editor);
        return;
    }
    let tool = &editor.sculpt;
    let (centre, active) = match &tool.stroke {
        Some(s) => (s.centre.map(|v| f64::from(v) / f64::from(UNIT)), true),
        None => {
            if ui.io().want_capture_mouse() {
                return;
            }
            match tool.hover {
                Some(h) => (h, false),
                None => return,
            }
        }
    };
    let Some(cache) = &tool.cache else {
        return;
    };
    let list = ui.get_background_draw_list();
    let colour = if active { STROKE_COLOUR } else { RING_COLOUR };
    ring(&list, screen, cache, centre, f64::from(tool.radius), colour);
    // The points that move, each a dot as big as its weight, where the stroke has them.
    let found = cache.index.within(
        &editor.image.points,
        [sculpt::fixed(centre[0]), sculpt::fixed(centre[2])],
        tool.radius_fixed(),
    );
    for (point, weight) in sculpt::weighted(&found, tool.falloff, tool.radius_fixed()) {
        let Some(at) = editor.shown(point).and_then(|p| screen.on_window(p)) else {
            continue;
        };
        let share = weight as f32 / FULL as f32;
        list.add_circle(
            at,
            1.5 + 3.5 * share,
            [
                DOT_COLOUR[0],
                DOT_COLOUR[1],
                DOT_COLOUR[2],
                0.35 + 0.6 * share,
            ],
        )
        .filled(true)
        .build();
    }
    if let Some(s) = &tool.stroke {
        // The raised (or lowered) height at the middle, next to the circle.
        let height = match s.mode {
            Mode::Drag => format!("{:+.2} m", s.amount),
            _ => format!(
                "{} m",
                tool.typed_height
                    .map_or(f64::from(s.target) / f64::from(UNIT), f64::from)
            ),
        };
        if let Some(at) = screen.on_window(s.centre) {
            list.add_text([at[0] + 10.0, at[1] - 22.0], STROKE_COLOUR, height);
        }
    }
}

/// A ring of `radius` metres round `centre` (metres), lying on the ground.
pub(super) fn ring(
    list: &DrawListMut<'_>,
    screen: &Screen,
    cache: &Cache,
    centre: [f64; 3],
    radius: f64,
    colour: [f32; 4],
) {
    let ring: Vec<[f32; 2]> = (0..=RING)
        .filter_map(|k| {
            let turn = k as f64 / RING as f64 * std::f64::consts::TAU;
            let (sin, cos) = portable::sin_cos(turn);
            let (x, z) = (centre[0] + radius * cos, centre[2] + radius * sin);
            let y = cache.ground.at(x, z).map_or(centre[1], |(y, _)| y);
            screen.on_window([x, y, z].map(sculpt::fixed))
        })
        .collect();
    if ring.len() > 2 {
        list.add_polyline(ring, colour).thickness(2.0).build();
    }
}

/// The Sculpt tool's row of the Item panel's fixed top: the kind of stroke.
pub(super) fn stroke_row(ui: &Ui, editor: &mut Editor) {
    let label = "Stroke";
    let tool = &mut editor.sculpt;
    let mut chosen = Mode::ALL
        .iter()
        .position(|&m| m == tool.mode)
        .unwrap_or_default();
    ui.set_next_item_width(
        ui.content_region_avail()[0]
            - ui.calc_text_size(label)[0]
            - ui.clone_style().item_spacing()[0],
    );
    if ui.combo_simple_string(
        format!("{label}##sculpt_mode"),
        &mut chosen,
        &Mode::ALL.map(Mode::name),
    ) {
        tool.mode = Mode::ALL[chosen];
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "What a stroke does: drag the ground up or down, raise it with a brush, level it, or lay bumps.",
        );
    }
}

/// The Sculpt tool's own row of the Item panel's fixed top: what the stroke chosen asks for.
pub(super) fn hint_row(ui: &Ui, editor: &mut Editor) {
    let (short, more) = match editor.sculpt.mode {
        Mode::Drag => (
            "Press on the ground and drag up or down.",
            "Press on the ground, drag up to raise it, down to lower it: the ground in the circle follows the mouse on the curve.",
        ),
        Mode::Brush => (
            "Hold the left button over the ground to raise it.",
            "Hold the left button over the ground to raise it, Ctrl and the left button to lower it.",
        ),
        Mode::Flatten => (
            "Hold the left button and sweep over the ground.",
            "Hold the left button and sweep over the ground: it is levelled.",
        ),
        Mode::Bumps => super::sculpt_bumps::hint(editor),
    };
    super::hint::note_line(ui, short, more);
}

/// The tool's part of the Item panel: how it strokes, the circle, the curve, what may move.
pub(super) fn options(ui: &Ui, editor: &mut Editor) {
    let tool = &mut editor.sculpt;
    if tool.mode == Mode::Bumps {
        super::sculpt_bumps::options(ui, editor);
        return;
    }
    let mut curve = Falloff::ALL
        .iter()
        .position(|&f| f == tool.falloff)
        .unwrap_or_default();
    if ui.combo_simple_string(
        "Curve##sculpt",
        &mut curve,
        &Falloff::ALL.map(Falloff::name),
    ) {
        tool.falloff = Falloff::ALL[curve];
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "How much of a stroke each point takes by its distance from the middle: smooth hill, dome, peak or cone.",
        );
    }
    ui.slider(
        "Radius (m)##sculpt",
        *RADIUS.start(),
        *RADIUS.end(),
        &mut tool.radius,
    );
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "The size of the circle the stroke works in. The wheel sets it too.",
        );
    }
    ui.slider(
        "Strength##sculpt",
        *STRENGTH.start(),
        *STRENGTH.end(),
        &mut tool.strength,
    );
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "How much the ground moves for each drag, or each second of brushing. 1 is the normal pace; up to 3 is faster, 0.1 is slow and fine.",
        );
    }
    ui.checkbox(
        "Include the ground beyond the course##sculpt",
        &mut tool.reach.scenery,
    );
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Lets strokes move the hills and banks beyond the course's edge too.",
        );
    }
    ui.checkbox("Include the road##sculpt", &mut tool.reach.road);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Lets strokes move the road too; off, the road stays as it is.",
        );
    }
    ui.checkbox("Include walls and fences##sculpt", &mut tool.reach.walls);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Lets strokes move walls and fences too; off, they stay as they are.",
        );
    }
    if tool.mode == Mode::Flatten {
        let mut typed = tool.typed_height.is_some();
        if ui.checkbox("Flatten to a typed height##sculpt", &mut typed) {
            tool.typed_height = typed.then(|| tool.hover.map_or(0.0, |h| h[1] as f32));
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Flattens to a height you type, not the height of the ground first clicked.",
            );
        }
        if let Some(height) = tool.typed_height.as_mut() {
            ui.set_next_item_width(ui.current_font_size() * 6.0);
            ui.input_float("Height (m)##sculpt", height);
            if ui.is_item_hovered() {
                super::hint::tip(ui, "The height to flatten to.");
            }
        } else {
            ui.text_disabled("Flattens to the height of the ground first clicked.");
        }
    }
    match tool.eligible() {
        Some(n) => ui.text_disabled(format!(
            "{} of the stage may move.",
            super::words::count(n, "point")
        )),
        None => ui.text_disabled("Looking at the ground ..."),
    }
}
