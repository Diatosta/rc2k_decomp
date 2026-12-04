//! The stage's textures in the N panel: the list of the textures its faces use, put on the selected
//! faces or used for new ones, and the adding of textures from other stages or of a picture.

use super::panel::{looks_to_change, retexture_selected};
use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::race::faces::BYTE_TEXTURES;
use rc2k_core::stage_edit::describe::surface_name;

/// How many rows of textures the list shows before it scrolls.
const TEXTURE_ROWS: f32 = 7.0;

/// The surfaces the stage's textures have, once each in order.
fn stage_surfaces(editor: &Editor) -> Vec<u8> {
    let mut kinds: Vec<u8> = editor
        .textures
        .iter()
        .flat_map(|t| t.surfaces.iter().copied())
        .collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds
}

/// The surfaces as words.
pub(super) fn surface_words(kinds: &[u8]) -> String {
    if kinds.is_empty() {
        "unknown".to_owned()
    } else {
        kinds
            .iter()
            .map(|&k| surface_name(k))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The texture picker: the textures the stage's faces use, filtered by surface (a face's surface is the
/// one its texture has, so a surface is chosen by choosing a texture of it).
pub(super) fn textures_ui(ui: &Ui, editor: &mut Editor) {
    let kinds = stage_surfaces(editor);
    let mut names: Vec<String> = vec!["every surface".to_owned()];
    names.extend(kinds.iter().map(|&k| surface_name(k).to_owned()));
    let mut at = editor
        .surface_filter
        .and_then(|k| kinds.iter().position(|&x| x == k))
        .map_or(0, |p| p + 1);
    ui.set_next_item_width(ui.current_font_size() * 9.0);
    if ui.combo_simple_string("Surface", &mut at, &names) {
        editor.surface_filter = at.checked_sub(1).map(|p| kinds[p]);
    }
    let shown: Vec<_> = editor
        .textures
        .iter()
        .filter(|t| {
            editor
                .surface_filter
                .is_none_or(|k| t.surfaces.contains(&k))
        })
        .cloned()
        .collect();
    ui.child_window("textures")
        .size([0.0, ui.text_line_height_with_spacing() * TEXTURE_ROWS])
        .border(true)
        .build(ui, || {
            for t in &shown {
                let label = format!(
                    "texture {}: {}, {} face(s)##texture{}",
                    t.texture,
                    surface_words(&t.surfaces),
                    t.faces,
                    t.texture
                );
                if ui
                    .selectable_config(&label)
                    .selected(editor.chosen_texture == Some(t.texture))
                    .build()
                {
                    editor.chosen_texture = Some(t.texture);
                }
            }
        });
    let chosen = editor.chosen_texture;
    let selected = looks_to_change(editor).len();
    {
        let _off = ui.begin_disabled_with_cond(chosen.is_none() || selected == 0);
        if ui.button(format!("Put on the {selected} selected face(s)"))
            && let Some(t) = chosen
        {
            retexture_selected(editor, t);
        }
    }
    {
        let _off = ui.begin_disabled_with_cond(chosen.is_none());
        if ui.button("Use for new faces")
            && let Some(t) = chosen
        {
            editor.new_look.texture = t;
        }
        if ui.button("Show a face with it") {
            editor.look_at = chosen
                .and_then(|t| editor.textures.iter().find(|e| e.texture == t))
                .map(|e| e.example);
        }
    }
    ui.separator();
    ui.text(format!(
        "{} texture(s) in the stage's table ({} past the first {BYTE_TEXTURES})",
        editor.texture_table().iter().filter(|&&k| k != 0).count(),
        editor.extras.textures.len()
    ));
    ui.set_next_item_width(ui.current_font_size() * 5.0);
    ui.input_int("Add: stage", &mut editor.add_from.0);
    ui.set_next_item_width(ui.current_font_size() * 5.0);
    ui.input_int("texture", &mut editor.add_from.1);
    if ui.button("Add to the stage") {
        let (stage, texture) = editor.add_from;
        editor.add_texture = Some((stage.max(0) as u32, texture.max(0) as u32));
    }
    ui.set_next_item_width(ui.current_font_size() * 14.0);
    ui.input_text("Picture file", &mut editor.picture_path)
        .build();
    {
        let _off = ui.begin_disabled_with_cond(
            editor.chosen_texture.is_none() || !matches!(editor.target, Target::Stage(_)),
        );
        if ui.button("Add it as a texture") {
            editor.add_picture = Some(editor.picture_path.clone());
        }
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(
        "Your own picture (a PCX or PNG, at most 256 x 256, named as given or inside the mod's folder) \
         becomes a texture of a stage of the mod, with the surface of the texture chosen in the list. \
         A face's surface (tarmac, gravel, grass ...) is the one its texture has: put another texture on it to \
         change it. The scene shows a new texture at once. A stage of a mod may have more than 256 textures \
         (it is then saved in the extended course format): add one from another stage's table, then put it on \
         faces.",
    );
}
