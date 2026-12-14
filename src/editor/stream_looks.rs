//! The Lines tool's stream pictures: the water, the bed and the banks each have a picture and a run
//! of more pictures laid in turn along the stream (the way a road's run is), which a road look (a
//! ready-made, the player's or a mod's) can lay in one click.

use super::lines::{current, edit, look_picker, look_thumb};
use super::preset_pictures::{Added, add_missing, picture_of, slot_table};
use super::state::Editor;
use super::texture_pick::PickTarget;
use super::wall_presets::{Laying, wait_for};
use crate::platform::ffi::imgui::ui::{TreeNodeFlags, Ui};
use rc2k_core::stage_edit::line_tool;
use rc2k_core::stage_edit::lines::Spec;
use rc2k_core::stage_edit::look::Look;
use rc2k_core::stage_edit::road_preset::RoadPreset;
use rc2k_core::stage_edit::road_sections::MOST_RUN;
use rc2k_core::stage_edit::stream::{Stream, StreamPart};
use rc2k_core::stage_edit::stream_look::{MOST_BYTES, StreamLook, StreamLookFile, built_in_stream};
use std::path::PathBuf;

/// `preset` laid along `part` of the stream line being edited, its pictures all in the stage's table.
pub(super) fn lay_now(
    editor: &mut Editor,
    preset: &RoadPreset,
    part: StreamPart,
) -> Result<(), String> {
    let Some(Spec::Stream(stream)) = current(editor).map(|l| l.spec) else {
        return Err("no stream line is being edited".to_owned());
    };
    let textures = preset.textures_in(&slot_table(editor)).map_err(|e| e.0)?;
    let laid = stream.with_textures(part, &textures).map_err(|e| e.0)?;
    edit(editor, |l, _| l.spec = Spec::Stream(laid));
    Ok(())
}

/// `look` laid along the water, bed and banks of the stream line being edited, its pictures all in
/// the stage's table.
pub(super) fn lay_whole_now(editor: &mut Editor, look: &StreamLook) -> Result<(), String> {
    let Some(Spec::Stream(stream)) = current(editor).map(|l| l.spec) else {
        return Err("no stream line is being edited".to_owned());
    };
    let laid = look.laid_on(stream, &slot_table(editor)).map_err(|e| e.0)?;
    edit(editor, |l, _| l.spec = Spec::Stream(laid));
    Ok(())
}

const FILE: &[u8] = b"var\\rc2k_stream_presets.toml";
const NOTICE: [f32; 4] = [1.0, 0.75, 0.25, 1.0];

/// What the panel keeps between frames: the player's saved stream looks and the rows' state.
#[derive(Default)]
pub struct StreamPanel {
    /// The player's looks as the file holds them, once read.
    loaded: Option<Loaded>,
    name: String,
    /// The look being renamed and the new name.
    rename: Option<(usize, String)>,
    /// The look asked to be deleted, until it is answered.
    deleting: Option<usize>,
    /// What the last thing done said.
    note: String,
}

struct Loaded {
    file: StreamLookFile,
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
        file: StreamLookFile::default(),
        refused,
    };
    match opened {
        Ok(text) => match StreamLookFile::parse(&text) {
            Ok(file) => Loaded {
                file,
                refused: None,
            },
            Err(why) => empty(Some(format!(
                "var/rc2k_stream_presets.toml is not read: {}",
                why.0
            ))),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => empty(None),
        Err(e) => empty(Some(format!(
            "var/rc2k_stream_presets.toml cannot be read: {e}"
        ))),
    }
}

impl StreamPanel {
    fn loaded(&mut self) -> &mut Loaded {
        self.loaded.get_or_insert_with(read)
    }

    /// The file written (a change to the player's looks made and kept), unless it was refused.
    fn save(&mut self) {
        let Some(loaded) = &self.loaded else {
            return;
        };
        if loaded.refused.is_some() {
            self.note = "the looks are not saved: their file is not one this program reads (fix \
                         or delete it)"
                .to_owned();
            return;
        }
        let written = loaded.file.to_text().map_err(|e| e.0).and_then(|text| {
            crate::files::write_file::write_whole_atomic(&path(), text.as_bytes())
                .map_err(|e| e.to_string())
        });
        if let Err(why) = written {
            crate::program_log::log(&format!("editor: var/rc2k_stream_presets.toml: {why}"));
            self.note = format!("the looks were not written: {why}");
        }
    }

    /// A look made, kept and said, or why not.
    fn finish_save(&mut self, did: Result<(), String>) {
        match did {
            Ok(()) => {
                self.note = format!("stream look \"{}\" saved", self.name.trim());
                self.name.clear();
                self.save();
            }
            Err(why) => self.note = why,
        }
    }
}

/// The look the stream line being edited makes, called `name`, kept as one of the player's.
#[cfg(feature = "remote")]
fn save_current(editor: &mut Editor, name: &str) -> Result<(), String> {
    let Some(Spec::Stream(stream)) = current(editor).map(|l| l.spec) else {
        return Err("no stream line is being edited".to_owned());
    };
    let look = StreamLook::of_stream(name, &stream, &|t| picture_of(editor, t)).map_err(|e| e.0)?;
    let mut panel = std::mem::take(&mut editor.lines.stream_presets);
    let did = panel.loaded().file.add(look).map_err(|e| e.0);
    panel.name = name.to_owned();
    panel.finish_save(did.clone());
    editor.lines.stream_presets = panel;
    did
}

/// Every stream look there is (ready-made, the player's, the mods'), for the remote driver.
#[cfg(feature = "remote")]
fn all_looks(editor: &mut Editor) -> Vec<StreamLook> {
    let mut all = built_in_stream();
    let mut panel = std::mem::take(&mut editor.lines.stream_presets);
    all.extend(panel.loaded().file.looks.clone());
    editor.lines.stream_presets = panel;
    for s in editor
        .lines
        .presets
        .shipped
        .get_or_insert_with(super::mod_presets::read_all)
        .iter()
    {
        if let Ok(p) = &s.result {
            all.extend(p.streams.clone());
        }
    }
    all
}

/// The remote test driver's buttons for the stream looks: `stream-save NAME` keeps the stream line's
/// pictures as one of the player's, `stream-look NAME` lays a look (ready-made, the player's or a
/// mod's) on the stream line, `stream-looks` lists them.
#[cfg(feature = "remote")]
pub(super) fn probe(editor: &mut Editor, what: &str) -> Option<String> {
    let (command, rest) = what.split_once(' ').unwrap_or((what, ""));
    match command {
        "stream-save" => Some(match save_current(editor, rest.trim()) {
            Ok(()) => format!("stream look \"{}\" saved", rest.trim()),
            Err(why) => format!("not saved: {why}"),
        }),
        "stream-looks" => Some(
            all_looks(editor)
                .iter()
                .map(|l| l.name.as_str())
                .collect::<Vec<_>>()
                .join(" | "),
        ),
        "stream-look" => Some(
            match all_looks(editor)
                .into_iter()
                .find(|l| l.name == rest.trim())
            {
                Some(look) => match lay_look(editor, &look) {
                    Ok(done) => done,
                    Err(why) => format!("not changed: {why}"),
                },
                None => format!("no stream look \"{}\"", rest.trim()),
            },
        ),
        _ => None,
    }
}

/// `look` laid on the whole stream (the pictures the stage lacks are asked for first).
fn lay_look(editor: &mut Editor, look: &StreamLook) -> Result<String, String> {
    let Some(Spec::Stream(stream)) = current(editor).map(|l| l.spec) else {
        return Err("no stream line is being edited".to_owned());
    };
    look.check().map_err(|e| e.0)?;
    let template = stream.bed.texture;
    match add_missing(editor, look.missing(&slot_table(editor)), template)? {
        Added::Asked(n) => {
            wait_for(editor, Laying::WholeStream(look.clone()), template);
            Ok(format!(
                "{n} texture(s) asked for \"{}\": the stream is laid when the stage has them",
                look.name
            ))
        }
        Added::Now(_) => {
            lay_whole_now(editor, look)?;
            Ok(format!("the stream is laid as \"{}\"", look.name))
        }
    }
}

/// The stream looks as rows of pictures (water first, then bed, then banks): the program's own, the
/// mods' and the player's, which a click lays on the water, bed and banks (the pictures the stage
/// lacks are asked for first), and saving the stream's pictures as a look.
pub(super) fn whole_looks(ui: &Ui, editor: &mut Editor, stream: Stream) {
    if !ui.collapsing_header("Stream looks", TreeNodeFlags::empty()) {
        return;
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(
        "The water, bed and banks laid in one click (the pictures are shown water first, then bed, \
         then banks).",
    );
    let mut panel = std::mem::take(&mut editor.lines.stream_presets);
    let mut chosen: Option<StreamLook> = None;
    let grid = |ui: &Ui, id: &str, looks: &[StreamLook]| -> Option<StreamLook> {
        let overviews: Vec<RoadPreset> = looks.iter().map(StreamLook::overview).collect();
        let members: Vec<&RoadPreset> = overviews.iter().collect();
        let _id = ui.push_id(id);
        super::road_presets::picture_grid(ui, &members).map(|at| looks[at].clone())
    };
    ui.text_disabled("Ready-made");
    chosen = chosen.or(grid(ui, "ready", &built_in_stream()));
    ui.separator();
    ui.text("Yours:");
    if let Some(why) = panel.loaded().refused.clone() {
        ui.text_colored(NOTICE, why);
    }
    let mine: Vec<StreamLook> = panel.loaded().file.looks.clone();
    if mine.is_empty() {
        ui.text_disabled("none yet: save the stream's pictures below.");
    }
    chosen = chosen.or(grid(ui, "yours", &mine));
    // What the mods in force ship, under their names.
    let shipped: Vec<(String, Vec<StreamLook>, Option<String>)> = editor
        .lines
        .presets
        .shipped
        .get_or_insert_with(super::mod_presets::read_all)
        .iter()
        .filter_map(|s| match &s.result {
            Ok(p) if p.streams.is_empty() => None,
            Ok(p) => Some((s.mod_id.clone(), p.streams.clone(), None)),
            Err(why) => Some((s.mod_id.clone(), Vec::new(), Some(why.clone()))),
        })
        .collect();
    for (mod_id, members, why) in shipped {
        ui.text_disabled(format!("From the mod {mod_id}:"));
        if let Some(why) = why {
            ui.text_colored(NOTICE, format!("not read: {why}"));
        }
        chosen = chosen.or(grid(ui, &format!("mod {mod_id}"), &members));
    }
    let mut ask = false;
    if !mine.is_empty() && ui.collapsing_header("Rename or delete yours", TreeNodeFlags::empty()) {
        for (at, look) in mine.iter().enumerate() {
            let _id = ui.push_id(1000 + at as i32);
            ui.text(&look.name);
            ui.same_line();
            if ui.small_button("Rename") {
                panel.rename = Some((at, look.name.clone()));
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
        ui.open_popup("Delete stream look");
    }
    if let Some((at, text)) = &mut panel.rename {
        let at = *at;
        ui.set_next_item_width(ui.current_font_size() * 10.0);
        ui.input_text("##rename stream look", text).build();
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
                    panel.note = format!("stream look renamed \"{name}\"");
                    panel.rename = None;
                    panel.save();
                }
                Err(why) => panel.note = why.0,
            }
        } else if cancel {
            panel.rename = None;
        }
    }
    ui.popup("Delete stream look", || {
        let name = panel
            .deleting
            .and_then(|at| panel.loaded().file.looks.get(at))
            .map(|l| l.name.clone())
            .unwrap_or_default();
        ui.text(format!("Delete the stream look \"{name}\"?"));
        if ui.button("Delete it")
            && let Some(at) = panel.deleting.take()
        {
            match panel.loaded().file.delete(at) {
                Ok(gone) => {
                    panel.note = format!("stream look \"{}\" deleted", gone.name);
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
    ui.text("Save as a new look:");
    ui.set_next_item_width(ui.current_font_size() * 10.0);
    ui.input_text("##new stream look", &mut panel.name).build();
    if ui.button("From this stream") {
        let did = StreamLook::of_stream(panel.name.trim(), &stream, &|t| picture_of(editor, t))
            .and_then(|l| panel.loaded().file.add(l))
            .map_err(|e| e.0);
        panel.finish_save(did);
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Keeps the pictures of the stream's water, bed and banks as they are now, each run in order (a part left to the ground's own picture cannot be kept).",
        );
    }
    if !panel.note.is_empty() {
        ui.text_disabled(&panel.note);
    }
    editor.lines.stream_presets = panel;
    if let Some(look) = chosen {
        match lay_look(editor, &look) {
            Ok(done) => editor.message = done,
            Err(why) => editor.refuse(format!("not changed: {why}")),
        }
    }
}

/// The stream's `part` made as `preset` says (its textures asked for first when the stage lacks them).
fn lay(editor: &mut Editor, preset: &RoadPreset, part: StreamPart) -> Result<String, String> {
    let Some(Spec::Stream(stream)) = current(editor).map(|l| l.spec) else {
        return Err("no stream line is being edited".to_owned());
    };
    preset.check().map_err(|e| e.0)?;
    let missing = preset.missing(&slot_table(editor));
    let template = stream.part(part).0.texture;
    match add_missing(editor, missing, template)? {
        Added::Asked(n) => {
            wait_for(editor, Laying::Stream(preset.clone(), part), template);
            Ok(format!(
                "{n} texture(s) asked for \"{}\": the stream's {} are laid when the stage has them",
                preset.name,
                part.name()
            ))
        }
        Added::Now(_) => {
            lay_now(editor, preset, part)?;
            Ok(format!(
                "the stream's {} are laid as \"{}\"",
                part.name(),
                preset.name
            ))
        }
    }
}

/// What a stream's picture of `part` is called in the panel, what a click on its button picks for and
/// what texture 0 is.
fn words(part: StreamPart) -> (&'static str, PickTarget, &'static str) {
    match part {
        StreamPart::Water => ("Water", PickTarget::StreamWater, "none chosen"),
        StreamPart::Bed => ("Bed", PickTarget::StreamBed, "the ground's own"),
        StreamPart::Banks => ("Banks", PickTarget::StreamBanks, "the ground's own"),
    }
}

/// The panel's rows for the picture of `part`: the first picture, the pictures after it laid in turn
/// along the stream, and the road looks to lay on it.
pub(super) fn part_rows(ui: &Ui, editor: &mut Editor, stream: Stream, part: StreamPart) {
    let (name, target, none) = words(part);
    let (look, run) = stream.part(part);
    let _id = ui.push_id(name);
    let set = |editor: &mut Editor, change: &dyn Fn(&mut Stream)| {
        edit(editor, |l, _| {
            if let Spec::Stream(mut s) = l.spec {
                change(&mut s);
                l.spec = Spec::Stream(s);
            }
        });
    };
    if part == StreamPart::Banks && stream.banks.is_none() {
        ui.text(format!("{name}: as the bed"));
        if ui.button("Banks of their own picture") {
            set(editor, &|s| s.banks = Some(s.bed));
        }
    } else {
        look_picker(ui, editor, target, name, none, look, |editor, look| {
            set(editor, &|s| match part {
                StreamPart::Water => s.water = look,
                StreamPart::Bed => s.bed = look,
                StreamPart::Banks => s.banks = Some(look),
            });
        });
        if part == StreamPart::Banks && ui.button("Banks as the bed##banksbed") {
            set(editor, &|s| {
                s.banks = None;
                s.banks_run = Default::default();
            });
        }
        if part != StreamPart::Water
            && look.texture != 0
            && ui.button("Use the ground's own picture")
        {
            set(editor, &|s| {
                let own = Look::default();
                match part {
                    StreamPart::Bed => {
                        s.bed = own;
                        s.bed_run = Default::default();
                    }
                    _ => {
                        s.banks = Some(own);
                        s.banks_run = Default::default();
                    }
                }
            });
        }
    }
    if look.texture == 0 && part != StreamPart::Water {
        return;
    }
    let table = editor.texture_table();
    let textures = run.textures(look.texture);
    let mut next = textures.clone();
    let mut changed = false;
    if textures.len() > 1 {
        ui.text_disabled(format!(
            "{} pictures laid in turn along the stream, round again",
            textures.len()
        ));
    }
    for (n, &texture) in textures.iter().enumerate().skip(1) {
        let _row = ui.push_id(n as i32);
        look_thumb(ui, editor, texture);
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
            if ui.small_button("Remove") {
                next.remove(n);
                changed = true;
            }
        });
    }
    let chosen = editor.chosen_texture.filter(|&t| t != 0);
    if super::greyed::unless(
        ui,
        chosen
            .is_none()
            .then_some("click a texture in the Textures window first"),
        || ui.button("Add the chosen texture to the run"),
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
    if changed {
        match stream.with_textures(part, &next) {
            Ok(laid) => edit(editor, |l, _| l.spec = Spec::Stream(laid)),
            Err(why) => editor.refuse(format!("not changed: {}", why.0)),
        }
    }
    if ui.collapsing_header("Ready-made and saved looks", TreeNodeFlags::empty()) {
        let _wrap = ui.push_text_wrap_pos(0.0);
        if let Some(preset) = super::road_presets::looks_to_choose(ui, editor, "stream looks") {
            match lay(editor, &preset, part) {
                Ok(done) => editor.message = done,
                Err(why) => editor.refuse(format!("not changed: {why}")),
            }
        }
    }
}
