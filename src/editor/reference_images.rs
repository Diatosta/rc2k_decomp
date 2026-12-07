//! The reference pictures of the orthographic views (`rc2k_core::stage_edit::references`): the
//! pictures of one editing session, the panel that names them and sets where they lie, their
//! drawing over the 3D scene (under the editor's windows), the files they are read from, and the
//! list's file beside the edits it belongs to.
//!
//! A picture is read between frames (`feed`), as the texture browser's thumbnails are, and kept as a
//! texture of the debug UI and as pixels to lay behind the scene; a picture of more than 4096
//! pixels on a side is shrunk first. A picture is drawn over the scene (under the windows) or, when
//! the player chose that, behind the stage's faces: then it is laid under the frame (`gfx::backdrop`)
//! and seen where no face is.

use super::state::{Editor, Target};
use super::views::Views;
use crate::platform::ffi::imgui::ui::{
    Context, ManagedTextureId, OwnedTextureData, TextureFormat, Ui,
};
use rc2k_core::gfx::big_picture::{self, BigPicture};
use rc2k_core::stage_edit::ortho::Side;
use rc2k_core::stage_edit::reference_picture::{MOST_SIDE, fitted};
use rc2k_core::stage_edit::references::{LEAST_WIDTH, MOST_PATH, Reference, References};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The longest a frame's picture-making takes before the rest is left for the next frames.
const BUDGET: Duration = Duration::from_millis(40);

/// The most bytes of a picture file read (a larger one is refused: it is not a map to trace).
const MOST_FILE: u64 = 192 << 20;

/// The most pixels a side of a JPEG may have (the decoder's own limit is 65535).
const MOST_JPEG_SIDE: usize = 16384;

/// The colour of a problem told in the panel.
const PROBLEM: [f32; 4] = [1.0, 0.45, 0.4, 1.0];

/// What a picture is, for the frame that draws it.
#[derive(Clone, Debug)]
pub enum Look {
    /// Made: the texture, and the picture's size in pixels as it was in its file.
    Ready {
        texture: ManagedTextureId,
        width: u32,
        height: u32,
    },
    /// Asked for, to be made by a coming frame.
    Pending,
    /// The file could not be read or is not a picture the editor takes.
    Failed(String),
}

enum Slot {
    Ready {
        texture: ManagedTextureId,
        width: u32,
        height: u32,
    },
    Failed(String),
}

#[derive(Default)]
struct Store {
    slots: HashMap<PathBuf, Slot>,
    wanted: Vec<PathBuf>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

/// The pictures forgotten: the debug UI's context they were made in is gone (the 3D's renderer was
/// swapped). The next frame that draws one makes it again.
pub fn forget_pages() {
    STORE.with_borrow_mut(|store| {
        store.slots.clear();
        store.wanted.clear();
    });
}

/// The picture at `file`, asking for it to be made when it has not been.
fn look(file: &Path) -> Look {
    STORE.with_borrow_mut(|store| match store.slots.get(file) {
        Some(Slot::Ready {
            texture,
            width,
            height,
        }) => Look::Ready {
            texture: *texture,
            width: *width,
            height: *height,
        },
        Some(Slot::Failed(why)) => Look::Failed(why.clone()),
        None => {
            if !store.wanted.iter().any(|w| w == file) {
                store.wanted.push(file.to_owned());
            }
            Look::Pending
        }
    })
}

/// The picture at `file` made again from the file the next time it is looked at.
fn forget(file: &Path) {
    STORE.with_borrow_mut(|store| {
        store.slots.remove(file);
    });
}

/// A picture file's pixels: a JPEG, a PNG or a PCX.
fn decode(file: &[u8]) -> Result<BigPicture, String> {
    if file.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return decode_jpeg(file);
    }
    big_picture::decode(file).map_err(|_| "not a PNG, JPEG or PCX picture".to_owned())
}

fn decode_jpeg(file: &[u8]) -> Result<BigPicture, String> {
    use zune_jpeg::JpegDecoder;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGB)
        .set_max_width(MOST_JPEG_SIDE)
        .set_max_height(MOST_JPEG_SIDE);
    let mut decoder = JpegDecoder::new_with_options(file, options);
    let bytes = decoder.decode().map_err(|e| format!("the JPEG: {e:?}"))?;
    let info = decoder.info().ok_or("the JPEG has no size")?;
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    if bytes.len() != width * height * 3 {
        return Err("the JPEG is not three colours".to_owned());
    }
    let pixels = bytes
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| 0xFF00_0000 | u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]))
        .collect();
    Ok(BigPicture {
        width: u32::from(info.width),
        height: u32::from(info.height),
        pixels,
    })
}

/// The picture at `file` read, shrunk and made a texture of `context`.
fn make(context: &mut Context, file: &Path) -> Result<Slot, String> {
    let size = std::fs::metadata(file)
        .map_err(|e| format!("{}: {e}", file.display()))?
        .len();
    if size > MOST_FILE {
        return Err(format!("the file is {} MB: too large", size >> 20));
    }
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let picture = decode(&bytes)?;
    if picture.width == 0 || picture.height == 0 {
        return Err("the picture is empty".to_owned());
    }
    let ready = fitted(&picture, MOST_SIDE);
    let texture = OwnedTextureData::from_pixels(
        TextureFormat::RGBA32,
        ready.width,
        ready.height,
        &ready.bytes,
    )
    .map_err(|e| format!("the picture cannot be a texture: {e}"))?;
    Ok(Slot::Ready {
        texture: context.register_texture(texture),
        width: picture.width,
        height: picture.height,
    })
}

/// The pictures asked for, made while the frame's budget lasts (called between frames).
pub fn feed(context: &mut Context) {
    let started = Instant::now();
    while started.elapsed() < BUDGET {
        let Some(file) = STORE
            .with_borrow_mut(|store| (!store.wanted.is_empty()).then(|| store.wanted.remove(0)))
        else {
            return;
        };
        let slot = make(context, &file).unwrap_or_else(|why| {
            crate::program_log::log(&format!(
                "editor: the reference picture {}: {why}",
                file.display()
            ));
            Slot::Failed(why)
        });
        STORE.with_borrow_mut(|store| {
            store.slots.insert(file, slot);
        });
    }
}

/// What the editor holds of its reference pictures.
pub struct State {
    pub list: References,
    /// The list was changed since it was read or saved.
    pub dirty: bool,
    /// The file name typed in the panel, and the side it was typed for.
    path_text: String,
    text_for: Option<Side>,
    /// A problem to tell (the list's file, a path).
    note: String,
}

impl State {
    pub fn new() -> Self {
        Self {
            list: References::default(),
            dirty: false,
            path_text: String::new(),
            text_for: None,
            note: String::new(),
        }
    }
}

/// The path of the list's file under the mod's folder, as the parts of a relative path: beside the
/// edit list of a stage, in the stage's own folder, or in the mod's `editor` folder for the mode's
/// course.
fn file_parts(editor: &Editor) -> Vec<String> {
    let clean = |name: &str| -> String {
        name.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    match (&editor.target, &editor.program) {
        (Target::Program, Some(program)) => vec![
            "editor".to_owned(),
            clean(&program.mode),
            format!("{}.views.toml", clean(&program.target)),
        ],
        (Target::Stage(stage), _) => vec![
            "stages".to_owned(),
            clean(&stage.name),
            "views.toml".to_owned(),
        ],
        _ => {
            let edits = rc2k_core::stage_edit::edits::file_name(editor.stage);
            let named = edits.replace(".edit.toml", ".views.toml");
            named.split('/').map(str::to_owned).collect()
        }
    }
}

fn file_of(editor: &Editor) -> Result<PathBuf, String> {
    let mut path = super::save::mods_root()?.join(&editor.mod_id);
    path.extend(file_parts(editor));
    Ok(path)
}

/// The list read from its file, when the mod's folder has one (the editor was opened).
pub(super) fn load(editor: &mut Editor) {
    editor.refs = State::new();
    let Ok(file) = file_of(editor) else {
        return;
    };
    match std::fs::read_to_string(&file) {
        Ok(text) => match References::parse(&text) {
            Ok(list) => editor.refs.list = list,
            Err(why) => {
                editor.refs.note = format!("{}: {}", file.display(), why.0);
                crate::program_log::log(&format!("editor: {}", editor.refs.note));
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            editor.refs.note = format!("{}: {e}", file.display());
            crate::program_log::log(&format!("editor: {}", editor.refs.note));
        }
    }
}

/// The list written beside the edits, when it changed: the line to add to the save's message.
pub(super) fn save(editor: &mut Editor) -> Option<String> {
    if !editor.refs.dirty {
        return None;
    }
    let result = save_file(editor);
    match &result {
        Ok(()) => editor.refs.dirty = false,
        Err(why) => editor.refs.note = why.clone(),
    }
    Some(match result {
        Ok(()) => "reference pictures saved".to_owned(),
        Err(why) => format!("reference pictures not saved: {why}"),
    })
}

fn save_file(editor: &Editor) -> Result<(), String> {
    let opened = super::save::open_mod(&editor.mod_id)?;
    let mut file = opened.folder;
    file.extend(file_parts(editor));
    if editor.refs.list.is_empty() {
        // Nothing to keep: an old file is taken away.
        return match std::fs::remove_file(&file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        };
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    std::fs::write(&file, editor.refs.list.to_text())
        .map_err(|e| format!("{}: {e}", file.display()))?;
    super::save::set_wrote();
    Ok(())
}

/// A picture's file as the list keeps it: relative to the mod's folder when it lies inside it.
fn kept_path(editor: &Editor, typed: &str) -> String {
    let typed = typed.trim();
    let inside = super::save::mods_root()
        .ok()
        .map(|root| root.join(&editor.mod_id))
        .and_then(|folder| {
            Path::new(typed)
                .strip_prefix(&folder)
                .ok()
                .map(Path::to_owned)
        });
    match inside {
        Some(relative) => relative.to_string_lossy().replace('\\', "/"),
        None => typed.to_owned(),
    }
}

/// The file a list's path names: as it is given, else inside the mod's folder.
fn resolve(editor: &Editor, path: &str) -> Result<PathBuf, String> {
    let as_given = PathBuf::from(path);
    let in_mod = super::save::mods_root()
        .ok()
        .map(|root| root.join(&editor.mod_id).join(path));
    [Some(as_given), in_mod]
        .into_iter()
        .flatten()
        .find(|p| p.is_file())
        .ok_or_else(|| format!("{path} is not a file (tried as given and inside the mod's folder)"))
}

/// The plane coordinates of what the orthographic view looks at, for a side, and how far along the
/// view's axis it is (where the picture's plane is put).
fn plane_of(views: &Views, side: Side) -> ([f64; 2], f64) {
    let Some(ortho) = views.ortho else {
        return ([0.0; 2], 0.0);
    };
    let (right, up) = side.plane();
    let normal = Reference::new(side, [0.0; 2]).normal();
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    (
        [dot(ortho.target, right), dot(ortho.target, up)],
        dot(ortho.target, normal),
    )
}

/// The panel's section: the picture of the side the view is on.
pub(super) fn section(ui: &Ui, editor: &mut Editor) {
    let Some(side) = editor.views.side(&editor.camera) else {
        ui.separator();
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(
            "Reference pictures: an orthographic view along an axis (keypad 1, 3, 7; Ctrl for the opposite side) shows the picture of its side.",
        );
        return;
    };
    ui.separator();
    ui.text(format!("Reference picture: {}", side.name()));
    if editor.refs.text_for != Some(side) {
        editor.refs.text_for = Some(side);
        editor.refs.path_text = editor
            .refs
            .list
            .get(side)
            .map(|r| r.path.clone())
            .unwrap_or_default();
    }
    let width = ui.content_region_avail()[0];
    ui.set_next_item_width(width);
    ui.input_text("##refpath", &mut editor.refs.path_text)
        .hint("picture file (PNG, JPEG or PCX)")
        .build();
    if ui.button("Load") {
        load_picture(editor, side);
    }
    let has = editor.refs.list.get(side).is_some();
    ui.same_line();
    {
        let _off = ui.begin_disabled_with_cond(!has);
        if ui.button("Read again")
            && let Some(file) = editor
                .refs
                .list
                .get(side)
                .and_then(|r| resolve(editor, &r.path).ok())
        {
            forget(&file);
        }
        ui.same_line();
        if ui.button("Remove") {
            editor.refs.list.remove(side);
            editor.refs.dirty = true;
            editor.refs.path_text.clear();
        }
    }
    if !editor.refs.note.is_empty() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(PROBLEM, &editor.refs.note);
    }
    let (here, here_depth) = plane_of(&editor.views, side);
    let Some(entry) = editor.refs.list.get(side).cloned() else {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(
            "Name a file and press Load: the picture is laid on this view's plane, at the middle of the view, and stays where it is in the course.",
        );
        return;
    };
    match resolve(editor, &entry.path).map(|f| look(&f)) {
        Ok(Look::Ready { width, height, .. }) => {
            ui.text_disabled(format!("{width} x {height} pixels"));
        }
        Ok(Look::Pending) => ui.text_disabled("reading the picture..."),
        Ok(Look::Failed(why)) => {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text_colored(PROBLEM, why);
        }
        Err(why) => {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text_colored(PROBLEM, why);
        }
    }
    let mut changed = entry.clone();
    ui.checkbox("Shown", &mut changed.visible);
    if ui.radio_button_bool("In front of the scene", !changed.behind) {
        changed.behind = false;
    }
    if ui.is_item_hovered() {
        ui.tooltip_text("Drawn over the scene, under the windows.");
    }
    if ui.radio_button_bool("Behind the faces", changed.behind) {
        changed.behind = true;
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "Drawn only where no face of the stage is; with the wireframe (Z) on it is seen over everything, with the edges over it.",
        );
    }
    ui.checkbox("Also in perspective", &mut changed.perspective);
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "Also shown in perspective views, laid on its plane in the world (the plane is where \"Plane at\" puts it along the view's axis).",
        );
    }
    ui.set_next_item_width(width * 0.5);
    let mut opacity = changed.opacity as f32;
    if let Ok(slider) = ui
        .slider_config("Opacity", 0.0f32, 1.0f32)
        .try_display_format("%.2f")
    {
        slider.build(&mut opacity);
    }
    changed.opacity = f64::from(opacity);
    ui.set_next_item_width(width * 0.5);
    ui.input_double("Width (m)", &mut changed.width);
    ui.set_next_item_width(width * 0.5);
    ui.input_double("Turned (degrees)", &mut changed.rotation);
    ui.set_next_item_width(width * 0.5);
    ui.input_double("Middle: right (m)", &mut changed.centre[0]);
    ui.set_next_item_width(width * 0.5);
    ui.input_double("Middle: up (m)", &mut changed.centre[1]);
    ui.set_next_item_width(width * 0.5);
    ui.input_double("Plane at (m)", &mut changed.depth);
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "How far along the view's axis the picture's plane is: the height of a top view's, the distance of a front view's. Only a perspective view shows it.",
        );
    }
    if ui.button("Middle at the view's") {
        changed.centre = here;
        changed.depth = here_depth;
    }
    changed.held();
    if changed != entry {
        if let Some(slot) = editor.refs.list.get_mut(side) {
            *slot = changed;
        }
        editor.refs.dirty = true;
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(format!(
        "Saved with the edits (Ctrl+S). Least width {LEAST_WIDTH} m."
    ));
}

/// The picture named in the panel laid on the side: a new one at the middle of the view.
fn load_picture(editor: &mut Editor, side: Side) {
    editor.refs.note.clear();
    let typed = editor.refs.path_text.clone();
    if typed.trim().is_empty() {
        editor.refs.note = "name a picture file".to_owned();
        return;
    }
    if typed.len() > MOST_PATH {
        editor.refs.note = "the path is too long".to_owned();
        return;
    }
    let path = kept_path(editor, &typed);
    let file = match resolve(editor, &path) {
        Ok(file) => file,
        Err(why) => {
            editor.refs.note = why;
            return;
        }
    };
    forget(&file);
    let (here, depth) = plane_of(&editor.views, side);
    let entry = editor.refs.list.entry(side, here);
    entry.path = path.clone();
    entry.depth = depth;
    editor.refs.path_text = path;
    editor.refs.dirty = true;
}

/// The cells a picture in perspective is cut into on a side, so that each is drawn as the flat
/// quad it nearly is.
const CELLS: usize = 24;

/// Which picture the view shows and how: the side's own picture in an orthographic view of that
/// side; in a perspective view every picture that asks for it (the last of them wins when more
/// than one is drawn behind the scene: one backdrop only).
fn shown(editor: &Editor) -> Vec<&Reference> {
    if let Some(side) = editor.views.side(&editor.camera) {
        return editor
            .refs
            .list
            .get(side)
            .into_iter()
            .filter(|r| r.visible && !r.path.is_empty())
            .collect();
    }
    if editor.views.is_ortho() {
        return Vec::new();
    }
    editor
        .refs
        .list
        .items
        .iter()
        .filter(|r| r.visible && r.perspective && !r.path.is_empty())
        .collect()
}

/// The picture (made) of a reference: its texture and its size in pixels.
fn made(editor: &Editor, entry: &Reference) -> Option<(ManagedTextureId, u32, u32)> {
    let file = resolve(editor, &entry.path).ok()?;
    match look(&file) {
        Look::Ready {
            texture,
            width,
            height,
        } => Some((texture, width, height)),
        _ => None,
    }
}

/// How wide a cell of the coverage grid is, in the window's pixels.
const COVER_CELL: f32 = 8.0;

/// Which cells of the window have a face of the stage drawn on them: a picture behind the faces is
/// seen only in the others.
struct Cover {
    columns: usize,
    rows: usize,
    cells: Vec<bool>,
}

impl Cover {
    fn new(ui: &Ui, screen: &super::panel::Screen, editor: &Editor) -> Self {
        let [w, h] = ui.io().display_size();
        let (columns, rows) = (
            (w / COVER_CELL).ceil() as usize + 1,
            (h / COVER_CELL).ceil() as usize + 1,
        );
        let mut cover = Self {
            columns,
            rows,
            cells: vec![false; columns * rows],
        };
        for (n, bytes) in editor.image.faces.iter().enumerate().take(MOST_COVER) {
            let n = n as u32;
            if !rc2k_core::stage_edit::image::is_drawn(bytes)
                || editor.session.is_removed(n)
                || editor.view_hidden.contains(&n)
            {
                continue;
            }
            let mut corners: Vec<[f64; 3]> = editor
                .shown_corners(bytes)
                .iter()
                .map(|p| p.map(f64::from))
                .collect();
            // A quad's corners run 0, 1, 3, 2 round its edge.
            if corners.len() == 4 {
                corners.swap(2, 3);
            }
            let polygon: Vec<[f32; 2]> = screen
                .projection
                .project_polygon_units(&corners)
                .iter()
                .map(|p| [p[0] as f32 * screen.scale[0], p[1] as f32 * screen.scale[1]])
                .collect();
            cover.fill(&polygon);
        }
        cover
    }

    /// The cells whose middle is inside the convex `polygon` covered.
    fn fill(&mut self, polygon: &[[f32; 2]]) {
        if polygon.len() < 3 {
            return;
        }
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in polygon {
            for k in 0..2 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        let range = |lo: f32, hi: f32, count: usize| {
            let first = ((lo / COVER_CELL).floor().max(0.0)) as usize;
            let last = ((hi / COVER_CELL).ceil().max(0.0) as usize).min(count);
            first..last
        };
        for row in range(low[1], high[1], self.rows) {
            for column in range(low[0], high[0], self.columns) {
                let middle = [
                    (column as f32 + 0.5) * COVER_CELL,
                    (row as f32 + 0.5) * COVER_CELL,
                ];
                if inside(polygon, middle) {
                    self.cells[row * self.columns + column] = true;
                }
            }
        }
    }

    fn covered(&self, at: [f32; 2]) -> bool {
        let (column, row) = (
            (at[0] / COVER_CELL).max(0.0) as usize,
            (at[1] / COVER_CELL).max(0.0) as usize,
        );
        column < self.columns && row < self.rows && self.cells[row * self.columns + column]
    }
}

/// The most faces whose cover is worked out in a frame.
const MOST_COVER: usize = 120_000;

/// Whether `p` is inside the convex polygon (either winding).
fn inside(polygon: &[[f32; 2]], p: [f32; 2]) -> bool {
    let (mut positive, mut negative) = (false, false);
    for k in 0..polygon.len() {
        let (a, b) = (polygon[k], polygon[(k + 1) % polygon.len()]);
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        positive |= cross > 0.0;
        negative |= cross < 0.0;
        if positive && negative {
            return false;
        }
    }
    true
}

/// The pictures drawn over the scene (under the windows): in an orthographic view of the side its
/// corners are where the view puts them, so it moves and zooms with the view; in a perspective
/// view it is laid on its plane in the world. A picture set behind the faces is drawn only where no
/// face of the stage is (as a modeller's background image is seen), or over everything, at its
/// opacity, while the wireframe is on (the faces are then seen through it).
pub(super) fn draw(ui: &Ui, screen: &super::panel::Screen, editor: &Editor) {
    let pictures = shown(editor);
    let cover = (!editor.wireframe && pictures.iter().any(|r| r.behind))
        .then(|| Cover::new(ui, screen, editor));
    for entry in pictures {
        let Some((texture, width, height)) = made(editor, entry) else {
            continue;
        };
        let aspect = f64::from(height) / f64::from(width);
        let alpha = entry.opacity.clamp(0.0, 1.0) as f32;
        let tint = [1.0, 1.0, 1.0, alpha];
        let list = ui.get_background_draw_list();
        let hidden = |at: [f32; 2]| entry.behind && cover.as_ref().is_some_and(|c| c.covered(at));
        if let Some(ortho) = editor.views.ortho {
            let (_, _, middle) = screen.projection.parts();
            let corners =
                entry.screen_corners(ortho.target, ortho.scale, middle.map(f64::from), aspect);
            let at = corners.map(|[x, y]| [x as f32 * screen.scale[0], y as f32 * screen.scale[1]]);
            if cover.is_none() {
                list.add_image_quad(
                    texture,
                    at[0],
                    at[1],
                    at[2],
                    at[3],
                    [0.0, 0.0],
                    [1.0, 0.0],
                    [1.0, 1.0],
                    [0.0, 1.0],
                    tint,
                );
                continue;
            }
            // Cells of the window, each its own piece of the picture, left out where a face is.
            let (across, down) = (
                [at[1][0] - at[0][0], at[1][1] - at[0][1]],
                [at[3][0] - at[0][0], at[3][1] - at[0][1]],
            );
            let det = across[0] * down[1] - across[1] * down[0];
            if det.abs() < 1e-6 {
                continue;
            }
            let uv = |p: [f32; 2]| {
                let d = [p[0] - at[0][0], p[1] - at[0][1]];
                [
                    (d[0] * down[1] - d[1] * down[0]) / det,
                    (across[0] * d[1] - across[1] * d[0]) / det,
                ]
            };
            let [w, h] = ui.io().display_size();
            let (low, high) = (
                at.iter()
                    .fold([f32::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]),
                at.iter()
                    .fold([f32::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]),
            );
            let rows = ((low[1].max(0.0) / COVER_CELL) as usize)
                ..((high[1].min(h) / COVER_CELL).ceil() as usize);
            for row in rows {
                let (top, bottom) = (row as f32 * COVER_CELL, (row + 1) as f32 * COVER_CELL);
                let mut run: Option<usize> = None;
                let columns = ((low[0].max(0.0) / COVER_CELL) as usize)
                    ..=((high[0].min(w) / COVER_CELL).ceil() as usize);
                for column in columns {
                    let middle = [(column as f32 + 0.5) * COVER_CELL, (top + bottom) / 2.0];
                    let [s, t] = uv(middle);
                    let shown =
                        (0.0..1.0).contains(&s) && (0.0..1.0).contains(&t) && !hidden(middle);
                    match (shown, run) {
                        (true, None) => run = Some(column),
                        (false, Some(first)) => {
                            run = None;
                            let (left, right) =
                                (first as f32 * COVER_CELL, column as f32 * COVER_CELL);
                            list.add_image_quad(
                                texture,
                                [left, top],
                                [right, top],
                                [right, bottom],
                                [left, bottom],
                                uv([left, top]),
                                uv([right, top]),
                                uv([right, bottom]),
                                uv([left, bottom]),
                                tint,
                            );
                        }
                        _ => {}
                    }
                }
            }
            continue;
        }
        // In perspective: a grid of cells, each a flat quad between the places the plane's corners
        // of the cell have on the window (a cell with a corner behind the eye is left out).
        let unit = f64::from(rc2k_core::stage_edit::image::UNIT);
        let grid: Vec<Option<[f32; 2]>> = (0..=CELLS)
            .flat_map(|j| (0..=CELLS).map(move |i| (i, j)))
            .map(|(i, j)| {
                let on =
                    entry.plane_place([i as f64 / CELLS as f64, j as f64 / CELLS as f64], aspect);
                let world = entry.world_point(on).map(|m| m * unit);
                let at = screen.projection.project_units(world)?;
                Some([
                    at[0] as f32 * screen.scale[0],
                    at[1] as f32 * screen.scale[1],
                ])
            })
            .collect();
        let share = |k: usize| k as f32 / CELLS as f32;
        for j in 0..CELLS {
            for i in 0..CELLS {
                let corner = |di: usize, dj: usize| grid[(j + dj) * (CELLS + 1) + i + di];
                let (Some(a), Some(b), Some(c), Some(d)) =
                    (corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1))
                else {
                    continue;
                };
                let middle = [
                    (a[0] + b[0] + c[0] + d[0]) / 4.0,
                    (a[1] + b[1] + c[1] + d[1]) / 4.0,
                ];
                if hidden(middle) {
                    continue;
                }
                list.add_image_quad(
                    texture,
                    a,
                    b,
                    c,
                    d,
                    [share(i), share(j)],
                    [share(i + 1), share(j)],
                    [share(i + 1), share(j + 1)],
                    [share(i), share(j + 1)],
                    tint,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An 8 x 8 baseline JPEG: the left half blue, the right half red.
    const TWO_COLOURS: [u8; 663] = [
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00,
        0x01, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0x03, 0x02, 0x02, 0x03, 0x02,
        0x02, 0x03, 0x03, 0x03, 0x03, 0x04, 0x03, 0x03, 0x04, 0x05, 0x08, 0x05, 0x05, 0x04, 0x04,
        0x05, 0x0A, 0x07, 0x07, 0x06, 0x08, 0x0C, 0x0A, 0x0C, 0x0C, 0x0B, 0x0A, 0x0B, 0x0B, 0x0D,
        0x0E, 0x12, 0x10, 0x0D, 0x0E, 0x11, 0x0E, 0x0B, 0x0B, 0x10, 0x16, 0x10, 0x11, 0x13, 0x14,
        0x15, 0x15, 0x15, 0x0C, 0x0F, 0x17, 0x18, 0x16, 0x14, 0x18, 0x12, 0x14, 0x15, 0x14, 0xFF,
        0xDB, 0x00, 0x43, 0x01, 0x03, 0x04, 0x04, 0x05, 0x04, 0x05, 0x09, 0x05, 0x05, 0x09, 0x14,
        0x0D, 0x0B, 0x0D, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14,
        0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14,
        0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14,
        0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x08,
        0x00, 0x08, 0x03, 0x01, 0x11, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01, 0xFF, 0xC4, 0x00,
        0x1F, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B,
        0xFF, 0xC4, 0x00, 0xB5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05,
        0x04, 0x04, 0x00, 0x00, 0x01, 0x7D, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21,
        0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xA1, 0x08,
        0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A,
        0x16, 0x17, 0x18, 0x19, 0x1A, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37,
        0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56,
        0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75,
        0x76, 0x77, 0x78, 0x79, 0x7A, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93,
        0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9,
        0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6,
        0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2,
        0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7,
        0xF8, 0xF9, 0xFA, 0xFF, 0xC4, 0x00, 0x1F, 0x01, 0x00, 0x03, 0x01, 0x01, 0x01, 0x01, 0x01,
        0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05,
        0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0xFF, 0xC4, 0x00, 0xB5, 0x11, 0x00, 0x02, 0x01, 0x02,
        0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00, 0x01, 0x02,
        0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22,
        0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09, 0x23, 0x33, 0x52, 0xF0, 0x15,
        0x62, 0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25, 0xF1, 0x17, 0x18, 0x19, 0x1A, 0x26,
        0x27, 0x28, 0x29, 0x2A, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47,
        0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66,
        0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x82, 0x83, 0x84,
        0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A,
        0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7,
        0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4,
        0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA,
        0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA, 0xFF, 0xDA, 0x00, 0x0C, 0x03, 0x01,
        0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00, 0xF9, 0x8F, 0xC0, 0x1F, 0xF2, 0xFF, 0x00,
        0xFF, 0x00, 0x6C, 0xFF, 0x00, 0xF6, 0x6A, 0xFD, 0x53, 0xC7, 0x3F, 0xF9, 0x96, 0xFF, 0x00,
        0xDC, 0x5F, 0xFD, 0xC4, 0x7E, 0xD7, 0xE0, 0xDF, 0xFC, 0xCC, 0x3F, 0xEE, 0x17, 0xFE, 0xE4,
        0x3F, 0xFF, 0xD9,
    ];

    #[test]
    fn a_jpeg_is_read_into_its_pixels() {
        let picture = decode(&TWO_COLOURS).expect("a JPEG");
        assert_eq!((picture.width, picture.height), (8, 8));
        let (blue, red) = (picture.pixels[1], picture.pixels[6]);
        assert_eq!(blue >> 24, 0xFF);
        // Near the colours it was made of (a JPEG is not exact).
        let near = |p: u32, rgb: [u32; 3]| {
            [(p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF]
                .iter()
                .zip(rgb)
                .all(|(&a, b)| a.abs_diff(b) < 24)
        };
        assert!(near(blue, [30, 30, 220]), "{blue:#x}");
        assert!(near(red, [220, 30, 30]), "{red:#x}");
    }

    #[test]
    fn a_file_that_is_no_picture_is_refused() {
        assert!(decode(b"not a picture").is_err());
        assert!(decode(&TWO_COLOURS[..40]).is_err());
    }
}
