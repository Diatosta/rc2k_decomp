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
    // One byte past the most the file may be: enough for the reader to refuse it by its size.
    let most = rc2k_core::stage_edit::wall_preset::MOST_BYTES as u64 + 1;
    let opened = std::fs::File::open(path()).and_then(|file| {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::Read::take(file, most), &mut text)?;
        Ok(text)
    });
    let text = match opened {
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
        let written = loaded.file.to_text().map_err(|e| e.0).and_then(|text| {
            crate::files::write_file::write_whole_atomic(&path(), text.as_bytes())
                .map_err(|e| e.to_string())
        });
        if let Err(why) = written {
            crate::program_log::log(&format!("editor: var/rc2k_wall_presets.toml: {why}"));
            self.note = format!("the presets were not written: {why}");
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
pub(super) fn section(ui: &Ui, editor: &mut Editor, wall: Wall) {
    if !ui.collapsing_header("Wall presets", TreeNodeFlags::empty()) {
        return;
    }
    let mut panel = std::mem::take(&mut editor.lines.presets);
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        "A preset is the whole look of a wall.",
        "A preset is the whole look of a wall: the layers' heights and the pictures along the wall \
         (its columns), how each picture lies, the post spacing, the thickness and whether the car \
         meets it. A picture the stage lacks is added to the stage.",
    );
    let mut chosen: Option<Preset> = None;
    ui.text("Ready-made:");
    let made = built_in();
    let total = ui.content_region_avail()[0];
    for group in Group::ALL {
        let mut used = None;
        for (n, built) in made.iter().enumerate().filter(|(_, b)| b.group == group) {
            let preset = &built.preset;
            if used.is_none() {
                ui.text_disabled(group.label());
            }
            let _id = ui.push_id(n as i32);
            if wrapped_button(ui, &preset.name, &mut used, total) {
                chosen = Some(preset.clone());
            }
            if ui.is_item_hovered() {
                super::hint::tip(ui, preset.describe());
            }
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
    let mut ask = false;
    for at in 0..count {
        let _id = ui.push_id(1000 + at as i32);
        let preset = panel.loaded().file.presets[at].clone();
        if ui.button(&preset.name) {
            chosen = Some(preset.clone());
        }
        if ui.is_item_hovered() {
            super::hint::tip(ui, preset.describe());
        }
        ui.same_line();
        if ui.small_button("Rename") {
            panel.rename = Some((at, preset.name.clone()));
        }
        ui.same_line();
        if ui.small_button("Delete") {
            panel.deleting = Some(at);
            ask = true;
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
        super::hint::tip(
            ui,
            "Keeps the wall line's settings as they are now, with the pattern.",
        );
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
        super::hint::tip(
            ui,
            "Pick the wall's faces (Move tool): one stack of faces, or up to four stacks side by side \
             along the wall for a pattern. The layers, their pictures and how each lies are kept, \
             with the post spacing, thickness and solid of the wall line.",
        );
    }
    if !panel.note.is_empty() {
        ui.text_disabled(&panel.note);
    }
    drop(_wrap);
    editor.lines.presets = panel;
    if let Some(preset) = chosen {
        match lay(editor, &preset) {
            Ok(done) => editor.message = done,
            Err(why) => editor.refuse(format!("not changed: {why}")),
        }
    }
}

/// A button on the row being filled (`used` is how much of its `total` width the row has, `None` before
/// its first button), or on a new row when it does not fit.
fn wrapped_button(ui: &Ui, label: &str, used: &mut Option<f32>, total: f32) -> bool {
    let width = ui.calc_text_size(label)[0] + ui.current_font_size();
    match used {
        Some(so_far) if *so_far + width <= total => {
            ui.same_line();
            *so_far += width;
        }
        _ => *used = Some(width),
    }
    ui.button(label)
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
        super::hint::tip(
            ui,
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
                    super::hint::tip(
                        ui,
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
