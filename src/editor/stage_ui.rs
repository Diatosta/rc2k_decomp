//! The stage of a mod in the N panel: what the editor saves as, and the form for a new stage made
//! from the one open.

use super::state::{Editor, NewKind, Target};
use crate::platform::ffi::imgui::ui::{TreeNodeFlags, Ui};

/// The stage of a mod: what the editor saves as, and the form for a new stage from the one open.
pub(super) fn stage_ui(ui: &Ui, editor: &mut Editor) {
    if let Target::Stage(stage) = &editor.target {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text(format!(
            "A stage of the mod {}: {} (the game's stage {}). Saving writes its whole course.",
            editor.mod_id, stage.name, editor.stage
        ));
        return;
    }
    if std::mem::take(&mut editor.form.show) {
        ui.set_next_item_open(true);
    }
    if !ui.collapsing_header("New stage of a mod from this one", TreeNodeFlags::empty()) {
        return;
    }
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(
            "Makes a stage in the mod named below (its field is further down), with this stage's texts, map, pictures and \
             settings. It is raced from a rally of the mod (rallies/<name>.toml) once the editor is closed.",
        );
    }
    let mut kind = usize::from(editor.form.kind == NewKind::Copy);
    if ui.combo_simple_string(
        "Made of",
        &mut kind,
        &[
            "Flat ground with a straight road",
            "A copy of this stage as it is now",
        ],
    ) {
        editor.form.kind = if kind == 0 {
            NewKind::Flat
        } else {
            NewKind::Copy
        };
    }
    ui.input_text("Stage name", &mut editor.form.name).build();
    ui.input_text("Shown as", &mut editor.form.display).build();
    if editor.form.kind == NewKind::Flat {
        ui.input_int("Checkpoints of road", &mut editor.form.span);
    }
    if ui.button("Create the stage in the mod") {
        editor.form.create = true;
    }
}
