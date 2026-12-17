//! Saving into a mod the editor did not make: the question asked first, and the line told after a
//! save about the mod it went into.

use super::state::Editor;
use crate::platform::ffi::imgui::ui::{Key, Ui};
use rc2k_core::mods::id::ModId;
use rc2k_core::stage_edit::mod_folder::{Standing, saved_line};

/// What the player was doing when the question was asked, to go on with it when it is answered yes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Resume {
    /// The Save button or Ctrl+S.
    Save,
    /// The new-stage form's Create button.
    Create,
    /// The Rallies window's Save or Delete (what waited is in `Editor::rallies`).
    Rally,
}

/// The question on screen: the mod it is about and what is resumed.
#[derive(Clone, Debug)]
pub(super) struct Ask {
    pub(super) mod_id: String,
    pub(super) name: String,
    pub(super) resume: Resume,
}

/// The display name of the mod `mod_id` when its folder is there and it was not made on this
/// machine (by the editor, the Mods page or `--new-mod`).
fn foreign_name(mod_id: &str) -> Option<String> {
    let root = super::save::mods_root().ok()?;
    let folder = root.join(mod_id);
    let text = super::save::read_text_limited(
        &folder.join("mod.toml"),
        rc2k_core::mods::MOST_MANIFEST_BYTES as u64,
    )
    .ok()?;
    if crate::mods::own_list::current().contains(mod_id) {
        return None;
    }
    let name = rc2k_core::mods::manifest::Manifest::parse(&text)
        .map_or_else(|_| mod_id.to_owned(), |m| m.name);
    Some(name)
}

/// The mod `mod_id`, which the player chose to save into, put in the list of the mods made on
/// this machine, so the question is not asked of it again. A list that cannot be written is told
/// in the program's log: the answer then holds for this session only.
fn make_own(mod_id: &str) {
    let added = ModId::new(mod_id)
        .map_err(|e| e.to_string())
        .and_then(|id| crate::mods::own_list::add(&crate::mods::own_list::file(), &id, false));
    if let Err(why) = added {
        crate::program_log::log(&format!(
            "editor: mods/{mod_id} is saved into, but is asked about again: {why}"
        ));
    }
}

/// Whether the save about to be made is held back to ask: the mod named in the panel is one the
/// editor did not make and the player has not said yes to it in this session. The question is then
/// put up (`resume` is what is done on yes).
pub(super) fn held_back(editor: &mut Editor, resume: Resume) -> bool {
    if editor.foreign_allowed.contains(&editor.mod_id) {
        return false;
    }
    let Some(name) = foreign_name(&editor.mod_id) else {
        return false;
    };
    editor.foreign_ask = Some(Ask {
        mod_id: editor.mod_id.clone(),
        name,
        resume,
    });
    editor.message = format!(
        "not saved yet: mods/{} was not made by the editor; answer the question",
        editor.mod_id
    );
    true
}

/// The question: save into the mod anyway, choose another name, or cancel (Escape).
pub(super) fn question(ui: &Ui, editor: &mut Editor) {
    const TITLE: &str = "A mod the editor did not make";
    if editor.foreign_ask.is_some() && !ui.is_popup_open(TITLE) {
        ui.open_popup(TITLE);
    }
    enum Answer {
        Anyway,
        Another,
        Cancel,
    }
    let mut answer = None;
    let asked = editor.foreign_ask.clone();
    ui.modal_popup(TITLE, || {
        let Some(ask) = &asked else {
            ui.close_current_popup();
            return;
        };
        ui.text(format!(
            "mods/{} is the mod \"{}\" (not made by the editor).",
            ask.mod_id, ask.name
        ));
        ui.text("Save into it anyway?");
        if ui.button("Save into it anyway") {
            answer = Some(Answer::Anyway);
        }
        ui.same_line();
        if ui.button("Choose another name") {
            answer = Some(Answer::Another);
        }
        ui.same_line();
        if ui.button("Cancel") || ui.is_key_pressed(Key::Escape) {
            answer = Some(Answer::Cancel);
        }
        if answer.is_some() {
            ui.close_current_popup();
        }
    });
    if editor.foreign_ask.is_some() && answer.is_none() && !ui.is_popup_open(TITLE) {
        // Closed by the popup's own Escape.
        answer = Some(Answer::Cancel);
    }
    let (Some(answer), Some(ask)) = (answer, asked) else {
        return;
    };
    editor.foreign_ask = None;
    editor.escape_eaten = !matches!(answer, Answer::Anyway);
    match answer {
        Answer::Anyway => {
            make_own(&ask.mod_id);
            editor.foreign_allowed.push(ask.mod_id);
            match ask.resume {
                Resume::Save => {
                    super::panel::save_now(editor);
                }
                Resume::Create => editor.form.create = true,
                Resume::Rally => super::rallies_ui::run_pending(editor),
            }
        }
        Answer::Another => {
            editor.rallies.pending = None;
            editor.message =
                "type another name in the Mod field (a mod that is not there is made)".to_owned();
        }
        Answer::Cancel => {
            editor.rallies.pending = None;
            editor.message = "not saved".to_owned();
        }
    }
}

/// The sentence about the mod `mod_id` a save went into: its folder and name, and, when it is off,
/// how to switch it on. A mod the editor made this session, or that it was asked to switch on, is
/// switched on when the editor closes.
pub(super) fn line(mod_id: &str) -> String {
    let Ok(id) = ModId::new(mod_id) else {
        return String::new();
    };
    let row = crate::mods::rows().into_iter().find(|r| r.id == mod_id);
    let name = row.as_ref().map(|r| r.name.clone()).or_else(|| {
        let text = super::save::read_text_limited(
            &super::save::mods_root().ok()?.join(mod_id).join("mod.toml"),
            rc2k_core::mods::MOST_MANIFEST_BYTES as u64,
        )
        .ok()?;
        rc2k_core::mods::manifest::Manifest::parse(&text)
            .ok()
            .map(|m| m.name)
    });
    let standing = match &row {
        _ if super::save::switch_on_pending(mod_id) => Standing::OnWhenClosed,
        Some(r) if r.enabled => Standing::On,
        _ => Standing::Off,
    };
    saved_line(&id, name.as_deref(), standing)
}
