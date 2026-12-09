//! The Lines tool's wall presets: ready-made looks of walls (the game's own and the player's, kept
//! in `var/rc2k_wall_presets.toml`) laid on the wall line in one click, the columns of pictures along
//! a wall, and saving the wall's look (from the line's settings or from picked faces) as a preset.
//!
//! A preset names its pictures by what they are, not by the stage's texture numbers
//! (`rc2k_core::stage_edit::wall_preset`); laying one in a stage that lacks a picture adds that
//! texture to the stage (past its first 256, in a stage of a mod), or refuses with the reason.

use super::lines::{current, edit};
use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::{TreeNodeFlags, Ui};
use rc2k_core::race::extended_course::{ASSET_FLAG, ExtraTexture, Traits};
use rc2k_core::race::faces::MOST_TEXTURES;
use rc2k_core::stage_edit::lines::{Spec, Wall};
use rc2k_core::stage_edit::texture_sets::TextureId;
use rc2k_core::stage_edit::wall_columns::columns_of;
use rc2k_core::stage_edit::wall_pattern::{LAYERS, MOST_COLUMNS, ORDERS};
use rc2k_core::stage_edit::wall_preset::{Group, Preset, PresetFile, Slot, built_in};
use std::path::PathBuf;

const FILE: &[u8] = b"var\\rc2k_wall_presets.toml";
const NOTICE: [f32; 4] = [1.0, 0.75, 0.25, 1.0];

/// What the panel keeps between frames.
#[derive(Default)]
pub struct PresetPanel {
    /// The player's presets as the file holds them, once read.
    loaded: Option<Loaded>,
    name: String,
    /// The preset being renamed and the new name.
    rename: Option<(usize, String)>,
    /// The preset asked to be deleted, until it is answered.
    deleting: Option<usize>,
    /// What the last thing done said.
    note: String,
    /// A preset waiting for the textures a mod's mode was asked to add to the course it builds: it
    /// is laid when the course built again has them (and the frames it has waited).
    waiting: Option<Waiting>,
}

/// A preset waiting for the course to be built again with its textures, and the lines the editor had
/// (the course loaded again starts from the document's, which has none of an unapplied line).
pub(super) struct Waiting {
    preset: Preset,
    frames: u32,
    lines: Vec<rc2k_core::stage_edit::lines::Line>,
    current: Option<u32>,
}

/// The frames a preset waits for the course to be built again with its textures.
const MOST_WAIT: u32 = 1800;

struct Loaded {
    file: PresetFile,
    /// Why the file was not read: it is left as it is and nothing is written over it.
    refused: Option<String>,
}

fn path() -> PathBuf {
    crate::files::host_path(FILE)
}

fn read() -> Loaded {
    let text = match std::fs::read_to_string(path()) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Loaded {
                file: PresetFile::default(),
                refused: None,
            };
        }
        Err(e) => {
            return Loaded {
                file: PresetFile::default(),
                refused: Some(format!("var/rc2k_wall_presets.toml cannot be read: {e}")),
            };
        }
    };
    match PresetFile::parse(&text) {
        Ok(file) => Loaded {
            file,
            refused: None,
        },
        Err(why) => Loaded {
            file: PresetFile::default(),
            refused: Some(format!("var/rc2k_wall_presets.toml is not read: {}", why.0)),
        },
    }
}

impl PresetPanel {
    fn loaded(&mut self) -> &mut Loaded {
        self.loaded.get_or_insert_with(read)
    }

    /// The file written (a change to the player's presets made and kept), unless it was refused.
    fn save(&mut self) {
        let Some(loaded) = &self.loaded else {
            return;
        };
        if loaded.refused.is_some() {
            self.note = "the presets are not saved: their file is not one this program reads (fix \
                         or delete it)"
                .to_owned();
            return;
        }
        let path = path();
        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".tmp");
        let temporary = PathBuf::from(temporary);
        if let Err(e) = std::fs::write(&temporary, loaded.file.to_text())
            .and_then(|()| std::fs::rename(&temporary, &path))
        {
            crate::program_log::log(&format!("editor: var/rc2k_wall_presets.toml: {e}"));
            self.note = format!("the presets were not written: {e}");
        }
    }
}

/// The stage's textures as a preset's pictures are looked for in them.
fn slot_table(editor: &Editor) -> Vec<Slot> {
    let mut table: Vec<Slot> = editor
        .base_table
        .iter()
        .map(|&kind| Slot { kind, record: None })
        .collect();
    let own = |t: &ExtraTexture| Slot {
        kind: t.kind,
        record: t.record.as_deref().copied(),
    };
    table.extend(editor.extras.textures.iter().map(own));
    if matches!(editor.target, Target::Edits) {
        table.extend(editor.session.list().textures.iter().map(own));
    }
    table
}

/// What texture `texture` of the stage is, to keep in a preset: its kind and, when the stage gave
/// it a record of its own, that. Refused, with the reason, for a picture another stage could not
/// have (a mod's added picture, a stage's own picture file).
fn picture_of(editor: &Editor, texture: u16) -> Result<(TextureId, Option<[u8; 0x80]>), String> {
    let table = slot_table(editor);
    let slot = table
        .get(usize::from(texture))
        .filter(|s| s.kind != 0)
        .ok_or_else(|| format!("texture {texture} is not in the stage's table"))?;
    if slot.kind & ASSET_FLAG != 0 {
        return Err(format!(
            "texture {texture} is a picture a mod adds: a preset keeps only the game's pictures"
        ));
    }
    if rc2k_core::mods::stage::PICTURES.contains(&(slot.kind >> 4)) {
        return Err(format!(
            "texture {texture} is a picture of this stage's own: a preset keeps only the game's pictures"
        ));
    }
    Ok((TextureId::Game(slot.kind), slot.record))
}

/// What adding the textures a preset needs came to.
enum Added {
    /// Added to the stage's table at once (how many).
    Now(usize),
    /// Asked of the mod's mode: the course is built again with them, then the preset is laid.
    Asked(usize),
}

/// The textures `preset` needs that the stage lacks added to the stage. Refused (nothing added) when
/// the stage cannot take them.
fn add_missing(editor: &mut Editor, preset: &Preset) -> Result<Added, String> {
    let missing = preset.missing(&slot_table(editor));
    if missing.is_empty() {
        return Ok(Added::Now(0));
    }
    if let Some(picture) = missing.iter().find(|p| p.kind().is_none()) {
        return Err(format!(
            "the picture {} is not one of the game's, which a preset can add to a stage",
            picture.texture
        ));
    }
    if editor.program.is_some() {
        // The table is the program's: its mode adds a game texture (with a record of its own, if the
        // picture has one) by an entry of its document, and the course is built again with it.
        if !editor.mode_takes(rc2k_program::editor::mode::HostEdits::TEXTURE) {
            return Err(format!(
                "this course's table of textures is made by a mod's program, which has no texture for \
                 {} picture(s) of the preset ({}), and this mode does not take textures into its document",
                missing.len(),
                missing
                    .iter()
                    .map(|p| p.texture.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if slot_table(editor).len() + missing.len() > MOST_TEXTURES {
            return Err(format!(
                "the course has room for {MOST_TEXTURES} textures, the preset needs {} more",
                missing.len()
            ));
        }
        for picture in &missing {
            editor.ask_mode(rc2k_program::editor::calls::HostEditIn::TextureAdd {
                kind: picture.kind().unwrap_or(0),
                record: picture
                    .record
                    .as_ref()
                    .map(rc2k_core::stage_edit::placement::record_hex),
            });
        }
        return Ok(Added::Asked(missing.len()));
    }
    if !matches!(editor.target, Target::Stage(_)) {
        return Err(format!(
            "this stage has no texture for {} picture(s) of the preset ({}), and only a stage of a mod \
             can have textures added: add them to its table first, or lay the preset in a stage of a mod",
            missing.len(),
            missing
                .iter()
                .map(|p| p.texture.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if slot_table(editor).len() + missing.len() > MOST_TEXTURES {
        return Err(format!(
            "the stage has room for {MOST_TEXTURES} textures, the preset needs {} more",
            missing.len()
        ));
    }
    for picture in &missing {
        editor.extras.textures.push(ExtraTexture {
            kind: picture.kind().unwrap_or(0),
            record: picture.record.map(Box::new),
            traits: Traits::default(),
        });
    }
    // The scene is made again with the table: the new textures' records are made when it loads.
    editor.reload = true;
    Ok(Added::Now(missing.len()))
}

/// The wall line being edited made as `preset` says (or, when its textures are asked of a mod's
/// mode, made when the course is built again with them).
fn lay(editor: &mut Editor, preset: &Preset) -> Result<String, String> {
    let Some(Spec::Wall(_)) = current(editor).map(|l| l.spec) else {
        return Err("no wall line is being edited".to_owned());
    };
    preset.check().map_err(|e| e.0)?;
    let added = match add_missing(editor, preset)? {
        Added::Asked(n) => {
            editor.lines.presets.waiting = Some(Waiting {
                preset: preset.clone(),
                frames: 0,
                lines: editor.session.lines().to_vec(),
                current: editor.lines.current,
            });
            return Ok(format!(
                "{n} texture(s) asked of the mod's mode for \"{}\": the course is built again, then the wall is laid",
                preset.name
            ));
        }
        Added::Now(n) => n,
    };
    lay_now(editor, preset, added)
}

/// The preset laid on the wall line being edited, its pictures all in the stage's table.
fn lay_now(editor: &mut Editor, preset: &Preset, added: usize) -> Result<String, String> {
    let Some(Spec::Wall(wall)) = current(editor).map(|l| l.spec) else {
        return Err("no wall line is being edited".to_owned());
    };
    let laid = preset.laid_on(wall, &slot_table(editor)).map_err(|e| e.0)?;
    edit(editor, |l, _| l.spec = Spec::Wall(laid));
    Ok(format!(
        "the wall is laid as \"{}\"{}",
        preset.name,
        match added {
            0 => String::new(),
            1 => " (1 texture added to the stage)".to_owned(),
            n => format!(" ({n} textures added to the stage)"),
        }
    ))
}

/// The preset waiting for its textures, taken out of the tool before the course loaded again resets it.
pub(super) fn take_waiting(editor: &mut Editor) -> Option<Waiting> {
    editor.lines.presets.waiting.take()
}

/// The preset that was waiting, put back into the tool the course loaded again made.
pub(super) fn give_waiting(editor: &mut Editor, waiting: Option<Waiting>) {
    editor.lines.presets.waiting = waiting;
}

/// A preset that waited for its textures laid once the course built again has them. Run every frame.
pub(super) fn lay_waiting(editor: &mut Editor) {
    let Some(mut waiting) = editor.lines.presets.waiting.take() else {
        return;
    };
    if !waiting.preset.missing(&slot_table(editor)).is_empty() {
        waiting.frames += 1;
        if waiting.frames >= MOST_WAIT {
            editor.refuse(format!(
                "not changed: the course was not built again with the textures of \"{}\" (see rc2k.log)",
                waiting.preset.name
            ));
        } else {
            editor.lines.presets.waiting = Some(waiting);
        }
        return;
    }
    // The course loaded again has the document's lines only: the wall line being edited comes back.
    if let Some(id) = waiting.current
        && !editor.session.lines().iter().any(|l| l.id == id)
    {
        super::lines::set_lines(editor, waiting.lines);
        editor.lines.current = Some(id);
    }
    match lay_now(editor, &waiting.preset, 0) {
        Ok(done) => editor.message = done,
        Err(why) => editor.refuse(format!("not changed: {why}")),
    }
}

/// The faces picked, drawn and not taken away.
fn picked(editor: &Editor) -> Vec<u32> {
    editor
        .selected
        .iter()
        .copied()
        .filter(|&f| {
            !editor.session.is_removed(f)
                && editor
                    .image
                    .faces
                    .get(f as usize)
                    .is_some_and(rc2k_core::stage_edit::image::is_drawn)
        })
        .collect()
}

/// The wall's settings with the look of the picked faces (their layers and pictures along the wall).
fn wall_of_picked(editor: &Editor, base: Wall) -> Result<Wall, String> {
    let faces = picked(editor);
    if faces.is_empty() {
        return Err(
            "pick the wall's faces first (Move tool: click a face, shift-click more; up to \
                    four stacks side by side make the pattern)"
                .to_owned(),
        );
    }
    let found = columns_of(&editor.image, &editor.users, &faces).map_err(|e| e.0)?;
    Ok(found.onto(base))
}

/// The panel: the ready-made and the player's presets, and saving the wall's look.
/// With no wall line (`wall` is `None`) a look chosen is the next wall line's.
pub(super) fn section(ui: &Ui, editor: &mut Editor, wall: Option<Wall>) {
    if !ui.collapsing_header("Wall looks", TreeNodeFlags::DEFAULT_OPEN) {
        return;
    }
    let mut panel = std::mem::take(&mut editor.lines.presets);
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(
        "Choose a look by its picture: the whole look of a wall (the layers' heights and the pictures \
         along it, how each lies, the post spacing, the thickness and whether the car meets it). A \
         picture the stage lacks is added to the stage. The last one chosen starts the next wall line.",
    );
    let last = remembered_name();
    if wall.is_none() {
        ui.text(format!("Next wall: {}", last.as_deref().unwrap_or("plain")));
    }
    let mut chosen: Option<Preset> = None;
    let made = built_in();
    for group in Group::ALL {
        let members: Vec<&Preset> = made
            .iter()
            .filter(|b| b.group == group)
            .map(|b| &b.preset)
            .collect();
        if members.is_empty() {
            continue;
        }
        ui.text_disabled(group.label());
        let _id = ui.push_id(group.label());
        if let Some(at) = picture_grid(ui, &members, last.as_deref()) {
            chosen = Some(members[at].clone());
        }
    }
    ui.separator();
    ui.text("Yours:");
    if let Some(why) = panel.loaded().refused.clone() {
        ui.text_colored(NOTICE, why);
    }
    let count = panel.loaded().file.presets.len();
    if count == 0 {
        ui.text_disabled("none yet: save the wall's look below.");
    }
    let mine: Vec<Preset> = panel.loaded().file.presets.clone();
    {
        let members: Vec<&Preset> = mine.iter().collect();
        let _id = ui.push_id("yours");
        if let Some(at) = picture_grid(ui, &members, last.as_deref()) {
            chosen = Some(members[at].clone());
        }
    }
    let mut ask = false;
    if count > 0 && ui.collapsing_header("Rename or delete yours", TreeNodeFlags::empty()) {
        for (at, preset) in mine.iter().enumerate() {
            let _id = ui.push_id(1000 + at as i32);
            let name = preset.name.clone();
            ui.text(&name);
            ui.same_line();
            if ui.small_button("Rename") {
                panel.rename = Some((at, name.clone()));
            }
            ui.same_line();
            if ui.small_button("Delete") {
                panel.deleting = Some(at);
                ask = true;
            }
        }
    }
    // Opened outside the rows' ids, where the popup is made.
    if ask {
        ui.open_popup("Delete wall preset");
    }
    if let Some((at, text)) = &mut panel.rename {
        let at = *at;
        ui.set_next_item_width(ui.current_font_size() * 10.0);
        ui.input_text("##rename wall preset", text).build();
        ui.same_line();
        let mut done = None;
        if ui.button("Rename it") {
            done = Some(text.trim().to_owned());
        }
        ui.same_line();
        let cancel = ui.button("Cancel##rename");
        if let Some(name) = done {
            let did = panel.loaded().file.rename(at, &name);
            match did {
                Ok(()) => {
                    panel.note = format!("preset renamed \"{name}\"");
                    panel.rename = None;
                    panel.save();
                }
                Err(why) => panel.note = why.0,
            }
        } else if cancel {
            panel.rename = None;
        }
    }
    ui.popup("Delete wall preset", || {
        let name = panel
            .deleting
            .and_then(|at| panel.loaded().file.presets.get(at))
            .map(|p| p.name.clone())
            .unwrap_or_default();
        ui.text(format!("Delete the preset \"{name}\"?"));
        if ui.button("Delete it")
            && let Some(at) = panel.deleting.take()
        {
            match panel.loaded().file.delete(at) {
                Ok(gone) => {
                    panel.note = format!("preset \"{}\" deleted", gone.name);
                    panel.rename = None;
                    panel.save();
                }
                Err(why) => panel.note = why.0,
            }
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Keep it") {
            panel.deleting = None;
            ui.close_current_popup();
        }
    });
    if let Some(wall) = wall {
        ui.separator();
        ui.text("Save as a new preset:");
        ui.set_next_item_width(ui.current_font_size() * 10.0);
        ui.input_text("##new wall preset", &mut panel.name).build();
        ui.same_line();
        if ui.button("From this wall") {
            let did = Preset::of_wall(panel.name.trim(), &wall, &|t| picture_of(editor, t))
                .and_then(|p| panel.loaded().file.add(p));
            finish_save(&mut panel, did.map_err(|e| e.0));
        }
        if ui.is_item_hovered() {
            ui.tooltip_text("Keeps the wall line's settings as they are now, with the pattern.");
        }
        ui.same_line();
        if ui.button("From picked faces") {
            let did = wall_of_picked(editor, wall)
                .and_then(|laid| {
                    Preset::of_wall(panel.name.trim(), &laid, &|t| picture_of(editor, t))
                        .map_err(|e| e.0)
                })
                .and_then(|p| panel.loaded().file.add(p).map_err(|e| e.0));
            finish_save(&mut panel, did);
        }
        if ui.is_item_hovered() {
            ui.tooltip_text(
            "Pick the wall's faces (Move tool): one stack of faces, or up to four stacks side by side \
             along the wall for a pattern. The layers, their pictures and how each lies are kept, \
             with the post spacing, thickness and solid of the wall line.",
        );
        }
    }
    if !panel.note.is_empty() {
        ui.text_disabled(&panel.note);
    }
    drop(_wrap);
    editor.lines.presets = panel;
    if let Some(preset) = chosen {
        remember(&preset.name);
        if wall.is_none() {
            editor.message = format!("Next wall: {}", preset.name);
            return;
        }
        match lay(editor, &preset) {
            Ok(done) => editor.message = done,
            Err(why) => editor.refuse(format!("not changed: {why}")),
        }
    }
}

/// The name of the look chosen last, for the next wall line to start with.
static LAST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn remembered_name() -> Option<String> {
    LAST.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn remember(name: &str) {
    *LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(name.to_owned());
}

/// `plain` with the look chosen last laid on it, and what to tell about it; `None` when none was
/// chosen, it is not there any more, or the stage lacks one of its pictures (it is not added
/// without the player's asking).
pub(super) fn remembered_on(editor: &Editor, plain: Wall) -> Option<(Wall, String)> {
    let name = remembered_name()?;
    let preset = built_in()
        .into_iter()
        .map(|b| b.preset)
        .chain(read().file.presets)
        .find(|p| p.name == name)?;
    let table = slot_table(editor);
    if !preset.missing(&table).is_empty() {
        return None;
    }
    let laid = preset.laid_on(plain, &table).ok()?;
    Some((laid, format!("it has the look \"{name}\" chosen last")))
}

/// The room a look's picture takes, in font sizes, and the room round it.
const CELL_EMS: f32 = 4.6;
const NAME_LINES: usize = 2;
const CELL_GAP_EMS: f32 = 0.5;
const CHOSEN_RIM: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const HOVER_RIM: [f32; 4] = [1.0, 1.0, 1.0, 0.8];
const EMPTY_CELL: [f32; 4] = [0.2, 0.2, 0.2, 1.0];

/// The looks as a grid of pictures with their names under them, wrapping to the panel's width. The
/// picture of a look is the first column's pictures of its layers piled up, each as tall as its
/// layer. The one clicked, if any; the look named `last` is rimmed.
fn picture_grid(ui: &Ui, presets: &[&Preset], last: Option<&str>) -> Option<usize> {
    let size = ui.current_font_size();
    let side = size * CELL_EMS;
    let gap = size * CELL_GAP_EMS;
    let cell_h = side + ui.text_line_height() * NAME_LINES as f32 + gap;
    let total = ui.content_region_avail()[0];
    let per_row = (((total + gap) / (side + gap)).floor() as usize).max(1);
    let origin = ui.cursor_screen_pos();
    let mut clicked = None;
    for (n, preset) in presets.iter().enumerate() {
        let pos = [
            origin[0] + (n % per_row) as f32 * (side + gap),
            origin[1] + (n / per_row) as f32 * cell_h,
        ];
        draw_stack(ui, preset, pos, side);
        ui.set_cursor_screen_pos(pos);
        let _id = ui.push_id(n as i32);
        let pressed = ui.invisible_button("##look", [side, cell_h - gap]);
        let hovered = ui.is_item_hovered();
        let list = ui.get_window_draw_list();
        let end = [pos[0] + side, pos[1] + side];
        if last == Some(preset.name.as_str()) {
            list.add_rect(pos, end, CHOSEN_RIM).thickness(2.0).build();
        } else if hovered {
            list.add_rect(pos, end, HOVER_RIM).thickness(1.5).build();
        }
        for (k, line) in names(ui, &preset.name, side).iter().enumerate() {
            list.add_text(
                [
                    pos[0],
                    pos[1] + side + 1.0 + k as f32 * ui.text_line_height(),
                ],
                [0.9, 0.9, 0.9, 1.0],
                line,
            );
        }
        if hovered {
            ui.tooltip(|| {
                let _wrap = ui.push_text_wrap_pos(size * 24.0);
                ui.text(&preset.name);
                ui.text_disabled(preset.describe());
            });
        }
        if pressed {
            clicked = Some(n);
        }
    }
    let rows = presets.len().div_ceil(per_row);
    ui.set_cursor_screen_pos([origin[0], origin[1] + rows as f32 * cell_h]);
    ui.dummy([0.0, 0.0]);
    clicked
}

/// The lines a name is shown in under its picture: wrapped to `wide`, the last cut with dots.
fn names(ui: &Ui, text: &str, wide: f32) -> Vec<String> {
    let mut lines = super::status::wrap(ui, text, wide);
    if lines.len() > NAME_LINES {
        lines.truncate(NAME_LINES);
        let last = lines.pop().unwrap_or_default();
        lines.push(clipped(ui, &format!("{last}.."), wide));
    }
    lines.iter().map(|l| clipped(ui, l, wide)).collect()
}

/// `text` cut with dots to fit `wide` pixels.
fn clipped(ui: &Ui, text: &str, wide: f32) -> String {
    if ui.calc_text_size(text)[0] <= wide {
        return text.to_owned();
    }
    let mut cut: Vec<char> = text.chars().collect();
    while cut.pop().is_some() {
        let shorter = cut.iter().collect::<String>() + "..";
        if ui.calc_text_size(&shorter)[0] <= wide {
            return shorter;
        }
    }
    String::new()
}

/// A look's picture at `pos`: its layers' first pictures piled up, the top layer at the top.
fn draw_stack(ui: &Ui, preset: &Preset, pos: [f32; 2], side: f32) {
    let layers: Vec<&rc2k_core::stage_edit::wall_preset::Layer> = preset
        .layers
        .iter()
        .filter(|l| !l.columns.is_empty())
        .collect();
    let total: f32 = layers.iter().map(|l| l.height.max(1) as f32).sum();
    if total <= 0.0 {
        return;
    }
    let mut y = pos[1];
    for layer in layers.iter().rev() {
        let high = side * layer.height.max(1) as f32 / total;
        let picture = &layer.columns[0];
        match super::thumbs::look(&picture.texture) {
            super::thumbs::Look::Ready {
                page,
                top_left,
                bottom_right,
            } => {
                ui.set_cursor_screen_pos([pos[0], y]);
                ui.image_config(page, [side, high])
                    .uv0(top_left)
                    .uv1(bottom_right)
                    .build();
            }
            _ => {
                ui.get_window_draw_list()
                    .add_rect([pos[0], y], [pos[0] + side, y + high], EMPTY_CELL)
                    .filled(true)
                    .build();
            }
        }
        y += high;
    }
}

/// A preset made, kept and said, or why not.
fn finish_save(panel: &mut PresetPanel, did: Result<(), String>) {
    match did {
        Ok(()) => {
            panel.note = format!("preset \"{}\" saved", panel.name.trim());
            panel.name.clear();
            panel.save();
        }
        Err(why) => panel.note = why,
    }
}

/// The wall line's pictures laid out as the columns along it, each picture with its order, and a
/// button that takes the layers and pattern of the picked faces.
pub(super) fn pattern_ui(ui: &Ui, editor: &mut Editor, wall: Wall) {
    let layers = wall.layer_count();
    let mut columns = wall.columns() as i32;
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    if ui.input_int("Columns along the wall##wallcolumns", &mut columns) {
        let columns = columns.clamp(1, MOST_COLUMNS as i32) as usize;
        edit(editor, |l, _| {
            l.spec = Spec::Wall(wall.with_columns(columns));
        });
        return;
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "The pictures repeat along the wall in this many columns: the first piece between posts \
             takes the first column's pictures, the next the second's, and so on round again.",
        );
    }
    if wall.columns() > 1 || wall.pattern.orders.iter().flatten().any(|&o| o != 0) {
        let table = editor.texture_table();
        for column in 0..wall.columns() {
            for layer in 0..layers.min(LAYERS) {
                let _id = ui.push_id((2000 + 10 * column + layer) as i32);
                ui.text(format!("Column {}, layer {}", column + 1, layer + 1));
                ui.same_line();
                let mut number = i32::from(wall.texture_at(layer, column));
                ui.set_next_item_width(ui.current_font_size() * 5.0);
                ui.input_int("##cell", &mut number);
                if ui.is_item_deactivated_after_edit() {
                    match u16::try_from(number)
                        .ok()
                        .filter(|&t| t != 0 && table.get(usize::from(t)).is_some_and(|&k| k != 0))
                    {
                        Some(t) => edit(editor, |l, _| {
                            l.spec = Spec::Wall(wall.with_texture_at(layer, column, t));
                        }),
                        None => editor.refuse(format!(
                            "not changed: the stage's list has no texture {number}"
                        )),
                    }
                }
                ui.same_line();
                let mut order = i32::from(wall.order_at(layer, column));
                ui.set_next_item_width(ui.current_font_size() * 4.0);
                if ui.slider("##order", 0, i32::from(ORDERS) - 1, &mut order) {
                    edit(editor, |l, _| {
                        let mut now = wall;
                        now.pattern.orders[column][layer] = order as u8;
                        l.spec = Spec::Wall(now);
                    });
                }
                if ui.is_item_hovered() {
                    ui.tooltip_text(
                        "How the picture lies on the face: its order, 0 to 7 (turns and flips).",
                    );
                }
            }
        }
    }
    if ui.button("Take the pattern from the picked faces") {
        match wall_of_picked(editor, wall) {
            Ok(laid) => {
                edit(editor, |l, _| l.spec = Spec::Wall(laid));
                editor.message = format!(
                    "the wall takes {} layer(s) in {} column(s) from the picked faces",
                    laid.layer_count(),
                    laid.columns()
                );
            }
            Err(why) => editor.refuse(format!("not changed: {why}")),
        }
    }
}
