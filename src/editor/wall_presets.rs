//! The Lines tool's wall presets: ready-made looks of walls (the game's own and the player's, kept
//! in `var/rc2k_wall_presets.toml`) laid on the wall line in one click, the columns of pictures along
//! a wall, and saving the wall's look (from the line's settings or from picked faces) as a preset.
//!
//! A preset names its pictures by what they are, not by the stage's texture numbers
//! (`rc2k_core::stage_edit::wall_preset`); laying one in a stage that lacks a picture adds that
//! texture to the stage (past its first 256, in a stage of a mod), or refuses with the reason.

use super::game_walls::Shown;
use super::lines::{current, edit};
use super::preset_pictures::{Added, add_missing, picture_of, slot_table};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{TreeNodeFlags, Ui};
use rc2k_core::stage_edit::lines::{Spec, Wall};
use rc2k_core::stage_edit::wall_columns::columns_of;
use rc2k_core::stage_edit::wall_pattern::{LAYERS, MOST_COLUMNS, ORDERS};
use rc2k_core::stage_edit::wall_preset::{
    Group, Picture, Preset, PresetFile, built_in, starting_look,
};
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
    /// A preset waiting for the textures it needs to be in the stage (asked of a mod's mode, or
    /// copied in from a mod's pictures): it is laid when the course built again has them.
    pub(super) waiting: Option<Waiting>,
    /// What the mods in force ship for the editor (`presets.toml`), read when the list is shown.
    pub(super) shipped: Option<Vec<super::mod_presets::Shipped>>,
    /// The walls read from the game's stages, and from the stage being edited when asked.
    pub(super) game: super::game_walls::GameWalls,
}

/// What a preset waiting for its textures will lay.
pub(super) enum Laying {
    /// Boxed: a preset is much larger than the others.
    Wall(Box<Preset>),
    /// A road preset on the section at point `point` of the line.
    Road(rc2k_core::stage_edit::road_preset::RoadPreset, usize),
    /// A road look laid along the water, bed or banks of the stream line being edited.
    Stream(
        rc2k_core::stage_edit::road_preset::RoadPreset,
        rc2k_core::stage_edit::stream::StreamPart,
    ),
    /// A stream look laid on the whole of the stream line being edited.
    WholeStream(rc2k_core::stage_edit::stream_look::StreamLook),
}

impl Laying {
    fn name(&self) -> &str {
        match self {
            Laying::Wall(p) => &p.name,
            Laying::Road(p, _) | Laying::Stream(p, _) => &p.name,
            Laying::WholeStream(l) => &l.name,
        }
    }

    /// The pictures of the preset the stage has no texture for.
    fn missing(&self, editor: &Editor) -> Vec<Picture> {
        let table = slot_table(editor);
        match self {
            Laying::Wall(p) => p.missing(&table),
            Laying::Road(p, _) | Laying::Stream(p, _) => p.missing(&table),
            Laying::WholeStream(l) => l.missing(&table),
        }
    }
}

/// A preset waiting for the course to be built again with its textures, and the lines the editor had
/// (the course loaded again starts from the document's, which has none of an unapplied line).
pub(super) struct Waiting {
    pub(super) laying: Laying,
    pub(super) frames: u32,
    pub(super) lines: Vec<rc2k_core::stage_edit::lines::Line>,
    pub(super) current: Option<u32>,
    /// The texture the pictures copied in are made like.
    pub(super) template: u16,
    /// How many added pictures the stage lacked when one was last asked for (`None`: none was).
    pub(super) asked_for: Option<usize>,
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

/// The wall line being edited made as `preset` says (or, when its textures are asked of a mod's
/// mode or copied in from a mod's pictures, made when the stage has them).
fn lay(editor: &mut Editor, preset: &Preset) -> Result<String, String> {
    let Some(Spec::Wall(wall)) = current(editor).map(|l| l.spec) else {
        return Err("no wall line is being edited".to_owned());
    };
    preset.check().map_err(|e| e.0)?;
    let missing = preset.missing(&slot_table(editor));
    let template = wall.texture;
    match add_missing(editor, missing, template)? {
        Added::Asked(n) => {
            wait_for(editor, Laying::Wall(Box::new(preset.clone())), template);
            Ok(format!(
                "{n} texture(s) asked for \"{}\": the wall is laid when the stage has them",
                preset.name
            ))
        }
        Added::Now(n) => lay_now(editor, &Laying::Wall(Box::new(preset.clone())), n),
    }
}

/// The preset made to wait for the textures it was given (`add_missing`'s asking).
pub(super) fn wait_for(editor: &mut Editor, laying: Laying, template: u16) {
    editor.lines.presets.waiting = Some(Waiting {
        laying,
        frames: 0,
        lines: editor.session.lines().to_vec(),
        current: editor.lines.current,
        template,
        asked_for: None,
    });
}

/// The preset laid on the line being edited, its pictures all in the stage's table.
fn lay_now(editor: &mut Editor, laying: &Laying, added: usize) -> Result<String, String> {
    let note = match added {
        0 => String::new(),
        1 => " (1 texture added to the stage)".to_owned(),
        n => format!(" ({n} textures added to the stage)"),
    };
    match laying {
        Laying::Wall(preset) => {
            let Some(Spec::Wall(wall)) = current(editor).map(|l| l.spec) else {
                return Err("no wall line is being edited".to_owned());
            };
            let laid = preset.laid_on(wall, &slot_table(editor)).map_err(|e| e.0)?;
            edit(editor, |l, _| l.spec = Spec::Wall(laid));
            Ok(format!("the wall is laid as \"{}\"{note}", preset.name))
        }
        Laying::Road(preset, point) => {
            super::road_presets::lay_now(editor, preset, *point)?;
            Ok(format!("the road is laid as \"{}\"{note}", preset.name))
        }
        Laying::Stream(preset, part) => {
            super::stream_looks::lay_now(editor, preset, *part)?;
            Ok(format!(
                "the stream's {} are laid as \"{}\"{note}",
                part.name(),
                preset.name
            ))
        }
        Laying::WholeStream(look) => {
            super::stream_looks::lay_whole_now(editor, look)?;
            Ok(format!("the stream is laid as \"{}\"{note}", look.name))
        }
    }
}

/// The preset waiting for its textures, taken out of the tool before the course loaded again resets it.
pub(super) fn take_waiting(editor: &mut Editor) -> Option<Waiting> {
    editor.lines.presets.waiting.take()
}

/// The preset that was waiting, put back into the tool the course loaded again made.
pub(super) fn give_waiting(editor: &mut Editor, waiting: Option<Waiting>) {
    editor.lines.presets.waiting = waiting;
}

/// A preset that waited for its textures laid once the stage has them. Run every frame.
pub(super) fn lay_waiting(editor: &mut Editor) {
    let Some(mut waiting) = editor.lines.presets.waiting.take() else {
        return;
    };
    let missing = waiting.laying.missing(editor);
    if !missing.is_empty() {
        waiting.frames += 1;
        let added: Vec<Picture> = missing.into_iter().filter(|p| p.kind().is_none()).collect();
        if !added.is_empty() && editor.add_picture.is_none() {
            // A picture is copied in at a time. When one was asked for and the stage still lacks as
            // many, the copy was refused (its reason is the message).
            if waiting.asked_for == Some(added.len()) {
                editor.refuse(format!(
                    "not changed: \"{}\" needs a picture that could not be added ({})",
                    waiting.laying.name(),
                    editor.message
                ));
                return;
            }
            if let Err(why) =
                super::preset_pictures::ask_next_added(editor, &added, waiting.template)
            {
                editor.refuse(format!("not changed: {why}"));
                return;
            }
            waiting.asked_for = Some(added.len());
        }
        if waiting.frames >= MOST_WAIT {
            editor.refuse(format!(
                "not changed: the stage was not built again with the textures of \"{}\" (see rc2k.log)",
                waiting.laying.name()
            ));
            return;
        }
        editor.lines.presets.waiting = Some(waiting);
        return;
    }
    // The course loaded again has the document's lines only: the line being edited comes back.
    if let Some(id) = waiting.current
        && !editor.session.lines().iter().any(|l| l.id == id)
    {
        super::lines::set_lines(editor, waiting.lines);
        editor.lines.current = Some(id);
    }
    match lay_now(editor, &waiting.laying, 0) {
        Ok(done) => editor.message = done,
        Err(why) => editor.refuse(format!("not changed: {why}")),
    }
}

/// The faces picked, drawn and not taken away.
pub(super) fn picked(editor: &Editor) -> Vec<u32> {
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
    super::hint::note(
        ui,
        "Choose a look by its picture; the last one chosen starts the next wall line.",
        "A look is a wall's whole look: layer heights and pictures, post spacing, thickness and whether the car meets it. A picture the stage lacks is added to the stage. The last one chosen starts the next wall line.",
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
    if let Some(game) = game_section(ui, editor, &mut panel, last.as_deref()) {
        chosen = Some(game);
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
    // What the mods in force ship, under their names.
    for (mod_id, members, why) in shipped_walls(&mut panel) {
        ui.text_disabled(format!("From the mod {mod_id}:"));
        if let Some(why) = why {
            ui.text_colored(NOTICE, format!("not read: {why}"));
        }
        let refs: Vec<&Preset> = members.iter().collect();
        let _id = ui.push_id(format!("mod {mod_id}").as_str());
        if let Some(at) = picture_grid(ui, &refs, last.as_deref()) {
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
                "Keeps the look of the wall you picked (Move tool): its layers, pictures and how each lies. Pick one stack of faces, or up to four side by side along the wall for a pattern.",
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

/// The looks read from the game's stages, by region and stage, and those of the stage being edited
/// when asked: the one clicked, if any.
fn game_section(
    ui: &Ui,
    editor: &Editor,
    panel: &mut PresetPanel,
    last: Option<&str>,
) -> Option<Preset> {
    let mut chosen = None;
    ui.text_disabled("From the game's stages");
    match panel.game.shown() {
        Shown::Reading => ui.text_disabled("reading the game's stages..."),
        Shown::Failed(why) => ui.text_colored(NOTICE, format!("not read: {why}")),
        Shown::Ready(regions) => {
            if regions.is_empty() {
                ui.text_disabled("none found");
            }
            for region in regions {
                let _id = ui.push_id(region.name);
                let count: usize = region.stages.iter().map(|s| s.presets.len()).sum();
                if !ui
                    .collapsing_header(format!("{} ({count})", region.name), TreeNodeFlags::empty())
                {
                    continue;
                }
                for stage in &region.stages {
                    if let Some(p) = stage_grid(ui, stage, last) {
                        chosen = Some(p);
                    }
                }
            }
        }
    }
    let _id = ui.push_id("here");
    match &panel.game.here {
        None => {}
        Some(Ok(stage)) => {
            if let Some(p) = stage_grid(ui, stage, last) {
                chosen = Some(p);
            }
        }
        Some(Err(why)) => ui.text_colored(NOTICE, format!("this stage's walls: {why}")),
    }
    if ui.small_button("Read this stage's walls") {
        panel.game.here = Some(super::game_walls::scan_here(editor));
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "The kinds of wall along this stage's road (a mod's stage too) listed as looks to lay.",
        );
    }
    chosen
}

/// A stage's looks under its name and their count in a head that opens and closes (closed at first:
/// the pictures of a closed stage are not made), those no wall line lays named after them: the one
/// clicked.
fn stage_grid(ui: &Ui, stage: &super::game_walls::Stage, last: Option<&str>) -> Option<Preset> {
    let _id = ui.push_id(stage.course as i32);
    let open = last.is_some_and(|l| stage.presets.iter().any(|p| p.name == l));
    let head = format!("{} ({})", stage.name, stage.presets.len());
    let flags = if open {
        TreeNodeFlags::DEFAULT_OPEN
    } else {
        TreeNodeFlags::empty()
    };
    if !ui.collapsing_header(head, flags) {
        return None;
    }
    let members: Vec<&Preset> = stage.presets.iter().collect();
    let notes: Vec<String> = stage
        .near
        .iter()
        .map(|n| match n {
            None => "As the stage has it.".to_owned(),
            Some(why) => format!("Near the stage's: {}.", why.join("; ")),
        })
        .collect();
    let chosen = noted_grid(ui, &members, last, &notes, true).map(|at| members[at].clone());
    if !stage.not.is_empty() {
        let words: Vec<String> = stage
            .not
            .iter()
            .map(|(what, why)| format!("{what}: {why}"))
            .collect();
        ui.text_disabled(format!("{} kind(s) not laid", stage.not.len()));
        if ui.is_item_hovered() {
            super::hint::tip(ui, words.join("\n"));
        }
    }
    chosen
}

/// The wall presets the mods in force ship, by mod: the mod's id, its presets and, when its file was
/// not read, why.
fn shipped_walls(panel: &mut PresetPanel) -> Vec<(String, Vec<Preset>, Option<String>)> {
    panel
        .shipped
        .get_or_insert_with(super::mod_presets::read_all)
        .iter()
        .filter_map(|s| match &s.result {
            Ok(p) if p.walls.is_empty() => None,
            Ok(p) => Some((s.mod_id.clone(), p.walls.clone(), None)),
            Err(why) => Some((s.mod_id.clone(), Vec::new(), Some(why.clone()))),
        })
        .collect()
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

/// `plain` with the look chosen last laid on it (with none chosen yet, the first built-in look the
/// stage has the pictures of), and what to tell about it; `None` when there is none to lay (a look
/// is not added to the stage without the player's asking).
pub(super) fn remembered_on(editor: &Editor, plain: Wall) -> Option<(Wall, String)> {
    let looks: Vec<Preset> = built_in()
        .into_iter()
        .map(|b| b.preset)
        .chain(read().file.presets)
        .chain(editor.lines.presets.game.all())
        .collect();
    let table = slot_table(editor);
    let last = remembered_name();
    let preset = starting_look(last.as_deref(), &looks, |p| p.missing(&table).is_empty())?;
    let laid = preset.laid_on(plain, &table).ok()?;
    let said = if last.as_deref() == Some(preset.name.as_str()) {
        format!("it has the look \"{}\" chosen last", preset.name)
    } else {
        format!("it has the look \"{}\"", preset.name)
    };
    Some((laid, said))
}

/// The room a look's picture takes, in font sizes, and the room round it.
const CELL_EMS: f32 = 3.6;
const CELL_GAP_EMS: f32 = 0.5;
const CHOSEN_RIM: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const HOVER_RIM: [f32; 4] = [1.0, 1.0, 1.0, 0.8];
const EMPTY_CELL: [f32; 4] = [0.2, 0.2, 0.2, 1.0];

/// The looks as rows: the picture of a look (the first column's pictures of its layers piled up,
/// each as tall as its layer) with its whole name beside it, wrapped to the panel's width. The one
/// clicked, if any; the look named `last` is rimmed.
fn picture_grid(ui: &Ui, presets: &[&Preset], last: Option<&str>) -> Option<usize> {
    noted_grid(ui, presets, last, &[], false)
}

/// `picture_grid` with a note for each look (said under its description when hovered; none past
/// the notes given). Of a stage's looks (`of_stage`) the stage's name is the list's head, so a row
/// says only the words after it, small, and the whole name is the tooltip's first line.
fn noted_grid(
    ui: &Ui,
    presets: &[&Preset],
    last: Option<&str>,
    notes: &[String],
    of_stage: bool,
) -> Option<usize> {
    let size = ui.current_font_size();
    let side = size * CELL_EMS;
    let gap = size * CELL_GAP_EMS;
    let total = ui.content_region_avail()[0];
    let line_height = ui.text_line_height();
    let mut clicked = None;
    for (n, preset) in presets.iter().enumerate() {
        let columns = columns_shown(preset);
        let wide = side * columns as f32 + gap * (columns - 1) as f32;
        let words = if of_stage {
            preset
                .name
                .rsplit_once(": ")
                .map_or(preset.name.as_str(), |(_, w)| w)
        } else {
            preset.name.as_str()
        };
        let lines = super::status::wrap(ui, words, total - wide - gap * 2.0);
        let row_h = side.max(line_height * lines.len() as f32);
        let pos = ui.cursor_screen_pos();
        for column in 0..columns {
            draw_stack(
                ui,
                preset,
                [pos[0] + column as f32 * (side + gap), pos[1]],
                side,
                column,
            );
        }
        ui.set_cursor_screen_pos(pos);
        let _id = ui.push_id(n as i32);
        let pressed = ui.invisible_button("##look", [total, row_h]);
        let hovered = ui.is_item_hovered();
        let list = ui.get_window_draw_list();
        let end = [pos[0] + wide, pos[1] + side];
        if last == Some(preset.name.as_str()) {
            list.add_rect(pos, end, CHOSEN_RIM).thickness(2.0).build();
        } else if hovered {
            list.add_rect(pos, end, HOVER_RIM).thickness(1.5).build();
        }
        let top = pos[1] + (row_h - line_height * lines.len() as f32) / 2.0;
        for (k, line) in lines.iter().enumerate() {
            list.add_text(
                [pos[0] + wide + gap, top + k as f32 * line_height],
                if of_stage {
                    [0.65, 0.65, 0.65, 1.0]
                } else {
                    [0.9, 0.9, 0.9, 1.0]
                },
                line,
            );
        }
        if hovered {
            let note = notes
                .get(n)
                .filter(|t| !t.is_empty())
                .map(|t| format!("\n{t}"))
                .unwrap_or_default();
            super::hint::tip(ui, format!("{}\n{}{note}", preset.name, preset.describe()));
        }
        if pressed {
            clicked = Some(n);
        }
        ui.set_cursor_screen_pos([pos[0], pos[1] + row_h + gap]);
    }
    ui.dummy([0.0, 0.0]);
    clicked
}

/// The most columns of a look a row shows pictures of.
const MOST_SHOWN_COLUMNS: usize = 3;

/// How many columns of pictures a look's row shows: the most any layer has, up to
/// `MOST_SHOWN_COLUMNS`, and at least one.
fn columns_shown(preset: &Preset) -> usize {
    preset
        .layers
        .iter()
        .map(|l| l.columns.len())
        .max()
        .unwrap_or(1)
        .clamp(1, MOST_SHOWN_COLUMNS)
}

/// A look's picture at `pos`: its layers' pictures of one column piled up (a layer with fewer
/// columns shows its last), the top layer at the top.
fn draw_stack(ui: &Ui, preset: &Preset, pos: [f32; 2], side: f32, column: usize) {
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
        let picture = &layer.columns[column.min(layer.columns.len() - 1)];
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
        super::hint::tip(
            ui,
            "The pictures repeat along the wall in this many columns: the first piece between posts takes the first column's pictures, the next the second's, and so on.",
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
                if ui.is_item_hovered() {
                    super::hint::tip(
                        ui,
                        "The picture of this layer in this column, by its number in the stage's texture list.",
                    );
                }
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
                        "How the picture lies on the face, 0 to 7 (turns and flips).",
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
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Copies the layers and columns of pictures from the faces you picked (Move tool).",
        );
    }
}

/// The game's stages' walls as the list has them (asked for when they were not yet): each
/// stage's looks by name, those that come near marked, or that they are being read.
#[cfg(feature = "remote")]
fn game_walls_said(editor: &mut Editor) -> String {
    match editor.lines.presets.game.shown() {
        Shown::Reading => "reading the game's stages".to_owned(),
        Shown::Failed(why) => format!("not read: {why}"),
        Shown::Ready(regions) => regions
            .iter()
            .flat_map(|r| r.stages.iter())
            .map(|s| {
                let names: Vec<String> = s
                    .presets
                    .iter()
                    .zip(&s.near)
                    .map(|(p, near)| match near {
                        None => p.name.clone(),
                        Some(_) => format!("{} (near)", p.name),
                    })
                    .collect();
                format!(
                    "{} ({}, {} not laid): {}",
                    s.name,
                    s.presets.len(),
                    s.not.len(),
                    names.join("; ")
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// The remote test driver's buttons for the wall presets: `wall-preset NAME` lays a preset
/// (ready-made, the game's stages', yours or a mod's) on the wall line being edited, `wall-save NAME`
/// keeps the wall's look, `wall-looks` says the game's stages' looks.
#[cfg(feature = "remote")]
pub(super) fn probe(editor: &mut Editor, what: &str) -> Option<String> {
    let (command, rest) = what.split_once(' ').unwrap_or((what, ""));
    if command == "wall-looks" {
        return Some(game_walls_said(editor));
    }
    if !matches!(command, "wall-preset" | "wall-save") {
        return None;
    }
    let Some(Spec::Wall(wall)) = current(editor).map(|l| l.spec) else {
        return Some("no wall line is being edited".to_owned());
    };
    let mut panel = std::mem::take(&mut editor.lines.presets);
    if command == "wall-save" {
        let did = Preset::of_wall(rest.trim(), &wall, &|t| picture_of(editor, t))
            .and_then(|p| panel.loaded().file.add(p))
            .map_err(|e| e.0);
        panel.name = rest.trim().to_owned();
        finish_save(&mut panel, did);
        let note = panel.note.clone();
        editor.lines.presets = panel;
        return Some(note);
    }
    let mut all: Vec<Preset> = built_in().into_iter().map(|b| b.preset).collect();
    all.extend(panel.loaded().file.presets.clone());
    all.extend(panel.game.all());
    for s in panel
        .shipped
        .get_or_insert_with(super::mod_presets::read_all)
        .iter()
    {
        if let Ok(p) = &s.result {
            all.extend(p.walls.clone());
        }
    }
    editor.lines.presets = panel;
    Some(match all.into_iter().find(|p| p.name == rest.trim()) {
        Some(preset) => match lay(editor, &preset) {
            Ok(done) => done,
            Err(why) => format!("not changed: {why}"),
        },
        None => format!("no wall preset \"{}\"", rest.trim()),
    })
}
