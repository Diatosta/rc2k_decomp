//! The stage of a mod in the N panel: what the editor saves as, and the form for a new stage made
//! from the one open.

use super::state::{Editor, NewKind, Target};
use crate::platform::ffi::imgui::ui::{TreeNodeFlags, Ui};
use rc2k_core::stage_edit::new_stage::{LEAST_SPAN, MOST_SPAN};

/// A checkpoint of a new stage's starting road is about this many metres from the next.
const METRES_PER_CHECKPOINT: i32 = 8;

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
    if editor.modes.open.is_some() {
        // A mod's mode works on its own stages: the form for a new stage from this one does not apply.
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
        super::hint::note(
            ui,
            "Makes a stage of a mod, looking like a game stage.",
            "Makes a stage in the mod named below (its field is further down), with its base stage's (the stage it looks \
             from) texts, map, pictures and settings. It is raced from a rally of the mod (rallies/<name>.toml) once the editor is closed.",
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
    ui.input_text("Mod", &mut editor.mod_id).build();
    super::hint::note(
        ui,
        "The mod the stage goes into.",
        "The mod the stage goes into (the tool shelf's Mod field is this one); one that is not there is made.",
    );
    ui.input_text("Stage name", &mut editor.form.name).build();
    ui.input_text("Shown as", &mut editor.form.display).build();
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
            "Only the straight road the blank stage starts with: a road line laid later (the Lines tool) replaces it.",
        );
    }
    let create_off = editor
        .form
        .name
        .trim()
        .is_empty()
        .then_some("name the stage first (Stage name)");
    if super::greyed::unless(ui, create_off, || ui.button("Create the stage in the mod")) {
        editor.form.create = true;
    }
}
