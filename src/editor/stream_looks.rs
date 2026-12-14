//! The Lines tool's stream pictures: the water, the bed and the banks each have a picture and a run
//! of more pictures laid in turn along the stream (the way a road's run is), which a road look (a
//! ready-made, the player's or a mod's) can lay in one click.

use super::lines::{current, edit, look_picker, look_thumb};
use super::preset_pictures::{Added, add_missing, slot_table};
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
use rc2k_core::stage_edit::stream_look::{StreamLook, built_in_stream};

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

/// The ready-made looks of whole streams, the game's own, as rows of pictures; a click lays one on
/// the water, bed and banks (the pictures the stage lacks are asked for first).
pub(super) fn whole_looks(ui: &Ui, editor: &mut Editor, stream: Stream) {
    if !ui.collapsing_header("Ready-made stream looks", TreeNodeFlags::empty()) {
        return;
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(
        "The water, bed and banks of the game's own streams, laid in one click (the pictures are \
         shown water first, then bed, then banks).",
    );
    let made = built_in_stream();
    let overviews: Vec<RoadPreset> = made.iter().map(StreamLook::overview).collect();
    let members: Vec<&RoadPreset> = overviews.iter().collect();
    let Some(at) = super::road_presets::picture_grid(ui, &members) else {
        return;
    };
    let look = &made[at];
    let template = stream.bed.texture;
    let result = match look
        .check()
        .map_err(|e| e.0)
        .and_then(|()| add_missing(editor, look.missing(&slot_table(editor)), template))
    {
        Ok(Added::Asked(n)) => {
            wait_for(editor, Laying::WholeStream(look.clone()), template);
            Ok(format!(
                "{n} texture(s) asked for \"{}\": the stream is laid when the stage has them",
                look.name
            ))
        }
        Ok(Added::Now(_)) => {
            lay_whole_now(editor, look).map(|()| format!("the stream is laid as \"{}\"", look.name))
        }
        Err(why) => Err(why),
    };
    match result {
        Ok(done) => editor.message = done,
        Err(why) => editor.refuse(format!("not changed: {why}")),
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
