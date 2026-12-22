//! The map window: the whole stage (or the whole course a program built) seen from above in a
//! window of its own that stays beside the 3D view. The picture is flat colours, drawn once into a
//! texture when the course changes (a short while after the last change, so a drag does not draw
//! it again and again); every frame only draws the texture and what moves over it: the camera's
//! wedge, the selection, the lines and the top reference picture's outline.
//!
//! Mouse: the wheel zooms about the cursor, a drag pans, a click puts the camera over that place
//! (at the height over the ground it had), a double click puts it behind the place looking at it.
//! The open mod mode's places are marked with their names; a click on a mark goes to that place.
//! Shift+M opens and closes the window; whether it is open is kept in `var`.

use super::overview::{Cache, ground_under};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{
    Condition, Context, DrawListMut, ManagedTextureId, MouseButton, OwnedTextureData,
    TextureFormat, TextureRegion, TextureSubresource, Ui, WindowFlags,
};
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::map_window::{
    Canvas, Layer, MapView, TEXTURE_SIDE, frame_camera, height_after_jump, wedge,
};
use rc2k_core::stage_edit::ortho::Side;
use rc2k_core::stage_edit::overview::Bounds;
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The file that keeps whether the window is open, in the game's own path form.
const PREFS_FILE: &[u8] = b"var\\rc2k_editor_map.toml";

/// How long the course must be unchanged before the picture is drawn again.
const QUIET: Duration = Duration::from_millis(350);

const GROUND_FREE: [u8; 4] = [14, 17, 22, 255];
const CHECKPOINT: [u8; 4] = [80, 230, 255, 255];
const CHECKPOINT_RADIUS: f32 = 2.2;

const PICKED: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const CAMERA: [f32; 4] = [1.0, 0.25, 0.2, 1.0];
const WEDGE_FILL: [f32; 4] = [1.0, 0.25, 0.2, 0.28];
const LINE: [f32; 4] = [0.35, 0.85, 1.0, 0.9];
const LINE_CURRENT: [f32; 4] = [1.0, 0.55, 0.15, 1.0];
const PICTURE: [f32; 4] = [0.9, 0.5, 1.0, 0.9];
const FRAME: [f32; 4] = [0.35, 0.4, 0.5, 1.0];
const TEXT: [f32; 4] = [0.8, 0.84, 0.9, 1.0];

/// The camera's wedge: half its angle (radians) and its length in pixels at the font size the
/// layout is made for.
const WEDGE_HALF_ANGLE: f64 = 0.55;
const WEDGE_REACH: f64 = 42.0;
/// How many selected faces are outlined (more is a crowd; the picture has them already).
const MOST_OUTLINED: usize = 1500;
/// How far, in pixels, the mouse may move between the button going down and up for a click, and
/// that it must move for a drag.
const CLICK_SLOP: f32 = 4.0;
/// The longest between the two presses of a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
/// How many units across a double click frames.
const FRAMED_ACROSS: f64 = 160.0;

/// A picture made, waiting for the next frame to be put in the texture.
struct Upload {
    layer: Layer,
    pixels: Vec<u8>,
}

#[derive(Default)]
struct Store {
    texture: Option<ManagedTextureId>,
    pending: Option<Upload>,
    /// The layer of the picture the texture holds.
    shown: Option<Layer>,
    /// Counts the times the texture was lost (the debug UI's context was made again).
    generation: u32,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

/// The picture put into the texture (called between frames).
pub fn feed(context: &mut Context) {
    let Some(upload) = STORE.with_borrow_mut(|store| store.pending.take()) else {
        return;
    };
    let side = TEXTURE_SIDE;
    let texture = match STORE.with_borrow(|store| store.texture) {
        Some(texture) => texture,
        None => {
            let blank = vec![0u8; side as usize * side as usize * 4];
            let made = OwnedTextureData::from_pixels(TextureFormat::RGBA32, side, side, &blank);
            let Ok(made) = made.inspect_err(|e| {
                crate::program_log::log(&format!("editor: the map's texture: {e}"));
            }) else {
                return;
            };
            let id = context.register_texture(made);
            STORE.with_borrow_mut(|store| store.texture = Some(id));
            id
        }
    };
    let Ok(region) = TextureRegion::new(0, 0, upload.layer.width, upload.layer.height) else {
        return;
    };
    let update = TextureSubresource::new(region, upload.layer.width as usize * 4, &upload.pixels);
    match context.try_with_texture_mut(texture, |mut t| t.update_subresource(update)) {
        Ok(()) => STORE.with_borrow_mut(|store| store.shown = Some(upload.layer)),
        Err(e) => crate::program_log::log(&format!("editor: the map's picture not stored: {e}")),
    }
}

/// The texture forgotten: the debug UI's context it was made in is gone. The window draws the
/// picture again.
pub fn forget() {
    STORE.with_borrow_mut(|store| {
        *store = Store {
            generation: store.generation.wrapping_add(1),
            ..Store::default()
        };
    });
}

/// What the course was when the picture was drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Key {
    revision: u32,
    removed: usize,
    generation: u32,
}

/// The map window's state in an editor.
pub struct State {
    pub open: bool,
    view: Option<MapView>,
    /// What the picture (made or about to be) was drawn for, and when that was first seen.
    wanted: Option<(Key, Instant)>,
    built: Option<Key>,
    /// The box round the stage (x, z) the picture was made for, for the view to fit.
    layer: Option<Layer>,
    refit: bool,
    press: Option<[f32; 2]>,
    /// A double click's second press was seen: its release frames the spot.
    double: bool,
    /// When and where the last press was (a second press soon after, in the same place, is a double click).
    last_click: Option<(Instant, [f32; 2])>,
    pub(super) at: super::float::Float,
    /// The top reference picture's file, as resolved for the path it is named by.
    picture: Option<(String, Option<PathBuf>)>,
    /// A refusal or a note told in the window's caption.
    note: String,
    /// Where the map's picture lay on the window in the last frame: corner and size.
    area: Option<([f32; 2], [f32; 2])>,
}

impl State {
    /// The state of a new editor: open as it was left.
    pub fn new() -> Self {
        let open = std::fs::read_to_string(crate::files::host_path(PREFS_FILE))
            .is_ok_and(|text| rc2k_core::stage_edit::map_window::prefs_open(&text));
        Self {
            open,
            view: None,
            wanted: None,
            built: None,
            layer: None,
            refit: false,
            press: None,
            double: false,
            last_click: None,
            at: Default::default(),
            picture: None,
            note: String::new(),
            area: None,
        }
    }

    /// The window opened or closed, and kept so.
    pub fn toggle(&mut self) {
        self.set_open(!self.open);
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        let text = rc2k_core::stage_edit::map_window::prefs_text(open);
        if let Err(e) = crate::files::write_file::write_whole_atomic(
            &crate::files::host_path(PREFS_FILE),
            text.as_bytes(),
        ) {
            crate::program_log::log(&format!(
                "editor: the map window's setting is not kept: {e}"
            ));
        }
    }
}

/// The picture drawn again when the course changed and was left alone for a moment (the first is
/// at once). Run each frame with the race at hand.
pub(super) fn prepare(o: &crate::owners::Owners<'static>, editor: &mut Editor) {
    if !editor.overview_map.open {
        return;
    }
    let key = Key {
        revision: editor.course_revision,
        removed: editor.session.list().removed.len(),
        generation: STORE.with_borrow(|store| store.generation),
    };
    let state = &mut editor.overview_map;
    if state.built == Some(key) {
        state.wanted = None;
        return;
    }
    let now = Instant::now();
    match state.wanted {
        Some((wanted, _)) if wanted == key => {}
        _ => state.wanted = Some((key, now)),
    }
    let waited = state.wanted.map_or(QUIET, |(_, since)| now - since);
    if state.built.is_some() && waited < QUIET {
        return;
    }
    let started = Instant::now();
    let Some(bounds) = Bounds::of(editor.image.points.iter().copied()) else {
        editor.overview_map.built = Some(key);
        editor.overview_map.note = "the stage has no points to show".to_owned();
        return;
    };
    let layer = Layer::fitting(
        [bounds.least[0], bounds.least[2]],
        [bounds.most[0], bounds.most[2]],
        TEXTURE_SIDE,
    );
    let cache = Cache::of(editor, &bounds, &mut |face| {
        super::run::first_surface(o.race, face)
    });
    let canvas = draw(&cache, &layer);
    crate::program_log::log(&format!(
        "editor: the map window's picture drawn in {} ms ({} faces)",
        started.elapsed().as_millis(),
        cache.face_count()
    ));
    STORE.with_borrow_mut(|store| {
        store.pending = Some(Upload {
            layer,
            pixels: canvas.pixels,
        });
    });
    let state = &mut editor.overview_map;
    // A stage of another size is fitted again; the same stage keeps the view.
    if state.layer.is_none_or(|old| old != layer) && state.view.is_none() {
        state.refit = true;
    }
    state.layer = Some(layer);
    state.built = Some(key);
    state.note.clear();
}

/// The picture: the faces from the ground up (what says most last), then the route's marks.
fn draw(cache: &Cache, layer: &Layer) -> Canvas {
    let mut canvas = Canvas::new(layer.width, layer.height, GROUND_FREE);
    let unit = f64::from(UNIT);
    let texel = |p: rc2k_core::stage_edit::image::Point| {
        layer.texel([f64::from(p[0]) / unit, f64::from(p[2]) / unit])
    };
    let mut faces: Vec<_> = cache.faces().iter().collect();
    // The faces that say most go last, and of the same sort the higher one covers the lower.
    faces.sort_by(|a, b| b.rank.cmp(&a.rank).then(a.height.total_cmp(&b.height)));
    for face in faces {
        let colour = face
            .colour
            .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        let corners = &face.corners[..face.count];
        match corners {
            [a, b, c] => canvas.triangle(texel(*a), texel(*b), texel(*c), colour),
            // A quad's corners are in a Z: going round it is 0, 1, 3, 2.
            [a, b, c, d] => canvas.quad([texel(*a), texel(*b), texel(*d), texel(*c)], colour),
            _ => {}
        }
    }
    for marker in cache.markers().iter().filter(|m| m.route) {
        canvas.dot(texel(marker.place), CHECKPOINT_RADIUS, CHECKPOINT);
    }
    canvas
}

/// The window. Called with the editor's other windows.
pub(super) fn window(ui: &Ui, editor: &mut Editor, layout: &super::layout::Frame) {
    let mut open = true;
    let first = 380.0 * layout.scale;
    let (first_at, first_size) =
        layout.first_of("map", [layout.width * 0.2, layout.top()], [first, first]);
    let (at, put) = layout.place(
        &editor.overview_map.at,
        ui,
        first_at,
        Condition::FirstUseEver,
    );
    let (size, grown) = layout.sized(&editor.overview_map.at, first_size, Condition::FirstUseEver);
    let flags = editor.overview_map.at.flags()
        | WindowFlags::NO_SCROLLBAR
        | WindowFlags::NO_SCROLL_WITH_MOUSE;
    let drawn = ui
        .window("Map##edit_map")
        .opened(&mut open)
        .flags(flags)
        .size(size, grown)
        .position(at, put)
        .bg_alpha(1.0)
        .build(|| {
            editor.overview_map.at.track(ui);
            body(ui, editor);
        });
    editor.overview_map.at.collapsed = drawn.is_none();
    if !open {
        editor.overview_map.set_open(false);
    }
}

/// What a frame's mouse did on the map.
enum Action {
    Jump([f64; 2]),
    Frame([f64; 2]),
}

fn body(ui: &Ui, editor: &mut Editor) {
    let line = ui.text_line_height_with_spacing();
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            TEXT,
            "Wheel zooms, drag pans, click moves the camera, double click frames a spot",
        );
    }
    if ui.small_button("Fit") {
        editor.overview_map.refit = true;
    }
    ui.same_line();
    let note = if editor.overview_map.note.is_empty() {
        "Shift+M closes"
    } else {
        editor.overview_map.note.as_str()
    };
    ui.text_colored(TEXT, note);
    let avail = ui.content_region_avail();
    let size = [
        f64::from(avail[0].max(16.0)),
        f64::from((avail[1] - line * 0.2).max(16.0)),
    ];
    let corner = ui.cursor_screen_pos();
    ui.invisible_button("##map_area", [size[0] as f32, size[1] as f32]);
    let hovered = ui.is_item_hovered();
    let shown = STORE.with_borrow(|store| store.texture.zip(store.shown));
    let state = &mut editor.overview_map;
    state.area = Some((corner, [size[0] as f32, size[1] as f32]));
    if state.refit
        && let Some(layer) = state.layer
    {
        state.view = Some(MapView::fitting(&layer, size));
        state.refit = false;
    }
    let Some(mut view) = state.view.or_else(|| {
        let view = MapView::fitting(&state.layer?, size);
        state.view = Some(view);
        Some(view)
    }) else {
        ui.get_window_draw_list().add_text(
            [corner[0] + 8.0, corner[1] + 8.0],
            TEXT,
            "drawing the map...",
        );
        return;
    };
    let action = mouse(ui, state, &mut view, size, hovered);
    state.view = Some(view);
    let origin = [f64::from(corner[0]), f64::from(corner[1])];
    let list = ui.get_window_draw_list();
    let end = [corner[0] + size[0] as f32, corner[1] + size[1] as f32];
    list.with_clip_rect(corner, end, || {
        list.add_rect(corner, end, [0.05, 0.06, 0.08, 1.0])
            .filled(true)
            .build();
        if let Some((texture, layer)) = shown
            && let Some(seen) = view.visible(&layer, size, TEXTURE_SIDE)
        {
            list.add_image(
                texture,
                [corner[0] + seen.from[0], corner[1] + seen.from[1]],
                [corner[0] + seen.to[0], corner[1] + seen.to[1]],
                seen.uv_from,
                seen.uv_to,
                [1.0, 1.0, 1.0, 1.0],
            );
        }
        let screen = |xz: [f64; 2]| {
            let p = view.to_window(xz, size);
            [(origin[0] + p[0]) as f32, (origin[1] + p[1]) as f32]
        };
        overlays(ui, &list, editor, &screen);
    });
    list.add_rect(corner, end, FRAME).build();
    if let Some(action) = action {
        // A click on a mark of the open mode's places goes to that place.
        let (Action::Jump(xz) | Action::Frame(xz)) = action;
        let p = view.to_window(xz, size);
        let at = [(origin[0] + p[0]) as f32, (origin[1] + p[1]) as f32];
        if !super::mode_places::map_click(ui, editor, at) {
            act(editor, action);
        }
    }
}

/// The mouse's part: wheel, drag and click. The action a click makes.
fn mouse(
    ui: &Ui,
    state: &mut State,
    view: &mut MapView,
    size: [f64; 2],
    hovered: bool,
) -> Option<Action> {
    let corner = ui.item_rect_min();
    let local = |p: [f32; 2]| [f64::from(p[0] - corner[0]), f64::from(p[1] - corner[1])];
    if hovered {
        let wheel = f64::from(ui.io().mouse_wheel());
        if wheel != 0.0 {
            view.wheel(wheel, local(ui.mouse_pos()), size);
        }
        if ui.is_mouse_clicked(MouseButton::Left) {
            state.press = Some(ui.mouse_pos());
            let now = Instant::now();
            let at = ui.mouse_pos();
            state.double = state.last_click.is_some_and(|(then, place)| {
                now - then <= DOUBLE_CLICK
                    && (at[0] - place[0]).powi(2) + (at[1] - place[1]).powi(2)
                        <= CLICK_SLOP * CLICK_SLOP
            });
            state.last_click = (!state.double).then_some((now, at));
        }
    }
    if state.press.is_some() && ui.is_mouse_dragging_with_threshold(MouseButton::Left, CLICK_SLOP) {
        let [dx, dy] = ui.io().mouse_delta().map(f64::from);
        view.pan([dx, dy]);
    }
    if ui.is_mouse_released(MouseButton::Left)
        && let Some(down) = state.press.take()
    {
        let up = ui.mouse_pos();
        let moved = (up[0] - down[0]).powi(2) + (up[1] - down[1]).powi(2);
        let double = std::mem::take(&mut state.double);
        if moved <= CLICK_SLOP * CLICK_SLOP {
            let world = view.to_world(local(down), size);
            return Some(if double {
                Action::Frame(world)
            } else {
                Action::Jump(world)
            });
        }
    }
    None
}

/// The camera moved by a click, or framing a spot.
fn act(editor: &mut Editor, action: Action) {
    let Some(bounds) = Bounds::of(editor.image.points.iter().copied()) else {
        return;
    };
    let (Action::Jump(xz) | Action::Frame(xz)) = action;
    let Some(ground) = ground_under(editor, &bounds, xz) else {
        editor.overview_map.note = "no ground of the stage there".to_owned();
        return;
    };
    let camera = editor.camera.place;
    match action {
        Action::Jump(_) => {
            let old = ground_under(editor, &bounds, [camera[0], camera[2]]);
            let height = height_after_jump(ground, old, camera[1]);
            editor.views.leave();
            editor.camera.place = [xz[0], height, xz[1]];
            editor.message = format!(
                "the camera is at {:.1}, {:.1}, {:.1} (from the map)",
                xz[0], height, xz[1]
            );
        }
        Action::Frame(_) => {
            let (place, pitch) = frame_camera(xz, ground, editor.camera.yaw);
            editor.views.leave();
            editor.camera.place = place;
            editor.camera.pitch = pitch;
            let size = editor
                .overview_map
                .area
                .map_or([400.0, 400.0], |(_, s)| s.map(f64::from));
            if let Some(view) = editor.overview_map.view.as_mut() {
                view.frame(xz, FRAMED_ACROSS, size);
            }
            editor.message = format!(
                "the camera frames {:.1}, {:.1} (from the map)",
                xz[0], xz[1]
            );
        }
    }
    editor.overview_map.note.clear();
}

/// What moves over the picture: the lines, the top picture's outline, the selection, the camera.
fn overlays(
    ui: &Ui,
    list: &DrawListMut<'_>,
    editor: &mut Editor,
    screen: &dyn Fn([f64; 2]) -> [f32; 2],
) {
    let unit = f64::from(UNIT);
    // The lines of the Lines tool.
    let current = editor.lines.current;
    for line in editor.session.lines() {
        let points: Vec<[f32; 2]> = line.points.iter().map(|p| screen(p.metres())).collect();
        let (colour, width) = if Some(line.id) == current {
            (LINE_CURRENT, 2.0)
        } else {
            (LINE, 1.5)
        };
        if points.len() >= 2 {
            list.add_polyline(points, colour).thickness(width).build();
        }
    }
    // The top reference picture's outline.
    if let Some(entry) = editor.refs.list.get(Side::Top).filter(|r| r.visible) {
        let file = picture_file(editor, &entry.path.clone());
        if let Some(file) = file
            && let super::reference_images::Look::Ready { width, height, .. } =
                super::reference_images::look(&file)
        {
            let aspect = f64::from(height) / f64::from(width);
            if let Some(entry) = editor.refs.list.get(Side::Top) {
                let corners = entry.world_corners(aspect, 1.0);
                let mut round: Vec<[f32; 2]> =
                    corners.iter().map(|(p, _)| screen([p[0], p[2]])).collect();
                round.push(round[0]);
                list.add_polyline(round, PICTURE).thickness(1.5).build();
            }
        }
    }
    // The selection.
    let outline = |face: u32| {
        let Some(bytes) = editor.image.faces.get(face as usize) else {
            return;
        };
        if bytes[0] >= 0x10 {
            return;
        }
        let corners = editor.shown_corners(bytes);
        let mut at: Vec<[f32; 2]> = corners
            .iter()
            .map(|p| screen([f64::from(p[0]) / unit, f64::from(p[2]) / unit]))
            .collect();
        if at.len() == 4 {
            at.swap(2, 3);
        }
        if at.len() >= 3 {
            at.push(at[0]);
            list.add_polyline(at, PICKED).thickness(1.5).build();
        }
    };
    for &face in editor.selected.iter().take(MOST_OUTLINED) {
        outline(face);
    }
    if let Some(face) = editor.picked_face() {
        outline(face);
    }
    // The camera: its wedge and its place.
    let scale = ui.current_font_size() / 13.0;
    let place = editor.camera.place;
    let apex = screen([place[0], place[2]]).map(f64::from);
    let corners = wedge(
        apex,
        editor.camera.yaw,
        WEDGE_HALF_ANGLE,
        WEDGE_REACH * f64::from(scale),
    );
    let at = corners.map(|c| [c[0] as f32, c[1] as f32]);
    list.add_triangle(at[0], at[1], at[2], WEDGE_FILL)
        .filled(true)
        .build();
    list.add_line(at[0], at[1], CAMERA).thickness(1.5).build();
    list.add_line(at[0], at[2], CAMERA).thickness(1.5).build();
    list.add_circle(at[0], 4.0 * scale, CAMERA)
        .filled(true)
        .build();
    // The open mod mode's places, over the rest.
    super::mode_places::map_marks(ui, list, editor, screen);
}

/// The file of the top reference picture, resolved once for the path it is named by.
fn picture_file(editor: &mut Editor, path: &str) -> Option<PathBuf> {
    let known = editor
        .overview_map
        .picture
        .as_ref()
        .is_some_and(|(p, _)| p == path);
    if !known {
        let file = super::reference_images::resolve(editor, path)
            .inspect_err(|why| {
                crate::program_log::log(&format!(
                    "editor: the overview map's picture {path} is not shown: {why}"
                ));
            })
            .ok();
        editor.overview_map.picture = Some((path.to_owned(), file));
    }
    editor
        .overview_map
        .picture
        .as_ref()
        .and_then(|(_, f)| f.clone())
}

/// The test driver's question (`tools/remote.py editormap`): the window opened or closed, then
/// where it is and what it shows.
#[cfg(feature = "remote")]
pub(super) fn ask(editor: &mut Editor, open: Option<bool>) -> String {
    if let Some(open) = open {
        editor.overview_map.set_open(open);
    }
    let state = &editor.overview_map;
    let area = state.area.map_or_else(
        || "not drawn".to_owned(),
        |(at, size)| format!("{:.0} {:.0} {:.0} {:.0}", at[0], at[1], size[0], size[1]),
    );
    let view = state.view.map_or_else(
        || "none".to_owned(),
        |v| {
            format!(
                "centre {:.1} {:.1} zoom {:.4}",
                v.centre[0], v.centre[1], v.zoom
            )
        },
    );
    let shown = STORE.with_borrow(|store| store.shown.is_some());
    format!(
        "map window: open {}; area {area}; view {view}; picture shown {shown}; note: {}",
        state.open, state.note
    )
}
