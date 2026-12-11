//! The reference pictures of the orthographic views (`rc2k_core::stage_edit::references`): the
//! pictures of one editing session, the panel that names them and sets where they lie, their
//! drawing over the 3D scene (under the editor's windows), the copies they are read from, and the
//! list that says what lies where. Both are kept on the player's machine under `var` (one folder
//! for each place the editor works on), never in a mod, where they could be shared by accident.
//!
//! A picture is read between frames (`feed`), as the texture browser's thumbnails are, and kept as a
//! texture of the debug UI and as a level the 3D scene draws from; a picture of more than 4096
//! pixels on a side is shrunk first. A picture is drawn over the scene (under the windows) or, when
//! the player chose that, in the 3D scene itself (`reference_scene`): behind the stage's faces, or on
//! its plane among them.

use super::state::{Editor, Target};
use super::value_field::{Field, Format, Scale};
use super::views::Views;
use crate::platform::ffi::imgui::ui::{
    Context, ManagedTextureId, OwnedTextureData, TextureFormat, Ui,
};
use crate::render::TextureId;
use rc2k_core::gfx::big_picture::{self, BigPicture};
use rc2k_core::stage_edit::ortho::Side;
use rc2k_core::stage_edit::reference_picture::{MOST_SIDE, fitted};
use rc2k_core::stage_edit::reference_store::{LIST_FILE, Slot as Place, is_copy_name};
use rc2k_core::stage_edit::references::{LEAST_WIDTH, MOST_PATH, Reference, References};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The longest a frame's picture-making takes before the rest is left for the next frames.
const BUDGET: Duration = Duration::from_millis(40);

/// The most pixels a side of a JPEG may have (the decoder's own limit is 65535).
const MOST_JPEG_SIDE: usize = 16384;

/// The colour of a problem told in the panel.
const PROBLEM: [f32; 4] = [1.0, 0.45, 0.4, 1.0];

/// A picture as the 3D scene draws it: a level of the drawing's textures.
#[derive(Clone, Copy, Debug)]
pub struct Level {
    pub id: TextureId,
    /// Its size in pixels (shrunk when the file's was more than a graphics card is trusted with).
    pub width: u32,
    pub height: u32,
    /// Its size as it was in its file, whose proportions the picture keeps.
    pub file_width: u32,
    pub file_height: u32,
}

/// What a picture is, for the frame that draws it.
#[derive(Clone, Debug)]
pub enum Look {
    /// Made: the texture, and the picture's size in pixels as it was in its file.
    Ready {
        texture: ManagedTextureId,
        width: u32,
        height: u32,
        level: Level,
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
        level: Level,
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
        for (_, slot) in store.slots.drain() {
            let_go(&slot);
        }
        store.wanted.clear();
    });
}

/// A slot's level given back to the drawing.
fn let_go(slot: &Slot) {
    if let Slot::Ready { level, .. } = slot {
        super::reference_scene::forgotten(*level);
        crate::draw_calls::texture_store::levels::release_picture_level(level.id);
    }
}

/// The picture at `file`, asking for it to be made when it has not been.
pub(super) fn look(file: &Path) -> Look {
    STORE.with_borrow_mut(|store| match store.slots.get(file) {
        Some(Slot::Ready {
            texture,
            width,
            height,
            level,
        }) => Look::Ready {
            texture: *texture,
            width: *width,
            height: *height,
            level: *level,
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
        if let Some(slot) = store.slots.remove(file) {
            let_go(&slot);
        }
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
    if size > super::reference_move::MOST_FILE {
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
    let texture = context.register_texture(texture);
    let level = Level {
        id: crate::draw_calls::texture_store::levels::make_picture_level(ready.width, ready.bytes),
        width: ready.width,
        height: ready.height,
        file_width: picture.width,
        file_height: picture.height,
    };
    Ok(Slot::Ready {
        texture,
        width: picture.width,
        height: picture.height,
        level,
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
    /// The file name typed in the panel for each side (`Side::ALL`'s order), filled from the list
    /// once it is read.
    path_text: [String; 6],
    synced: bool,
    /// The side whose section is open because the view is on it (so that it opens once, as the
    /// view arrives).
    opened_for: Option<Side>,
    /// A problem to tell (the list's file, a path), and the side's section it is told in.
    note: String,
    note_side: Option<Side>,
}

impl State {
    pub fn new() -> Self {
        Self {
            list: References::default(),
            dirty: false,
            path_text: Default::default(),
            synced: false,
            opened_for: None,
            note: String::new(),
            note_side: None,
        }
    }
}

/// The place the editor's reference pictures belong to: the stage of the mod, the game's stage
/// edited by a list of edits, or the course a mode's program builds.
fn slot_of(editor: &Editor) -> Place {
    match (&editor.target, &editor.program) {
        (Target::Program, Some(program)) => Place::Course {
            mode: program.mode.clone(),
            target: program.target.clone(),
        },
        (Target::Stage(stage), _) => Place::Stage(stage.name.clone()),
        _ => Place::Level(editor.stage),
    }
}

/// The folder of this place's list and pictures, on this machine under `var` (never in a mod).
fn folder_of(editor: &Editor) -> PathBuf {
    super::reference_move::folder_for(&editor.mod_id, &slot_of(editor))
}

/// Where an older version kept this place's list: inside the mod's folder.
fn old_file_of(editor: &Editor) -> Result<PathBuf, String> {
    let mut path = super::save::mods_root()?.join(&editor.mod_id);
    path.extend(slot_of(editor).old_file());
    Ok(path)
}

/// A new stage not made yet has no reference pictures: the base stage's are not its own.
pub(super) fn start_blank(editor: &mut Editor) {
    editor.refs = State::new();
}

/// The list read from this place's folder. A list an older version kept in the mod is moved here
/// first (`move_out_of_the_mod`); what it did is told in the editor's message.
pub(super) fn load(editor: &mut Editor) {
    editor.refs = State::new();
    let moved = old_file_of(editor).ok().and_then(|old| {
        let mod_folder = super::save::mods_root().ok()?.join(&editor.mod_id);
        super::reference_move::move_old_list(&old, &folder_of(editor), &mod_folder)
    });
    if let Some(told) = moved {
        crate::program_log::log(&format!("editor: {told}"));
        editor.message = if editor.message.is_empty() {
            told
        } else {
            format!("{}; {told}", editor.message)
        };
        editor.keep_message = true;
    }
    let file = folder_of(editor).join(LIST_FILE);
    match super::save::read_text_limited(
        &file,
        rc2k_core::stage_edit::references::MOST_BYTES as u64,
    ) {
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

/// The list written to this place's folder, when it changed: the line to add to the save's message.
pub(super) fn save(editor: &mut Editor) -> Option<String> {
    if !editor.refs.dirty {
        return None;
    }
    let result = save_file(editor);
    match &result {
        Ok(()) => editor.refs.dirty = false,
        Err(why) => {
            editor.refs.note = why.clone();
            editor.refs.note_side = None;
        }
    }
    Some(match result {
        Ok(()) => "reference pictures saved on this machine (not in the mod)".to_owned(),
        Err(why) => format!("reference pictures not saved: {why}"),
    })
}

fn save_file(editor: &Editor) -> Result<(), String> {
    let folder = folder_of(editor);
    let file = folder.join(LIST_FILE);
    if editor.refs.list.is_empty() {
        // Nothing to keep: an old file is taken away.
        return match std::fs::remove_file(&file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        };
    }
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let text = editor.refs.list.to_text().map_err(|e| e.0)?;
    crate::files::write_file::write_whole_atomic(&file, text.as_bytes())
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// The copy a list's path names in this place's folder: the list holds plain names only.
pub(super) fn resolve(editor: &Editor, path: &str) -> Result<PathBuf, String> {
    if !is_copy_name(path) {
        return Err(format!("{path} is not a picture copy's name"));
    }
    let file = folder_of(editor).join(path);
    if file.is_file() {
        Ok(file)
    } else {
        Err(format!(
            "not copied: {path} - choose the picture again (Choose...) to copy it"
        ))
    }
}

/// The copy `name` taken away when no side of the list uses it any more (nor another list kept in
/// the folder), so that pictures the player is done with do not pile up.
fn drop_unused(editor: &Editor, name: &str) {
    if !is_copy_name(name)
        || Side::ALL
            .iter()
            .any(|&s| editor.refs.list.get(s).is_some_and(|r| r.path == name))
    {
        return;
    }
    let folder = folder_of(editor);
    let other_list_uses = std::fs::read_dir(&folder).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let file = entry.file_name();
            let file = file.to_string_lossy();
            file.ends_with(".toml")
                && file != LIST_FILE
                && std::fs::read_to_string(entry.path()).is_ok_and(|t| t.contains(name))
        })
    });
    if other_list_uses {
        return;
    }
    let file = folder.join(name);
    forget(&file);
    let _ = std::fs::remove_file(file);
}

/// The plane coordinates of what the orthographic view looks at, for a side, and how far along the
/// view's axis it is (where the picture's plane is put).
pub(super) fn plane_of(views: &Views, side: Side) -> ([f64; 2], f64) {
    let Some(ortho) = views.ortho else {
        return ([0.0; 2], 0.0);
    };
    plane_at(ortho.target, side)
}

/// The plane coordinates of a point for a side, and how far along the side's axis it is.
fn plane_at(point: [f64; 3], side: Side) -> ([f64; 2], f64) {
    let (right, up) = side.plane();
    let normal = Reference::new(side, [0.0; 2]).normal();
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    ([dot(point, right), dot(point, up)], dot(point, normal))
}

/// How far a drag of one pixel changes a length (metres) and a turn (degrees).
const LENGTH_SPEED: f32 = 0.05;
const TURN_SPEED: f32 = 0.5;

/// A figure of a picture: one drag box with its unit that also takes a typed value, named beside it.
/// True when changed.
fn figure(ui: &Ui, name: &str, value: &mut f64, how: Figure, wide: f32, tip: &str) -> bool {
    ui.set_next_item_width(wide * 0.6);
    let (speed, format) = match how {
        Figure::Length => (LENGTH_SPEED, Format::metres(2)),
        Figure::Turn => (TURN_SPEED, Format::degrees(1)),
    };
    Field::new(name, Scale::Drag { speed }, format)
        .tip(tip)
        .live(ui, value)
}

/// What a figure measures.
#[derive(Clone, Copy)]
enum Figure {
    Length,
    Turn,
}

/// The panel's section: the pictures of every side, each editable from any view, the view's own
/// side first and open.
pub(super) fn section(ui: &Ui, editor: &mut Editor) {
    use crate::platform::ffi::imgui::ui::{Condition, TreeNodeFlags};
    let own = editor.views.side(&editor.camera);
    if !editor.refs.synced {
        editor.refs.synced = true;
        for side in Side::ALL {
            editor.refs.path_text[side_index(side)] = editor
                .refs
                .list
                .get(side)
                .map(|r| r.path.clone())
                .unwrap_or_default();
        }
    }
    if own.is_none() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "Every side's picture is set here, from any view.",
            "Every side's picture is set here, from any view. A view along an axis (keypad 1, 3, 7; Ctrl: opposite side) shows its side's picture.",
        );
    }
    if editor.refs.note_side.is_none() && !editor.refs.note.is_empty() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(PROBLEM, &editor.refs.note);
    }
    let mut order: Vec<Side> = Side::ALL.to_vec();
    if let Some(own) = own {
        order.retain(|&s| s != own);
        order.insert(0, own);
    }
    let opened_for = editor.refs.opened_for;
    for side in order {
        let _id = ui.push_id(side.key());
        let held = editor.refs.list.get(side).is_some();
        let label = if held {
            format!("{} (picture)###head", side.name())
        } else {
            format!("{}###head", side.name())
        };
        if own == Some(side) && opened_for != own {
            // The view moved to this side: its section opens (the player may close it).
            ui.set_next_item_open_with_cond(true, Condition::Always);
        }
        if ui.collapsing_header(&label, TreeNodeFlags::empty()) {
            side_section(ui, editor, side, own == Some(side));
        }
    }
    editor.refs.opened_for = own;
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        "Saved on this machine with the edits (Ctrl+S), never in the mod.",
        format!(
            "Saved on this machine with the edits (Ctrl+S), never in the mod. Least width {LEAST_WIDTH} m. Drag a figure (Shift finer, Alt faster); click it without moving (or Ctrl+click) to type."
        ),
    );
}

/// One side's picture: its file, and where and how it lies. `own`: the view is on this side.
fn side_section(ui: &Ui, editor: &mut Editor, side: Side, own: bool) {
    let width = ui.content_region_avail()[0];
    let at = side_index(side);
    ui.set_next_item_width(width);
    ui.input_text("##refpath", &mut editor.refs.path_text[at])
        .hint("picture file (PNG, JPEG or PCX)")
        .build();
    let mut typed = std::mem::take(&mut editor.refs.path_text[at]);
    let chosen =
        super::file_choice::button(ui, super::file_choice::Asker::ReferencePicture, &mut typed);
    editor.refs.path_text[at] = typed;
    if ui.button("Load") || chosen {
        load_picture(editor, side);
    }
    let has = editor.refs.list.get(side).is_some();
    ui.same_line();
    {
        let _off = ui.begin_disabled_with_cond(!has);
        if ui.button("Remove") {
            let old = editor.refs.list.get(side).map(|r| r.path.clone());
            editor.refs.list.remove(side);
            editor.refs.dirty = true;
            editor.refs.path_text[at].clear();
            if let Some(old) = old {
                drop_unused(editor, &old);
            }
        }
    }
    if editor.refs.note_side == Some(side) && !editor.refs.note.is_empty() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(PROBLEM, &editor.refs.note);
    }
    let Some(entry) = editor.refs.list.get(side).cloned() else {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "Name a file and press Load.",
            "Name a file and press Load: a copy of the picture is kept on this machine (not in the mod), laid on this side's plane at the middle of the view, and stays where it is in the course.",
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
        super::hint::tip(
            ui,
            "Drawn over the scene, under the windows (in this side's own view).",
        );
    }
    if ui.radio_button_bool("Behind the faces", changed.behind) {
        changed.behind = true;
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Drawn in the 3D scene at the far end of this side's view: seen where no face of the stage is (the sky's place), hidden by the faces. With the wireframe (Z) on it is seen between the lines.",
        );
    }
    ui.checkbox("Also in perspective", &mut changed.perspective);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Also drawn in the perspective views, on its plane in the world (\"Plane at\"), hidden by the faces before it.",
        );
    }
    ui.set_next_item_width(width * 0.6);
    let mut opacity = changed.opacity as f32;
    if let Ok(slider) = ui
        .slider_config("Opacity", 0.0f32, 1.0f32)
        .try_display_format("%.2f")
    {
        slider.build(&mut opacity);
    }
    changed.opacity = f64::from(opacity);
    figure(
        ui,
        "Width",
        &mut changed.width,
        Figure::Length,
        width,
        "How wide the picture lies in the course.",
    );
    figure(
        ui,
        "Turned",
        &mut changed.rotation,
        Figure::Turn,
        width,
        "How far the picture is turned on its plane.",
    );
    figure(
        ui,
        "Middle: right",
        &mut changed.centre[0],
        Figure::Length,
        width,
        "Where the picture's middle is, along the view's right.",
    );
    figure(
        ui,
        "Middle: up",
        &mut changed.centre[1],
        Figure::Length,
        width,
        "Where the picture's middle is, along the view's up.",
    );
    figure(
        ui,
        "Plane at",
        &mut changed.depth,
        Figure::Length,
        width,
        "How far along the side's axis the picture's plane is: the height of a top view's, the distance of a front view's. Only a perspective view shows it.",
    );
    if own {
        let (here, here_depth) = plane_of(&editor.views, side);
        if ui.button("Middle at the view's") {
            changed.centre = here;
            changed.depth = here_depth;
        }
    }
    changed.held();
    if changed != entry {
        if let Some(slot) = editor.refs.list.get_mut(side) {
            *slot = changed;
        }
        editor.refs.dirty = true;
    }
}

fn side_index(side: Side) -> usize {
    Side::ALL.iter().position(|&s| s == side).unwrap_or(0)
}

/// The picture named in the panel laid on the side: a new one at the middle of the view.
fn load_picture(editor: &mut Editor, side: Side) {
    editor.refs.note.clear();
    editor.refs.note_side = Some(side);
    let typed = editor.refs.path_text[side_index(side)].clone();
    if typed.trim().is_empty() {
        editor.refs.note = "name a picture file".to_owned();
        return;
    }
    if typed.len() > MOST_PATH {
        editor.refs.note = "the path is too long".to_owned();
        return;
    }
    let typed = typed.trim();
    let folder = folder_of(editor);
    // A copy's own name chooses that copy again; anything else is a picture to copy in.
    let name = if is_copy_name(typed) && folder.join(typed).is_file() {
        typed.to_owned()
    } else {
        let copied = super::save::mods_root()
            .map(|root| root.join(&editor.mod_id))
            .and_then(|mod_folder| super::reference_move::resolve_source(&mod_folder, typed))
            .and_then(|(source, _)| super::reference_move::copy_into(&folder, &source));
        match copied {
            Ok(name) => name,
            Err(why) => {
                editor.refs.note = why;
                return;
            }
        }
    };
    forget(&folder.join(&name));
    let old = editor.refs.list.get(side).map(|r| r.path.clone());
    // In a perspective view the middle is what an orthographic view from here would look at.
    let (here, depth) = plane_at(editor.views.looked_at(&editor.camera), side);
    let entry = editor.refs.list.entry(side, here);
    entry.path = name.clone();
    entry.depth = depth;
    editor.refs.path_text[side_index(side)] = name;
    editor.refs.dirty = true;
    if let Some(old) = old {
        drop_unused(editor, &old);
    }
}

/// The picture the view shows: the side's own, in an orthographic view of that side.
fn shown(editor: &Editor) -> Option<&Reference> {
    let side = editor.views.side(&editor.camera)?;
    editor
        .refs
        .list
        .get(side)
        .filter(|r| r.visible && !r.path.is_empty())
}

/// The picture drawn over the scene (under the windows): its corners are where the view puts them,
/// so it moves and zooms with the view.
pub(super) fn draw(ui: &Ui, screen: &super::panel::Screen, editor: &Editor) {
    let (Some(entry), Some(ortho)) = (shown(editor), editor.views.ortho) else {
        return;
    };
    // Behind the faces, the picture is drawn in the 3D scene (`reference_scene`).
    if entry.behind {
        return;
    }
    let Ok(file) = resolve(editor, &entry.path) else {
        return;
    };
    let Look::Ready {
        texture,
        width,
        height,
        ..
    } = look(&file)
    else {
        return;
    };
    let (_, _, middle) = screen.projection.parts();
    let aspect = f64::from(height) / f64::from(width);
    let corners = entry.screen_corners(ortho.target, ortho.scale, middle.map(f64::from), aspect);
    let at = corners.map(|[x, y]| [x as f32 * screen.scale[0], y as f32 * screen.scale[1]]);
    let alpha = entry.opacity.clamp(0.0, 1.0) as f32;
    ui.get_background_draw_list().add_image_quad(
        texture,
        at[0],
        at[1],
        at[2],
        at[3],
        [0.0, 0.0],
        [1.0, 0.0],
        [1.0, 1.0],
        [0.0, 1.0],
        [1.0, 1.0, 1.0, alpha],
    );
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
