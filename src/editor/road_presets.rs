//! The Lines tool's road runs and road presets: the pictures laid one after another along a road
//! section's road (the "Road run" rows of the Item panel's section), and ready-made, the player's
//! (`var/rc2k_road_presets.toml`) and mods' looks of them laid on the section in one click, saved
//! from the section or from picked faces.
//!
//! A preset names its pictures by what they are, not by the stage's texture numbers
//! (`rc2k_core::stage_edit::road_preset`); `preset_pictures` finds or adds the stage's textures.

use super::game_road_looks::Shown;
use super::lines::{current, edit};
use super::preset_pictures::{Added, add_missing, picture_of, slot_table};
use super::state::Editor;
use super::wall_presets::{Laying, picked, wait_for};
use crate::platform::ffi::imgui::ui::{TreeNodeFlags, Ui};
use rc2k_core::stage_edit::game_road_looks::Listed;
use rc2k_core::stage_edit::line_tool;
use rc2k_core::stage_edit::road_picked::run_of_faces;
use rc2k_core::stage_edit::road_preset::{MOST_BYTES, RoadPreset, RoadPresetFile, built_in};
use rc2k_core::stage_edit::road_scan::route_faces;
use rc2k_core::stage_edit::road_sections::{MOST_RUN, RoadRun, RoadSection};
use std::path::PathBuf;

const FILE: &[u8] = b"var\\rc2k_road_presets.toml";
const NOTICE: [f32; 4] = [1.0, 0.75, 0.25, 1.0];

/// What the panel keeps between frames.
#[derive(Default)]
pub struct RoadPanel {
    /// The player's presets as the file holds them, once read.
    loaded: Option<Loaded>,
    name: String,
    /// The preset being renamed and the new name.
    rename: Option<(usize, String)>,
    /// The preset asked to be deleted, until it is answered.
    deleting: Option<usize>,
    /// What the last thing done said.
    note: String,
    /// The ready-made looks of the game's own stages.
    pub(super) game: super::game_road_looks::GameLooks,
}

struct Loaded {
    file: RoadPresetFile,
    /// Why the file was not read: it is left as it is and nothing is written over it.
    refused: Option<String>,
}

fn path() -> PathBuf {
    crate::files::host_path(FILE)
}

fn read() -> Loaded {
    // One byte past the most the file may be: enough for the reader to refuse it by its size.
    let most = MOST_BYTES as u64 + 1;
    let opened = std::fs::File::open(path()).and_then(|file| {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::Read::take(file, most), &mut text)?;
        Ok(text)
    });
    let empty = |refused| Loaded {
        file: RoadPresetFile::default(),
        refused,
    };
    match opened {
        Ok(text) => match RoadPresetFile::parse(&text) {
            Ok(file) => Loaded {
                file,
                refused: None,
            },
            Err(why) => empty(Some(format!(
                "var/rc2k_road_presets.toml is not read: {}",
                why.0
            ))),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => empty(None),
        Err(e) => empty(Some(format!(
            "var/rc2k_road_presets.toml cannot be read: {e}"
        ))),
    }
}

impl RoadPanel {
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
            crate::program_log::log(&format!("editor: var/rc2k_road_presets.toml: {why}"));
            self.note = format!("the presets were not written: {why}");
        }
    }
}

/// The section that starts at point `point` of the road line being edited.
fn section_at(editor: &Editor, point: usize) -> Option<RoadSection> {
    current(editor)?.points.get(point)?.section
}

/// The section's run of pictures set to `textures` (the first the road's own).
fn put_run(editor: &mut Editor, point: usize, textures: &[u16]) {
    match RoadRun::of_textures(textures) {
        Ok((first, run)) => edit(editor, |l, _| {
            if let Some(s) = l.points.get_mut(point).and_then(|p| p.section.as_mut()) {
                s.road.texture = first;
                s.run = run;
            }
        }),
        Err(why) => editor.refuse(format!("not changed: {why}")),
    }
}

/// `preset` laid on the section at `point`, its pictures all in the stage's table.
pub(super) fn lay_now(
    editor: &mut Editor,
    preset: &RoadPreset,
    point: usize,
) -> Result<(), String> {
    let section =
        section_at(editor, point).ok_or("no section starts at the point the preset was for")?;
    let laid = preset
        .laid_on(section, &slot_table(editor))
        .map_err(|e| e.0)?;
    edit(editor, |l, _| {
        if let Some(p) = l.points.get_mut(point) {
            p.section = Some(laid);
        }
    });
    Ok(())
}

/// The road at `point` made as `preset` says (or, when its textures are asked for, made when the
/// stage has them).
fn lay(editor: &mut Editor, preset: &RoadPreset, point: usize) -> Result<String, String> {
    let section = section_at(editor, point).ok_or("no section starts at this point")?;
    preset.check().map_err(|e| e.0)?;
    let missing = preset.missing(&slot_table(editor));
    let template = section.road.texture;
    match add_missing(editor, missing, template)? {
        Added::Asked(n) => {
            wait_for(editor, Laying::Road(preset.clone(), point), template);
            Ok(format!(
                "{n} texture(s) asked for \"{}\": the road is laid when the stage has them",
                preset.name
            ))
        }
        Added::Now(n) => {
            lay_now(editor, preset, point)?;
            Ok(format!(
                "the road is laid as \"{}\"{}",
                preset.name,
                match n {
                    0 => String::new(),
                    1 => " (1 texture added to the stage)".to_owned(),
                    n => format!(" ({n} textures added to the stage)"),
                }
            ))
        }
    }
}

/// The run the picked faces make: their textures in order along the road and how they lie.
fn run_of_picked(editor: &Editor) -> Result<rc2k_core::stage_edit::road_picked::PickedRun, String> {
    let faces = picked(editor);
    if faces.is_empty() {
        return Err(
            "pick the road's faces first (Move tool: click a face, shift-click more): a row of faces one after \
             another along the road, one round of the pattern"
                .to_owned(),
        );
    }
    let route = route_faces(&editor.image);
    let rank = |f: u32| route.iter().position(|&r| r == f);
    run_of_faces(&editor.image, &faces, &rank).map_err(|e| e.0)
}

/// The "Road run" rows of the section at `point`: the pictures laid along the road in turn, to add,
/// move, take away or take from the picked faces, and the road presets under them.
pub(super) fn run_band(ui: &Ui, editor: &mut Editor, section: &RoadSection, point: usize) {
    let textures = section.run.textures(section.road.texture);
    let table = editor.texture_table();
    let mut next = textures.clone();
    let mut changed = false;
    if let Some(_table) = super::lines_over_ui::band(ui, "section", "Road run") {
        super::lines_over_ui::row(ui, "Pictures", || {
            ui.text(format!(
                "{} of {MOST_RUN}, laid in turn along the road",
                textures.len()
            ));
        });
        for (n, &texture) in textures.iter().enumerate() {
            super::lines_over_ui::row(ui, &format!("{}", n + 1), || {
                super::lines::look_thumb(ui, editor, texture);
                ui.same_line();
                ui.group(|| {
                    let mut number = i32::from(texture);
                    ui.set_next_item_width(ui.current_font_size() * 5.0);
                    ui.input_int("##runnumber", &mut number);
                    if ui.is_item_deactivated_after_edit() {
                        match line_tool::listed_texture(&table, number) {
                            Some(t) => {
                                next[n] = t;
                                changed = true;
                            }
                            None => editor.refuse(format!(
                                "not changed: the stage's list has no texture {number}"
                            )),
                        }
                    }
                    if ui.small_button("Up") && n > 0 {
                        next.swap(n, n - 1);
                        changed = true;
                    }
                    ui.same_line();
                    if ui.small_button("Down") && n + 1 < next.len() {
                        next.swap(n, n + 1);
                        changed = true;
                    }
                    ui.same_line();
                    if ui.small_button("Remove") && next.len() > 1 {
                        next.remove(n);
                        changed = true;
                    }
                });
            });
        }
        super::lines_over_ui::row(ui, "Add", || {
            let chosen = editor.chosen_texture.filter(|&t| t != 0);
            if super::greyed::unless(
                ui,
                chosen
                    .is_none()
                    .then_some("click a texture in the Textures window first"),
                || ui.button("The chosen texture"),
            ) && let Some(t) = chosen
            {
                if next.len() < MOST_RUN {
                    next.push(t);
                    changed = true;
                } else {
                    editor.refuse(format!(
                        "not changed: a run has {MOST_RUN} pictures at the most"
                    ));
                }
            }
            ui.same_line();
            if ui.button("From faces") {
                match run_of_picked(editor) {
                    Ok(picked) => {
                        let order = picked.order;
                        next = picked.textures;
                        changed = true;
                        edit(editor, |l, _| {
                            if let Some(s) =
                                l.points.get_mut(point).and_then(|p| p.section.as_mut())
                            {
                                s.road.kind = rc2k_core::stage_edit::placement::kind_with_order(
                                    s.road.kind,
                                    order,
                                );
                            }
                        });
                    }
                    Err(why) => editor.refuse(format!("not changed: {why}")),
                }
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    "Take the run from the picked faces: pick a row of faces one after another along the road (Move tool), one round of the pattern. Their pictures are read in order along the road and the section lays them so, the first as the road's own; the faces' turn is kept.",
                );
            }
        });
    }
    if changed {
        put_run(editor, point, &next);
    }
    presets(ui, editor, section, point);
}

/// The room a look's pictures take, in font sizes, and the room round it.
const CELL_EMS: f32 = 1.5;
const GAP_EMS: f32 = 0.4;
const HOVER_RIM: [f32; 4] = [1.0, 1.0, 1.0, 0.8];
const EMPTY_CELL: [f32; 4] = [0.2, 0.2, 0.2, 1.0];

/// The looks as rows: a strip of the look's pictures in order, its whole name beside it, wrapped to
/// the panel's width. The one clicked, if any.
pub(super) fn picture_grid(ui: &Ui, presets: &[&RoadPreset]) -> Option<usize> {
    noted_grid(ui, presets, &[])
}

/// `picture_grid` with what each look's hover says under its name (`notes`, by place; a look past
/// them says what its pictures are).
fn noted_grid(ui: &Ui, presets: &[&RoadPreset], notes: &[String]) -> Option<usize> {
    let size = ui.current_font_size();
    let side = size * CELL_EMS;
    let gap = size * GAP_EMS;
    let total = ui.content_region_avail()[0];
    let line_height = ui.text_line_height();
    let mut clicked = None;
    for (n, preset) in presets.iter().enumerate() {
        // The strip is at most two rows of four.
        let per_row = 4usize;
        let strip_w = side * per_row.min(preset.pictures.len()) as f32;
        let strip_rows = preset.pictures.len().div_ceil(per_row);
        let lines = super::status::wrap(ui, &preset.name, (total - strip_w - gap * 2.0).max(side));
        let row_h = (side * strip_rows as f32).max(line_height * lines.len() as f32);
        let pos = ui.cursor_screen_pos();
        let _id = ui.push_id(n as i32);
        for (k, picture) in preset.pictures.iter().enumerate() {
            let at = [
                pos[0] + side * (k % per_row) as f32,
                pos[1] + side * (k / per_row) as f32,
            ];
            match super::thumbs::look(&picture.texture) {
                super::thumbs::Look::Ready {
                    page,
                    top_left,
                    bottom_right,
                } => {
                    ui.set_cursor_screen_pos(at);
                    ui.image_config(page, [side, side])
                        .uv0(top_left)
                        .uv1(bottom_right)
                        .build();
                }
                _ => ui
                    .get_window_draw_list()
                    .add_rect(at, [at[0] + side, at[1] + side], EMPTY_CELL)
                    .filled(true)
                    .build(),
            }
        }
        ui.set_cursor_screen_pos(pos);
        let pressed = ui.invisible_button("##look", [total, row_h]);
        let hovered = ui.is_item_hovered();
        let list = ui.get_window_draw_list();
        if hovered {
            list.add_rect(
                pos,
                [pos[0] + strip_w, pos[1] + side * strip_rows as f32],
                HOVER_RIM,
            )
            .thickness(1.5)
            .build();
        }
        let top = pos[1] + (row_h - line_height * lines.len() as f32) / 2.0;
        for (k, line) in lines.iter().enumerate() {
            list.add_text(
                [pos[0] + strip_w + gap, top + k as f32 * line_height],
                [0.9, 0.9, 0.9, 1.0],
                line,
            );
        }
        if hovered {
            let note = notes.get(n).cloned().unwrap_or_else(|| preset.describe());
            super::hint::tip(ui, format!("{}\n{note}", preset.name));
        }
        if pressed {
            clicked = Some(n);
        }
        ui.set_cursor_screen_pos([pos[0], pos[1] + row_h + gap]);
    }
    ui.dummy([0.0, 0.0]);
    clicked
}

/// The ready-made road looks: the hand-picked favourites, then the game's own stages' looks by
/// region (read from the install the first time, a note while they are). The one clicked, if any.
fn ready_made(ui: &Ui, panel: &mut RoadPanel) -> Option<RoadPreset> {
    let mut chosen = None;
    ui.text_disabled("Favourites");
    let made = built_in();
    {
        let members: Vec<&RoadPreset> = made.iter().map(|b| &b.preset).collect();
        let _id = ui.push_id("ready");
        if let Some(at) = picture_grid(ui, &members) {
            chosen = Some(members[at].clone());
        }
    }
    ui.text_disabled("From the game's stages");
    match panel.game.shown() {
        Shown::Reading => ui.text_disabled("reading the game's stages..."),
        Shown::Failed(why) => ui.text_colored(NOTICE, format!("not read: {why}")),
        Shown::Ready(groups) => {
            if groups.is_empty() {
                ui.text_disabled("none found");
            }
            for group in groups {
                let _id = ui.push_id(group.region);
                if !ui.collapsing_header(
                    format!("{} ({})", group.region, group.looks.len()),
                    TreeNodeFlags::empty(),
                ) {
                    continue;
                }
                let members: Vec<&RoadPreset> = group.looks.iter().map(|l| &l.preset).collect();
                let notes: Vec<String> = group.looks.iter().map(Listed::describe).collect();
                if let Some(at) = noted_grid(ui, &members, &notes) {
                    chosen = Some(members[at].clone());
                }
            }
        }
    }
    chosen
}

/// Every road look by its name: the ready-made ones (favourites, then the game's stages' as far
/// as they are read), the player's and the mods'.
#[cfg(feature = "remote")]
fn every_look(editor: &mut Editor) -> Vec<RoadPreset> {
    let mut all: Vec<RoadPreset> = built_in().into_iter().map(|b| b.preset).collect();
    let mut panel = std::mem::take(&mut editor.lines.road_presets);
    for group in panel.game.groups() {
        all.extend(group.looks.iter().map(|l| l.preset.clone()));
    }
    all.extend(panel.loaded().file.presets.clone());
    editor.lines.road_presets = panel;
    let shipped = editor
        .lines
        .presets
        .shipped
        .get_or_insert_with(super::mod_presets::read_all);
    for s in shipped.iter() {
        if let Ok(p) = &s.result {
            all.extend(p.roads.clone());
        }
    }
    all
}

/// The ready-made, the player's and the mods' road looks as lists of pictures (a run is a run along a
/// stream as well as along a road); the one clicked, if any. `id` keeps the lists apart from others
/// on the panel.
pub(super) fn looks_to_choose(ui: &Ui, editor: &mut Editor, id: &str) -> Option<RoadPreset> {
    let _id = ui.push_id(id);
    let mut panel = std::mem::take(&mut editor.lines.road_presets);
    let mut chosen: Option<RoadPreset> = ready_made(ui, &mut panel);
    let mine: Vec<RoadPreset> = panel.loaded().file.presets.clone();
    if !mine.is_empty() {
        ui.text_disabled("Yours");
        let members: Vec<&RoadPreset> = mine.iter().collect();
        let _id = ui.push_id("yours");
        if let Some(at) = picture_grid(ui, &members) {
            chosen = Some(members[at].clone());
        }
    }
    editor.lines.road_presets = panel;
    let shipped: Vec<(String, Vec<RoadPreset>)> = editor
        .lines
        .presets
        .shipped
        .get_or_insert_with(super::mod_presets::read_all)
        .iter()
        .filter_map(|s| match &s.result {
            Ok(p) if !p.roads.is_empty() => Some((s.mod_id.clone(), p.roads.clone())),
            _ => None,
        })
        .collect();
    for (mod_id, members) in shipped {
        ui.text_disabled(format!("From the mod {mod_id}"));
        let refs: Vec<&RoadPreset> = members.iter().collect();
        let _id = ui.push_id(format!("mod {mod_id}").as_str());
        if let Some(at) = picture_grid(ui, &refs) {
            chosen = Some(members[at].clone());
        }
    }
    chosen
}

/// A preset made, kept and said, or why not.
fn finish_save(panel: &mut RoadPanel, did: Result<(), String>) {
    match did {
        Ok(()) => {
            panel.note = format!("preset \"{}\" saved", panel.name.trim());
            panel.name.clear();
            panel.save();
        }
        Err(why) => panel.note = why,
    }
}

/// The road presets under the run's rows: the ready-made ones, the mods' and the player's, and saving
/// the run (from the section or from picked faces).
fn presets(ui: &Ui, editor: &mut Editor, section: &RoadSection, point: usize) {
    if !ui.collapsing_header("Road looks", TreeNodeFlags::empty()) {
        return;
    }
    let mut panel = std::mem::take(&mut editor.lines.road_presets);
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        "A road look lays a run of pictures along the road, one after another.",
        "A road look is a run of pictures laid one after another along the road, round again: the \
         way the game's dirt roads are laid. A picture the stage lacks is added to the stage (in a \
         stage of a mod).",
    );
    let mut chosen: Option<RoadPreset> = ready_made(ui, &mut panel);
    ui.separator();
    ui.text("Yours:");
    if let Some(why) = panel.loaded().refused.clone() {
        ui.text_colored(NOTICE, why);
    }
    let mine: Vec<RoadPreset> = panel.loaded().file.presets.clone();
    if mine.is_empty() {
        ui.text_disabled("none yet: save the section's road look below.");
    }
    {
        let members: Vec<&RoadPreset> = mine.iter().collect();
        let _id = ui.push_id("yours");
        if let Some(at) = picture_grid(ui, &members) {
            chosen = Some(members[at].clone());
        }
    }
    // What the mods in force ship, under their names.
    let shipped: Vec<(String, Vec<RoadPreset>, Option<String>)> = editor
        .lines
        .presets
        .shipped
        .get_or_insert_with(super::mod_presets::read_all)
        .iter()
        .filter_map(|s| match &s.result {
            Ok(p) if p.roads.is_empty() => None,
            Ok(p) => Some((s.mod_id.clone(), p.roads.clone(), None)),
            Err(why) => Some((s.mod_id.clone(), Vec::new(), Some(why.clone()))),
        })
        .collect();
    for (mod_id, members, why) in shipped {
        ui.text_disabled(format!("From the mod {mod_id}:"));
        if let Some(why) = why {
            ui.text_colored(NOTICE, format!("not read: {why}"));
        }
        let refs: Vec<&RoadPreset> = members.iter().collect();
        let _id = ui.push_id(format!("mod {mod_id}").as_str());
        if let Some(at) = picture_grid(ui, &refs) {
            chosen = Some(members[at].clone());
        }
    }
    let mut ask = false;
    if !mine.is_empty() && ui.collapsing_header("Rename or delete yours", TreeNodeFlags::empty()) {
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
        ui.open_popup("Delete road preset");
    }
    if let Some((at, text)) = &mut panel.rename {
        let at = *at;
        ui.set_next_item_width(ui.current_font_size() * 10.0);
        ui.input_text("##rename road preset", text).build();
        ui.same_line();
        let mut done = None;
        if ui.button("Rename it") {
            done = Some(text.trim().to_owned());
        }
        ui.same_line();
        let cancel = ui.button("Cancel##rename");
        if let Some(name) = done {
            match panel.loaded().file.rename(at, &name) {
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
    ui.popup("Delete road preset", || {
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
    ui.input_text("##new road preset", &mut panel.name).build();
    if ui.button("From this road") {
        let did = RoadPreset::of_section(panel.name.trim(), section, &|t| picture_of(editor, t))
            .and_then(|p| panel.loaded().file.add(p));
        finish_save(&mut panel, did.map_err(|e| e.0));
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Keeps the section's run of pictures as it is now (the road's own first).",
        );
    }
    ui.same_line();
    if ui.button("From picked faces") {
        let did = run_of_picked(editor)
            .and_then(|run| {
                RoadPreset::of_textures(panel.name.trim(), &run.textures, Some(run.order), &|t| {
                    picture_of(editor, t)
                })
                .map_err(|e| e.0)
            })
            .and_then(|p| panel.loaded().file.add(p).map_err(|e| e.0));
        finish_save(&mut panel, did);
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Pick a row of road faces one after another along the road (Move tool), one round of the pattern: their pictures are kept in order along the road, with the turn they lie in.",
        );
    }
    if !panel.note.is_empty() {
        ui.text_disabled(&panel.note);
    }
    drop(_wrap);
    editor.lines.road_presets = panel;
    if let Some(preset) = chosen {
        match lay(editor, &preset, point) {
            Ok(done) => editor.message = done,
            Err(why) => editor.refuse(format!("not changed: {why}")),
        }
    }
}

/// The game's stages' looks as the list has them (asked for when they were not yet): how many in
/// each region and their names, or that they are being read.
#[cfg(feature = "remote")]
fn game_looks_said(editor: &mut Editor) -> String {
    match editor.lines.road_presets.game.shown() {
        Shown::Reading => "reading the game's stages".to_owned(),
        Shown::Failed(why) => format!("not read: {why}"),
        Shown::Ready(groups) => groups
            .iter()
            .map(|g| {
                let names: Vec<&str> = g.looks.iter().map(|l| l.preset.name.as_str()).collect();
                format!("{} ({}): {}", g.region, g.looks.len(), names.join("; "))
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// The remote test driver's buttons for the road runs: `road-run T1 T2 ..` sets the chosen point's
/// section's run, `road-preset NAME` lays a preset (ready-made, the game's stages', yours or a
/// mod's) on it, `road-save NAME` keeps the section's run as one of yours, `road-looks` says the
/// game's stages' looks.
#[cfg(feature = "remote")]
pub(super) fn probe(editor: &mut Editor, what: &str) -> Option<String> {
    let (command, rest) = what.split_once(' ').unwrap_or((what, ""));
    if command == "road-looks" {
        return Some(game_looks_said(editor));
    }
    if !matches!(command, "road-run" | "road-preset" | "road-save") {
        return None;
    }
    let Some(&point) = editor.lines.selected.iter().next() else {
        return Some("choose a point of a road line first".to_owned());
    };
    let Some(section) = section_at(editor, point) else {
        return Some("no section starts at the chosen point".to_owned());
    };
    Some(match command {
        "road-run" => {
            let textures: Result<Vec<u16>, _> = rest.split_whitespace().map(str::parse).collect();
            match textures {
                Ok(t) => {
                    put_run(editor, point, &t);
                    editor.message.clone()
                }
                Err(_) => "road-run T1 T2 ..: texture numbers".to_owned(),
            }
        }
        "road-save" => {
            let mut panel = std::mem::take(&mut editor.lines.road_presets);
            let did = RoadPreset::of_section(rest.trim(), &section, &|t| picture_of(editor, t))
                .and_then(|p| panel.loaded().file.add(p))
                .map_err(|e| e.0);
            panel.name = rest.trim().to_owned();
            finish_save(&mut panel, did);
            let note = panel.note.clone();
            editor.lines.road_presets = panel;
            note
        }
        _ => {
            let all = every_look(editor);
            match all.into_iter().find(|p| p.name == rest.trim()) {
                Some(preset) => match lay(editor, &preset, point) {
                    Ok(done) => done,
                    Err(why) => format!("not changed: {why}"),
                },
                None => format!("no road preset \"{}\"", rest.trim()),
            }
        }
    })
}
