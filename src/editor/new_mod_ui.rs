//! The shelf's "New mod..." button: a small window that asks for the new mod's id and name and
//! whether it has a program, and makes the mod with the rule every way of making a mod uses
//! (`mods::new_mod`). The mod made becomes the one the editor saves into.

use super::state::Editor;
use crate::platform::ffi::imgui::ui::{Key, Ui};

const TITLE: &str = "New mod";

/// The button, as wide as the shelf. It opens the window with the id the Mod field holds.
pub(super) fn button(ui: &Ui, editor: &mut Editor) {
    if ui.button_with_size("New mod...", [ui.content_region_avail()[0], 0.0]) {
        editor.new_mod = Some(rc2k_core::mods::new_mod_form::Form {
            id: editor.mod_id.clone(),
            ..Default::default()
        });
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "Make a mod: its folder in the mods folder, with a manifest; with a program, also a Rust project that builds it",
        );
    }
}

/// The window, while the button's form is open.
pub(super) fn window(ui: &Ui, editor: &mut Editor) {
    if editor.new_mod.is_some() && !ui.is_popup_open(TITLE) {
        ui.open_popup(TITLE);
    }
    let Some(mut form) = editor.new_mod.clone() else {
        return;
    };
    let mut make = false;
    let mut cancel = false;
    ui.modal_popup(TITLE, || {
        if ui.input_text("Id", &mut form.id).build() | ui.input_text("Name", &mut form.name).build()
        {
            form.refusal.clear();
        }
        super::hint::note(
            ui,
            "The id names the mod's folder.",
            "Lower-case letters, digits, - and _. The name is what the game's Mods page shows; left empty, it is the id.",
        );
        ui.checkbox("With a program", &mut form.program);
        super::hint::note(
            ui,
            "A program is code the mod runs in the game.",
            "A Rust project that builds the program is made in the game's mod_sources folder, with a build script that puts the program into the mod. Building it needs Rust (rustup).",
        );
        if !form.refusal.is_empty() {
            ui.text_wrapped(&form.refusal);
        }
        make = ui.button("Make the mod");
        ui.same_line();
        cancel = ui.button("Cancel") || ui.is_key_pressed(Key::Escape);
        if make || cancel {
            ui.close_current_popup();
        }
    });
    if !make && !cancel && !ui.is_popup_open(TITLE) {
        // Closed by the popup's own Escape.
        cancel = true;
    }
    if cancel {
        editor.new_mod = None;
        editor.escape_eaten = true;
        return;
    }
    if make {
        form.id = form.id.trim().to_owned();
        match super::save::make_mod(&form.request(true)) {
            Ok(made) => {
                editor.mod_id = made.new.id.to_string();
                // The new stage's form lists the mods again, with this one.
                editor.form.mods_read = false;
                editor.message = made.text();
                editor.new_mod = None;
                return;
            }
            Err(why) => form.refusal = format!("No mod was made: {why}"),
        }
    }
    editor.new_mod = Some(form);
}
