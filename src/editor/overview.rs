//! The whole-stage view: every face of the stage drawn from above (or high and slanted) in the
//! window's background, fitted to the stage's bounding box, with no draw distance. The game's own
//! scene cannot show a whole stage (it draws the grid of cells round the camera, a few thousand
//! faces at most), so the editor draws the faces it holds itself, one flat colour for what each is.
//! Mouse: the left button pans, the wheel zooms about the cursor, the right button turns and
//! tilts; keys: W A S D pan, Q E zoom, the arrows turn and tilt, R fits the stage again, M leaves.

use super::run::key;
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{DrawFlags, MouseButton, Ui};
use rc2k_core::math::portable;
use rc2k_core::stage_edit::describe::{Class, classify};
use rc2k_core::stage_edit::image::{FaceBytes, MARKER, Point, is_drawn};
use rc2k_core::stage_edit::overview::{Bounds, Overview, Projector, keep_lowest_ranks};

/// The most faces drawn in a frame: the window's draw list is rebuilt every frame, and a stage's
/// ground can hold far more faces than the frame has time for. Past it the faces that say least
/// (the scenery, then the ground) are left out, and the caption says so.
pub const MOST_FACES: usize = 70_000;

/// How far above the ground a road is taken to lie when what hides what is worked out, in units:
/// the road is laid on the ground, and from above the two are as high as each other.
const ROAD_LIFT: f64 = 1.5;

/// How far the mouse turns the view, in radians for a pixel.
const TURN: f64 = 0.006;
/// How much a notch of the wheel zooms, in octaves (a factor of two each).
const WHEEL_OCTAVES: f64 = 0.25;
/// How fast the keys pan (the share of the window's short side a second) and zoom (octaves a
/// second).
const KEY_PAN: f64 = 0.7;
const KEY_ZOOM_OCTAVES: f64 = 1.3;
/// How fast the arrows turn the view, in radians a second.
const KEY_TURN: f64 = 1.2;

const BACKGROUND: [f32; 4] = [0.055, 0.065, 0.085, 1.0];
const PICKED: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const CAMERA: [f32; 4] = [1.0, 0.25, 0.2, 1.0];
const TEXT: [f32; 4] = [0.9, 0.92, 0.95, 1.0];

/// The whole-stage view's state while it is open.
#[derive(Clone, Copy, Debug, Default)]
pub struct Map {
    /// The view; none until the first frame fits the stage to the window.
    pub view: Option<Overview>,
    /// The box round the stage, once worked out.
    bounds: Option<Bounds>,
    /// The view is to fit the stage again.
    pub refit: bool,
    /// Where the left button went down, while it is down (a release near it is a click).
    press: Option<[f32; 2]>,
}

/// What a face is drawn as: the colour, and how early it goes in (the faces that say most go last
/// and are the ones kept when there are too many).
pub(super) fn paint(class: Class) -> Option<([f32; 3], u8)> {
    Some(match class {
        Class::Road => ([0.62, 0.62, 0.66], 0),
        Class::Wall => ([0.85, 0.5, 0.35], 1),
        Class::Fence => ([0.9, 0.8, 0.45], 2),
        Class::Ground => ([0.45, 0.68, 0.36], 3),
        Class::Scenery => ([0.3, 0.52, 0.42], 4),
        _ => return None,
    })
}

/// What a marker is drawn as, in a dot, and from how many pixels a unit it shows (the route's
/// checkpoints are too many to tell apart from far off, and the road already says where it goes).
fn dot(class: Class) -> Option<([f32; 4], f64)> {
    Some(match class {
        Class::Checkpoint { forwards: true } => ([0.3, 0.9, 1.0, 1.0], 1.5),
        Class::Checkpoint { forwards: false } => ([0.2, 0.5, 0.9, 1.0], 1.5),
        Class::Object(_) => ([1.0, 0.6, 0.15, 1.0], 0.35),
        Class::Camera => ([0.8, 0.5, 1.0, 1.0], 0.1),
        Class::Lamp => ([1.0, 1.0, 0.6, 1.0], 1.5),
        Class::Sound => ([0.9, 0.4, 0.8, 1.0], 1.5),
        _ => return None,
    })
}

impl Editor {
    /// The whole-stage view opened, or closed again.
    pub fn toggle_map(&mut self) {
        self.map_cache = None;
        self.map = match self.map {
            Some(_) => None,
            None => Some(Map::default()),
        };
        self.message = if self.map.is_some() {
            "the whole stage (M for the camera again)".to_owned()
        } else {
            "the camera".to_owned()
        };
    }
}

/// The view's keys for a frame of `seconds`: `down` and `pressed` say which keys are.
pub(super) fn keys(
    editor: &mut Editor,
    seconds: f64,
    down: &dyn Fn(usize) -> bool,
    pressed: &dyn Fn(usize) -> bool,
    size: [f64; 2],
) {
    let Some(map) = editor.map.as_mut() else {
        return;
    };
    if pressed(key::R) {
        map.refit = true;
    }
    let Some(view) = map.view.as_mut() else {
        return;
    };
    let axis =
        |plus: usize, minus: usize| f64::from(i32::from(down(plus)) - i32::from(down(minus)));
    let shift = if down(key::SHIFT) { 3.0 } else { 1.0 };
    let step = KEY_PAN * size[0].min(size[1]) * seconds * shift;
    // The stage follows the keys as a camera over it would: W moves the view up the screen.
    view.pan([-axis(key::D, key::A) * step, axis(key::W, key::S) * step]);
    let zoom = axis(key::E, key::Q);
    if zoom != 0.0 {
        view.zoom_about(
            portable::exp2(KEY_ZOOM_OCTAVES * zoom * seconds),
            [0.0, 0.0],
        );
    }
    view.yaw += axis(key::RIGHT, key::LEFT) * KEY_TURN * seconds;
    view.tilt_by(axis(key::UP, key::DOWN) * KEY_TURN * seconds);
}

/// How far, in pixels, the mouse may move between the button going down and up for a click.
const CLICK_SLOP: f32 = 4.0;

/// The mouse's part: pan, zoom and turn. A click of the left button gives the place of the screen
/// (pixels from the middle) the camera is to jump to.
fn mouse(ui: &Ui, map: &mut Map, size: [f64; 2]) -> Option<[f64; 2]> {
    let view = map.view.as_mut()?;
    if ui.io().want_capture_mouse() {
        map.press = None;
        return None;
    }
    let mut click = None;
    if ui.is_mouse_clicked(MouseButton::Left) {
        map.press = Some(ui.mouse_pos());
    }
    if ui.is_mouse_released(MouseButton::Left)
        && let Some(down) = map.press.take()
    {
        let up = ui.mouse_pos();
        if (up[0] - down[0]).powi(2) + (up[1] - down[1]).powi(2) <= CLICK_SLOP * CLICK_SLOP {
            click = Some([
                f64::from(up[0]) - size[0] / 2.0,
                f64::from(up[1]) - size[1] / 2.0,
            ]);
        }
    }
    let [dx, dy] = ui.io().mouse_delta().map(f64::from);
    if ui.is_mouse_down(MouseButton::Left) {
        view.pan([dx, dy]);
    }
    if ui.is_mouse_down(MouseButton::Right) {
        view.yaw += dx * TURN;
        view.tilt_by(dy * TURN);
    }
    let wheel = f64::from(ui.io().mouse_wheel());
    if wheel != 0.0 {
        let [x, y] = ui.mouse_pos().map(f64::from);
        view.zoom_about(
            portable::exp2(WHEEL_OCTAVES * wheel),
            [x - size[0] / 2.0, y - size[1] / 2.0],
        );
    }
    click
}

/// A face's colour from its class, its height in the stage (higher is lighter) and how upright
/// it is.
pub(super) fn shade(base: [f32; 3], height: f64) -> [f32; 4] {
    let k = (0.62 + 0.5 * height.clamp(0.0, 1.0)) as f32;
    [base[0] * k, base[1] * k, base[2] * k, 1.0]
}

/// A face of the stage as the view draws it, worked out once: what it is, where its corners are.
pub(super) struct Drawn {
    /// Its colour (the class's, shaded by its height) and how early it goes in.
    pub(super) colour: [f32; 4],
    pub(super) rank: u8,
    road: bool,
    /// How high it is, in units (the mean of its corners).
    pub(super) height: f64,
    /// The corners (three or four) in the course's fixed point.
    pub(super) corners: [Point; 4],
    pub(super) count: usize,
}

/// A marker shown as a dot.
pub(super) struct Marker {
    pub(super) place: Point,
    /// A checkpoint of the route.
    pub(super) route: bool,
    colour: [f32; 4],
    /// The zoom from which it shows.
    from: f64,
}

/// What the view draws of the stage, kept while the course does not change: working out what each
/// face is (its class, its surface, its corners) costs far more than placing it, and the view
/// is drawn again every frame.
pub struct Cache {
    /// The course's revision and the faces taken away it was made for.
    revision: u32,
    removed: usize,
    faces: Vec<Drawn>,
    markers: Vec<Marker>,
}

/// A drawn face of the course as the views see it from above.
pub(super) struct Seen {
    pub class: Class,
    /// The face's first surface kind, as `surface_of` told.
    pub surface: Option<u8>,
    /// The face's corners as shown (a face's first four), `count` of them.
    pub corners: [Point; 4],
    pub count: usize,
    /// The mean height of the corners, in metres.
    pub height: f64,
}

/// What a face that is drawn and has three corners or more looks like from above; `None` for any
/// other. `surface_of` is the face's first surface kind (asked only for the faces that are seen).
pub(super) fn seen(
    editor: &Editor,
    face: &FaceBytes,
    surface_of: &mut dyn FnMut(&FaceBytes) -> Option<u8>,
) -> Option<Seen> {
    if !is_drawn(face) {
        return None;
    }
    let shown = editor.shown_corners(face);
    if shown.len() < 3 {
        return None;
    }
    let surface = surface_of(face);
    let count = shown.len().min(4);
    let mut corners = [[0; 3]; 4];
    corners[..count].copy_from_slice(&shown[..count]);
    let height = shown.iter().map(|p| f64::from(p[1])).sum::<f64>()
        / shown.len() as f64
        / f64::from(rc2k_core::stage_edit::image::UNIT);
    Some(Seen {
        class: classify(&editor.image, face, surface),
        surface,
        corners,
        count,
        height,
    })
}

impl Cache {
    pub(super) fn of(
        editor: &Editor,
        bounds: &Bounds,
        surface_of: &mut dyn FnMut(&FaceBytes) -> Option<u8>,
    ) -> Self {
        let height_of =
            |y: f64| (y - bounds.least[1]) / (bounds.most[1] - bounds.least[1]).max(1.0);
        let mut faces = Vec::new();
        let mut markers = Vec::new();
        for (n, face) in editor.image.faces.iter().enumerate() {
            if editor.session.is_removed(n as u32) {
                continue;
            }
            if face[0] == MARKER {
                let Some(place) = editor.shown_place(face) else {
                    continue;
                };
                let class = classify(&editor.image, face, None);
                if let Some((colour, from)) = dot(class) {
                    markers.push(Marker {
                        place,
                        route: matches!(class, Class::Checkpoint { .. }),
                        colour,
                        from,
                    });
                }
                continue;
            }
            let Some(seen) = seen(editor, face, surface_of) else {
                continue;
            };
            let Some((base, rank)) = paint(seen.class) else {
                continue;
            };
            faces.push(Drawn {
                colour: shade(base, height_of(seen.height)),
                rank,
                road: seen.class == Class::Road,
                height: seen.height,
                corners: seen.corners,
                count: seen.count,
            });
        }
        Self {
            revision: editor.course_revision,
            removed: editor.session.list().removed.len(),
            faces,
            markers,
        }
    }

    pub(super) fn faces(&self) -> &[Drawn] {
        &self.faces
    }

    pub(super) fn markers(&self) -> &[Marker] {
        &self.markers
    }

    pub(super) fn face_count(&self) -> usize {
        self.faces.len()
    }

    fn is_for(&self, editor: &Editor) -> bool {
        self.revision == editor.course_revision
            && self.removed == editor.session.list().removed.len()
    }
}

/// One face to draw.
struct Piece {
    depth: f64,
    rank: u8,
    colour: [f32; 4],
    corners: [[f32; 2]; 4],
    count: usize,
}

/// The faces' corners in the window's pixels, the quad's in the order that goes round it.
fn pixels(view: &Projector, middle: [f64; 2], corners: &[Point]) -> ([[f32; 2]; 4], f64) {
    let mut out = [[0.0f32; 2]; 4];
    let mut depth = 0.0;
    for (k, &p) in corners.iter().take(4).enumerate() {
        let placed = view.place(p);
        out[k] = [
            (middle[0] + placed.at[0]) as f32,
            (middle[1] + placed.at[1]) as f32,
        ];
        depth += placed.depth;
    }
    // A quad's corners are 0, 1, 2, 3 across (a Z): going round it is 0, 1, 3, 2.
    if corners.len() == 4 {
        out.swap(2, 3);
    }
    (out, depth / corners.len().max(1) as f64)
}

/// Draws the view (the window's background) and takes the mouse. `surface_of` is a face's first
/// surface kind, which tells a road from the ground.
///
/// A click on the map gives the place the fly camera is to go to (over the ground there), or why
/// it cannot (no ground of the stage there).
pub(super) fn draw(
    ui: &Ui,
    editor: &mut Editor,
    surface_of: &mut dyn FnMut(&FaceBytes) -> Option<u8>,
) -> Option<Result<[f64; 3], &'static str>> {
    let display = ui.io().display_size();
    let size = [f64::from(display[0]), f64::from(display[1])];
    let middle = [size[0] / 2.0, size[1] / 2.0];
    let list = ui.get_background_draw_list();
    list.add_rect([0.0, 0.0], display, BACKGROUND)
        .filled(true)
        .build();
    let bounds = match editor.map.as_ref().and_then(|m| m.bounds) {
        Some(b) => Some(b),
        None => Bounds::of(editor.image.points.iter().copied()),
    };
    let Some(bounds) = bounds else {
        list.add_text(
            [12.0, display[1] - 26.0],
            TEXT,
            "The stage has no points to show.",
        );
        return None;
    };
    let map = editor.map.as_mut()?;
    map.bounds = Some(bounds);
    match map.view.as_mut() {
        Some(view) if map.refit => {
            view.fit(&bounds, size);
            map.refit = false;
        }
        Some(_) => {}
        None => {
            map.view = Some(Overview::fitting(&bounds, size));
            map.refit = false;
        }
    }
    let jump = mouse(ui, map, size);
    let view = map.view?;
    if !editor
        .map_cache
        .as_ref()
        .is_some_and(|cache| cache.is_for(editor))
    {
        let cache = Cache::of(editor, &bounds, surface_of);
        editor.map_cache = Some(cache);
    }
    let editor = &*editor;
    let cache = editor.map_cache.as_ref()?;
    let projector = view.projector();
    let mut pieces: Vec<Piece> = Vec::new();
    let mut dots: Vec<([f32; 2], [f32; 4])> = Vec::new();
    for marker in &cache.markers {
        if view.zoom >= marker.from {
            let at = projector.place(marker.place).at;
            dots.push((
                [(middle[0] + at[0]) as f32, (middle[1] + at[1]) as f32],
                marker.colour,
            ));
        }
    }
    let total = cache.faces.len();
    for face in &cache.faces {
        let corners = &face.corners[..face.count];
        let (at, depth) = pixels(&projector, middle, corners);
        let (mut least, mut most) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &at[..face.count] {
            for k in 0..2 {
                least[k] = least[k].min(p[k]);
                most[k] = most[k].max(p[k]);
            }
        }
        if most[0] < 0.0 || most[1] < 0.0 || least[0] > display[0] || least[1] > display[1] {
            continue;
        }
        pieces.push(Piece {
            depth: if face.road { depth + ROAD_LIFT } else { depth },
            rank: face.rank,
            colour: face.colour,
            corners: at,
            count: face.count,
        });
    }
    if pieces.len() > MOST_FACES {
        let ranks: Vec<u8> = pieces.iter().map(|p| p.rank).collect();
        let mut keep = keep_lowest_ranks(&ranks, MOST_FACES).into_iter();
        pieces.retain(|_| keep.next().unwrap_or(false));
    }
    // Farther first: what is nearer the eye covers it.
    pieces.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    let drawn = pieces.len();
    list.with_draw_flags(DrawFlags::AA_FILL, false, || {
        for p in &pieces {
            if p.count == 3 {
                list.add_triangle(p.corners[0], p.corners[1], p.corners[2], p.colour)
                    .filled(true)
                    .build();
            } else {
                list.add_quad_filled(
                    p.corners[0],
                    p.corners[1],
                    p.corners[2],
                    p.corners[3],
                    p.colour,
                );
            }
        }
    });
    for (at, colour) in dots {
        list.add_circle(at, 2.0, colour).filled(true).build();
    }
    let outline = |face: u32| {
        let Some(bytes) = editor.image.faces.get(face as usize) else {
            return;
        };
        if bytes[0] >= 0x10 {
            return;
        }
        let corners = editor.shown_corners(bytes);
        let (at, _) = pixels(&projector, middle, &corners);
        let n = corners.len().min(4);
        for k in 0..n {
            list.add_line(at[k], at[(k + 1) % n], PICKED)
                .thickness(2.0)
                .build();
        }
    };
    for &face in &editor.selected {
        outline(face);
    }
    if let Some(face) = editor.picked_face() {
        outline(face);
    }
    // The camera's place and the way it looks.
    let place = editor.camera.place;
    let (sin, cos) = portable::sin_cos(editor.camera.yaw);
    let ahead = [sin, cos];
    let reach = 24.0 / view.zoom;
    let screen_of = |x: f64, y: f64, z: f64| {
        let at = view
            .place([x, y, z].map(|v| (v * f64::from(rc2k_core::stage_edit::image::UNIT)) as i32))
            .at;
        [(middle[0] + at[0]) as f32, (middle[1] + at[1]) as f32]
    };
    let (here, there) = (
        screen_of(place[0], place[1], place[2]),
        screen_of(
            place[0] + ahead[0] * reach,
            place[1],
            place[2] + ahead[1] * reach,
        ),
    );
    list.add_line(here, there, CAMERA).thickness(2.0).build();
    list.add_circle(here, 4.0, CAMERA).filled(true).build();
    // The warnings of the last build, each ringed where it is.
    for point in super::problem_spot::warning_points(editor) {
        let at = view.place(point).at;
        list.add_circle(
            [(middle[0] + at[0]) as f32, (middle[1] + at[1]) as f32],
            9.0,
            super::problem_spot::warning_colour(),
        )
        .thickness(2.5)
        .build();
    }
    let note = if drawn < total {
        format!(" ({drawn} of {total} faces drawn)")
    } else {
        format!(" ({total} faces)")
    };
    list.add_text(
        [12.0, display[1] - 44.0],
        TEXT,
        format!(
            "The whole stage{note}. The red dot is the camera. R fits the stage, M returns to the camera."
        ),
    );
    list.add_text(
        [12.0, display[1] - 26.0],
        TEXT,
        "Left button pans (a click puts the camera there, over the ground), wheel zooms, right button turns and tilts (W A S D, Q E and the arrows too).",
    );
    let at = jump?;
    let xz = view.ground_at(at);
    Some(
        ground_under(editor, &bounds, xz)
            .map(|ground| view.jump_place(at, ground))
            .ok_or("no ground of the stage there: click on the stage"),
    )
}

/// The rings of places round a click, in units, a jump looks at when no face is right under it, and
/// how many places a ring has.
const RINGS: [f64; 4] = [3.0, 8.0, 16.0, 32.0];
const RING_PLACES: usize = 8;

/// The height of the stage's ground at the place `xz` (units): the highest face under it, else under
/// the nearest ring of places round it (the road is a thin line between the grounds), else the
/// nearest corner of a face.
pub(super) fn ground_under(editor: &Editor, bounds: &Bounds, xz: [f64; 2]) -> Option<f64> {
    use rc2k_core::stage_edit::overview::{JUMP_RAY_START, JUMP_REACH, height_near};
    use rc2k_core::stage_edit::pick::{Ray, pick};
    let top = bounds.most[1] + JUMP_RAY_START;
    let wanted = |f: u32| {
        !editor.session.is_removed(f) && editor.image.faces.get(f as usize).is_some_and(is_drawn)
    };
    let height_at = |x: f64, z: f64| {
        let ray = Ray {
            origin: [x, top, z],
            direction: [0.0, -1.0, 0.0],
        };
        pick(&editor.image, &ray, wanted)
            .first()
            .map(|hit| top - hit.distance)
    };
    if let Some(height) = height_at(xz[0], xz[1]) {
        return Some(height);
    }
    for radius in RINGS {
        let highest = (0..RING_PLACES)
            .filter_map(|k| {
                let turn = std::f64::consts::TAU * k as f64 / RING_PLACES as f64;
                let (sin, cos) = portable::sin_cos(turn);
                height_at(xz[0] + radius * cos, xz[1] + radius * sin)
            })
            .max_by(f64::total_cmp);
        if highest.is_some() {
            return highest;
        }
    }
    height_near(
        // The corners of the faces drawn (a marker's point may lie anywhere).
        editor
            .image
            .faces
            .iter()
            .enumerate()
            .filter(|(n, face)| is_drawn(face) && !editor.session.is_removed(*n as u32))
            .flat_map(|(_, face)| editor.image.corners(face)),
        xz,
        JUMP_REACH,
    )
}
