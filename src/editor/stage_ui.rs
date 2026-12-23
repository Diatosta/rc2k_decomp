//! The stage of a mod in the N panel: what the editor saves as, and the form for a new stage made
//! from the one open.

use super::layout::Frame;
use super::state::{Editor, NewKind, Target};
use crate::platform::ffi::imgui::ui::{Condition, Ui, WindowFlags};
use rc2k_core::mods::id::ModId;
use rc2k_core::mods::manifest::Manifest;
use rc2k_core::stage_edit::mod_choice::{self, ModEntry};
use rc2k_core::stage_edit::new_stage::{LEAST_SPAN, MOST_SPAN, folder_name_of};

/// The list's entry for a mod that is not there yet.
const NEW_MOD: &str = "(a new mod...)";

/// The room a field's label has at the right of it, in font sizes.
const LABEL_EMS: f32 = 11.0;

/// A checkpoint of a new stage's starting road is about this many metres from the next.
const METRES_PER_CHECKPOINT: i32 = 8;

/// The stage of a mod: what the editor saves as, and the form for a new stage from the one open.
pub(super) fn stage_ui(ui: &Ui, editor: &mut Editor) {
    if let Target::Stage(stage) = &editor.target {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text(format!(
            "A stage of the mod {}: {} (the game's stage {}). Saving writes its whole course.",
            editor.mod_id,
            stage.name,
            super::words::stage(editor.stage)
        ));
        return;
    }
    if editor.modes.open.is_some() {
        // A mod's mode works on its own stages: the form for a new stage from this one does not apply.
        return;
    }
    let wide = ui.content_region_avail()[0];
    if ui.button_with_size("New stage of a mod from this one...", [wide, 0.0]) {
        editor.form.show = !editor.form.show;
    }
}

/// Whether the form for a new stage applies to what is open.
pub(super) fn form_applies(editor: &Editor) -> bool {
    matches!(editor.target, Target::Edits) && editor.modes.open.is_none()
}

/// The form for a new stage made from the one open, in a window of its own (its fields have room
/// for their labels there).
pub(super) fn window(ui: &Ui, editor: &mut Editor, frame: &Frame) {
    if !editor.form.show {
        editor.form.mods_read = false;
        return;
    }
    if !form_applies(editor) {
        editor.form.show = false;
        return;
    }
    let mut open = true;
    let size = [
        (frame.width * 0.4).min(frame.scale * 620.0),
        (frame.height * 0.7).min(frame.scale * 640.0),
    ];
    ui.window("New stage of a mod##edit_new_stage")
        .opened(&mut open)
        .flags(WindowFlags::NO_SAVED_SETTINGS)
        .size(size, Condition::Appearing)
        .position(
            [(frame.width - size[0]) / 2.0, frame.height * 0.12],
            Condition::Appearing,
        )
        .build(|| form(ui, editor));
    if !open {
        editor.form.show = false;
    }
}

/// The form's fields: each has the room its label needs at the right of it.
fn form(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    let _fields = ui.push_item_width(-ui.current_font_size() * LABEL_EMS);
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        super::hint::note(
            ui,
            "Makes a stage of a mod, looking like a game stage.",
            "Makes a stage in the mod named below, with its base stage's texts, map, pictures and settings. It is raced from a rally of the mod once the editor is closed.",
        );
    }
    if !editor.form.looks.is_empty() {
        // The scene shown is the preview: the stage's textures, sky, light and weather are what the
        // new stage has.
        let labels: Vec<&str> = editor.form.looks.iter().map(|(_, l)| l.as_str()).collect();
        let shown = editor
            .form
            .looks
            .iter()
            .position(|&(course, _)| course == editor.stage)
            .unwrap_or(0);
        let mut pick = shown;
        if ui.combo_simple_string("Look from", &mut pick, &labels) && pick != shown {
            editor.form.look_change = editor.form.looks.get(pick).map(|&(course, _)| course);
        }
        super::hint::note(
            ui,
            "The stage's textures, sky, light and weather.",
            "The textures, sky, light and weather of that stage (the scene shows them); its name, map and pictures are the base's too.",
        );
    }
    let mut kind = usize::from(editor.form.kind == NewKind::Copy);
    if ui.combo_simple_string(
        "Made of",
        &mut kind,
        &["Flat ground, straight road", "A copy of this stage"],
    ) {
        editor.form.kind = if kind == 0 {
            NewKind::Flat
        } else {
            NewKind::Copy
        };
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Start from flat ground with a straight road, or from a copy of the stage open now.",
        );
    }
    mod_choice_fields(ui, editor);
    if ui.input_text("Name", &mut editor.form.display).build() && !editor.form.name_typed {
        editor.form.name = folder_name_of(&editor.form.display);
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "The stage's name as the game shows it.");
    }
    if editor.form.name_typed {
        ui.input_text("Folder name", &mut editor.form.name).build();
        if ui.is_item_hovered() {
            super::hint::tip(ui, "The name of the stage's folder in the mod.");
        }
        if ui.small_button("Follow the name again") {
            editor.form.name_typed = false;
            editor.form.name = folder_name_of(&editor.form.display);
        }
    } else {
        ui.text_disabled(format!(
            "Folder: {} (follows the name until you type your own)",
            editor.form.name
        ));
        if ui.small_button("Type a folder name") {
            editor.form.name_typed = true;
        }
    }
    if editor.form.kind == NewKind::Flat {
        let mut metres = editor.form.span.saturating_mul(METRES_PER_CHECKPOINT);
        if ui.input_int("Length of road (m)", &mut metres) {
            editor.form.span = ((metres + METRES_PER_CHECKPOINT / 2) / METRES_PER_CHECKPOINT)
                .clamp(LEAST_SPAN as i32, MOST_SPAN as i32);
        }
        editor.form.span = editor.form.span.clamp(LEAST_SPAN as i32, MOST_SPAN as i32);
        ui.text_disabled(format!(
            "{} checkpoints ({LEAST_SPAN} to {MOST_SPAN}, about {METRES_PER_CHECKPOINT} m each)",
            editor.form.span
        ));
        super::hint::note(
            ui,
            "A straight road to start with.",
            "How long the stage's first straight road is. A road line you lay later replaces it.",
        );
    }
    let create_off = editor
        .form
        .display
        .trim()
        .is_empty()
        .then_some("name the stage first (Name)");
    if super::greyed::unless(ui, create_off, || ui.button("Create the stage in the mod")) {
        editor.form.create = true;
    }
}

/// The mods in the mods folder the editor can write into: the folders with a manifest it can read.
fn installed_mods() -> Vec<ModEntry> {
    let Ok(root) = super::save::mods_root() else {
        return Vec::new();
    };
    let Ok(folders) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let own = crate::mods::own_list::current();
    let found = folders
        .filter_map(Result::ok)
        .filter(|f| f.path().is_dir())
        .filter_map(|f| {
            let id = f.file_name().into_string().ok()?;
            ModId::new(&id).ok()?;
            let text = super::save::read_text_limited(
                &f.path().join("mod.toml"),
                rc2k_core::mods::MOST_MANIFEST_BYTES as u64,
            )
            .ok()?;
            let manifest = Manifest::parse(&text).ok()?;
            Some(ModEntry {
                by_editor: own.contains(&id),
                id,
                name: manifest.name,
            })
        })
        .collect();
    mod_choice::ordered(found)
}

/// The Mod field: a list of the mods that are there (the last one the form put a stage into
/// chosen first) and an entry for a new mod, whose id is then typed.
fn mod_choice_fields(ui: &Ui, editor: &mut Editor) {
    if !editor.form.mods_read {
        editor.form.mods_read = true;
        editor.form.mods = installed_mods();
        let chosen = mod_choice::preselected(
            &editor.form.mods,
            super::interface::last_stage_mod().as_deref(),
            &editor.mod_id,
        );
        editor.form.new_mod = chosen.is_none();
        if let Some(n) = chosen {
            editor.mod_id.clone_from(&editor.form.mods[n].id);
        }
    }
    let mut labels: Vec<String> = editor.form.mods.iter().map(ModEntry::label).collect();
    let new_place = mod_choice::new_mod_place(&editor.form.mods);
    labels.insert(new_place, NEW_MOD.to_owned());
    let shown = if editor.form.new_mod {
        new_place
    } else {
        editor
            .form
            .mods
            .iter()
            .position(|m| m.id == editor.mod_id)
            .map_or(new_place, |index| {
                mod_choice::place_of(&editor.form.mods, index)
            })
    };
    let mut pick = shown;
    if ui.combo_simple_string("Mod", &mut pick, &labels) && pick != shown {
        match mod_choice::mod_at(&editor.form.mods, pick) {
            Some(entry) => {
                editor.form.new_mod = false;
                editor.mod_id.clone_from(&entry.id);
            }
            None => {
                editor.form.new_mod = true;
                // A new mod needs an id of its own: not that of the mod that was chosen.
                if editor.form.mods.iter().any(|m| m.id == editor.mod_id) {
                    editor.mod_id.clear();
                }
            }
        }
    }
    if pick == new_place {
        ui.input_text("New mod's id", &mut editor.mod_id).build();
        super::hint::note(
            ui,
            "The id of the mod to make.",
            "Lower-case letters, digits, - and _. The mod is made with the stage (the tool shelf's Mod field is this one).",
        );
    } else {
        super::hint::note(
            ui,
            "The mod the stage goes into.",
            "The mods the editor made come first. A mod it did not make is asked about before the stage is written into it; a stage name the mod already has is refused.",
        );
    }
}
